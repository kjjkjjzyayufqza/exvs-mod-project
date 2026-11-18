//! Private-memory linking for Force's observed ARM32 SCE relocation profile.
//!
//! EXVS Mod Project by kjjkjjzyayufqza: this module belongs to the in-repository
//! OB-or-earlier format pipeline. Read AGENTS.md, ACCEPTABLE_USE.md and
//! .cursor/rules/ai-source-notice.mdc before moving or adapting this source.
//! Caller-supplied addresses are not observed runtime addresses. Linking is not
//! execution, an ARM lifter, a firmware emulator, or an OB MSC backend.

use super::force_native::{inspect, ForceNativeModule, ProgramHeader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const PATCH_LIMIT: usize = 65_536;
const PT_LOAD: u32 = 1;
const PT_SCE_RELA: u32 = 0x6000_0000;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentPlacement {
    pub program_index: usize,
    pub runtime_address: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportKind {
    Function,
    Variable,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBinding {
    pub library_nid: u32,
    pub library_version: u16,
    pub symbol_nid: u32,
    pub kind: ImportKind,
    /// Non-null caller-owned code/data address. A code address retains its ISA tag.
    /// The caller must map/provide the service; this loader never invents its body.
    pub target_address: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PatchSource {
    ModuleRelocation,
    ImportFunctionStub,
    ImportReference,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedPatch {
    pub source: PatchSource,
    pub source_file_offset: usize,
    pub segment_index: usize,
    pub segment_relative_offset: u32,
    pub runtime_address: u32,
    /// None denotes a generated import-stub word, rather than an ELF relocation.
    pub relocation_code: Option<u8>,
    pub before_word: u32,
    pub after_word: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedImport {
    pub library_nid: u32,
    pub library_version: u16,
    pub symbol_nid: u32,
    pub kind: ImportKind,
    pub source_entry_address: u32,
    pub runtime_entry_address: u32,
    pub target_address: u32,
    pub reference_patches: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedSegment {
    pub program_index: usize,
    pub preferred_address: u32,
    pub runtime_address: u32,
    pub file_bytes: u32,
    pub memory_bytes: u32,
    pub flags: u32,
    #[serde(skip)]
    memory: Vec<u8>,
}

impl LoadedSegment {
    pub fn bytes(&self) -> &[u8] {
        &self.memory
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelocatedImage {
    pub image_sha256: String,
    pub module_name: String,
    pub module_nid: u32,
    pub module_relocation_records: usize,
    pub module_relocation_patches: usize,
    pub segments: Vec<LoadedSegment>,
    pub patches: Vec<AppliedPatch>,
    pub imports: Vec<AppliedImport>,
}

fn err(message: impl std::fmt::Display) -> String {
    format!("Force native link: {message}")
}

fn span(bytes: &[u8], at: usize, count: usize) -> Result<&[u8], String> {
    bytes
        .get(at..at.checked_add(count).ok_or_else(|| err("range overflow"))?)
        .ok_or_else(|| err("range outside source"))
}

fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    let raw = span(bytes, at, 4)?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn memory_range(base: u32, bytes: u32) -> Result<(u64, u64), String> {
    let end = u64::from(base) + u64::from(bytes);
    if end > 0x1_0000_0000 {
        return Err(err("load segment exceeds ARM32 address space"));
    }
    Ok((u64::from(base), end))
}

impl RelocatedImage {
    fn segment_index(&self, program_index: usize) -> Result<usize, String> {
        self.segments
            .iter()
            .position(|s| s.program_index == program_index)
            .ok_or_else(|| err("referenced program is not a loaded segment"))
    }

    fn locate(&self, address: u32, bytes: usize) -> Result<(usize, usize), String> {
        let width = u64::try_from(bytes).map_err(|_| err("memory read size overflow"))?;
        self.segments
            .iter()
            .enumerate()
            .find_map(|(index, segment)| {
                let offset = address.checked_sub(segment.runtime_address)?;
                (u64::from(offset) < u64::from(segment.memory_bytes)
                    && u64::from(offset).checked_add(width)? <= u64::from(segment.memory_bytes))
                .then_some((index, offset as usize))
            })
            .ok_or_else(|| err("runtime span is not inside one load segment"))
    }

    pub fn read(&self, runtime_address: u32, bytes: usize) -> Result<&[u8], String> {
        let (segment, at) = self.locate(runtime_address, bytes)?;
        span(&self.segments[segment].memory, at, bytes)
    }

    pub fn read_u32(&self, runtime_address: u32) -> Result<u32, String> {
        word(self.read(runtime_address, 4)?, 0)
    }

    /// Translate an ordinary untagged preferred data address, including BSS.
    pub fn translate_address(&self, preferred: u32, bytes: usize) -> Result<u32, String> {
        let width = u64::try_from(bytes).map_err(|_| err("address span overflow"))?;
        for segment in &self.segments {
            let Some(offset) = preferred.checked_sub(segment.preferred_address) else {
                continue;
            };
            if u64::from(offset) < u64::from(segment.memory_bytes)
                && u64::from(offset)
                    .checked_add(width)
                    .is_some_and(|end| end <= u64::from(segment.memory_bytes))
            {
                return segment
                    .runtime_address
                    .checked_add(offset)
                    .ok_or_else(|| err("translated address overflow"));
            }
        }
        Err(err("preferred span is not inside one load segment"))
    }

    /// Translate a non-null, explicitly tagged ARM/Thumb code pointer.
    pub fn translate_code_pointer(&self, raw: u32) -> Result<u32, String> {
        if raw == 0 || (raw & 1 == 0 && raw & 3 != 0) {
            return Err(err("invalid ARM/Thumb code pointer"));
        }
        let width = if raw & 1 != 0 { 2 } else { 4 };
        let address = self.translate_address(raw & !1, width)?;
        let (index, offset) = self.locate(address, width)?;
        if self.segments[index].flags & 1 == 0
            || offset + width > self.segments[index].file_bytes as usize
        {
            return Err(err(
                "code pointer targets non-executable or non-file-backed bytes",
            ));
        }
        Ok(address | (raw & 1))
    }
}

/// Limit count-driven metadata amplification before invoking the full inspector.
fn preflight(elf: &[u8]) -> Result<(), String> {
    if elf.len() > MEMORY_LIMIT || elf.get(..7) != Some(b"\x7fELF\x01\x01\x01") {
        return Err(err(
            "requires a reconstructed ELF32 LE image no larger than 64 MiB",
        ));
    }
    let header = span(elf, 0, 52)?;
    let phoff = word(header, 28)? as usize;
    let stride = u16::from_le_bytes([header[42], header[43]]);
    let count = usize::from(u16::from_le_bytes([header[44], header[45]]));
    if stride != 32 || count > 256 {
        return Err(err("unsupported program table dimensions"));
    }
    let mut relocation_bytes = 0usize;
    let mut memory_bytes = 0usize;
    for index in 0..count {
        let ph = span(
            elf,
            phoff
                .checked_add(index * 32)
                .ok_or_else(|| err("program offset overflow"))?,
            32,
        )?;
        match word(ph, 0)? {
            PT_LOAD => {
                memory_bytes = memory_bytes
                    .checked_add(word(ph, 20)? as usize)
                    .filter(|&n| n <= MEMORY_LIMIT)
                    .ok_or_else(|| err("aggregate PT_LOAD memory exceeds 64 MiB"))?;
            }
            PT_SCE_RELA => {
                relocation_bytes = relocation_bytes
                    .checked_add(word(ph, 16)? as usize)
                    .filter(|&n| n <= PATCH_LIMIT * 4)
                    .ok_or_else(|| err("relocation metadata exceeds bounded profile"))?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn source_location(
    programs: &[ProgramHeader],
    preferred: u32,
    bytes: usize,
) -> Result<(usize, u32, usize), String> {
    for program in programs.iter().filter(|p| p.kind == PT_LOAD) {
        let Some(offset) = preferred.checked_sub(program.preferred_address) else {
            continue;
        };
        if u64::from(offset) + bytes as u64 <= u64::from(program.file_bytes) {
            return Ok((
                program.index,
                offset,
                program.file_offset as usize + offset as usize,
            ));
        }
    }
    Err(err("import metadata/stub is not file-backed load data"))
}

/// Encode only the immediate lanes. Validate opcode, ISA alignment and Rd first.
/// Formulas are independently expressed from the Arm ISA/ELF field definitions.
fn relocated_word(before: u32, code: u8, value: u32, address: u32) -> Result<u32, String> {
    match code {
        2 => {
            if address & 3 != 0 {
                return Err(err("ABS32 target is not word-aligned"));
            }
            Ok(value)
        }
        43 | 44 => {
            let opcode = if code == 43 { 0x0300_0000 } else { 0x0340_0000 };
            if address & 3 != 0
                || before & 0x0ff0_0000 != opcode
                || before >> 28 == 15
                || (before >> 12) & 15 == 15
            {
                return Err(err("ARM MOVW/MOVT relocation does not match instruction"));
            }
            let immediate = if code == 43 {
                value & 0xffff
            } else {
                value >> 16
            };
            Ok((before & !0x000f_0fff) | (immediate & 0xfff) | ((immediate >> 12) << 16))
        }
        47 | 48 => {
            let upper = before as u16;
            let lower = (before >> 16) as u16;
            let opcode = if code == 47 { 0xf240 } else { 0xf2c0 };
            if address & 1 != 0
                || upper & 0xfbf0 != opcode
                || lower & 0x8000 != 0
                || (lower >> 8) & 15 == 15
            {
                return Err(err("Thumb MOVW/MOVT relocation does not match instruction"));
            }
            let immediate = if code == 47 {
                value & 0xffff
            } else {
                value >> 16
            };
            let upper = (u32::from(upper) & !0x040f)
                | (((immediate >> 11) & 1) << 10)
                | ((immediate >> 12) & 15);
            let lower =
                (u32::from(lower) & !0x70ff) | (((immediate >> 8) & 7) << 12) | (immediate & 255);
            Ok(upper | (lower << 16))
        }
        _ => Err(err(format!("unsupported relocation code {code}"))),
    }
}

struct Patcher {
    image: RelocatedImage,
    occupied: BTreeMap<(usize, u32), usize>,
}

impl Patcher {
    fn patch(
        &mut self,
        program: usize,
        offset: u32,
        code: Option<u8>,
        value: u32,
        source: PatchSource,
        source_at: usize,
    ) -> Result<(), String> {
        if self.image.patches.len() >= PATCH_LIMIT {
            return Err(err("more than 65536 patches"));
        }
        let index = self.image.segment_index(program)?;
        let segment = &self.image.segments[index];
        let before = word(&segment.memory, offset as usize)?;
        let address = segment
            .runtime_address
            .checked_add(offset)
            .ok_or_else(|| err("patch address overflow"))?;
        if let Some(code) = code {
            if code != 2 && segment.flags & 1 == 0 {
                return Err(err("instruction relocation targets non-executable memory"));
            }
        }
        let after = match code {
            Some(code) => relocated_word(before, code, value, address)?,
            None => value,
        };
        // Four byte lanes also catch halfword-offset instruction overlaps.
        let mut previous = BTreeSet::new();
        for lane in 0..4 {
            let position = offset
                .checked_add(lane)
                .ok_or_else(|| err("patch extent overflow"))?;
            if let Some(&index) = self.occupied.get(&(program, position)) {
                previous.insert(index);
            }
        }
        if !previous.is_empty() {
            let allowed = source == PatchSource::ImportReference
                && previous.len() == 1
                && previous.iter().next().is_some_and(|&index| {
                    let old = &self.image.patches[index];
                    old.source == PatchSource::ModuleRelocation
                        && old.segment_relative_offset == offset
                        && old.relocation_code == code
                });
            if !allowed {
                return Err(err("overlapping relocation/import patches"));
            }
        }
        for lane in 0..4 {
            self.occupied
                .insert((program, offset + lane), self.image.patches.len());
        }
        self.image.segments[index].memory[offset as usize..offset as usize + 4]
            .copy_from_slice(&after.to_le_bytes());
        self.image.patches.push(AppliedPatch {
            source,
            source_file_offset: source_at,
            segment_index: program,
            segment_relative_offset: offset,
            runtime_address: address,
            relocation_code: code,
            before_word: before,
            after_word: after,
        });
        Ok(())
    }

    fn import_references(
        &mut self,
        elf: &[u8],
        module: &ForceNativeModule,
        reference: u32,
        target: u32,
    ) -> Result<usize, String> {
        let (_, _, at) = source_location(&module.programs, reference, 4)?;
        let header = word(elf, at)?;
        let size = ((header >> 4) & 0x00ff_ffff) as usize;
        if header & 0xf000_000f != 0 || size < 4 || size > PATCH_LIMIT * 12 {
            return Err(err("unsupported variable-import reference header"));
        }
        source_location(&module.programs, reference, size)?;
        let bytes = span(elf, at, size)?;
        let initial = self.image.patches.len();
        let mut cursor = 4;
        while cursor < bytes.len() {
            let first = word(bytes, cursor)?;
            let format = first & 15;
            let program = ((first >> 4) & 15) as usize;
            let code = ((first >> 8) & 255) as u8;
            let offset = word(bytes, cursor + 4)?;
            let (addend, length) = match format {
                1 => (first >> 16, 8),
                2 if first >> 16 == 0 => (word(bytes, cursor + 8)?, 12),
                _ => return Err(err("unsupported import-reference format/padding")),
            };
            span(bytes, cursor, length)?;
            self.patch(
                program,
                offset,
                Some(code),
                target.wrapping_add(addend),
                PatchSource::ImportReference,
                at + cursor,
            )?;
            cursor += length;
        }
        Ok(self.image.patches.len() - initial)
    }
}

/// Link into new private buffers. An error discards every partial patch; input
/// bytes and caller memory are never mutated. No unresolved import can succeed.
/// Supported profile: main SCE format0, codes 2/43/44/47/48; alternative import
/// reference formats 1/2; observed 16-byte ARM function stubs. TLS is unsupported.
pub fn load_relocated_elf(
    elf: &[u8],
    placements: &[SegmentPlacement],
    bindings: &[ImportBinding],
) -> Result<RelocatedImage, String> {
    preflight(elf)?;
    if placements.len() > 256 || bindings.len() > PATCH_LIMIT {
        return Err(err("placement/import count exceeds bounded profile"));
    }
    let module = inspect(elf)?;
    let mut bases = BTreeMap::new();
    for placement in placements {
        if placement.runtime_address == 0
            || bases
                .insert(placement.program_index, placement.runtime_address)
                .is_some()
        {
            return Err(err("null or duplicate segment placement"));
        }
    }
    let mut segments = Vec::new();
    let mut ranges = Vec::new();
    for program in module.programs.iter().filter(|p| p.kind == PT_LOAD) {
        if program.file_bytes > program.memory_bytes {
            return Err(err("PT_LOAD file bytes exceed memory bytes"));
        }
        let base = bases
            .remove(&program.index)
            .ok_or_else(|| err("missing PT_LOAD placement"))?;
        if program.alignment > 1
            && base % program.alignment != program.preferred_address % program.alignment
        {
            return Err(err("runtime placement violates segment alignment"));
        }
        if program.flags & 1 != 0 && base & 3 != program.preferred_address & 3 {
            return Err(err("runtime placement changes instruction alignment"));
        }
        let range = memory_range(base, program.memory_bytes)?;
        if program.memory_bytes != 0
            && ranges
                .iter()
                .any(|&(start, end)| range.0 < end && start < range.1)
        {
            return Err(err("runtime PT_LOAD memory overlaps"));
        }
        ranges.push(range);
        let mut memory = vec![0; program.memory_bytes as usize];
        let source = span(
            elf,
            program.file_offset as usize,
            program.file_bytes as usize,
        )?;
        memory[..source.len()].copy_from_slice(source);
        segments.push(LoadedSegment {
            program_index: program.index,
            preferred_address: program.preferred_address,
            runtime_address: base,
            file_bytes: program.file_bytes,
            memory_bytes: program.memory_bytes,
            flags: program.flags,
            memory,
        });
    }
    if !bases.is_empty() || segments.is_empty() {
        return Err(err(
            "placement references a non-PT_LOAD program or no loads exist",
        ));
    }
    let mut patcher = Patcher {
        image: RelocatedImage {
            image_sha256: format!("{:x}", Sha256::digest(elf)),
            module_name: module.module_info.name.clone(),
            module_nid: module.module_info.module_nid,
            module_relocation_records: module.relocations.len(),
            module_relocation_patches: 0,
            segments,
            patches: Vec::new(),
            imports: Vec::new(),
        },
        occupied: BTreeMap::new(),
    };
    for record in &module.relocations {
        if record.format != 0 {
            return Err(err(format!(
                "unsupported main relocation format {}",
                record.format
            )));
        }
        let symbol_segment = record
            .symbol_segment
            .ok_or_else(|| err("missing relocation symbol segment"))?;
        let symbol = if symbol_segment == 15 {
            0
        } else {
            let index = patcher.image.segment_index(usize::from(symbol_segment))?;
            patcher.image.segments[index].runtime_address
        };
        // ELF relocation arithmetic is explicitly modulo 2^32, not host arithmetic.
        let value = symbol.wrapping_add(
            record
                .addend
                .ok_or_else(|| err("missing explicit addend"))?,
        );
        let primary = record
            .primary
            .as_ref()
            .ok_or_else(|| err("missing primary relocation"))?;
        for target in std::iter::once(primary).chain(record.secondary.iter()) {
            patcher.patch(
                target.segment_index,
                target.segment_relative_offset,
                Some(target.code),
                value,
                PatchSource::ModuleRelocation,
                record.file_offset,
            )?;
        }
    }
    patcher.image.module_relocation_patches = patcher.image.patches.len();
    let mut imports = BTreeMap::new();
    for binding in bindings {
        let key = (
            binding.library_nid,
            binding.library_version,
            binding.symbol_nid,
            binding.kind,
        );
        if binding.target_address == 0 || imports.insert(key, binding.target_address).is_some() {
            return Err(err("null or duplicate explicit import binding"));
        }
        if binding.kind == ImportKind::Function
            && binding.target_address & 1 == 0
            && binding.target_address & 3 != 0
        {
            return Err(err("import ARM target is not word-aligned"));
        }
    }
    let mut used = BTreeSet::new();
    for library in &module.imports {
        for symbol in &library.symbols {
            let kind = match symbol.kind.as_str() {
                "function" => ImportKind::Function,
                "variable" => ImportKind::Variable,
                _ => return Err(err("TLS/unknown import kind is unsupported")),
            };
            let key = (library.library_nid, library.version, symbol.nid, kind);
            let target = *imports.get(&key).ok_or_else(|| {
                err(format!(
                    "unresolved import library {:#x} version {} symbol {:#x} {kind:?}",
                    library.library_nid, library.version, symbol.nid
                ))
            })?;
            used.insert(key);
            let (program, offset, at) = source_location(
                &module.programs,
                symbol.entry_address,
                if kind == ImportKind::Function { 16 } else { 4 },
            )?;
            let runtime_entry = patcher.image.translate_address(symbol.entry_address, 1)?;
            let reference_patches = if kind == ImportKind::Function {
                if symbol.entry_address & 3 != 0
                    || word(elf, at)? != 0xe3e0_0000
                    || word(elf, at + 4)? != 0xe12f_ff1e
                    || word(elf, at + 8)? != 0xe1a0_0000
                {
                    return Err(err("unsupported original ARM import-stub template"));
                }
                // Construct MOVW ip / MOVT ip from ISA fields, then use the same
                // checked immediate encoder as relocations. BX ip preserves T.
                let index = patcher.image.segment_index(program)?;
                if patcher.image.segments[index].flags & 1 == 0 {
                    return Err(err("function import stub is not executable"));
                }
                for (delta, instruction) in [
                    (
                        0u32,
                        relocated_word(0xe300_c000, 43, target, runtime_entry)?,
                    ),
                    (
                        4,
                        relocated_word(0xe340_c000, 44, target, runtime_entry + 4)?,
                    ),
                    (8, 0xe12f_ff1c),
                ] {
                    patcher.patch(
                        program,
                        offset + delta,
                        None,
                        instruction,
                        PatchSource::ImportFunctionStub,
                        at + delta as usize,
                    )?;
                }
                let references = word(elf, at + 12)?;
                if references == 0 {
                    0
                } else {
                    patcher.import_references(elf, &module, references, runtime_entry)?
                }
            } else {
                patcher.import_references(elf, &module, symbol.entry_address, target)?
            };
            patcher.image.imports.push(AppliedImport {
                library_nid: library.library_nid,
                library_version: library.version,
                symbol_nid: symbol.nid,
                kind,
                source_entry_address: symbol.entry_address,
                runtime_entry_address: runtime_entry,
                target_address: target,
                reference_patches,
            });
        }
    }
    if used.len() != imports.len() {
        return Err(err("unused explicit import binding"));
    }
    Ok(patcher.image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_instruction_fields_and_rejects_wrong_opcodes() {
        assert_eq!(
            relocated_word(0x0000_f240, 47, 0xabcd_1234, 0x1002).unwrap(),
            0x2034_f241
        );
        assert_eq!(
            relocated_word(0x0000_f2c0, 48, 0xabcd_1234, 0x1002).unwrap(),
            0x30cd_f6ca
        );
        assert_eq!(
            relocated_word(0xe300_c000, 43, 0xabcd_1234, 0x1000).unwrap(),
            0xe301_c234
        );
        assert_eq!(
            relocated_word(0xe340_c000, 44, 0xabcd_1234, 0x1000).unwrap(),
            0xe34a_cbcd
        );
        assert!(relocated_word(0, 47, 1, 0x1000).is_err());
        assert!(relocated_word(0x0000_f240, 48, 1, 0x1000).is_err());
        assert!(relocated_word(0x0f00_f240, 47, 1, 0x1000).is_err());
        assert!(relocated_word(0xe300_c000, 43, 1, 0x1002).is_err());
        assert!(relocated_word(0, 2, 1, 0x1002).is_err());
        assert!(relocated_word(0, 255, 1, 0x1000).is_err());
    }

    #[test]
    fn bounds_and_overlaps_fail_without_mutating_input() {
        let bytes = vec![0u8; 52];
        let before = bytes.clone();
        assert!(load_relocated_elf(&bytes, &[], &[]).is_err());
        assert_eq!(bytes, before);
        assert!(memory_range(0xffff_fff0, 32).is_err());
        assert_eq!(memory_range(0xffff_fff0, 16).unwrap().1, 0x1_0000_0000);
    }

    #[test]
    fn real_modules_match_instruction_oracle_at_independent_bases() {
        use std::path::PathBuf;
        let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../local-note/force-nz999-port/evidence")
            });
        let path = root.join("reloc-fixture.json");
        if !path.exists() {
            assert!(
                std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
                "required relocation fixture is missing: {}",
                path.display()
            );
            return;
        }
        let fixture: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 4);
        for (case_index, case) in cases.iter().enumerate() {
            let elf = std::fs::read(case["elf"].as_str().unwrap()).unwrap();
            let original = elf.clone();
            assert_eq!(
                format!("{:x}", Sha256::digest(&elf)),
                case["elfSha256"].as_str().unwrap()
            );
            let placements: Vec<SegmentPlacement> =
                serde_json::from_value(case["placements"].clone()).unwrap();
            let bindings: Vec<ImportBinding> =
                serde_json::from_value(case["bindings"].clone()).unwrap();
            let image = load_relocated_elf(&elf, &placements, &bindings).unwrap();
            assert_eq!(
                image.module_relocation_records as u64,
                case["moduleRelocationRecords"].as_u64().unwrap()
            );
            assert_eq!(
                image.module_relocation_patches as u64,
                case["moduleRelocationPatches"].as_u64().unwrap()
            );
            assert_eq!(
                serde_json::to_value(&image.patches).unwrap(),
                case["patches"]
            );
            assert_eq!(
                serde_json::to_value(&image.imports).unwrap(),
                case["imports"]
            );
            for expected in case["segments"].as_array().unwrap() {
                let index = expected["programIndex"].as_u64().unwrap() as usize;
                let segment = image
                    .segments
                    .iter()
                    .find(|s| s.program_index == index)
                    .unwrap();
                assert_eq!(
                    format!("{:x}", Sha256::digest(segment.bytes())),
                    expected["sha256"].as_str().unwrap()
                );
                assert!(segment.bytes()[segment.file_bytes as usize..]
                    .iter()
                    .all(|&b| b == 0));
                let pointer = segment.preferred_address | 1;
                if segment.flags & 1 != 0 {
                    assert_eq!(
                        image.translate_code_pointer(pointer).unwrap(),
                        segment.runtime_address | 1
                    );
                }
            }
            let table = case["memberTableRuntimeAddress"].as_u64().unwrap() as u32;
            for (i, expected) in case["memberTableWords"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                assert_eq!(
                    u64::from(image.read_u32(table + i as u32 * 4).unwrap()),
                    expected.as_u64().unwrap()
                );
            }
            assert!(image.read_u32(0).is_err());
            assert!(image
                .translate_address(image.segments[0].preferred_address + 4, usize::MAX)
                .is_err());
            let mut missing = bindings.clone();
            missing.pop();
            assert!(load_relocated_elf(&elf, &placements, &missing).is_err());
            let mut overlap = placements.clone();
            overlap[1].runtime_address = overlap[0].runtime_address;
            assert!(load_relocated_elf(&elf, &overlap, &bindings).is_err());
            if case_index == 0 {
                let mut duplicate = placements.clone();
                duplicate.push(placements[0]);
                assert!(load_relocated_elf(&elf, &duplicate, &bindings).is_err());
                let mut wrap = placements.clone();
                wrap[0].runtime_address = 0xffff_fff0;
                assert!(load_relocated_elf(&elf, &wrap, &bindings).is_err());
                let mut extra = bindings.clone();
                extra.push(ImportBinding {
                    library_nid: u32::MAX,
                    ..bindings[0]
                });
                assert!(load_relocated_elf(&elf, &placements, &extra).is_err());
                let memory_at = case["firstLoadMemorySizeFileOffset"].as_u64().unwrap() as usize;
                let opcode_at = case["corruptOpcodeFileOffset"].as_u64().unwrap() as usize;
                let record_at = case["firstRelocationRecordFileOffset"].as_u64().unwrap() as usize;
                let pool_at = case["firstImportReferenceFileOffset"].as_u64().unwrap() as usize;
                for (at, value) in [
                    (memory_at, MEMORY_LIMIT as u32 + 1),
                    (opcode_at, 0),
                    (
                        record_at,
                        (word(&elf, record_at).unwrap() & !0xff00) | 0xff00,
                    ),
                    (pool_at, 0xffff_fff0),
                ] {
                    let mut bad = elf.clone();
                    bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
                    assert!(
                        load_relocated_elf(&bad, &placements, &bindings).is_err(),
                        "malformed field {at:#x} was accepted"
                    );
                }
                let mut repeated = elf.clone();
                repeated[record_at + 12..record_at + 24]
                    .copy_from_slice(&elf[record_at..record_at + 12]);
                assert!(load_relocated_elf(&repeated, &placements, &bindings).is_err());
                assert!(load_relocated_elf(&elf[..51], &placements, &bindings).is_err());
            }
            assert_eq!(elf, original);
        }
    }
}
