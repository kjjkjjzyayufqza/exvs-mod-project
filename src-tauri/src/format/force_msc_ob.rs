//! Lower verified Force callback IR into this project's actual unit MSC compiler.
//!
//! Source modules, native service indices, resource IDs and target addresses are
//! profile data. An image-matched native binding and explicit value adaptations
//! are required before a host operation can become an OB syscall. This backend
//! emits a callable state-machine library, not a replacement action scheduler.

use super::force_msc::{
    BinaryOperation, Destination, ExecutableProgram, Instruction, ServiceIdentity, Value,
};
use super::force_msc_bindings::{
    ArgumentProjection, BindingRegistry, MappingEvidence, ServiceBinding, TargetExecutionScope,
    TargetMapping,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
const MAX_ADAPTATIONS: usize = 65_536;
const MAX_REMAP_ENTRIES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum ProjectionValue {
    SourceArgument(usize),
    Owner,
    CallContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordRemap {
    pub source: u32,
    pub target: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AdaptationKind {
    Identity,
    WordMap {
        entries: Vec<WordRemap>,
    },
    /// Wrapping signed multiplication, truncation toward zero, then wrapping bias.
    SignedRatio {
        numerator: i32,
        denominator: i32,
        bias: i32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectionAdaptation {
    pub projection: ProjectionValue,
    pub source_units: String,
    pub target_units: String,
    pub evidence: Vec<String>,
    pub adaptation: AdaptationKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingAdaptations {
    pub vector_index: u16,
    pub selector_prefix: Vec<u32>,
    pub values: Vec<ProjectionAdaptation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObOptions {
    pub target_image_sha256: String,
    pub target_execution_scope: TargetExecutionScope,
    pub namespace: String,
    /// Every projected source word needs an explicit identity or conversion policy.
    pub adaptations: Vec<BindingAdaptations>,
    /// Reviewed stateful/corrected adapters, rather than a guessed syscall alias.
    pub shims: Vec<MscShim>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MscShim {
    pub service: ServiceIdentity,
    pub vector_index: u16,
    pub selector_prefix: Vec<u32>,
    pub argument_words: usize,
    pub target_image_sha256: String,
    pub target_execution_scope: TargetExecutionScope,
    pub evidence_level: MappingEvidence,
    pub source_evidence: Vec<String>,
    pub target_evidence: Vec<String>,
    pub state_ownership: String,
    pub model_resource_clock_contract: String,
    /// int function(owner, callContext, sourceArg0, ..., sourceArgN).
    pub function_symbol: String,
    /// void function(); must reset all adapter-owned persistent state.
    pub reset_symbol: String,
    /// Definitions supplied as reviewed profile data; compiled by the same MSC parser.
    pub msc_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObArtifact {
    pub c_source: String,
    pub target_image_sha256: String,
    pub target_execution_scope: TargetExecutionScope,
    pub source_service: ServiceIdentity,
    pub executable_callback_indices: Vec<u32>,
    pub unsupported_callback_indices: Vec<u32>,
    pub syscalls: Vec<u16>,
    pub execute_symbol: String,
    pub reset_symbol: String,
    /// Total slots in the generated execute function's native BEGIN frame.
    pub execute_frame_words: usize,
    /// Maximum pre-BEGIN stack top passing this prologue only. This is not a
    /// proof of temporary-expression, nested-callee or scheduler headroom.
    pub prologue_max_entry_stack_words: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObCompiledArtifact {
    pub source: ObArtifact,
    pub bytecode: Vec<u8>,
}

fn fail(value: impl AsRef<str>) -> String {
    format!("Force OB backend: {}", value.as_ref())
}
fn hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit())
}
fn literal(value: u32) -> String {
    format!("0x{value:08X}")
}
fn evidence(values: &[String]) -> bool {
    !values.is_empty() && values.iter().all(|x| !x.trim().is_empty())
}

fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 128
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn validate_options(options: &ObOptions) -> Result<(), String> {
    options.target_execution_scope.validate().map_err(fail)?;
    let mut chars = options.namespace.bytes();
    if !hash(&options.target_image_sha256)
        || options.namespace.len() > 64
        || !chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err(fail("invalid target image or source namespace"));
    }
    if options.adaptations.len() > MAX_ADAPTATIONS {
        return Err(fail("too many adaptation groups"));
    }
    if options.shims.len() > MAX_ADAPTATIONS {
        return Err(fail("too many service shims"));
    }
    let mut symbols = BTreeSet::new();
    let mut shared_sources = BTreeMap::new();
    for (index, shim) in options.shims.iter().enumerate() {
        if !hash(&shim.service.module_image_sha256)
            || shim.service.interface_id.trim().is_empty()
            || !shim
                .target_image_sha256
                .eq_ignore_ascii_case(&options.target_image_sha256)
            || shim.target_execution_scope != options.target_execution_scope
            || shim.evidence_level == MappingEvidence::SourceOnly
            || !evidence(&shim.source_evidence)
            || !evidence(&shim.target_evidence)
            || shim.argument_words > 64
            || shim.selector_prefix.len() > shim.argument_words
            || shim.state_ownership.trim().is_empty()
            || shim.model_resource_clock_contract.trim().is_empty()
            || !identifier(&shim.function_symbol)
            || !identifier(&shim.reset_symbol)
            || shim.function_symbol == "main"
            || shim.reset_symbol == "main"
            || shim.msc_source.trim().is_empty()
            || shim.msc_source.len() > MAX_SOURCE_BYTES
        {
            return Err(fail("shim needs matched identity/execution scope, native evidence, explicit ownership and valid source symbols"));
        }
        let unit = crate::msc_toolchain::compile::parse::parse_unit(&shim.msc_source)
            .map_err(|e| fail(format!("shim MSC source: {e}")))?;
        let entry = unit
            .functions
            .iter()
            .find(|f| f.name == shim.function_symbol)
            .ok_or_else(|| fail("shim entry function is absent"))?;
        let reset = unit
            .functions
            .iter()
            .find(|f| f.name == shim.reset_symbol)
            .ok_or_else(|| fail("shim reset function is absent"))?;
        if entry.ret != "int"
            || entry.args.len() != shim.argument_words + 2
            || entry.args.iter().any(|(ty, _)| ty != "int")
            || reset.ret != "void"
            || !reset.args.is_empty()
        {
            return Err(fail(
                "shim entry/reset signatures do not match the declared native-word ABI",
            ));
        }
        let inventory = (
            unit.globals.clone(),
            unit.functions
                .iter()
                .map(|function| {
                    (
                        function.name.clone(),
                        function.ret.clone(),
                        function.args.clone(),
                    )
                })
                .collect::<Vec<_>>(),
        );
        let mut inventory_names = BTreeSet::new();
        for name in unit
            .functions
            .iter()
            .map(|f| &f.name)
            .chain(unit.globals.iter().map(|(_, name)| name))
        {
            if name == "main"
                || name.starts_with(&format!("{}_", options.namespace))
                || !inventory_names.insert(name.clone())
            {
                return Err(fail(
                    "shim symbols collide with generated state, entry points or another adapter",
                ));
            }
        }
        if let Some(previous) = shared_sources.get(shim.msc_source.as_str()) {
            if previous != &inventory {
                return Err(fail(
                    "exact shared shim source has a different parsed symbol inventory",
                ));
            }
        } else {
            for name in inventory_names {
                if !symbols.insert(name) {
                    return Err(fail(
                        "shim symbols collide with a nonidentical adapter source",
                    ));
                }
            }
            shared_sources.insert(shim.msc_source.as_str(), inventory);
        }
        if options.shims[..index].iter().any(|s| {
            s.service == shim.service
                && s.vector_index == shim.vector_index
                && s.selector_prefix == shim.selector_prefix
                && s.argument_words == shim.argument_words
        }) {
            return Err(fail("ambiguous image-scoped service shim"));
        }
    }
    for (index, group) in options.adaptations.iter().enumerate() {
        if options.adaptations[..index].iter().any(|g| {
            g.vector_index == group.vector_index && g.selector_prefix == group.selector_prefix
        }) {
            return Err(fail("duplicate adaptation slot/selector group"));
        }
        for (index, value) in group.values.iter().enumerate() {
            if value.source_units.trim().is_empty()
                || value.target_units.trim().is_empty()
                || !evidence(&value.evidence)
                || group.values[..index]
                    .iter()
                    .any(|v| v.projection == value.projection)
            {
                return Err(fail(
                    "adaptation needs unique projection, units and evidence",
                ));
            }
            match &value.adaptation {
                AdaptationKind::Identity => {}
                AdaptationKind::SignedRatio { denominator, .. } if *denominator != 0 => {}
                AdaptationKind::SignedRatio { .. } => {
                    return Err(fail("zero adaptation denominator"))
                }
                AdaptationKind::WordMap { entries } => {
                    if entries.is_empty() || entries.len() > MAX_REMAP_ENTRIES {
                        return Err(fail("resource/value map outside 1..4096"));
                    }
                    let mut keys = BTreeSet::new();
                    if entries.iter().any(|row| !keys.insert(row.source)) {
                        return Err(fail("duplicate source resource/value key"));
                    }
                }
            }
        }
    }
    Ok(())
}

struct Emitter<'a> {
    source: String,
    options: &'a ObOptions,
    executable: &'a ExecutableProgram,
    registry: &'a BindingRegistry,
    syscalls: BTreeSet<u16>,
    // Declaration identity is not just an entry name: exact shared source can
    // describe operations belonging to distinct source interfaces.
    used_shims: BTreeSet<usize>,
}

impl<'a> Emitter<'a> {
    fn line(&mut self, line: impl AsRef<str>) -> Result<(), String> {
        if self
            .source
            .len()
            .saturating_add(line.as_ref().len())
            .saturating_add(1)
            > MAX_SOURCE_BYTES
        {
            return Err(fail("generated source exceeds 8 MiB"));
        }
        self.source.push_str(line.as_ref());
        self.source.push('\n');
        Ok(())
    }
    fn name(&self, suffix: impl AsRef<str>) -> String {
        format!("{}_{}", self.options.namespace, suffix.as_ref())
    }
    fn value(&self, value: Value) -> String {
        match value {
            Value::Immediate(v) => literal(v),
            Value::Object(i) => self.name(format!("object_{i}")),
            Value::Argument(i) => self.name(format!("argument_{i}")),
            Value::Local(i) => self.name(format!("local_{i}")),
            Value::ContextFlags => self.name("flags"),
            Value::ContextReturn => self.name("context_return"),
            Value::ErrorVector => self.name("error_vector"),
        }
    }
    fn destination(&self, value: Destination) -> String {
        self.value(match value {
            Destination::Object(i) => Value::Object(i),
            Destination::Argument(i) => Value::Argument(i),
            Destination::Local(i) => Value::Local(i),
            Destination::ContextFlags => Value::ContextFlags,
            Destination::ContextReturn => Value::ContextReturn,
            Destination::ErrorVector => Value::ErrorVector,
        })
    }
    fn assign(&mut self, destination: &str, expression: impl AsRef<str>) -> Result<(), String> {
        self.line(format!("{destination} = {};", expression.as_ref()))
    }
    fn fault(&mut self, code: u32) -> Result<(), String> {
        self.assign(&self.name("fault"), literal(code))?;
        self.line("return 4;")
    }
    fn signal(&mut self, code: u32) -> Result<(), String> {
        self.assign(&self.name("signal"), literal(code))?;
        self.line("return 3;")
    }
    fn next(&mut self, pc: usize) -> Result<(), String> {
        self.assign(&self.name("pc"), pc.to_string())?;
        self.line("continue;")
    }
    fn divide(&mut self, destination: &str, left: &str, right: &str) -> Result<(), String> {
        self.line(format!("if ({right} == 0) {{"))?;
        self.fault(3)?;
        self.line("}")?;
        self.line(format!("if ({left} == 0x80000000) {{"))?;
        self.line(format!("if ({right} == 0xFFFFFFFF) {{"))?;
        self.assign(destination, "0x80000000")?;
        self.line("} else {")?;
        self.assign(destination, format!("{left} / {right}"))?;
        self.line("}")?;
        self.line("} else {")?;
        self.assign(destination, format!("{left} / {right}"))?;
        self.line("}")
    }
    fn binary(
        &mut self,
        destination: Destination,
        operation: BinaryOperation,
        left: Value,
        right: Value,
    ) -> Result<(), String> {
        let destination = self.destination(destination);
        let left = self.value(left);
        let right = self.value(right);
        if matches!(operation, BinaryOperation::SignedDivide) {
            return self.divide(&destination, &left, &right);
        }
        let operator = match operation {
            BinaryOperation::Add => "+",
            BinaryOperation::Subtract => "-",
            BinaryOperation::Multiply => "*",
            BinaryOperation::BitAnd => "&",
            BinaryOperation::BitOr => "|",
            BinaryOperation::BitXor => "^",
            BinaryOperation::Equal => "==",
            BinaryOperation::NotEqual => "!=",
            BinaryOperation::UnsignedLessThan | BinaryOperation::SignedLessThan => "<",
            BinaryOperation::UnsignedLessOrEqual | BinaryOperation::SignedLessOrEqual => "<=",
            BinaryOperation::SignedDivide => unreachable!(),
        };
        let expression = if matches!(
            operation,
            BinaryOperation::UnsignedLessThan | BinaryOperation::UnsignedLessOrEqual
        ) {
            format!("({left} ^ 0x80000000) {operator} ({right} ^ 0x80000000)")
        } else {
            format!("{left} {operator} {right}")
        };
        self.assign(&destination, expression)
    }
    fn adaptation(
        &self,
        binding: &ServiceBinding,
        projection: &ProjectionValue,
    ) -> Result<&ProjectionAdaptation, String> {
        self.options
            .adaptations
            .iter()
            .find(|g| {
                g.vector_index == binding.vector_index
                    && g.selector_prefix == binding.selector_prefix
            })
            .and_then(|g| g.values.iter().find(|v| &v.projection == projection))
            .ok_or_else(|| {
                fail(format!(
                    "slot {} selector {:?} needs explicit adaptation for {projection:?}",
                    binding.vector_index, binding.selector_prefix
                ))
            })
    }
    fn projected(
        &mut self,
        binding: &ServiceBinding,
        projection: &ArgumentProjection,
        index: usize,
        args: &[Value],
    ) -> Result<String, String> {
        let (key, expression) = match projection {
            ArgumentProjection::Literal(value) => return Ok(literal(*value)),
            ArgumentProjection::SourceArgument(i) => {
                (ProjectionValue::SourceArgument(*i), self.value(args[*i]))
            }
            ArgumentProjection::Owner => (
                ProjectionValue::Owner,
                self.value(Value::Object(
                    self.executable.program().layout.owner_object_word,
                )),
            ),
            ArgumentProjection::CallContext => (
                ProjectionValue::CallContext,
                self.value(Value::Object(
                    self.executable.program().layout.call_context_object_word,
                )),
            ),
        };
        let adaptation = self.adaptation(binding, &key)?.clone();
        let destination = self.name(format!("projected_{index}"));
        self.assign(&destination, expression)?;
        match adaptation.adaptation {
            AdaptationKind::Identity => {}
            AdaptationKind::SignedRatio {
                numerator,
                denominator,
                bias,
            } => {
                self.assign(
                    &destination,
                    format!("{destination} * {}", literal(numerator as u32)),
                )?;
                self.divide(&destination, &destination, &literal(denominator as u32))?;
                self.assign(
                    &destination,
                    format!("{destination} + {}", literal(bias as u32)),
                )?;
            }
            AdaptationKind::WordMap { entries } => {
                self.assign(&self.name("map_found"), "0")?;
                // Compare a preserved input, never a previously mapped output.
                self.assign(&self.name("map_input"), &destination)?;
                for row in entries {
                    self.line(format!(
                        "if ({} == {}) {{",
                        self.name("map_input"),
                        literal(row.source)
                    ))?;
                    self.assign(&destination, literal(row.target))?;
                    self.assign(&self.name("map_found"), "1")?;
                    self.line("}")?;
                }
                self.line(format!("if ({} == 0) {{", self.name("map_found")))?;
                self.fault(7)?;
                self.line("}")?;
            }
        }
        Ok(destination)
    }
    fn host_call(
        &mut self,
        slot: u16,
        args: &[Value],
        destination: Option<Destination>,
        site: Option<u32>,
        next: usize,
    ) -> Result<(), String> {
        let program = self.executable.program();
        let contract = self
            .registry
            .contracts()
            .iter()
            .find(|c| c.service == program.service)
            .ok_or_else(|| fail("no image-scoped source service contract"))?;
        if slot >= contract.vector_slots {
            return Err(fail("host vector index outside source contract"));
        }
        let mut groups: BTreeMap<Vec<u32>, Vec<ServiceBinding>> = BTreeMap::new();
        for binding in contract.bindings.iter().filter(|b| b.vector_index == slot) {
            // Exclude only prefixes proved impossible by an immediate source value.
            if binding.selector_prefix.iter().enumerate().any(|(i, expected)| matches!(args.get(i), Some(Value::Immediate(actual)) if actual != expected)) { continue; }
            groups
                .entry(binding.selector_prefix.clone())
                .or_default()
                .push(binding.clone());
        }
        if groups.is_empty() {
            return Err(fail(format!(
                "slot {slot} has no selector binding at source {site:?}"
            )));
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        let mut guaranteed_match = false;
        groups.retain(|(prefix, _)| {
            if guaranteed_match {
                return false;
            }
            if prefix.len() <= args.len()
                && prefix
                    .iter()
                    .enumerate()
                    .all(|(i, v)| matches!(args[i],Value::Immediate(actual) if actual==*v))
            {
                guaranteed_match = true;
            }
            true
        });
        let policy = &program.continuation;
        self.line(format!(
            "if ({} == 0) {{",
            self.name(format!("available_{slot}"))
        ))?;
        self.assign(&self.name("error_vector"), literal(u32::from(slot)))?;
        self.assign(
            &self.name("flags"),
            format!(
                "{} | {}",
                self.name("flags"),
                literal(policy.missing_vector_or_mask)
            ),
        )?;
        self.signal(policy.host_signal_code)?;
        self.line("}")?;
        self.assign(&self.name("selected"), "0")?;
        for (prefix, bindings) in groups {
            let condition = if prefix.len() > args.len() {
                "0".to_string()
            } else if prefix.is_empty() {
                "1".to_string()
            } else {
                prefix
                    .iter()
                    .enumerate()
                    .map(|(i, v)| format!("({} == {})", self.value(args[i]), literal(*v)))
                    .collect::<Vec<_>>()
                    .join(" && ")
            };
            self.line(format!("if ({} == 0) {{", self.name("selected")))?;
            self.line(format!("if ({condition}) {{"))?;
            self.assign(&self.name("selected"), "1")?;
            // Specificity is selected BEFORE checking arity; never fall back.
            let binding = bindings
                .into_iter()
                .find(|b| args.len() >= b.min_argument_words && args.len() <= b.max_argument_words);
            if let Some(binding) = binding {
                let shim = self
                    .options
                    .shims
                    .iter()
                    .enumerate()
                    .find(|(_, s)| {
                        s.service == program.service
                            && s.vector_index == slot
                            && s.selector_prefix == prefix
                            && s.argument_words == args.len()
                    })
                    .map(|(index, shim)| (index, shim.clone()));
                if let Some((index, shim)) = shim {
                    self.used_shims.insert(index);
                    let mut forwarded = vec![
                        self.value(Value::Object(program.layout.owner_object_word)),
                        self.value(Value::Object(program.layout.call_context_object_word)),
                    ];
                    forwarded.extend(args.iter().map(|v| self.value(*v)));
                    self.assign(
                        &self.name("host_result"),
                        format!("{}({})", shim.function_symbol, forwarded.join(", ")),
                    )?;
                    if let Some(destination) = destination {
                        self.assign(&self.destination(destination), self.name("host_result"))?;
                    }
                } else {
                    let (image, scope, syscall, projections, level, refs) = match &binding.target {
                        TargetMapping::Unresolved { reason } => {
                            return Err(fail(format!("slot {slot} selector {prefix:?}: {reason}")))
                        }
                        TargetMapping::Msc {
                            image_sha256,
                            execution_scope,
                            syscall,
                            arguments,
                            evidence_level,
                            evidence,
                        } => (
                            image_sha256,
                            execution_scope,
                            *syscall,
                            arguments,
                            *evidence_level,
                            evidence,
                        ),
                    };
                    if !image.eq_ignore_ascii_case(&self.options.target_image_sha256)
                        || scope.as_ref() != Some(&self.options.target_execution_scope)
                        || level == MappingEvidence::SourceOnly
                        || !evidence(refs)
                        || syscall > 0x75
                    {
                        return Err(fail("target mapping lacks matched image/execution scope/native evidence or supported MSC syscall"));
                    }
                    let mut projected = Vec::new();
                    for (index, projection) in projections.iter().enumerate() {
                        projected.push(self.projected(&binding, projection, index, args)?);
                    }
                    self.line(format!(
                        "// Source slot {slot}, call site {}; explicit native binding.",
                        site.map(literal).unwrap_or_else(|| "unrecorded".into())
                    ))?;
                    self.assign(
                        &self.name("host_result"),
                        format!("sys_{syscall:X}({})", projected.join(", ")),
                    )?;
                    self.syscalls.insert(syscall);
                    if let Some(destination) = destination {
                        self.assign(&self.destination(destination), self.name("host_result"))?;
                    }
                }
            } else {
                self.fault(6)?;
            }
            self.line("}")?;
            self.line("}")?;
        }
        self.line(format!("if ({} == 0) {{", self.name("selected")))?;
        self.fault(6)?;
        self.line("}")?;
        self.line(format!(
            "if (({} & {}) != 0) {{",
            self.name("flags"),
            literal(policy.post_call_block_mask)
        ))?;
        self.assign(
            &self.name("flags"),
            format!(
                "{} | {}",
                self.name("flags"),
                literal(policy.post_call_or_mask)
            ),
        )?;
        self.signal(policy.host_signal_code)?;
        self.line("}")?;
        self.next(next)
    }
}

/// Emit a callable MSC-C library. No file write, repack, scheduler or runtime launch.
pub fn emit_source(
    executable: &ExecutableProgram,
    registry: &BindingRegistry,
    options: &ObOptions,
) -> Result<ObArtifact, String> {
    validate_options(options)?;
    let program = executable.program();
    let coverage = executable.coverage();
    let slots: BTreeSet<_> = program
        .callbacks
        .iter()
        .filter_map(|c| c.instructions.as_ref())
        .flatten()
        .filter_map(|i| {
            if let Instruction::HostCall { vector_index, .. } = i {
                Some(*vector_index)
            } else {
                None
            }
        })
        .collect();
    let globals = program.layout.object_words + program.layout.argument_words + 8 + slots.len();
    let mut budgeted_sources = BTreeSet::new();
    let shim_globals = options
        .shims
        .iter()
        .filter(|s| s.service == program.service)
        .filter(|s| budgeted_sources.insert(s.msc_source.as_str()))
        .map(|s| {
            crate::msc_toolchain::compile::parse::parse_unit(&s.msc_source).map(|u| u.globals.len())
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(fail)?
        .into_iter()
        .sum::<usize>();
    if globals.saturating_add(shim_globals) > 65_536 {
        return Err(fail("source state exceeds MSC 16-bit variable-index space"));
    }
    let locals = program
        .callbacks
        .iter()
        .map(|c| c.local_words)
        .max()
        .unwrap_or(0);
    // Two parameters, six executor temporaries, callback locals, 64 projected
    // words and the source argument handoff bank. A normal entry already has
    // its two supplied arguments and an argc marker before BEGIN executes.
    let execute_frame_words = 72 + locals + program.layout.argument_words;
    if execute_frame_words + 3 >= 1024 {
        return Err(fail(format!("execute frame needs {execute_frame_words} words; native BEGIN rejects minimum entry 3 + frame >= 1024")));
    }
    let mut e = Emitter {
        source: String::new(),
        options,
        executable,
        registry,
        syscalls: BTreeSet::new(),
        used_shims: BTreeSet::new(),
    };
    e.line("// AI decision (2026-11-01): Lower explicit callback IR without guessing native service equivalence.")?;
    e.line("// Origin: AI-assisted MSC generation; image-scoped bindings and explicit state ownership.")?;
    for i in 0..program.layout.object_words {
        e.line(format!("int {};", e.name(format!("object_{i}"))))?;
    }
    for i in 0..program.layout.argument_words {
        e.line(format!("int {};", e.name(format!("argument_{i}"))))?;
    }
    for suffix in [
        "flags",
        "context_return",
        "error_vector",
        "callback",
        "result",
        "signal",
        "fault",
        "steps",
    ] {
        e.line(format!("int {};", e.name(suffix)))?;
    }
    for slot in &slots {
        e.line(format!("int {};", e.name(format!("available_{slot}"))))?;
    }
    e.line("void main() { }")?;
    e.line(format!(
        "int {}(int entry, int limit) {{",
        e.name("execute")
    ))?;
    for suffix in [
        "pc",
        "selected",
        "host_result",
        "map_found",
        "map_input",
        "known",
    ] {
        e.line(format!("int {} = 0;", e.name(suffix)))?;
    }
    for i in 0..locals {
        e.line(format!("int {} = 0;", e.name(format!("local_{i}"))))?;
    }
    for i in 0..64 {
        e.line(format!("int {} = 0;", e.name(format!("projected_{i}"))))?;
    }
    for i in 0..program.layout.argument_words {
        e.line(format!("int {} = 0;", e.name(format!("handoff_{i}"))))?;
    }
    e.assign(&e.name("fault"), "0")?;
    e.assign(&e.name("signal"), "0")?;
    e.assign(&e.name("steps"), "0")?;
    e.line("if (limit <= 0) {")?;
    e.fault(1)?;
    e.line("}")?;
    e.line("if (limit > 1000000) {")?;
    e.fault(1)?;
    e.line("}")?;
    e.line(format!(
        "if (({} & {}) != 0) {{ return 2; }}",
        e.name("flags"),
        literal(program.continuation.entry_block_mask)
    ))?;
    if program.callbacks.is_empty() {
        return Err(fail("no declared callbacks"));
    }
    // A flat chain avoids a deeply recursive OR AST for large dynamic registries.
    for callback in &program.callbacks {
        e.line(format!("if (entry == {}) {{", literal(callback.index)))?;
        e.assign(&e.name("known"), "1")?;
        e.line("}")?;
    }
    e.line(format!("if ({} == 0) {{", e.name("known")))?;
    e.fault(2)?;
    e.line("}")?;
    e.assign(&e.name("callback"), "entry")?;
    e.line(format!("while ({} < limit) {{", e.name("steps")))?;
    e.assign(&e.name("steps"), format!("{} + 1", e.name("steps")))?;
    for callback in &program.callbacks {
        e.line(format!(
            "if ({} == {}) {{",
            e.name("callback"),
            literal(callback.index)
        ))?;
        if let Some(body) = &callback.instructions {
            for (pc, instruction) in body.iter().enumerate() {
                e.line(format!("if ({} == {pc}) {{", e.name("pc")))?;
                match instruction {
                    Instruction::Set { destination, value } => {
                        e.assign(&e.destination(*destination), e.value(*value))?;
                        e.next(pc + 1)?;
                    }
                    Instruction::Binary {
                        destination,
                        operation,
                        left,
                        right,
                    } => {
                        e.binary(*destination, *operation, *left, *right)?;
                        e.next(pc + 1)?;
                    }
                    Instruction::Branch {
                        condition,
                        if_zero,
                        if_nonzero,
                    } => {
                        e.line(format!("if ({} == 0) {{", e.value(*condition)))?;
                        e.assign(&e.name("pc"), if_zero.to_string())?;
                        e.line("} else {")?;
                        e.assign(&e.name("pc"), if_nonzero.to_string())?;
                        e.line("}")?;
                        e.line("continue;")?;
                    }
                    Instruction::Jump { target } => e.next(*target)?,
                    Instruction::HostCall {
                        vector_index,
                        arguments,
                        destination,
                        source_address,
                    } => e.host_call(
                        *vector_index,
                        arguments,
                        *destination,
                        *source_address,
                        pc + 1,
                    )?,
                    Instruction::Handoff {
                        callback_index,
                        arguments,
                        clear_arguments_on_return,
                    } => {
                        if let Some(args) = arguments {
                            for (i, value) in args.iter().enumerate() {
                                e.assign(&e.name(format!("handoff_{i}")), e.value(*value))?;
                            }
                            for i in 0..program.layout.argument_words {
                                let rhs = if i < args.len() {
                                    e.name(format!("handoff_{i}"))
                                } else {
                                    "0".into()
                                };
                                e.assign(&e.name(format!("argument_{i}")), rhs)?;
                            }
                        }
                        if *clear_arguments_on_return {
                            e.assign(
                                &e.name("flags"),
                                format!(
                                    "{} | {}",
                                    e.name("flags"),
                                    literal(program.continuation.clear_arguments_after_return_mask)
                                ),
                            )?;
                        }
                        for i in 0..locals {
                            e.assign(&e.name(format!("local_{i}")), "0")?;
                        }
                        e.assign(&e.name("callback"), literal(*callback_index))?;
                        e.next(0)?;
                    }
                    Instruction::Return { value } => {
                        e.assign(&e.name("result"), e.value(*value))?;
                        let mask = program.continuation.clear_arguments_after_return_mask;
                        e.line(format!(
                            "if (({} & {}) != 0) {{",
                            e.name("flags"),
                            literal(mask)
                        ))?;
                        for i in 0..program.layout.argument_words {
                            e.assign(&e.name(format!("argument_{i}")), "0")?;
                        }
                        e.assign(
                            &e.name("flags"),
                            format!("{} & {}", e.name("flags"), literal(!mask)),
                        )?;
                        e.line("}")?;
                        e.line("return 1;")?;
                    }
                    Instruction::Signal { code } => e.signal(*code)?,
                }
                e.line("}")?;
            }
        }
        e.fault(2)?;
        e.line("}")?;
    }
    e.fault(2)?;
    e.line("}")?;
    e.assign(&e.name("fault"), "5")?;
    e.line("return 5;")?;
    e.line("}")?;
    e.line(format!("void {}() {{", e.name("reset")))?;
    // Only emitted module/selector/arity matches own reset effects. Cleanup
    // can still read the previous source owner and resource words.
    let mut reset_symbols = BTreeSet::new();
    for (index, shim) in options.shims.iter().enumerate() {
        if e.used_shims.contains(&index) && reset_symbols.insert(shim.reset_symbol.as_str()) {
            e.line(format!("{}();", shim.reset_symbol))?;
        }
    }
    for i in 0..program.layout.object_words {
        e.assign(&e.name(format!("object_{i}")), "0")?;
    }
    for i in 0..program.layout.argument_words {
        e.assign(&e.name(format!("argument_{i}")), "0")?;
    }
    for suffix in [
        "flags",
        "context_return",
        "error_vector",
        "callback",
        "result",
        "signal",
        "fault",
        "steps",
    ] {
        e.assign(&e.name(suffix), "0")?;
    }
    for slot in &slots {
        e.assign(&e.name(format!("available_{slot}")), "1")?;
    }
    e.line("}")?;
    let mut emitted_sources = BTreeSet::new();
    for (index, shim) in options.shims.iter().enumerate() {
        if e.used_shims.contains(&index) && emitted_sources.insert(shim.msc_source.as_str()) {
            e.line(format!(
                "// Reviewed stateful adapter {}; native evidence is profile-owned.",
                shim.function_symbol
            ))?;
            e.line(&shim.msc_source)?;
        }
    }
    e.line("// End, origin is AI-assisted MSC generation; image-scoped bindings and explicit state ownership.")?;
    Ok(ObArtifact {
        c_source: e.source,
        target_image_sha256: options.target_image_sha256.clone(),
        target_execution_scope: options.target_execution_scope.clone(),
        source_service: program.service.clone(),
        executable_callback_indices: coverage.executable_callback_indices,
        unsupported_callback_indices: coverage.unsupported_callback_indices,
        syscalls: e.syscalls.into_iter().collect(),
        execute_symbol: format!("{}_execute", options.namespace),
        reset_symbol: format!("{}_reset", options.namespace),
        execute_frame_words,
        prologue_max_entry_stack_words: 1023 - execute_frame_words,
    })
}

/// Compile through the repository's legacy-compatible Rust unit MSC path.
pub fn compile(
    executable: &ExecutableProgram,
    registry: &BindingRegistry,
    options: &ObOptions,
) -> Result<ObCompiledArtifact, String> {
    let source = emit_source(executable, registry, options)?;
    let bytecode = crate::msc_toolchain::compile_c(&source.c_source, false)
        .map_err(|e| fail(format!("MSC compiler: {e}")))?;
    let unit = crate::msc_toolchain::compile::parse::parse_unit(&source.c_source).map_err(fail)?;
    let function = unit
        .functions
        .iter()
        .position(|f| f.name == source.execute_symbol)
        .ok_or_else(|| fail("generated execute function missing"))?;
    let file = crate::msc_toolchain::binary::parse_msc(&bytecode).map_err(fail)?;
    let begin = file
        .scripts
        .get(function)
        .and_then(|script| script.commands().next())
        .ok_or_else(|| fail("compiled execute BEGIN missing"))?;
    if begin.u32_at(0) != Some(2) || begin.u32_at(1) != Some(source.execute_frame_words as u32) {
        return Err(fail(
            "compiled execute BEGIN differs from the guarded native frame requirement",
        ));
    }
    Ok(ObCompiledArtifact { source, bytecode })
}
