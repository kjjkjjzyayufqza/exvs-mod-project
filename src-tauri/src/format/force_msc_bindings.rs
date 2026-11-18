//! Validate image-scoped native service contracts before lowering a host call.
//!
//! A vector index belongs to its module interface. This registry never assumes
//! that a native slot has the same meaning as an MSC syscall with that number.
//! Source discoveries and target mappings are supplied as data. An unresolved
//! mapping remains inspectable but cannot produce a target invocation.

use super::force_msc::{HostRequest, ServiceIdentity};
use serde::{Deserialize, Serialize};

const MAX_VECTOR_SLOTS: u16 = 4096;
const MAX_ARGUMENT_WORDS: usize = 64;
const MAX_BINDINGS: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MappingEvidence {
    SourceOnly,
    NativeAbi,
    RuntimeConfirmed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum ArgumentProjection {
    Literal(u32),
    SourceArgument(usize),
    Owner,
    CallContext,
}

/// The same executable can install different syscall tables on different
/// script classes. A linework owner is also part of the native calling context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetExecutionScope {
    pub script_class: String,
    /// Native calling-context/linework ownership contract, not a model handle
    /// or an assertion that two live objects with this label are interchangeable.
    pub linework_owner: String,
}

impl TargetExecutionScope {
    pub fn validate(&self) -> Result<(), String> {
        if self.script_class.trim().is_empty() || self.linework_owner.trim().is_empty() {
            return Err(fail("target script class and linework owner must be explicit"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TargetMapping {
    Unresolved {
        reason: String,
    },
    Msc {
        image_sha256: String,
        /// Legacy descriptors can be inspected, but cannot lower without scope.
        #[serde(default)]
        execution_scope: Option<TargetExecutionScope>,
        syscall: u16,
        arguments: Vec<ArgumentProjection>,
        evidence_level: MappingEvidence,
        evidence: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceBinding {
    pub vector_index: u16,
    /// Exact leading argument words. Empty matches every selector on this slot.
    pub selector_prefix: Vec<u32>,
    pub min_argument_words: usize,
    pub max_argument_words: usize,
    pub semantic: String,
    pub native_entry: Option<u32>,
    pub source_evidence: Vec<String>,
    pub target: TargetMapping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceContract {
    pub service: ServiceIdentity,
    pub engine_image_sha256: String,
    pub vector_slots: u16,
    pub bindings: Vec<ServiceBinding>,
}

#[derive(Debug, Clone)]
pub struct BindingRegistry {
    contracts: Vec<ServiceContract>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoweredMscCall {
    pub target_image_sha256: String,
    pub target_execution_scope: TargetExecutionScope,
    pub syscall: u16,
    pub arguments: Vec<u32>,
    pub source_service: ServiceIdentity,
    pub source_vector_index: u16,
    pub source_address: Option<u32>,
    pub semantic: String,
}

fn fail(message: impl AsRef<str>) -> String {
    format!("Force service binding: {}", message.as_ref())
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn has_evidence(items: &[String]) -> bool {
    !items.is_empty() && items.iter().all(|item| !item.trim().is_empty())
}

impl BindingRegistry {
    pub fn new(contracts: Vec<ServiceContract>) -> Result<Self, String> {
        let mut total = 0usize;
        for (index, contract) in contracts.iter().enumerate() {
            if !valid_hash(&contract.service.module_image_sha256)
                || !valid_hash(&contract.engine_image_sha256)
                || contract.service.interface_id.trim().is_empty()
            {
                return Err(fail("invalid module, engine image, or interface identity"));
            }
            if contract.vector_slots == 0 || contract.vector_slots > MAX_VECTOR_SLOTS {
                return Err(fail("invalid service vector length"));
            }
            if contracts[..index]
                .iter()
                .any(|other| other.service == contract.service)
            {
                return Err(fail("duplicate service identity"));
            }
            total = total
                .checked_add(contract.bindings.len())
                .ok_or_else(|| fail("binding count overflow"))?;
            if total > MAX_BINDINGS {
                return Err(fail("too many service bindings"));
            }
            for (binding_index, binding) in contract.bindings.iter().enumerate() {
                if binding.vector_index >= contract.vector_slots
                    || binding.min_argument_words > binding.max_argument_words
                    || binding.max_argument_words > MAX_ARGUMENT_WORDS
                    || binding.selector_prefix.len() > binding.min_argument_words
                    || binding.semantic.trim().is_empty()
                    || !has_evidence(&binding.source_evidence)
                {
                    return Err(fail("invalid slot, arity, selector, or source evidence"));
                }
                if contract.bindings[..binding_index].iter().any(|other| {
                    other.vector_index == binding.vector_index
                        && other.selector_prefix == binding.selector_prefix
                        && other.min_argument_words <= binding.max_argument_words
                        && binding.min_argument_words <= other.max_argument_words
                }) {
                    return Err(fail("ambiguous selector and argument-count binding"));
                }
                match &binding.target {
                    TargetMapping::Unresolved { reason } => {
                        if reason.trim().is_empty() {
                            return Err(fail("an unresolved mapping needs a reason"));
                        }
                    }
                    TargetMapping::Msc {
                        image_sha256,
                        execution_scope,
                        arguments,
                        evidence,
                        ..
                    } => {
                        if !valid_hash(image_sha256)
                            || arguments.len() > MAX_ARGUMENT_WORDS
                            || !has_evidence(evidence)
                        {
                            return Err(fail("invalid target image, arguments, or evidence"));
                        }
                        if let Some(scope) = execution_scope {
                            scope.validate()?;
                        }
                        if arguments.iter().any(|argument| {
                            matches!(argument, ArgumentProjection::SourceArgument(i) if *i >= binding.min_argument_words)
                        }) {
                            return Err(fail("target mapping reads an optional or missing argument"));
                        }
                    }
                }
            }
        }
        Ok(Self { contracts })
    }

    pub fn contracts(&self) -> &[ServiceContract] {
        &self.contracts
    }

    pub fn resolve(&self, request: &HostRequest) -> Result<&ServiceBinding, String> {
        let contract = self
            .contracts
            .iter()
            .find(|contract| contract.service == request.service)
            .ok_or_else(|| fail("unknown module/interface service identity"))?;
        if request.vector_index >= contract.vector_slots {
            return Err(fail("service vector index out of range"));
        }
        let specificity = contract
            .bindings
            .iter()
            .filter(|binding| {
                binding.vector_index == request.vector_index
                    && request.arguments.starts_with(&binding.selector_prefix)
            })
            .map(|binding| binding.selector_prefix.len())
            .max()
            .ok_or_else(|| fail("selector has no explicit binding"))?;
        contract
            .bindings
            .iter()
            .find(|binding| {
                binding.vector_index == request.vector_index
                    && binding.selector_prefix.len() == specificity
                    && request.arguments.starts_with(&binding.selector_prefix)
                    && request.arguments.len() >= binding.min_argument_words
                    && request.arguments.len() <= binding.max_argument_words
            })
            .ok_or_else(|| fail("source argument count violates the selected binding"))
    }

    /// Kept for callers inspecting legacy manifests. Image identity alone cannot
    /// authorize a mapped call: use `lower_scoped` with the actual script owner.
    pub fn lower(
        &self,
        request: &HostRequest,
        target_image_sha256: &str,
    ) -> Result<LoweredMscCall, String> {
        let binding = self.resolve(request)?;
        match &binding.target {
            TargetMapping::Unresolved { reason } => return Err(fail(reason)),
            TargetMapping::Msc { .. } => {}
        }
        let _ = target_image_sha256;
        Err(fail("target execution scope is required for MSC lowering"))
    }

    /// Resolve only explicit image/class/owner-matched native mappings.
    /// This returns a request for an emitter; it does not execute the call.
    pub fn lower_scoped(
        &self,
        request: &HostRequest,
        target_image_sha256: &str,
        target_scope: &TargetExecutionScope,
    ) -> Result<LoweredMscCall, String> {
        target_scope.validate()?;
        let binding = self.resolve(request)?;
        let (image, scope, syscall, projections, level) = match &binding.target {
            TargetMapping::Unresolved { reason } => return Err(fail(reason)),
            TargetMapping::Msc {
                image_sha256,
                execution_scope,
                syscall,
                arguments,
                evidence_level,
                ..
            } => (
                image_sha256,
                execution_scope.as_ref().ok_or_else(|| fail("binding has no target execution scope"))?,
                *syscall,
                arguments,
                *evidence_level,
            ),
        };
        if !valid_hash(target_image_sha256) || !image.eq_ignore_ascii_case(target_image_sha256) {
            return Err(fail("target image identity does not match the binding"));
        }
        if scope != target_scope {
            return Err(fail("target script class or linework owner does not match the binding"));
        }
        if level == MappingEvidence::SourceOnly {
            return Err(fail(
                "source-only evidence cannot authorize target lowering",
            ));
        }
        let arguments = projections
            .iter()
            .map(|projection| match projection {
                ArgumentProjection::Literal(value) => *value,
                ArgumentProjection::SourceArgument(index) => request.arguments[*index],
                ArgumentProjection::Owner => request.owner,
                ArgumentProjection::CallContext => request.call_context,
            })
            .collect();
        Ok(LoweredMscCall {
            target_image_sha256: image.clone(),
            target_execution_scope: scope.clone(),
            syscall,
            arguments,
            source_service: request.service.clone(),
            source_vector_index: request.vector_index,
            source_address: request.source_address,
            semantic: binding.semantic.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> TargetExecutionScope {
        TargetExecutionScope {
            script_class: "SyntheticDepictionScript".into(),
            linework_owner: "synthetic-depiction-linework".into(),
        }
    }

    fn identity(interface: &str) -> ServiceIdentity {
        ServiceIdentity {
            module_image_sha256: "a".repeat(64),
            interface_id: interface.into(),
            vector_source_address: None,
        }
    }

    fn binding(prefix: Vec<u32>) -> ServiceBinding {
        ServiceBinding {
            vector_index: 2,
            min_argument_words: prefix.len().max(1),
            max_argument_words: 4,
            selector_prefix: prefix,
            semantic: "animationPosition".into(),
            native_entry: None,
            source_evidence: vec!["source-case/native-handler".into()],
            target: TargetMapping::Unresolved {
                reason: "target consumer not proved".into(),
            },
        }
    }

    fn contract(interface: &str, bindings: Vec<ServiceBinding>) -> ServiceContract {
        ServiceContract {
            service: identity(interface),
            engine_image_sha256: "b".repeat(64),
            vector_slots: 32,
            bindings,
        }
    }

    fn request(interface: &str, arguments: Vec<u32>) -> HostRequest {
        HostRequest {
            service: identity(interface),
            vector_index: 2,
            arguments,
            owner: 17,
            call_context: 18,
            source_address: None,
        }
    }

    #[test]
    fn same_slot_in_distinct_interfaces_stays_separate() {
        let mut ai = binding(vec![0]);
        ai.semantic = "controllerWrite".into();
        let registry = BindingRegistry::new(vec![
            contract("motion", vec![binding(vec![0])]),
            contract("ai", vec![ai]),
        ])
        .unwrap();
        assert_eq!(
            registry
                .resolve(&request("motion", vec![0]))
                .unwrap()
                .semantic,
            "animationPosition"
        );
        assert_eq!(
            registry.resolve(&request("ai", vec![0])).unwrap().semantic,
            "controllerWrite"
        );
        assert!(registry.resolve(&request("other", vec![0])).is_err());
    }

    #[test]
    fn malformed_specific_selector_does_not_fall_back() {
        let general = binding(vec![]);
        let mut specific = binding(vec![1]);
        specific.min_argument_words = 3;
        let registry =
            BindingRegistry::new(vec![contract("motion", vec![general, specific])]).unwrap();
        assert!(registry.resolve(&request("motion", vec![1, 99])).is_err());
        assert!(registry.resolve(&request("motion", vec![2, 99])).is_ok());
    }

    #[test]
    fn unresolved_and_source_only_mappings_cannot_lower() {
        let registry =
            BindingRegistry::new(vec![contract("motion", vec![binding(vec![0])])]).unwrap();
        assert!(registry
            .lower(&request("motion", vec![0]), &"c".repeat(64))
            .is_err());
        let mut value = binding(vec![0]);
        value.target = TargetMapping::Msc {
            image_sha256: "c".repeat(64),
            execution_scope: Some(scope()),
            syscall: 71,
            arguments: vec![ArgumentProjection::SourceArgument(0)],
            evidence_level: MappingEvidence::SourceOnly,
            evidence: vec!["target-source-only".into()],
        };
        let registry = BindingRegistry::new(vec![contract("motion", vec![value])]).unwrap();
        assert!(registry
            .lower_scoped(&request("motion", vec![0]), &"c".repeat(64), &scope())
            .is_err());
    }

    #[test]
    fn explicit_native_mapping_preserves_projected_raw_words() {
        let mut value = binding(vec![2]);
        value.min_argument_words = 2;
        value.target = TargetMapping::Msc {
            image_sha256: "c".repeat(64),
            execution_scope: Some(scope()),
            syscall: 71,
            arguments: vec![
                ArgumentProjection::Literal(9),
                ArgumentProjection::SourceArgument(1),
                ArgumentProjection::Owner,
                ArgumentProjection::CallContext,
            ],
            evidence_level: MappingEvidence::NativeAbi,
            evidence: vec!["target-case/native-handler".into()],
        };
        let registry = BindingRegistry::new(vec![contract("motion", vec![value])]).unwrap();
        let call = request("motion", vec![2, u32::MAX]);
        assert!(registry.lower(&call, &"c".repeat(64)).is_err());
        assert!(registry.lower_scoped(&call, &"d".repeat(64), &scope()).is_err());
        let lowered = registry.lower_scoped(&call, &"c".repeat(64), &scope()).unwrap();
        assert_eq!(lowered.syscall, 71);
        assert_eq!(lowered.arguments, vec![9, u32::MAX, 17, 18]);
        assert_eq!(lowered.target_execution_scope, scope());

        let mut wrong_class = scope();
        wrong_class.script_class = "SyntheticBehaviourScript".into();
        assert!(registry.lower_scoped(&call, &"c".repeat(64), &wrong_class).is_err());
        let mut wrong_owner = scope();
        wrong_owner.linework_owner = "another-linework-owner".into();
        assert!(registry.lower_scoped(&call, &"c".repeat(64), &wrong_owner).is_err());
    }

    #[test]
    fn rejects_duplicate_bindings_and_unsafe_projection() {
        assert!(BindingRegistry::new(vec![contract(
            "motion",
            vec![binding(vec![1]), binding(vec![1])]
        )])
        .is_err());
        let mut value = binding(vec![1]);
        value.target = TargetMapping::Msc {
            image_sha256: "c".repeat(64),
            execution_scope: Some(scope()),
            syscall: 71,
            arguments: vec![ArgumentProjection::SourceArgument(1)],
            evidence_level: MappingEvidence::NativeAbi,
            evidence: vec!["target-case/native-handler".into()],
        };
        assert!(BindingRegistry::new(vec![contract("motion", vec![value])]).is_err());
    }

    #[test]
    fn legacy_unscoped_descriptor_is_inspectable_but_cannot_lower() {
        let mut value = binding(vec![0]);
        value.target = serde_json::from_value(serde_json::json!({
            "kind": "msc",
            "imageSha256": "c".repeat(64),
            "syscall": 71,
            "arguments": [],
            "evidenceLevel": "nativeAbi",
            "evidence": ["legacy-target-handler"]
        })).unwrap();
        let registry = BindingRegistry::new(vec![contract("motion", vec![value])]).unwrap();
        assert!(registry.resolve(&request("motion", vec![0])).is_ok());
        assert!(registry.lower_scoped(&request("motion", vec![0]), &"c".repeat(64), &scope()).is_err());
    }
}
