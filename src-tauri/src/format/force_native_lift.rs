//! Authenticated native-to-MSC lifting inside kjjkjjzyayufqza's EXVS Mod Project.
//! Source bytes and explicit ABI/effect projections constrain this bounded subset.
//! A lifted callback does not approve a game provider, actor owner or installation.

use super::force_arm::{Condition, Instruction as ArmInstruction, Opcode, Operand};
use super::force_arm_decode::{decode_instruction, read_member_registry, MemberTable};
use super::force_msc::{
    BinaryOperation as Bin, Callback, ContinuationPolicy, Destination as Dest, ExecutableProgram,
    ExecutionLayout, Instruction as Ir, MachineState, Program, ServiceIdentity, Value,
};
use super::force_native_reloc::{ImportKind, RelocatedImage};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeCodeRange {
    pub address: u32,
    pub bytes: u32,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeImportIdentity {
    pub library_nid: u32,
    pub library_version: u16,
    pub symbol_nid: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImmutableImportedWord {
    pub import: NativeImportIdentity,
    pub bytes: [u8; 4],
    pub sha256: String,
    /// Caller evidence must establish invocation-wide immutability and no alias
    /// with source object/context, source stack or permitted external host state.
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeArgumentRegister {
    pub register: u8,
    pub argument: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeStackArgument {
    pub offset: i32,
    pub argument: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum NativeHostEffects {
    Unproved,
    ReplyFlagsAndDisjointExternalState,
}

/// A source context carries a direct two-word member pointer plus arguments.
/// Signal1 yields with that state retained; it does not invoke the next member.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeContextContinuationProjection {
    pub member_entry_byte_offset: i32,
    pub member_adjustment_byte_offset: i32,
    pub argument_base_byte_offset: i32,
    pub member_entry_object_word: usize,
    pub member_adjustment_object_word: usize,
    /// Dense IR identity (>=1;0invalid), not a third native header word.
    pub member_ir_index_object_word: usize,
    pub jump_buffer_bytes: u32,
    pub signal_code: u32,
    pub registry_sha256: String,
    /// Invocation-wide immutable registry and no alias with native/host writes.
    pub registry_immutability_evidence: Vec<String>,
    pub driver_abi_evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeLiftLayout {
    pub source: ServiceIdentity,
    pub semantic: ExecutionLayout,
    pub wrapper: ContinuationPolicy,
    pub expected_this_adjustment: i32,
    pub argument_registers: Vec<NativeArgumentRegister>,
    pub stack_arguments: Vec<NativeStackArgument>,
    /// Offsets relative to the registry-adjusted native this pointer.
    pub context_pointer_offset: i32,
    pub owner_offset: i32,
    pub call_context_offset: i32,
    pub vector_pointer_offset: i32,
    pub vector_slots: u16,
    /// Source service entries are a declared admitted-domain precondition.
    /// They are not invented numeric function pointers or registry approvals.
    pub available_services: Vec<u16>,
    pub immutable_words: Vec<ImmutableImportedWord>,
    pub signal_imports: Vec<NativeImportIdentity>,
    pub code: Vec<NativeCodeRange>,
    pub stack_bytes: usize,
    pub instruction_limit: usize,
    pub work_limit: usize,
    /// The source providers may change their own opaque state, return R0 and
    /// context flags, but may not alias source registers/stack/object/context
    /// header or argument storage, sealed guard data, or an admitted registry.
    /// AAPCS callee-saved registers/SP must be preserved. These are explicit
    /// caller contracts; supplying references is not proof of a live provider.
    pub host_effect_evidence: Vec<String>,
    pub host_effects: NativeHostEffects,
    pub source_abi_evidence: Vec<String>,
    #[serde(default)]
    pub context_continuation: Option<NativeContextContinuationProjection>,
}

#[derive(Debug, Serialize)]
pub struct NativeLiftWitness {
    pub address: u32,
    pub thumb: bool,
    pub bytes: Vec<u8>,
    pub mnemonic: String,
}

#[derive(Debug, Serialize)]
pub struct NativeCallbackIndex {
    pub native_index: u32,
    pub ir_index: u32,
    pub source_entry: u32,
    pub this_adjustment: i32,
    pub encoded_adjustment: u32,
}

#[derive(Debug, Serialize)]
pub struct NativeLiftArtifact {
    pub schema: &'static str,
    pub program: Program,
    pub native_callback_index: u32,
    pub ir_callback_index: u32,
    /// Original source table extent and holes are retained separately from the
    /// semantic IR's dense, one-based domain of authenticated nonnull entries.
    pub native_member_table: MemberTable,
    pub native_member_table_sha256: String,
    pub null_native_indices: Vec<u32>,
    pub callback_indices: Vec<NativeCallbackIndex>,
    pub source_entry: u32,
    pub this_adjustment: i32,
    pub witnesses: Vec<NativeLiftWitness>,
    pub immutable_import_addresses: Vec<u32>,
    pub contract: NativeLiftLayout,
    pub native_provider_approval: bool,
    pub target_installation_proven: bool,
}

impl NativeLiftArtifact {
    /// Source callers select native registry indices. Translate through this
    /// explicit mapping; native index0 or an arbitrary base is not an IR ID.
    pub fn semantic_callback_index(&self, native_index: u32) -> Result<u32, String> {
        self.callback_indices
            .iter()
            .find(|entry| entry.native_index == native_index)
            .map(|entry| entry.ir_index)
            .ok_or_else(|| {
                fail("native callback index is null or outside the authenticated registry")
            })
    }

    /// Resolve a retained pair without executing it. A caller/scheduler must
    /// establish its own lifetime and invocation boundary before using the ID.
    pub fn pending_native_member(
        &self,
        state: &MachineState,
    ) -> Result<&NativeCallbackIndex, String> {
        let projection = self
            .contract
            .context_continuation
            .as_ref()
            .ok_or_else(|| fail("no context-continuation projection"))?;
        let word = |index: usize| {
            state
                .object
                .get(index)
                .copied()
                .ok_or_else(|| fail("pending-member shadow lies outside semantic state"))
        };
        let ir_index = word(projection.member_ir_index_object_word)?;
        let entry = word(projection.member_entry_object_word)?;
        let adjustment = word(projection.member_adjustment_object_word)?;
        self.callback_indices
            .iter()
            .find(|row| {
                row.ir_index == ir_index
                    && row.source_entry == entry
                    && row.encoded_adjustment == adjustment
            })
            .ok_or_else(|| {
                fail("pending native member identity/entry/adjustment is not authenticated")
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Unknown,
    Word,
    Constant(u32),
    Object(i32),
    Context(i32),
    Vector(i32),
    Stack(i32),
    Owner,
    CallContext,
    Service(u16),
    Immutable(usize),
    MemberEntry(u32),
    MemberAdjustment(u32),
    Saved(u8),
    Return,
    CallReturn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flags {
    Unknown,
    Compare(Option<(u32, u32)>),
    Zero(Option<u32>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    registers: Vec<Tag>,
    stack: BTreeMap<i32, Tag>,
    flags: Flags,
    pending_entry: Option<u32>,
    pending_adjustment: Option<u32>,
}

impl State {
    fn join(&mut self, other: &Self) -> bool {
        let before = self.clone();
        for (left, right) in self.registers.iter_mut().zip(&other.registers) {
            if left != right {
                *left = match (&*left, right) {
                    (Tag::Word | Tag::Constant(_), Tag::Word | Tag::Constant(_)) => Tag::Word,
                    _ => Tag::Unknown,
                };
            }
        }
        for key in self
            .stack
            .keys()
            .chain(other.stack.keys())
            .copied()
            .collect::<BTreeSet<_>>()
        {
            let left = self.stack.get(&key).cloned().unwrap_or(Tag::Unknown);
            let right = other.stack.get(&key).cloned().unwrap_or(Tag::Unknown);
            let joined = if left == right {
                left
            } else if matches!(left, Tag::Word | Tag::Constant(_))
                && matches!(right, Tag::Word | Tag::Constant(_))
            {
                Tag::Word
            } else {
                Tag::Unknown
            };
            self.stack.insert(key, joined);
        }
        if self.flags != other.flags {
            self.flags = match (&self.flags, &other.flags) {
                (Flags::Compare(_), Flags::Compare(_)) => Flags::Compare(None),
                (Flags::Zero(_), Flags::Zero(_)) => Flags::Zero(None),
                _ => Flags::Unknown,
            };
        }
        if self.pending_entry != other.pending_entry {
            self.pending_entry = None;
        }
        if self.pending_adjustment != other.pending_adjustment {
            self.pending_adjustment = None;
        }
        *self != before
    }
}

#[derive(Clone)]
enum Flow {
    Jump(u32),
    Branch(Value, u32, u32),
    Return(Value),
    Signal(u32),
}

struct Node {
    source: ArmInstruction,
    code: Vec<Ir>,
    flow: Flow,
}

struct Lifter<'a> {
    image: &'a RelocatedImage,
    layout: &'a NativeLiftLayout,
    immutable: Vec<u32>,
    registry_words: BTreeMap<u32, Tag>,
    members: BTreeMap<u32, (u32, u32, u32)>,
    flag_left: usize,
    flag_right: usize,
    temporary: usize,
}

fn fail(message: impl std::fmt::Display) -> String {
    format!("Force native lift: {message}")
}

fn refs(values: &[String]) -> bool {
    !values.is_empty() && values.iter().all(|value| !value.trim().is_empty())
}

fn import_matches(left: &NativeImportIdentity, library: u32, version: u16, symbol: u32) -> bool {
    left.library_nid == library && left.library_version == version && left.symbol_nid == symbol
}

fn reg(operand: &Operand) -> Result<usize, String> {
    match operand {
        Operand::Register {
            register,
            shift: None,
        } if *register < 16 => Ok(*register as usize),
        _ => Err(fail("requires an unshifted core register")),
    }
}

fn literal(operand: &Operand) -> Result<u32, String> {
    match operand {
        Operand::Immediate { value, .. } => Ok(*value),
        _ => Err(fail("requires an immediate native value")),
    }
}

fn word_tag(tag: &Tag, value: Value) -> Result<Value, String> {
    match tag {
        Tag::Constant(value) => Ok(Value::Immediate(*value)),
        Tag::Word | Tag::Owner | Tag::CallContext => Ok(value),
        _ => Err(fail(format!(
            "unproved pointer/opaque/unknown word use: {tag:?}"
        ))),
    }
}

fn set(code: &mut Vec<Ir>, destination: usize, value: Value) {
    code.push(Ir::Set {
        destination: Dest::Local(destination),
        value,
    });
}

fn binary(code: &mut Vec<Ir>, destination: usize, operation: Bin, left: Value, right: Value) {
    code.push(Ir::Binary {
        destination: Dest::Local(destination),
        operation,
        left,
        right,
    });
}

impl Lifter<'_> {
    fn commit_pending_member(&self, state: &State, code: &mut Vec<Ir>) -> Result<(), String> {
        if let (Some(entry), Some(adjustment)) = (state.pending_entry, state.pending_adjustment) {
            if entry == adjustment {
                let projection = self
                    .layout
                    .context_continuation
                    .as_ref()
                    .ok_or_else(|| fail("missing member projection"))?;
                let pair = self
                    .members
                    .get(&entry)
                    .ok_or_else(|| fail("pending member row is not authenticated"))?;
                code.push(Ir::Set {
                    destination: Dest::Object(projection.member_ir_index_object_word),
                    value: Value::Immediate(pair.2),
                });
            }
        }
        Ok(())
    }
    fn context_argument(&self, offset: i32) -> Option<usize> {
        let projection = self.layout.context_continuation.as_ref()?;
        let relative = offset.checked_sub(projection.argument_base_byte_offset)?;
        if relative < 0 || relative & 3 != 0 {
            return None;
        }
        let index = relative as usize / 4;
        (index < self.layout.semantic.argument_words).then_some(index)
    }

    fn stack_local(&self, offset: i32) -> Result<usize, String> {
        if offset & 3 != 0 || offset >= 0 || -(offset as i64) > self.layout.stack_bytes as i64 {
            return Err(fail("source stack address outside aligned bounded frame"));
        }
        Ok(16 + ((-offset) as usize / 4) - 1)
    }

    fn value(&self, state: &State, operand: &Operand) -> Result<Value, String> {
        match operand {
            Operand::Immediate { value, .. } => Ok(Value::Immediate(*value)),
            Operand::Register { .. } => {
                let index = reg(operand)?;
                word_tag(&state.registers[index], Value::Local(index))
            }
            _ => Err(fail("unsupported scalar operand")),
        }
    }

    fn tag(&self, state: &State, operand: &Operand) -> Result<Tag, String> {
        match operand {
            Operand::Immediate { value, .. } => Ok(Tag::Constant(*value)),
            Operand::Register { .. } => Ok(state.registers[reg(operand)?].clone()),
            _ => Err(fail("unsupported abstract operand")),
        }
    }

    fn assign(
        &self,
        state: &mut State,
        code: &mut Vec<Ir>,
        index: usize,
        tag: Tag,
        value: Option<Value>,
    ) {
        if let Some(value) = value {
            set(code, index, value);
        }
        state.registers[index] = tag;
    }

    fn address(&self, state: &State, operand: &Operand) -> Result<Tag, String> {
        let Operand::Memory {
            base,
            index: None,
            displacement,
            shift: None,
            ..
        } = operand
        else {
            return Err(fail(
                "indexed/shifted memory is outside this lifting subset",
            ));
        };
        let base = state
            .registers
            .get(*base as usize)
            .ok_or_else(|| fail("memory base register"))?;
        let add = |offset: i32| {
            offset
                .checked_add(*displacement)
                .ok_or_else(|| fail("symbolic address overflow"))
        };
        Ok(match base {
            Tag::Object(offset) => Tag::Object(add(*offset)?),
            Tag::Context(offset) => Tag::Context(add(*offset)?),
            Tag::Vector(offset) => Tag::Vector(add(*offset)?),
            Tag::Stack(offset) => Tag::Stack(add(*offset)?),
            Tag::Constant(value) => Tag::Constant(value.wrapping_add(*displacement as u32)),
            _ => return Err(fail("unproved native memory alias")),
        })
    }

    fn load(&self, state: &State, address: &Tag) -> Result<(Tag, Option<Value>), String> {
        let result = match address {
            Tag::Object(offset) if *offset == self.layout.context_pointer_offset => {
                (Tag::Context(0), None)
            }
            Tag::Object(offset) if *offset == self.layout.vector_pointer_offset => {
                (Tag::Vector(0), None)
            }
            Tag::Object(offset) if *offset == self.layout.owner_offset => (
                Tag::Owner,
                Some(Value::Object(self.layout.semantic.owner_object_word)),
            ),
            Tag::Object(offset) if *offset == self.layout.call_context_offset => (
                Tag::CallContext,
                Some(Value::Object(self.layout.semantic.call_context_object_word)),
            ),
            Tag::Context(offset) if *offset == self.layout.semantic.flags_byte_offset as i32 => {
                (Tag::Word, Some(Value::ContextFlags))
            }
            Tag::Context(offset)
                if *offset == self.layout.semantic.error_vector_byte_offset as i32 =>
            {
                (Tag::Word, Some(Value::ErrorVector))
            }
            Tag::Context(offset) if *offset == self.layout.semantic.return_byte_offset as i32 => {
                (Tag::Word, Some(Value::ContextReturn))
            }
            Tag::Context(offset) => {
                let projection = self
                    .layout
                    .context_continuation
                    .as_ref()
                    .ok_or_else(|| fail("unmodeled native source-context read"))?;
                if *offset == projection.member_entry_byte_offset {
                    (
                        Tag::MemberEntry(
                            state.pending_entry.ok_or_else(|| {
                                fail("unproved initial/joined context member entry")
                            })?,
                        ),
                        None,
                    )
                } else if *offset == projection.member_adjustment_byte_offset {
                    (
                        Tag::MemberAdjustment(state.pending_adjustment.ok_or_else(|| {
                            fail("unproved initial/joined context member adjustment")
                        })?),
                        None,
                    )
                } else if let Some(index) = self.context_argument(*offset) {
                    (Tag::Word, Some(Value::Argument(index)))
                } else {
                    return Err(fail("unmodeled native source-context read"));
                }
            }
            Tag::Vector(offset) if *offset >= 0 && *offset & 3 == 0 => {
                let slot = u16::try_from(*offset / 4)
                    .map_err(|_| fail("source vector offset exceeds16-bit slot domain"))?;
                if slot >= self.layout.vector_slots
                    || !self.layout.available_services.contains(&slot)
                {
                    return Err(fail(
                        "source service availability is not an admitted proven precondition",
                    ));
                }
                (Tag::Service(slot), None)
            }
            Tag::Stack(offset) => {
                if *offset >= 0 {
                    let argument = self
                        .layout
                        .stack_arguments
                        .iter()
                        .find(|argument| argument.offset == *offset)
                        .ok_or_else(|| fail("undeclared native caller-stack argument"))?;
                    return Ok((Tag::Word, Some(Value::Argument(argument.argument))));
                }
                let Tag::Stack(sp) = state.registers[13] else {
                    return Err(fail("unknown SP at source stack read"));
                };
                if *offset < sp {
                    return Err(fail(
                        "source reads deallocated or below-frame stack storage",
                    ));
                }
                let tag = state.stack.get(offset).cloned().unwrap_or(Tag::Unknown);
                let value = match &tag {
                    Tag::Constant(value) => Some(Value::Immediate(*value)),
                    Tag::Word | Tag::Owner | Tag::CallContext => {
                        Some(Value::Local(self.stack_local(*offset)?))
                    }
                    Tag::Unknown => {
                        return Err(fail("read of uninitialized/join-ambiguous source stack"))
                    }
                    _ => None,
                };
                (tag, value)
            }
            Tag::Constant(address) => {
                if let Some(tag) = self.registry_words.get(address) {
                    return Ok((*tag, None));
                }
                let index = self
                    .immutable
                    .iter()
                    .position(|value| value == address)
                    .ok_or_else(|| {
                        fail("absolute read lacks an immutable imported-word contract")
                    })?;
                (Tag::Immutable(index), None)
            }
            _ => return Err(fail("unmodeled native object/context/memory read")),
        };
        Ok(result)
    }

    fn store(
        &self,
        state: &mut State,
        code: &mut Vec<Ir>,
        address: Tag,
        source: &Operand,
    ) -> Result<(), String> {
        let tag = self.tag(state, source)?;
        match address {
            Tag::Stack(offset) => {
                let slot = self.stack_local(offset)?;
                let Tag::Stack(sp) = state.registers[13] else {
                    return Err(fail("unknown source SP"));
                };
                if offset < sp {
                    return Err(fail("source writes below allocated stack frame"));
                }
                if matches!(
                    tag,
                    Tag::Word | Tag::Constant(_) | Tag::Owner | Tag::CallContext
                ) {
                    set(code, slot, self.value(state, source)?);
                } else if matches!(tag, Tag::Unknown) {
                    return Err(fail("cannot preserve unknown stack write"));
                }
                state.stack.insert(offset, tag);
            }
            Tag::Context(offset) => {
                if let Some(projection) = &self.layout.context_continuation {
                    if offset == projection.member_entry_byte_offset {
                        let Tag::MemberEntry(index) = tag else {
                            return Err(fail(
                                "context member entry is not an authenticated registry word",
                            ));
                        };
                        let pair = self.members.get(&index).ok_or_else(|| {
                            fail("context member entry is outside the authenticated registry")
                        })?;
                        code.push(Ir::Set {
                            destination: Dest::Object(projection.member_ir_index_object_word),
                            value: Value::Immediate(0),
                        });
                        code.push(Ir::Set {
                            destination: Dest::Object(projection.member_entry_object_word),
                            value: Value::Immediate(pair.0),
                        });
                        state.pending_entry = Some(index);
                        self.commit_pending_member(state, code)?;
                        return Ok(());
                    }
                    if offset == projection.member_adjustment_byte_offset {
                        let Tag::MemberAdjustment(index) = tag else {
                            return Err(fail(
                                "context member adjustment is not an authenticated registry word",
                            ));
                        };
                        let pair = self.members.get(&index).ok_or_else(|| {
                            fail("context member adjustment is outside the authenticated registry")
                        })?;
                        code.push(Ir::Set {
                            destination: Dest::Object(projection.member_ir_index_object_word),
                            value: Value::Immediate(0),
                        });
                        code.push(Ir::Set {
                            destination: Dest::Object(projection.member_adjustment_object_word),
                            value: Value::Immediate(pair.1),
                        });
                        state.pending_adjustment = Some(index);
                        self.commit_pending_member(state, code)?;
                        return Ok(());
                    }
                    if let Some(index) = self.context_argument(offset) {
                        code.push(Ir::Set {
                            destination: Dest::Argument(index),
                            value: self.value(state, source)?,
                        });
                        return Ok(());
                    }
                }
                let destination = if offset == self.layout.semantic.flags_byte_offset as i32 {
                    Dest::ContextFlags
                } else if offset == self.layout.semantic.error_vector_byte_offset as i32 {
                    Dest::ErrorVector
                } else if offset == self.layout.semantic.return_byte_offset as i32 {
                    Dest::ContextReturn
                } else {
                    return Err(fail("unmodeled source-context write"));
                };
                code.push(Ir::Set {
                    destination,
                    value: self.value(state, source)?,
                });
            }
            _ => {
                return Err(fail(
                    "native write could alias an object, immutable guard or external memory",
                ))
            }
        }
        Ok(())
    }

    fn condition(
        &self,
        state: &State,
        code: &mut Vec<Ir>,
        condition: Condition,
    ) -> Result<Result<bool, Value>, String> {
        if matches!(condition, Condition::Al) {
            return Ok(Ok(true));
        }
        if let Flags::Compare(Some((left, right))) = state.flags {
            let n = left.wrapping_sub(right) >> 31 != 0;
            let z = left == right;
            let c = left >= right;
            let v = ((left ^ right) & (left ^ left.wrapping_sub(right))) >> 31 != 0;
            return Ok(Ok(match condition {
                Condition::Eq => z,
                Condition::Ne => !z,
                Condition::Hs => c,
                Condition::Lo => !c,
                Condition::Mi => n,
                Condition::Pl => !n,
                Condition::Vs => v,
                Condition::Vc => !v,
                Condition::Hi => c && !z,
                Condition::Ls => !c || z,
                Condition::Ge => n == v,
                Condition::Lt => n != v,
                Condition::Gt => !z && n == v,
                Condition::Le => z || n != v,
                Condition::Al => true,
            }));
        }
        if let Flags::Zero(Some(value)) = state.flags {
            return match condition {
                Condition::Eq => Ok(Ok(value == 0)),
                Condition::Ne => Ok(Ok(value != 0)),
                _ => Err(fail("condition requires unmodeled C/V flags")),
            };
        }
        let (operation, left, right) = match (&state.flags, condition) {
            (Flags::Compare(None), Condition::Eq) => (Bin::Equal, self.flag_left, self.flag_right),
            (Flags::Compare(None), Condition::Ne) => {
                (Bin::NotEqual, self.flag_left, self.flag_right)
            }
            (Flags::Compare(None), Condition::Lt) => {
                (Bin::SignedLessThan, self.flag_left, self.flag_right)
            }
            (Flags::Compare(None), Condition::Le) => {
                (Bin::SignedLessOrEqual, self.flag_left, self.flag_right)
            }
            (Flags::Compare(None), Condition::Gt) => {
                (Bin::SignedLessThan, self.flag_right, self.flag_left)
            }
            (Flags::Compare(None), Condition::Ge) => {
                (Bin::SignedLessOrEqual, self.flag_right, self.flag_left)
            }
            (Flags::Compare(None), Condition::Lo) => {
                (Bin::UnsignedLessThan, self.flag_left, self.flag_right)
            }
            (Flags::Compare(None), Condition::Ls) => {
                (Bin::UnsignedLessOrEqual, self.flag_left, self.flag_right)
            }
            (Flags::Compare(None), Condition::Hi) => {
                (Bin::UnsignedLessThan, self.flag_right, self.flag_left)
            }
            (Flags::Compare(None), Condition::Hs) => {
                (Bin::UnsignedLessOrEqual, self.flag_right, self.flag_left)
            }
            (Flags::Zero(None), Condition::Eq | Condition::Ne) => {
                binary(
                    code,
                    self.temporary,
                    if matches!(condition, Condition::Eq) {
                        Bin::Equal
                    } else {
                        Bin::NotEqual
                    },
                    Value::Local(self.flag_left),
                    Value::Immediate(0),
                );
                return Ok(Err(Value::Local(self.temporary)));
            }
            _ => return Err(fail("unknown or unsupported native condition flags")),
        };
        binary(
            code,
            self.temporary,
            operation,
            Value::Local(left),
            Value::Local(right),
        );
        Ok(Err(Value::Local(self.temporary)))
    }

    fn execute(
        &self,
        instruction: &ArmInstruction,
        input: &State,
    ) -> Result<(State, Vec<Ir>, Flow), String> {
        let mut state = input.clone();
        let mut code = Vec::new();
        let operands = &instruction.operands;
        let next = instruction
            .address
            .checked_add(instruction.bytes.len() as u32)
            .ok_or_else(|| fail("source PC overflow"))?;
        let mut flow = Flow::Jump(next);
        if !matches!(instruction.condition, Condition::Al)
            && !matches!(instruction.opcode, Opcode::B)
        {
            return Err(fail(
                "conditional non-branch/IT instruction requires a separate proved lowering",
            ));
        }
        if instruction.writeback || instruction.post_index {
            return Err(fail(
                "memory writeback/postindex outside current lifting subset",
            ));
        }
        match instruction.opcode {
            Opcode::Nop if operands.is_empty() => {}
            Opcode::Mov | Opcode::Movw | Opcode::Movt if operands.len() == 2 => {
                let destination = reg(&operands[0])?;
                if destination >= 15 {
                    return Err(fail("MOV to native PC"));
                }
                let mut tag = self.tag(&state, &operands[1])?;
                let mut value = if matches!(
                    tag,
                    Tag::Word | Tag::Owner | Tag::CallContext | Tag::Constant(_)
                ) {
                    Some(self.value(&state, &operands[1])?)
                } else {
                    None
                };
                if matches!(instruction.opcode, Opcode::Movw) {
                    let immediate = literal(&operands[1])? & 0xFFFF;
                    tag = Tag::Constant(immediate);
                    value = Some(Value::Immediate(immediate));
                } else if matches!(instruction.opcode, Opcode::Movt) {
                    let Tag::Constant(old) = state.registers[destination] else {
                        return Err(fail(
                            "dynamic MOVT requires an additional proved bitwise lowering",
                        ));
                    };
                    let immediate = (old & 0xFFFF) | (literal(&operands[1])? << 16);
                    tag = Tag::Constant(immediate);
                    value = Some(Value::Immediate(immediate));
                }
                if matches!(tag, Tag::Unknown) {
                    return Err(fail("MOV of unknown native register"));
                }
                self.assign(&mut state, &mut code, destination, tag, value);
                if instruction.update_flags {
                    let value = word_tag(&tag, Value::Local(destination))?;
                    set(&mut code, self.flag_left, value);
                    state.flags = Flags::Zero(if let Tag::Constant(value) = tag {
                        Some(value)
                    } else {
                        None
                    });
                }
            }
            Opcode::Add | Opcode::Sub | Opcode::And | Opcode::Orr | Opcode::Eor | Opcode::Mul
                if matches!(operands.len(), 2 | 3) =>
            {
                let destination = reg(&operands[0])?;
                if destination >= 15 {
                    return Err(fail("arithmetic native PC write"));
                }
                let left = if operands.len() == 2 {
                    &operands[0]
                } else {
                    &operands[1]
                };
                let right = operands.last().expect("arithmetic source");
                let left_tag = self.tag(&state, left)?;
                let right_tag = self.tag(&state, right)?;
                let operation = match instruction.opcode {
                    Opcode::Add => Bin::Add,
                    Opcode::Sub => Bin::Subtract,
                    Opcode::And => Bin::BitAnd,
                    Opcode::Orr => Bin::BitOr,
                    Opcode::Eor => Bin::BitXor,
                    Opcode::Mul => Bin::Multiply,
                    _ => unreachable!(),
                };
                let pointer_offset = match left_tag {
                    Tag::Object(offset)
                    | Tag::Context(offset)
                    | Tag::Vector(offset)
                    | Tag::Stack(offset)
                        if matches!(instruction.opcode, Opcode::Add | Opcode::Sub) =>
                    {
                        let Tag::Constant(amount) = right_tag else {
                            return Err(fail("dynamic pointer arithmetic"));
                        };
                        let offset = if matches!(instruction.opcode, Opcode::Add) {
                            offset.checked_add(amount as i32)
                        } else {
                            offset.checked_sub(amount as i32)
                        }
                        .ok_or_else(|| fail("pointer offset overflow"))?;
                        Some(match left_tag {
                            Tag::Object(_) => Tag::Object(offset),
                            Tag::Context(_) => Tag::Context(offset),
                            Tag::Vector(_) => Tag::Vector(offset),
                            _ => Tag::Stack(offset),
                        })
                    }
                    _ => None,
                };
                let tag = if let Some(pointer) = pointer_offset {
                    pointer
                } else {
                    let left = self.value(&state, left)?;
                    let right = self.value(&state, right)?;
                    if let (Tag::Constant(left_word), Tag::Constant(right_word)) =
                        (left_tag, right_tag)
                    {
                        let value = match operation {
                            Bin::Add => left_word.wrapping_add(right_word),
                            Bin::Subtract => left_word.wrapping_sub(right_word),
                            Bin::BitAnd => left_word & right_word,
                            Bin::BitOr => left_word | right_word,
                            Bin::BitXor => left_word ^ right_word,
                            Bin::Multiply => left_word.wrapping_mul(right_word),
                            _ => unreachable!(),
                        };
                        set(&mut code, destination, Value::Immediate(value));
                        Tag::Constant(value)
                    } else {
                        binary(&mut code, destination, operation, left, right);
                        Tag::Word
                    }
                };
                state.registers[destination] = tag;
                if let Tag::Stack(offset) = tag {
                    if offset > 0
                        || offset & 3 != 0
                        || -(offset as i64) > self.layout.stack_bytes as i64
                    {
                        return Err(fail(
                            "source stack adjustment exceeds bounded aligned frame",
                        ));
                    }
                }
                if instruction.update_flags {
                    // Only N/Z predicates are admitted after these operations.
                    // C/V-dependent conditions require CMP or a future exact lift.
                    if matches!(tag, Tag::Word | Tag::Constant(_)) {
                        set(
                            &mut code,
                            self.flag_left,
                            word_tag(&tag, Value::Local(destination))?,
                        );
                        state.flags = Flags::Zero(if let Tag::Constant(value) = tag {
                            Some(value)
                        } else {
                            None
                        });
                    } else {
                        state.flags = Flags::Unknown;
                    }
                }
            }
            Opcode::Cmp | Opcode::Tst if operands.len() == 2 => {
                let left_tag = self.tag(&state, &operands[0])?;
                let right_tag = self.tag(&state, &operands[1])?;
                if matches!(instruction.opcode, Opcode::Cmp)
                    && left_tag == right_tag
                    && matches!(left_tag, Tag::Immutable(_))
                {
                    // Equal reads of the same sealed imported word. Never a
                    // numeric-value guess, arbitrary pointer read or host proof.
                    set(&mut code, self.flag_left, Value::Immediate(0));
                    set(&mut code, self.flag_right, Value::Immediate(0));
                    state.flags = Flags::Compare(Some((0, 0)));
                } else {
                    let left = self.value(&state, &operands[0])?;
                    let right = self.value(&state, &operands[1])?;
                    if matches!(instruction.opcode, Opcode::Tst) {
                        binary(&mut code, self.flag_left, Bin::BitAnd, left, right);
                        state.flags = Flags::Zero(match (left_tag, right_tag) {
                            (Tag::Constant(left), Tag::Constant(right)) => Some(left & right),
                            _ => None,
                        });
                    } else {
                        set(&mut code, self.flag_left, left);
                        set(&mut code, self.flag_right, right);
                        state.flags = Flags::Compare(match (left_tag, right_tag) {
                            (Tag::Constant(left), Tag::Constant(right)) => Some((left, right)),
                            _ => None,
                        });
                    }
                }
            }
            Opcode::Ldr | Opcode::Ldrd | Opcode::Str | Opcode::Strd => {
                let pair = matches!(instruction.opcode, Opcode::Ldrd | Opcode::Strd);
                let count = if pair { 2 } else { 1 };
                if operands.len() != count + 1 {
                    return Err(fail("native memory operand count"));
                }
                let address = self.address(&state, &operands[count])?;
                for index in 0..count {
                    let offset = index as i32 * 4;
                    let address = match address {
                        Tag::Object(value) => Tag::Object(
                            value
                                .checked_add(offset)
                                .ok_or_else(|| fail("load offset"))?,
                        ),
                        Tag::Context(value) => Tag::Context(
                            value
                                .checked_add(offset)
                                .ok_or_else(|| fail("load offset"))?,
                        ),
                        Tag::Vector(value) => Tag::Vector(
                            value
                                .checked_add(offset)
                                .ok_or_else(|| fail("load offset"))?,
                        ),
                        Tag::Stack(value) => Tag::Stack(
                            value
                                .checked_add(offset)
                                .ok_or_else(|| fail("load offset"))?,
                        ),
                        Tag::Constant(value) => Tag::Constant(value.wrapping_add(offset as u32)),
                        _ => return Err(fail("native memory address class")),
                    };
                    if matches!(instruction.opcode, Opcode::Ldr | Opcode::Ldrd) {
                        let destination = reg(&operands[index])?;
                        if destination >= 15 {
                            return Err(fail("memory load into native PC"));
                        }
                        let (tag, value) = self.load(&state, &address)?;
                        self.assign(&mut state, &mut code, destination, tag, value);
                    } else {
                        self.store(&mut state, &mut code, address, &operands[index])?;
                    }
                }
            }
            Opcode::Push | Opcode::Pop if !operands.is_empty() => {
                let registers = operands.iter().map(reg).collect::<Result<Vec<_>, _>>()?;
                if registers.windows(2).any(|pair| pair[0] >= pair[1]) || registers.contains(&13) {
                    return Err(fail("stack register list"));
                }
                let Tag::Stack(old_sp) = state.registers[13] else {
                    return Err(fail("unknown SP at PUSH/POP"));
                };
                let bytes = i32::try_from(registers.len() * 4).map_err(|_| fail("stack span"))?;
                if matches!(instruction.opcode, Opcode::Push) {
                    let sp = old_sp
                        .checked_sub(bytes)
                        .ok_or_else(|| fail("PUSH overflow"))?;
                    self.stack_local(sp)?;
                    state.registers[13] = Tag::Stack(sp);
                    for (index, register) in registers.iter().enumerate() {
                        self.store(
                            &mut state,
                            &mut code,
                            Tag::Stack(sp + index as i32 * 4),
                            &operands[index],
                        )?;
                        if *register == 15 {
                            return Err(fail("PUSH PC outside ABI subset"));
                        }
                    }
                } else {
                    for (index, register) in registers.iter().enumerate() {
                        let (tag, value) =
                            self.load(&state, &Tag::Stack(old_sp + index as i32 * 4))?;
                        if *register == 15 {
                            if tag != Tag::Return {
                                return Err(fail(
                                    "POP PC is not the authenticated entry return token",
                                ));
                            }
                            flow = Flow::Return(self.value(
                                &state,
                                &Operand::Register {
                                    register: 0,
                                    shift: None,
                                },
                            )?);
                        } else {
                            self.assign(&mut state, &mut code, *register, tag, value);
                        }
                    }
                    state.registers[13] = Tag::Stack(
                        old_sp
                            .checked_add(bytes)
                            .ok_or_else(|| fail("POP overflow"))?,
                    );
                    if matches!(flow, Flow::Return(_)) {
                        self.return_abi(&state)?;
                    }
                }
            }
            Opcode::B if operands.len() == 1 => {
                let target = literal(&operands[0])? & !1;
                flow = match self.condition(&state, &mut code, instruction.condition)? {
                    Ok(true) => Flow::Jump(target),
                    Ok(false) => Flow::Jump(next),
                    Err(value) => Flow::Branch(value, next, target),
                };
            }
            Opcode::Cbz | Opcode::Cbnz if operands.len() == 2 => {
                let tag = self.tag(&state, &operands[0])?;
                let target = literal(&operands[1])? & !1;
                let nonzero = match tag {
                    Tag::Service(_) => Some(true),
                    Tag::Constant(value) => Some(value != 0),
                    _ => None,
                };
                if let Some(nonzero) = nonzero {
                    let take = nonzero == matches!(instruction.opcode, Opcode::Cbnz);
                    flow = Flow::Jump(if take { target } else { next });
                } else {
                    let value = self.value(&state, &operands[0])?;
                    flow = if matches!(instruction.opcode, Opcode::Cbnz) {
                        Flow::Branch(value, next, target)
                    } else {
                        Flow::Branch(value, target, next)
                    };
                }
            }
            Opcode::Bl | Opcode::Blx if operands.len() == 1 => {
                if !matches!(state.registers[13], Tag::Stack(offset) if offset & 7 == 0) {
                    return Err(fail(
                        "source public-call SP is not8-byte aligned under the entry ABI",
                    ));
                }
                let target = self.tag(&state, &operands[0])?;
                if let Tag::Service(slot) = target {
                    if !matches!(instruction.opcode, Opcode::Blx)
                        || state.registers[0] != Tag::Owner
                        || state.registers[1] != Tag::CallContext
                    {
                        return Err(fail(
                            "service call owner/context/call-kind projection differs from ABI",
                        ));
                    }
                    let Tag::Constant(count) = state.registers[2] else {
                        return Err(fail("dynamic service arity"));
                    };
                    let Tag::Stack(argv) = state.registers[3] else {
                        return Err(fail("service argv is not bounded native stack"));
                    };
                    if count > self.layout.semantic.argument_words as u32 || count > 64 {
                        return Err(fail("service argv count exceeds ABI"));
                    }
                    let mut arguments = Vec::new();
                    for index in 0..count {
                        let (tag, value) = self.load(
                            &state,
                            &Tag::Stack(
                                argv.checked_add(index as i32 * 4)
                                    .ok_or_else(|| fail("argv overflow"))?,
                            ),
                        )?;
                        arguments.push(
                            value
                                .ok_or_else(|| fail(format!("opaque service argument {tag:?}")))?,
                        );
                    }
                    code.push(Ir::HostCall {
                        vector_index: slot,
                        arguments,
                        destination: Some(Dest::Local(0)),
                        source_address: Some(instruction.address),
                    });
                    state.registers[0] = Tag::Word;
                    for register in [1, 2, 3, 12] {
                        state.registers[register] = Tag::Unknown;
                    }
                    state.registers[14] = Tag::CallReturn;
                    state.flags = Flags::Unknown;
                } else if let Tag::Constant(target) = target {
                    let imported = self
                        .image
                        .imports
                        .iter()
                        .find(|import| {
                            import.kind == ImportKind::Function
                                && import.runtime_entry_address == (target & !1)
                        })
                        .ok_or_else(|| {
                            fail("direct native call is not an authenticated imported signal")
                        })?;
                    if !self.layout.signal_imports.iter().any(|identity| {
                        import_matches(
                            identity,
                            imported.library_nid,
                            imported.library_version,
                            imported.symbol_nid,
                        )
                    }) || state.registers[0]
                        != Tag::Context(self.layout.semantic.jump_buffer_byte_offset as i32)
                    {
                        return Err(fail(
                            "nonlocal signal import/buffer ownership is not projected",
                        ));
                    }
                    let Tag::Constant(signal) = state.registers[1] else {
                        return Err(fail("dynamic nonlocal signal code"));
                    };
                    if self.layout.context_continuation.is_some() && matches!(signal, 0 | 2) {
                        return Err(fail(
                            "native zero-normalization/immediate restart is not a deferred yield",
                        ));
                    }
                    if signal != self.layout.wrapper.host_signal_code {
                        let projection =
                            self.layout.context_continuation.as_ref().ok_or_else(|| {
                                fail("native signal differs from declared wrapper signal")
                            })?;
                        if signal != projection.signal_code {
                            return Err(fail("unsupported native continuation signal; immediate restart is not a deferred yield"));
                        }
                        match (state.pending_entry, state.pending_adjustment) {
                            (Some(entry), Some(adjustment)) if entry == adjustment && self.members.contains_key(&entry) => {}
                            _ => return Err(fail("deferred signal requires a complete matching authenticated member pair")),
                        }
                    }
                    flow = Flow::Signal(signal);
                } else {
                    return Err(fail("unresolved indirect native call"));
                }
            }
            Opcode::Bx if operands.len() == 1 => {
                if self.tag(&state, &operands[0])? != Tag::Return {
                    return Err(fail("indirect native branch is not the entry return token"));
                }
                self.return_abi(&state)?;
                flow = Flow::Return(self.value(
                    &state,
                    &Operand::Register {
                        register: 0,
                        shift: None,
                    },
                )?);
            }
            _ => {
                return Err(fail(format!(
                    "unsupported decoded operation {:?}",
                    instruction.opcode
                )))
            }
        }
        if let Tag::Stack(sp) = state.registers[13] {
            // Stack ownership ends when SP rises. Reallocation cannot revive
            // old scalar, saved-register or immutable-word provenance: an ABI
            // callee may freely use storage below its caller's current SP.
            state.stack.retain(|offset, _| *offset >= sp);
        }
        Ok((state, code, flow))
    }

    fn return_abi(&self, state: &State) -> Result<(), String> {
        if state.pending_entry.is_some() || state.pending_adjustment.is_some() {
            return Err(fail(
                "member-header writes require an explicit projected nonlocal boundary",
            ));
        }
        if state.registers[13] != Tag::Stack(0)
            || (4..12).any(|register| state.registers[register] != Tag::Saved(register as u8))
        {
            return Err(fail(
                "normal return does not restore native SP/callee-saved identities",
            ));
        }
        Ok(())
    }
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn validate<'a>(
    image: &'a RelocatedImage,
    layout: &'a NativeLiftLayout,
) -> Result<Lifter<'a>, String> {
    if layout.source.module_image_sha256 != image.image_sha256
        || layout.source.interface_id.is_empty()
        || layout.source.interface_id.len() > 128
        || !refs(&layout.source_abi_evidence)
        || !refs(&layout.host_effect_evidence)
        || !matches!(
            layout.host_effects,
            NativeHostEffects::ReplyFlagsAndDisjointExternalState
        )
        || layout.stack_bytes < 16
        || layout.stack_bytes > 2048
        || layout.stack_bytes & 3 != 0
        || layout.instruction_limit == 0
        || layout.instruction_limit > 4096
        || layout.work_limit < layout.instruction_limit
        || layout.work_limit > 65_536
        || layout.code.is_empty()
        || layout.code.len() > 16
        || layout.vector_slots == 0
        || layout.vector_slots > 4096
        || layout.available_services.len() > 4096
        || layout.immutable_words.len() > 64
        || layout.signal_imports.len() > 16
    {
        return Err(fail(
            "image/ABI/effect contract or bounded lifting limits are invalid",
        ));
    }
    let mut total = 0usize;
    let mut ranges = Vec::new();
    for range in &layout.code {
        let end = range
            .address
            .checked_add(range.bytes)
            .ok_or_else(|| fail("code range overflow"))?;
        total = total
            .checked_add(range.bytes as usize)
            .filter(|&value| value <= 65_536)
            .ok_or_else(|| fail("code byte budget exceeds64KiB"))?;
        if range.bytes < 2
            || range.address & 1 != 0
            || ranges
                .iter()
                .any(|&(start, stop)| range.address < stop && start < end)
            || sha(image.read(range.address, range.bytes as usize)?) != range.sha256
        {
            return Err(fail(
                "native code range overlaps, lacks bytes or differs from its SHA witness",
            ));
        }
        ranges.push((range.address, end));
    }
    let offsets = [
        layout.context_pointer_offset,
        layout.owner_offset,
        layout.call_context_offset,
        layout.vector_pointer_offset,
    ];
    if offsets.iter().any(|offset| *offset < 0 || *offset & 3 != 0)
        || offsets.iter().copied().collect::<BTreeSet<_>>().len() != offsets.len()
        || layout.semantic.flags_byte_offset > i32::MAX as u32
        || layout.semantic.error_vector_byte_offset > i32::MAX as u32
        || layout.semantic.return_byte_offset > i32::MAX as u32
        || layout.semantic.jump_buffer_byte_offset > i32::MAX as u32
    {
        return Err(fail(
            "object/context projection offsets overlap or are not aligned",
        ));
    }
    if let Some(projection) = &layout.context_continuation {
        let header = [
            projection.member_entry_byte_offset,
            projection.member_adjustment_byte_offset,
        ];
        let words = [
            projection.member_entry_object_word,
            projection.member_adjustment_object_word,
            projection.member_ir_index_object_word,
        ];
        let argument_end = layout
            .semantic
            .argument_words
            .checked_mul(4)
            .and_then(|bytes| i32::try_from(bytes).ok())
            .and_then(|bytes| projection.argument_base_byte_offset.checked_add(bytes))
            .ok_or_else(|| fail("context argument projection overflows"))?;
        let reserved = [
            layout.semantic.return_byte_offset,
            layout.semantic.error_vector_byte_offset,
            layout.semantic.flags_byte_offset,
            layout.semantic.jump_buffer_byte_offset,
        ];
        let jump_end = layout
            .semantic
            .jump_buffer_byte_offset
            .checked_add(projection.jump_buffer_bytes)
            .filter(|end| *end <= i32::MAX as u32)
            .ok_or_else(|| fail("source jump-buffer span overflows"))?;
        let overlaps_jump = |start: i64, end: i64| {
            start < jump_end as i64 && (layout.semantic.jump_buffer_byte_offset as i64) < end
        };
        if projection.signal_code != 1
            || projection.signal_code == layout.wrapper.host_signal_code
            || projection.jump_buffer_bytes != 108
            || !refs(&projection.registry_immutability_evidence)
            || !refs(&projection.driver_abi_evidence)
            || projection.registry_sha256.len() != 64
            || !projection
                .registry_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
            || projection.argument_base_byte_offset < 0
            || projection.argument_base_byte_offset & 3 != 0
            || argument_end > layout.semantic.jump_buffer_byte_offset as i32
            || overlaps_jump(
                projection.argument_base_byte_offset as i64,
                argument_end as i64,
            )
            || header.iter().any(|offset| {
                *offset < 0
                    || *offset & 3 != 0
                    || (*offset >= projection.argument_base_byte_offset && *offset < argument_end)
                    || overlaps_jump(*offset as i64, *offset as i64 + 4)
                    || reserved.contains(&(*offset as u32))
            })
            || header[0] == header[1]
            || reserved.iter().any(|offset| {
                (*offset as i32) >= projection.argument_base_byte_offset
                    && (*offset as i32) < argument_end
            })
            || words.iter().any(|index| {
                *index >= layout.semantic.object_words
                    || *index == layout.semantic.owner_object_word
                    || *index == layout.semantic.call_context_object_word
            })
            || words.iter().copied().collect::<BTreeSet<_>>().len() != words.len()
        {
            return Err(fail("deferred context header/arguments/shadows/immutable registry ABI is invalid; only signal1 is admitted"));
        }
    }
    let mut registers = BTreeSet::new();
    for argument in &layout.argument_registers {
        if !(1..=3).contains(&argument.register)
            || argument.argument >= layout.semantic.argument_words
            || !registers.insert(argument.register)
        {
            return Err(fail(
                "argument-register projection is not unique AAPCS r1..r3",
            ));
        }
    }
    let mut stack_offsets = BTreeSet::new();
    for argument in &layout.stack_arguments {
        if argument.offset < 0
            || argument.offset & 3 != 0
            || argument.offset > 256
            || argument.argument >= layout.semantic.argument_words
            || !stack_offsets.insert(argument.offset)
        {
            return Err(fail("caller-stack argument projection is invalid"));
        }
    }
    let services = layout
        .available_services
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    if services.len() != layout.available_services.len()
        || services.iter().any(|slot| *slot >= layout.vector_slots)
    {
        return Err(fail("duplicate/out-of-range available-service projection"));
    }
    let mut immutable = Vec::new();
    for word in &layout.immutable_words {
        if !refs(&word.evidence) || sha(&word.bytes) != word.sha256 {
            return Err(fail(
                "immutable word requires byte witness and separation evidence",
            ));
        }
        let matches = image
            .imports
            .iter()
            .filter(|import| {
                import.kind == ImportKind::Variable
                    && import_matches(
                        &word.import,
                        import.library_nid,
                        import.library_version,
                        import.symbol_nid,
                    )
            })
            .collect::<Vec<_>>();
        if matches.len() != 1
            || matches[0].target_address & 3 != 0
            || immutable.contains(&matches[0].target_address)
        {
            return Err(fail(
                "immutable word is not one unique aligned authenticated imported variable",
            ));
        }
        immutable.push(matches[0].target_address);
    }
    for identity in &layout.signal_imports {
        if image
            .imports
            .iter()
            .filter(|import| {
                import.kind == ImportKind::Function
                    && import_matches(
                        identity,
                        import.library_nid,
                        import.library_version,
                        import.symbol_nid,
                    )
            })
            .count()
            != 1
        {
            return Err(fail("signal role is not one authenticated function import"));
        }
    }
    let flag_left = 16 + layout.stack_bytes / 4;
    Ok(Lifter {
        image,
        layout,
        immutable,
        registry_words: BTreeMap::new(),
        members: BTreeMap::new(),
        flag_left,
        flag_right: flag_left + 1,
        temporary: flag_left + 2,
    })
}

/// Lift one caller-selected authenticated member, not an authored callback
/// template. Fixed-point abstract states preserve real source branches/loops.
/// Unsupported memory/control/ABI effects return an exact source-PC frontier.
///
/// The available-service and immutable-word/disjoint-host assumptions are an
/// explicit admitted domain. They are retained verbatim in the artifact and do
/// not constitute a native provider or installation approval.
pub fn lift_native_member(
    image: &RelocatedImage,
    table: MemberTable,
    callback_index: u32,
    layout: &NativeLiftLayout,
) -> Result<NativeLiftArtifact, String> {
    let mut lifter = validate(image, layout)?;
    let registry = read_member_registry(image, table)?;
    let table_bytes = table
        .count
        .checked_mul(8)
        .ok_or_else(|| fail("member table size overflow"))?;
    let table_end = table
        .address
        .checked_add(table_bytes)
        .ok_or_else(|| fail("member table end overflow"))?;
    let native_member_table_sha256 = sha(image.read(table.address, table_bytes as usize)?);
    let callback_indices = registry
        .callbacks
        .iter()
        .enumerate()
        .map(|(ordinal, source)| {
            Ok(NativeCallbackIndex {
                native_index: source.index,
                ir_index: ordinal as u32 + 1,
                source_entry: source.entry_address,
                this_adjustment: source.this_adjustment,
                encoded_adjustment: image
                    .read_u32(table.address + (source.index - table.first_index) * 8 + 4)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if let Some(projection) = &layout.context_continuation {
        if native_member_table_sha256 != projection.registry_sha256 {
            return Err(fail(
                "source member table differs from its immutable byte witness",
            ));
        }
        if lifter
            .immutable
            .iter()
            .any(|address| *address >= table.address && *address < table_end)
        {
            return Err(fail("registry data aliases a sealed imported word"));
        }
        for source in &callback_indices {
            let address = table.address + (source.native_index - table.first_index) * 8;
            lifter
                .registry_words
                .insert(address, Tag::MemberEntry(source.native_index));
            lifter
                .registry_words
                .insert(address + 4, Tag::MemberAdjustment(source.native_index));
            lifter.members.insert(
                source.native_index,
                (
                    source.source_entry,
                    source.encoded_adjustment,
                    source.ir_index,
                ),
            );
        }
    }
    let callback = registry
        .callbacks
        .iter()
        .find(|callback| callback.index == callback_index)
        .ok_or_else(|| fail("selected native member is null or absent"))?;
    let ir_callback_index = callback_indices
        .iter()
        .find(|entry| entry.native_index == callback_index)
        .expect("selected authenticated callback has a dense index")
        .ir_index;
    if callback.this_adjustment != layout.expected_this_adjustment
        || callback.virtual_offset.is_some()
    {
        return Err(fail(
            "registry this-adjustment/virtual dispatch differs from projected entry ABI",
        ));
    }
    let entry = callback.entry_address & !1;
    let thumb = callback.entry_address & 1 != 0;
    let in_range = |address: u32, length: usize| -> bool {
        address.checked_add(length as u32).is_some_and(|end| {
            layout
                .code
                .iter()
                .any(|range| address >= range.address && end <= range.address + range.bytes)
        })
    };
    if !in_range(entry, if thumb { 2 } else { 4 }) {
        return Err(fail(
            "selected native member does not belong to authenticated code ranges",
        ));
    }
    let mut initial = State {
        registers: vec![Tag::Unknown; 16],
        stack: BTreeMap::new(),
        flags: Flags::Unknown,
        pending_entry: None,
        pending_adjustment: None,
    };
    initial.registers[0] = Tag::Object(0);
    initial.registers[13] = Tag::Stack(0);
    initial.registers[14] = Tag::Return;
    for register in 4..12 {
        initial.registers[register] = Tag::Saved(register as u8);
    }
    let mut initialization = Vec::new();
    for argument in &layout.argument_registers {
        initial.registers[argument.register as usize] = Tag::Word;
        set(
            &mut initialization,
            argument.register as usize,
            Value::Argument(argument.argument),
        );
    }
    let mut states = BTreeMap::from([(entry, initial)]);
    let mut pending = VecDeque::from([entry]);
    let mut nodes = BTreeMap::<u32, Node>::new();
    let mut lanes = BTreeMap::<u32, u32>::new();
    let mut work = 0usize;
    while let Some(address) = pending.pop_front() {
        work += 1;
        if work > layout.work_limit
            || (!nodes.contains_key(&address) && nodes.len() >= layout.instruction_limit)
        {
            return Err(fail("native CFG fixed-point/instruction budget exhausted"));
        }
        if !in_range(address, if thumb { 2 } else { 4 }) {
            return Err(fail(format!(
                "unproved native branch/fallthrough outside code ranges at {address:#x}"
            )));
        }
        let instruction = decode_instruction(image, address, thumb)
            .map_err(|error| fail(format!("source {address:#x}: {error}")))?;
        if !in_range(address, instruction.bytes.len()) {
            return Err(fail(
                "decoded native instruction straddles its authenticated code range",
            ));
        }
        for offset in 0..instruction.bytes.len() as u32 {
            if let Some(owner) = lanes.insert(address + offset, address) {
                if owner != address {
                    return Err(fail("native CFG enters the middle of an instruction"));
                }
            }
        }
        let (output, code, flow) =
            lifter
                .execute(&instruction, &states[&address])
                .map_err(|error| {
                    fail(format!(
                        "source {address:#x} {}: {error}",
                        instruction.mnemonic
                    ))
                })?;
        let successors = match flow {
            Flow::Jump(target) => vec![target],
            Flow::Branch(_, zero, nonzero) => vec![zero, nonzero],
            Flow::Return(_) | Flow::Signal(_) => Vec::new(),
        };
        nodes.insert(
            address,
            Node {
                source: instruction,
                code,
                flow,
            },
        );
        for target in successors {
            let changed = match states.get_mut(&target) {
                Some(old) => old.join(&output),
                None => {
                    states.insert(target, output.clone());
                    true
                }
            };
            if changed && !pending.contains(&target) {
                pending.push_back(target);
            }
        }
    }
    // Rebuild after the fixed point. Earlier nodes can have been discovered
    // under a more precise pre-join state; only final joined states may emit IR.
    let mut final_nodes = BTreeMap::new();
    for (&address, state) in &states {
        let instruction = decode_instruction(image, address, thumb)?;
        let (_, code, flow) = lifter
            .execute(&instruction, state)
            .map_err(|error| fail(format!("final source {address:#x}: {error}")))?;
        final_nodes.insert(
            address,
            Node {
                source: instruction,
                code,
                flow,
            },
        );
    }
    let mut offsets = BTreeMap::new();
    let mut size = initialization.len();
    for (&address, node) in &final_nodes {
        offsets.insert(address, size);
        size = size
            .checked_add(node.code.len() + 1)
            .filter(|&value| value <= 65_536)
            .ok_or_else(|| fail("lifted semantic program exceeds65536 operations"))?;
    }
    // Sorted native blocks need not start at the selected entry after a
    // backwards branch; enter it explicitly instead of relying on map order.
    initialization.push(Ir::Jump {
        target: offsets[&entry] + 1,
    });
    for offset in offsets.values_mut() {
        *offset += 1;
    }
    let mut instructions = initialization;
    for node in final_nodes.values() {
        instructions.extend(node.code.clone());
        let target = |address| {
            offsets
                .get(&address)
                .copied()
                .ok_or_else(|| fail("final CFG target has no block"))
        };
        instructions.push(match node.flow {
            Flow::Jump(address) => Ir::Jump {
                target: target(address)?,
            },
            Flow::Branch(condition, zero, nonzero) => Ir::Branch {
                condition,
                if_zero: target(zero)?,
                if_nonzero: target(nonzero)?,
            },
            Flow::Return(value) => Ir::Return { value },
            Flow::Signal(code) => Ir::Signal { code },
        });
    }
    let mut wrapper = layout.wrapper.clone();
    // Actual source flag loads, OR/store and nonlocal-signal import are lifted
    // in the body. A second automatic post-call check would skip that code.
    wrapper.post_call_block_mask = 0;
    wrapper.post_call_or_mask = 0;
    let program = Program {
        service: layout.source.clone(),
        layout: layout.semantic.clone(),
        continuation: wrapper,
        source_callback_count: registry.callbacks.len(),
        callbacks: registry
            .callbacks
            .iter()
            .zip(&callback_indices)
            .map(|(source, mapping)| Callback {
                index: mapping.ir_index,
                source_code_address: Some(source.entry_address),
                local_words: if source.index == callback_index {
                    lifter.temporary + 1
                } else {
                    0
                },
                instructions: if source.index == callback_index {
                    Some(instructions.clone())
                } else {
                    None
                },
            })
            .collect(),
    };
    ExecutableProgram::new(program.clone()).map_err(fail)?;
    Ok(NativeLiftArtifact {
        schema: "force-native-ai-lift-v1",
        program,
        native_callback_index: callback_index,
        ir_callback_index,
        native_member_table: table,
        native_member_table_sha256,
        null_native_indices: registry.null_indices,
        callback_indices,
        source_entry: callback.entry_address,
        this_adjustment: callback.this_adjustment,
        witnesses: final_nodes
            .values()
            .map(|node| NativeLiftWitness {
                address: node.source.address,
                thumb: node.source.thumb,
                bytes: node.source.bytes.clone(),
                mnemonic: node.source.mnemonic.clone(),
            })
            .collect(),
        immutable_import_addresses: lifter.immutable.clone(),
        contract: layout.clone(),
        native_provider_approval: false,
        target_installation_proven: false,
    })
}
