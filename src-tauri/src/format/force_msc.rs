//! Execute explicitly lowered Force native-script callbacks through a scoped host API.
//!
//! This is an executable, bounded integer/control-flow bridge. It does not infer
//! a syscall meaning from its vector index, execute arbitrary ARM, or treat an
//! unlowered callback as an empty function. Source-specific programs and resource
//! keys are supplied as data; no unit's arsenal is hardcoded in this module.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_PROGRAM_BYTES: usize = 8 * 1024 * 1024;
const MAX_CALLBACKS: usize = 65_536;
const MAX_INSTRUCTIONS: usize = 262_144;
const MAX_OBJECT_WORDS: usize = 65_536;
const MAX_ARGUMENT_WORDS: usize = 64;
const MAX_LOCAL_WORDS: usize = 4096;
const MAX_STEPS: usize = 1_000_000;

fn error(message: impl AsRef<str>) -> String {
    format!("Force MSC: {}", message.as_ref())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceIdentity {
    pub module_image_sha256: String,
    pub interface_id: String,
    pub vector_source_address: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionLayout {
    pub object_words: usize,
    pub argument_words: usize,
    pub flags_byte_offset: u32,
    pub return_byte_offset: u32,
    pub error_vector_byte_offset: u32,
    pub jump_buffer_byte_offset: u32,
    pub owner_object_word: usize,
    pub call_context_object_word: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinuationPolicy {
    pub entry_block_mask: u32,
    pub post_call_block_mask: u32,
    pub post_call_or_mask: u32,
    pub missing_vector_or_mask: u32,
    pub host_signal_code: u32,
    pub clear_arguments_after_return_mask: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Value {
    Immediate(u32),
    Object(usize),
    Argument(usize),
    Local(usize),
    ContextFlags,
    ContextReturn,
    ErrorVector,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Destination {
    Object(usize),
    Argument(usize),
    Local(usize),
    ContextFlags,
    ContextReturn,
    ErrorVector,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BinaryOperation {
    Add,
    Subtract,
    Multiply,
    /// Signed truncation toward zero; zero divisor is rejected before writing.
    SignedDivide,
    BitAnd,
    BitOr,
    BitXor,
    Equal,
    NotEqual,
    UnsignedLessThan,
    UnsignedLessOrEqual,
    SignedLessThan,
    SignedLessOrEqual,
}

impl BinaryOperation {
    fn apply(self, left: u32, right: u32) -> Result<u32, String> {
        Ok(match self {
            Self::Add => left.wrapping_add(right),
            Self::Subtract => left.wrapping_sub(right),
            Self::Multiply => left.wrapping_mul(right),
            Self::SignedDivide => {
                if right == 0 {
                    return Err(error("signed division by zero"));
                }
                (left as i32).wrapping_div(right as i32) as u32
            }
            Self::BitAnd => left & right,
            Self::BitOr => left | right,
            Self::BitXor => left ^ right,
            Self::Equal => u32::from(left == right),
            Self::NotEqual => u32::from(left != right),
            Self::UnsignedLessThan => u32::from(left < right),
            Self::UnsignedLessOrEqual => u32::from(left <= right),
            Self::SignedLessThan => u32::from((left as i32) < (right as i32)),
            Self::SignedLessOrEqual => u32::from((left as i32) <= (right as i32)),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Instruction {
    Set {
        destination: Destination,
        value: Value,
    },
    Binary {
        destination: Destination,
        operation: BinaryOperation,
        left: Value,
        right: Value,
    },
    Branch {
        condition: Value,
        if_zero: usize,
        if_nonzero: usize,
    },
    Jump {
        target: usize,
    },
    HostCall {
        vector_index: u16,
        arguments: Vec<Value>,
        destination: Option<Destination>,
        source_address: Option<u32>,
    },
    Handoff {
        callback_index: u32,
        /// None preserves arguments. Some replaces them and zeros the tail.
        arguments: Option<Vec<Value>>,
        clear_arguments_on_return: bool,
    },
    Return {
        value: Value,
    },
    Signal {
        code: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Callback {
    pub index: u32,
    pub source_code_address: Option<u32>,
    pub local_words: usize,
    /// None is explicitly unsupported, not a no-op implementation.
    pub instructions: Option<Vec<Instruction>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub service: ServiceIdentity,
    pub layout: ExecutionLayout,
    pub continuation: ContinuationPolicy,
    pub source_callback_count: usize,
    pub callbacks: Vec<Callback>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineState {
    pub object: Vec<u32>,
    pub arguments: Vec<u32>,
    pub context_flags: u32,
    pub context_return: u32,
    pub error_vector: u32,
    pub current_callback: Option<u32>,
}

impl MachineState {
    pub fn new(layout: &ExecutionLayout) -> Result<Self, String> {
        validate_layout(layout)?;
        Ok(Self {
            object: vec![0; layout.object_words],
            arguments: vec![0; layout.argument_words],
            context_flags: 0,
            context_return: 0,
            error_vector: 0,
            current_callback: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostRequest {
    pub service: ServiceIdentity,
    pub vector_index: u16,
    pub arguments: Vec<u32>,
    pub owner: u32,
    pub call_context: u32,
    pub source_address: Option<u32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostReply {
    pub value: u32,
    /// Source host callbacks can mutate the shared execution-context flags.
    /// None leaves the existing flags unchanged.
    pub context_flags: Option<u32>,
}

pub trait Host {
    fn is_available(&self, service: &ServiceIdentity, vector_index: u16) -> bool;
    fn invoke(&mut self, request: &HostRequest) -> Result<HostReply, String>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Outcome {
    Returned { value: u32, steps: usize },
    BlockedAtEntry { flags: u32 },
    SourceSignal { code: u32, flags: u32, steps: usize },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub source_callback_count: usize,
    pub declared_callback_count: usize,
    pub executable_callback_indices: Vec<u32>,
    pub unsupported_callback_indices: Vec<u32>,
    pub missing_callback_indices: Vec<u32>,
}

pub struct ExecutableProgram {
    program: Program,
    by_index: BTreeMap<u32, usize>,
}

fn validate_layout(layout: &ExecutionLayout) -> Result<(), String> {
    if layout.object_words == 0 || layout.object_words > MAX_OBJECT_WORDS {
        return Err(error("object-word count outside 1..65536"));
    }
    if layout.argument_words == 0 || layout.argument_words > MAX_ARGUMENT_WORDS {
        return Err(error("argument-word count outside 1..64"));
    }
    if layout.owner_object_word >= layout.object_words
        || layout.call_context_object_word >= layout.object_words
    {
        return Err(error("host owner/context word outside object"));
    }
    for offset in [
        layout.flags_byte_offset,
        layout.return_byte_offset,
        layout.error_vector_byte_offset,
        layout.jump_buffer_byte_offset,
    ] {
        if offset & 3 != 0 || offset > 1024 * 1024 {
            return Err(error("unaligned or excessive source-context offset"));
        }
    }
    if layout.flags_byte_offset == layout.return_byte_offset
        || layout.flags_byte_offset == layout.error_vector_byte_offset
        || layout.return_byte_offset == layout.error_vector_byte_offset
    {
        return Err(error("overlapping source-context scalar offsets"));
    }
    let argument_end = 8usize + layout.argument_words * 4;
    if (layout.return_byte_offset as usize) < argument_end
        || (layout.error_vector_byte_offset as usize) < argument_end
        || (layout.flags_byte_offset as usize) < argument_end
        || layout.jump_buffer_byte_offset <= layout.flags_byte_offset
    {
        return Err(error(
            "source-context scalar/jump layout overlaps forwarded arguments",
        ));
    }
    Ok(())
}

fn validate_value(value: Value, layout: &ExecutionLayout, locals: usize) -> Result<(), String> {
    let valid = match value {
        Value::Object(index) => index < layout.object_words,
        Value::Argument(index) => index < layout.argument_words,
        Value::Local(index) => index < locals,
        _ => true,
    };
    if !valid {
        return Err(error("operand references an out-of-range word"));
    }
    Ok(())
}

fn validate_destination(
    value: Destination,
    layout: &ExecutionLayout,
    locals: usize,
) -> Result<(), String> {
    let operand = match value {
        Destination::Object(i) => Value::Object(i),
        Destination::Argument(i) => Value::Argument(i),
        Destination::Local(i) => Value::Local(i),
        Destination::ContextFlags => Value::ContextFlags,
        Destination::ContextReturn => Value::ContextReturn,
        Destination::ErrorVector => Value::ErrorVector,
    };
    validate_value(operand, layout, locals)
}

impl ExecutableProgram {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_PROGRAM_BYTES {
            return Err(error("program JSON exceeds 8 MiB"));
        }
        let program: Program =
            serde_json::from_slice(bytes).map_err(|e| error(format!("program JSON: {e}")))?;
        Self::new(program)
    }

    pub fn new(program: Program) -> Result<Self, String> {
        validate_layout(&program.layout)?;
        if program.service.module_image_sha256.len() != 64
            || !program
                .service
                .module_image_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            || program.service.interface_id.is_empty()
            || program.service.interface_id.len() > 1024
        {
            return Err(error(
                "service identity requires an image digest and scoped interface ID",
            ));
        }
        if program.source_callback_count == 0
            || program.source_callback_count > MAX_CALLBACKS
            || program.callbacks.len() > MAX_CALLBACKS
        {
            return Err(error("callback count outside supported bound"));
        }
        let mut by_index = BTreeMap::new();
        let mut instruction_count = 0usize;
        for (position, callback) in program.callbacks.iter().enumerate() {
            if callback.index == 0
                || callback.index as usize > program.source_callback_count
                || by_index.insert(callback.index, position).is_some()
            {
                return Err(error("duplicate, null or out-of-range callback index"));
            }
            if callback.local_words > MAX_LOCAL_WORDS {
                return Err(error("too many callback local words"));
            }
            if let Some(body) = &callback.instructions {
                if body.is_empty() {
                    return Err(error(
                        "empty executable body; use unsupported or an explicit return",
                    ));
                }
                instruction_count = instruction_count
                    .checked_add(body.len())
                    .ok_or_else(|| error("instruction count overflow"))?;
                if instruction_count > MAX_INSTRUCTIONS {
                    return Err(error("program exceeds instruction budget"));
                }
            }
        }
        for callback in &program.callbacks {
            let Some(body) = &callback.instructions else {
                continue;
            };
            let operand = |v| validate_value(v, &program.layout, callback.local_words);
            let destination = |v| validate_destination(v, &program.layout, callback.local_words);
            let branch = |pc: usize| {
                if pc < body.len() {
                    Ok(())
                } else {
                    Err(error("branch target outside callback"))
                }
            };
            for instruction in body {
                match instruction {
                    Instruction::Set {
                        destination: d,
                        value,
                    } => {
                        destination(*d)?;
                        operand(*value)?;
                    }
                    Instruction::Binary {
                        destination: d,
                        left,
                        right,
                        ..
                    } => {
                        destination(*d)?;
                        operand(*left)?;
                        operand(*right)?;
                    }
                    Instruction::Branch {
                        condition,
                        if_zero,
                        if_nonzero,
                    } => {
                        operand(*condition)?;
                        branch(*if_zero)?;
                        branch(*if_nonzero)?;
                    }
                    Instruction::Jump { target } => branch(*target)?,
                    Instruction::HostCall {
                        arguments,
                        destination: d,
                        ..
                    } => {
                        if arguments.len() > MAX_ARGUMENT_WORDS {
                            return Err(error("host call has too many arguments"));
                        }
                        for v in arguments {
                            operand(*v)?;
                        }
                        if let Some(d) = d {
                            destination(*d)?;
                        }
                    }
                    Instruction::Handoff {
                        callback_index,
                        arguments,
                        ..
                    } => {
                        if !by_index.contains_key(callback_index) {
                            return Err(error("handoff target is not declared"));
                        }
                        if let Some(arguments) = arguments {
                            if arguments.len() > program.layout.argument_words {
                                return Err(error("handoff exceeds source argument capacity"));
                            }
                            for v in arguments {
                                operand(*v)?;
                            }
                        }
                    }
                    Instruction::Return { value } => operand(*value)?,
                    Instruction::Signal { .. } => {}
                }
            }
        }
        Ok(Self { program, by_index })
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn coverage(&self) -> Coverage {
        Coverage {
            source_callback_count: self.program.source_callback_count,
            declared_callback_count: self.program.callbacks.len(),
            executable_callback_indices: self
                .program
                .callbacks
                .iter()
                .filter(|c| c.instructions.is_some())
                .map(|c| c.index)
                .collect(),
            unsupported_callback_indices: self
                .program
                .callbacks
                .iter()
                .filter(|c| c.instructions.is_none())
                .map(|c| c.index)
                .collect(),
            missing_callback_indices: (1..=self.program.source_callback_count as u32)
                .filter(|i| !self.by_index.contains_key(i))
                .collect(),
        }
    }

    pub fn execute(
        &self,
        index: u32,
        state: &mut MachineState,
        host: &mut impl Host,
        max_steps: usize,
    ) -> Result<Outcome, String> {
        if max_steps == 0 || max_steps > MAX_STEPS {
            return Err(error("execution step budget outside 1..1000000"));
        }
        if state.object.len() != self.program.layout.object_words
            || state.arguments.len() != self.program.layout.argument_words
        {
            return Err(error("machine-state layout differs from program"));
        }
        if state.context_flags & self.program.continuation.entry_block_mask != 0 {
            return Ok(Outcome::BlockedAtEntry {
                flags: state.context_flags,
            });
        }
        let mut index = index;
        let mut position = *self
            .by_index
            .get(&index)
            .ok_or_else(|| error("unknown callback"))?;
        let mut locals = vec![0; self.program.callbacks[position].local_words];
        let mut pc = 0usize;
        state.current_callback = Some(index);
        for steps in 1..=max_steps {
            let callback = &self.program.callbacks[position];
            let body = callback.instructions.as_ref().ok_or_else(|| {
                error(format!(
                    "callback {index} has no verified executable lowering"
                ))
            })?;
            let instruction = body.get(pc).ok_or_else(|| {
                error(format!(
                    "callback {index} fell past its explicit control flow"
                ))
            })?;
            match instruction {
                Instruction::Set { destination, value } => {
                    let value = read(*value, state, &locals);
                    write(*destination, value, state, &mut locals);
                    pc += 1;
                }
                Instruction::Binary {
                    destination,
                    operation,
                    left,
                    right,
                } => {
                    let value = operation
                        .apply(read(*left, state, &locals), read(*right, state, &locals))?;
                    write(*destination, value, state, &mut locals);
                    pc += 1;
                }
                Instruction::Branch {
                    condition,
                    if_zero,
                    if_nonzero,
                } => {
                    pc = if read(*condition, state, &locals) == 0 {
                        *if_zero
                    } else {
                        *if_nonzero
                    };
                }
                Instruction::Jump { target } => pc = *target,
                Instruction::HostCall {
                    vector_index,
                    arguments,
                    destination,
                    source_address,
                } => {
                    if !host.is_available(&self.program.service, *vector_index) {
                        state.error_vector = u32::from(*vector_index);
                        state.context_flags |= self.program.continuation.missing_vector_or_mask;
                        return Ok(Outcome::SourceSignal {
                            code: self.program.continuation.host_signal_code,
                            flags: state.context_flags,
                            steps,
                        });
                    }
                    let request = HostRequest {
                        service: self.program.service.clone(),
                        vector_index: *vector_index,
                        arguments: arguments.iter().map(|v| read(*v, state, &locals)).collect(),
                        owner: state.object[self.program.layout.owner_object_word],
                        call_context: state.object[self.program.layout.call_context_object_word],
                        source_address: *source_address,
                    };
                    let reply = host.invoke(&request).map_err(|e| {
                        error(format!(
                            "host interface {} slot {vector_index}: {e}",
                            self.program.service.interface_id
                        ))
                    })?;
                    if let Some(flags) = reply.context_flags {
                        state.context_flags = flags;
                    }
                    if let Some(destination) = destination {
                        write(*destination, reply.value, state, &mut locals);
                    }
                    if state.context_flags & self.program.continuation.post_call_block_mask != 0 {
                        state.context_flags |= self.program.continuation.post_call_or_mask;
                        return Ok(Outcome::SourceSignal {
                            code: self.program.continuation.host_signal_code,
                            flags: state.context_flags,
                            steps,
                        });
                    }
                    pc += 1;
                }
                Instruction::Handoff {
                    callback_index,
                    arguments,
                    clear_arguments_on_return,
                } => {
                    if let Some(arguments) = arguments {
                        let values: Vec<_> =
                            arguments.iter().map(|v| read(*v, state, &locals)).collect();
                        state.arguments.fill(0);
                        state.arguments[..values.len()].copy_from_slice(&values);
                    }
                    if *clear_arguments_on_return {
                        state.context_flags |=
                            self.program.continuation.clear_arguments_after_return_mask;
                    }
                    index = *callback_index;
                    state.current_callback = Some(index);
                    position = self.by_index[&index];
                    locals = vec![0; self.program.callbacks[position].local_words];
                    pc = 0;
                }
                Instruction::Return { value } => {
                    let value = read(*value, state, &locals);
                    let mask = self.program.continuation.clear_arguments_after_return_mask;
                    if state.context_flags & mask != 0 {
                        state.arguments.fill(0);
                        state.context_flags &= !mask;
                    }
                    return Ok(Outcome::Returned { value, steps });
                }
                Instruction::Signal { code } => {
                    return Ok(Outcome::SourceSignal {
                        code: *code,
                        flags: state.context_flags,
                        steps,
                    })
                }
            }
        }
        Err(error(format!(
            "execution budget exhausted at callback {index}, instruction {pc}"
        )))
    }
}

fn read(value: Value, state: &MachineState, locals: &[u32]) -> u32 {
    match value {
        Value::Immediate(v) => v,
        Value::Object(i) => state.object[i],
        Value::Argument(i) => state.arguments[i],
        Value::Local(i) => locals[i],
        Value::ContextFlags => state.context_flags,
        Value::ContextReturn => state.context_return,
        Value::ErrorVector => state.error_vector,
    }
}

fn write(destination: Destination, value: u32, state: &mut MachineState, locals: &mut [u32]) {
    match destination {
        Destination::Object(i) => state.object[i] = value,
        Destination::Argument(i) => state.arguments[i] = value,
        Destination::Local(i) => locals[i] = value,
        Destination::ContextFlags => state.context_flags = value,
        Destination::ContextReturn => state.context_return = value,
        Destination::ErrorVector => state.error_vector = value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(arguments: usize) -> ExecutionLayout {
        let return_offset = 8 + arguments as u32 * 4;
        ExecutionLayout {
            object_words: 12,
            argument_words: arguments,
            flags_byte_offset: return_offset + 8,
            return_byte_offset: return_offset,
            error_vector_byte_offset: return_offset + 4,
            jump_buffer_byte_offset: return_offset + 16,
            owner_object_word: 2,
            call_context_object_word: 3,
        }
    }

    fn program(arguments: usize, body: Vec<Instruction>) -> Program {
        Program {
            service: ServiceIdentity {
                module_image_sha256: "a".repeat(64),
                interface_id: "motion-service".into(),
                vector_source_address: None,
            },
            layout: layout(arguments),
            continuation: ContinuationPolicy {
                entry_block_mask: 0x100,
                post_call_block_mask: 0x100,
                post_call_or_mask: 0x200,
                missing_vector_or_mask: 0x900,
                host_signal_code: 11,
                clear_arguments_after_return_mask: 1,
            },
            source_callback_count: 1,
            callbacks: vec![Callback {
                index: 1,
                source_code_address: None,
                local_words: 2,
                instructions: Some(body),
            }],
        }
    }

    #[derive(Default)]
    struct RecordingHost {
        calls: Vec<HostRequest>,
        unavailable: bool,
        flags: Option<u32>,
    }

    #[test]
    fn signed_division_preserves_source_truncation_and_rejects_zero() {
        assert_eq!(
            BinaryOperation::SignedDivide
                .apply((-199i32) as u32, 100)
                .unwrap(),
            (-1i32) as u32
        );
        assert_eq!(
            BinaryOperation::SignedDivide
                .apply(i32::MIN as u32, (-1i32) as u32)
                .unwrap(),
            i32::MIN as u32
        );
        assert!(BinaryOperation::SignedDivide.apply(12, 0).is_err());
    }
    impl Host for RecordingHost {
        fn is_available(&self, service: &ServiceIdentity, _slot: u16) -> bool {
            !self.unavailable && service.interface_id == "motion-service"
        }
        fn invoke(&mut self, request: &HostRequest) -> Result<HostReply, String> {
            self.calls.push(request.clone());
            Ok(HostReply {
                value: request.arguments.last().copied().unwrap_or(0),
                context_flags: self.flags,
            })
        }
    }

    #[test]
    fn forwards_dynamic_motion_and_ai_argument_capacities() {
        for capacity in [8, 25] {
            let source = program(
                capacity,
                vec![
                    Instruction::HostCall {
                        vector_index: 34,
                        arguments: vec![Value::Argument(capacity - 1)],
                        destination: Some(Destination::Local(0)),
                        source_address: None,
                    },
                    Instruction::Return {
                        value: Value::Local(0),
                    },
                ],
            );
            let mut state = MachineState::new(&source.layout).unwrap();
            state.arguments[capacity - 1] = 1234;
            let executable = ExecutableProgram::new(source).unwrap();
            let mut host = RecordingHost::default();
            assert!(matches!(
                executable.execute(1, &mut state, &mut host, 20).unwrap(),
                Outcome::Returned { value: 1234, .. }
            ));
            assert_eq!(host.calls[0].arguments, [1234]);
        }
    }

    #[test]
    fn missing_vector_preserves_partial_entry_and_raises_source_signal() {
        let source = program(
            8,
            vec![
                Instruction::Set {
                    destination: Destination::Object(5),
                    value: Value::Immediate(1),
                },
                Instruction::HostCall {
                    vector_index: 4,
                    arguments: vec![],
                    destination: None,
                    source_address: None,
                },
                Instruction::Return {
                    value: Value::Immediate(0),
                },
            ],
        );
        let mut state = MachineState::new(&source.layout).unwrap();
        let mut host = RecordingHost {
            unavailable: true,
            ..Default::default()
        };
        let outcome = ExecutableProgram::new(source)
            .unwrap()
            .execute(1, &mut state, &mut host, 20)
            .unwrap();
        assert!(matches!(
            outcome,
            Outcome::SourceSignal {
                code: 11,
                flags: 0x900,
                ..
            }
        ));
        assert_eq!(state.object[5], 1);
        assert_eq!(state.error_vector, 4);
        assert!(host.calls.is_empty());
    }

    #[test]
    fn post_call_signal_stops_subsequent_calls_and_keeps_scoped_identity() {
        let source = program(
            8,
            vec![
                Instruction::HostCall {
                    vector_index: 11,
                    arguments: vec![Value::Immediate(7)],
                    destination: None,
                    source_address: None,
                },
                Instruction::HostCall {
                    vector_index: 11,
                    arguments: vec![Value::Immediate(8)],
                    destination: None,
                    source_address: None,
                },
                Instruction::Return {
                    value: Value::Immediate(0),
                },
            ],
        );
        let mut state = MachineState::new(&source.layout).unwrap();
        let mut host = RecordingHost {
            flags: Some(0x100),
            ..Default::default()
        };
        let outcome = ExecutableProgram::new(source)
            .unwrap()
            .execute(1, &mut state, &mut host, 20)
            .unwrap();
        assert!(matches!(
            outcome,
            Outcome::SourceSignal {
                code: 11,
                flags: 0x300,
                ..
            }
        ));
        assert_eq!(host.calls.len(), 1);
        assert_eq!(host.calls[0].service.interface_id, "motion-service");
    }

    #[test]
    fn unsupported_callback_is_not_executed_as_an_empty_function() {
        let mut source = program(
            8,
            vec![Instruction::Return {
                value: Value::Immediate(0),
            }],
        );
        source.callbacks[0].instructions = None;
        let mut state = MachineState::new(&source.layout).unwrap();
        let executable = ExecutableProgram::new(source).unwrap();
        assert_eq!(executable.coverage().unsupported_callback_indices, [1]);
        assert!(executable
            .execute(1, &mut state, &mut RecordingHost::default(), 20)
            .unwrap_err()
            .contains("no verified"));
    }

    #[test]
    fn rejects_invalid_control_flow_and_out_of_range_operands_before_host_calls() {
        assert!(ExecutableProgram::new(program(8, vec![Instruction::Jump { target: 2 }])).is_err());
        assert!(ExecutableProgram::new(program(
            8,
            vec![Instruction::Return {
                value: Value::Argument(8)
            }]
        ))
        .is_err());
        let executable =
            ExecutableProgram::new(program(8, vec![Instruction::Jump { target: 0 }])).unwrap();
        let mut state = MachineState::new(&executable.program().layout).unwrap();
        assert!(executable
            .execute(1, &mut state, &mut RecordingHost::default(), 5)
            .unwrap_err()
            .contains("budget exhausted"));
    }

    #[test]
    fn callback_handoff_forwards_and_clears_the_declared_argument_bank() {
        let mut source = program(
            25,
            vec![Instruction::Handoff {
                callback_index: 2,
                arguments: Some(vec![Value::Immediate(45)]),
                clear_arguments_on_return: true,
            }],
        );
        source.source_callback_count = 2;
        source.callbacks.push(Callback {
            index: 2,
            source_code_address: None,
            local_words: 0,
            instructions: Some(vec![Instruction::Return {
                value: Value::Argument(0),
            }]),
        });
        let mut state = MachineState::new(&source.layout).unwrap();
        state.arguments.fill(7);
        let outcome = ExecutableProgram::new(source)
            .unwrap()
            .execute(1, &mut state, &mut RecordingHost::default(), 20)
            .unwrap();
        assert!(matches!(outcome, Outcome::Returned { value: 45, .. }));
        assert_eq!(state.arguments, vec![0; 25]);
        assert_eq!(state.context_flags & 1, 0);
        assert_eq!(state.current_callback, Some(2));
    }
}
