//! Bounded inspection of Force's ARM32 Vita SELF/ELF native modules.
//!
//! These readers report link-time metadata. They do not apply relocations,
//! execute code, recover gameplay semantics, or translate ARM into OB MSC.
//! Layout references are pinned in local-note/force-nz999-port/12-arm-native-abi.md.

use flate2::{Decompress, FlushDecompress, Status};
use serde::Serialize;

const LIMIT: usize = 64 * 1024 * 1024;
const PROGRAM_LIMIT: usize = 256;
const LIBRARY_LIMIT: usize = 4096;
const SYMBOL_LIMIT: usize = 65_536;
const RELOCATION_LIMIT: usize = 1_000_000;
const PT_LOAD: u32 = 1;
const PT_SCE_RELA: u32 = 0x6000_0000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfHeader {
    pub version: u32,
    pub header_length_word: u64,
    pub declared_elf_bytes: u64,
    pub size_word_at_32: u64,
    pub elf_header_offset: u64,
    pub program_table_offset: u64,
    pub segment_info_offset: u64,
    pub raw_header: Vec<u8>,
    pub segments: Vec<SelfSegment>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfSegment {
    pub index: usize,
    pub stored_offset: u64,
    pub stored_bytes: u64,
    pub compression: u64,
    pub encryption: u64,
    pub raw_record: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElfHeader {
    pub class: u8,
    pub data_encoding: u8,
    pub machine: u16,
    pub elf_type: u16,
    pub version: u32,
    /// In ET_SCE_RELEXEC this encodes module-info segment and relative offset.
    pub entry_raw: u32,
    pub program_table_offset: u32,
    pub program_count: u16,
    pub flags: u32,
    pub raw_header: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramHeader {
    pub index: usize,
    pub kind: u32,
    pub file_offset: u32,
    pub preferred_address: u32,
    pub physical_address_word: u32,
    pub file_bytes: u32,
    pub memory_bytes: u32,
    pub flags: u32,
    pub alignment: u32,
    pub raw_record: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeAddress {
    pub raw_address: u32,
    pub instruction_address: u32,
    pub thumb: bool,
    pub file_offset: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo {
    pub segment_index: usize,
    pub segment_relative_offset: u32,
    pub file_offset: usize,
    pub preferred_address: u32,
    pub attributes: u16,
    pub version: u16,
    pub name: String,
    pub module_type: u8,
    pub gp_value: u32,
    pub export_top: u32,
    pub export_end: u32,
    pub import_top: u32,
    pub import_end: u32,
    pub module_nid: u32,
    pub tls_start: u32,
    pub tls_file_bytes: u32,
    pub tls_memory_bytes: u32,
    pub module_start_offset: u32,
    pub module_stop_offset: u32,
    /// Metadata addresses may omit a Thumb tag; export symbols preserve theirs.
    pub start_preferred_address: Option<u32>,
    pub stop_preferred_address: Option<u32>,
    pub exidx_top: u32,
    pub exidx_end: u32,
    pub extab_top: u32,
    pub extab_end: u32,
    pub raw_record: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeSymbol {
    pub kind: String,
    pub nid: u32,
    pub entry_address: u32,
    pub entry_file_offset: Option<usize>,
    pub code: Option<CodeAddress>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportLibrary {
    pub file_offset: usize,
    pub size: u8,
    pub version: u16,
    pub flags: u16,
    pub function_count: u16,
    pub variable_count: u32,
    pub tls_variable_count: u32,
    pub library_nid: u32,
    pub library_name_pointer: u32,
    pub library_name: Option<String>,
    pub nid_table_pointer: u32,
    pub entry_table_pointer: u32,
    pub symbols: Vec<NativeSymbol>,
    pub raw_record: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportLibrary {
    pub file_offset: usize,
    pub size: u8,
    pub version: u16,
    pub flags: u16,
    pub function_count: u16,
    pub variable_count: u16,
    pub tls_variable_count: u16,
    pub library_nid: u32,
    pub library_name_pointer: u32,
    pub library_name: Option<String>,
    pub function_nid_table_pointer: u32,
    pub function_entry_table_pointer: u32,
    pub variable_nid_table_pointer: u32,
    pub variable_entry_table_pointer: u32,
    pub tls_nid_table_pointer: u32,
    pub tls_entry_table_pointer: u32,
    pub symbols: Vec<NativeSymbol>,
    pub raw_record: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelocationTarget {
    pub code: u8,
    pub segment_index: usize,
    pub segment_relative_offset: u32,
    pub preferred_address: u32,
    pub file_offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelocationRecord {
    pub relocation_program_index: usize,
    pub file_offset: usize,
    pub format: u8,
    pub raw_words: Vec<u32>,
    /// Only independent format-0 records are normalized; other formats stay raw.
    pub symbol_segment: Option<u8>,
    pub addend: Option<u32>,
    pub primary: Option<RelocationTarget>,
    pub secondary: Option<RelocationTarget>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceNativeModule {
    pub container: String,
    pub source_bytes: usize,
    pub elf_bytes: usize,
    pub cpu: String,
    pub address_semantics: String,
    pub relocations_applied: bool,
    pub behavior_analyzed: bool,
    pub self_header: Option<SelfHeader>,
    pub elf_header: ElfHeader,
    pub programs: Vec<ProgramHeader>,
    pub module_info: ModuleInfo,
    pub exports: Vec<ExportLibrary>,
    pub imports: Vec<ImportLibrary>,
    pub relocations: Vec<RelocationRecord>,
}

/// ARM CPPABI32 member-function pointers use the low bit of adj, not ptr,
/// to distinguish a vtable byte offset from a direct ARM/Thumb code pointer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberFunctionPointer {
    pub index: usize,
    pub file_offset: usize,
    pub pointer_word: u32,
    pub adjustment_word: u32,
    pub is_null: bool,
    pub is_virtual: bool,
    pub this_adjustment: i32,
    pub vtable_byte_offset: Option<u32>,
    pub direct_code: Option<CodeAddress>,
}

fn error(message: impl AsRef<str>) -> String {
    format!("Force native: {}", message.as_ref())
}

fn span(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| error("range overflow"))?;
    bytes
        .get(offset..end)
        .ok_or_else(|| error(format!("range {offset:#x}+{length:#x} exceeds file")))
}

fn word16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let raw = span(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

fn word32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let raw = span(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn word64(bytes: &[u8], offset: usize) -> Result<u64, String> {
    let raw = span(bytes, offset, 8)?;
    Ok(u64::from_le_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]))
}

fn bounded_usize(value: u64, label: &str) -> Result<usize, String> {
    let result =
        usize::try_from(value).map_err(|_| error(format!("{label} does not fit host size")))?;
    if result > LIMIT {
        return Err(error(format!("{label} exceeds 64 MiB inspection limit")));
    }
    Ok(result)
}

fn count_bytes(count: usize, stride: usize) -> Result<usize, String> {
    count
        .checked_mul(stride)
        .ok_or_else(|| error("table length overflow"))
}

fn read_header(bytes: &[u8], at: usize) -> Result<ElfHeader, String> {
    let header = span(bytes, at, 52)?;
    if header.get(..7) != Some(b"\x7fELF\x01\x01\x01") {
        return Err(error("expected ELF32 little-endian version-1 header"));
    }
    if word16(header, 18)? != 40 || word32(header, 20)? != 1 {
        return Err(error("expected ARM machine 40 and ELF version 1"));
    }
    if word16(header, 16)? != 0xfe04 {
        return Err(error(
            "module-info reader supports ET_SCE_RELEXEC 0xFE04 only",
        ));
    }
    if word16(header, 40)? != 52 || word16(header, 42)? != 32 {
        return Err(error("invalid ELF/program header sizes"));
    }
    let count = word16(header, 44)?;
    if count == 0 || usize::from(count) > PROGRAM_LIMIT {
        return Err(error("program count outside 1..256"));
    }
    Ok(ElfHeader {
        class: header[4],
        data_encoding: header[5],
        machine: word16(header, 18)?,
        elf_type: word16(header, 16)?,
        version: word32(header, 20)?,
        entry_raw: word32(header, 24)?,
        program_table_offset: word32(header, 28)?,
        program_count: count,
        flags: word32(header, 36)?,
        raw_header: header.to_vec(),
    })
}

fn read_programs(bytes: &[u8], table: usize, count: usize) -> Result<Vec<ProgramHeader>, String> {
    let raw = span(bytes, table, count_bytes(count, 32)?)?;
    let mut result = Vec::with_capacity(count);
    for (index, entry) in raw.chunks_exact(32).enumerate() {
        let program = ProgramHeader {
            index,
            kind: word32(entry, 0)?,
            file_offset: word32(entry, 4)?,
            preferred_address: word32(entry, 8)?,
            physical_address_word: word32(entry, 12)?,
            file_bytes: word32(entry, 16)?,
            memory_bytes: word32(entry, 20)?,
            flags: word32(entry, 24)?,
            alignment: word32(entry, 28)?,
            raw_record: entry.to_vec(),
        };
        if program.kind == PT_LOAD && program.file_bytes > program.memory_bytes {
            return Err(error(format!(
                "load segment {index} file size exceeds memory size"
            )));
        }
        if program.alignment > 1 && !program.alignment.is_power_of_two() {
            return Err(error(format!(
                "segment {index} alignment is not a power of two"
            )));
        }
        program
            .preferred_address
            .checked_add(program.memory_bytes)
            .ok_or_else(|| error(format!("segment {index} address range overflows")))?;
        result.push(program);
    }
    Ok(result)
}

fn insert_range(
    ranges: &mut Vec<(usize, usize)>,
    at: usize,
    len: usize,
    label: &str,
) -> Result<(), String> {
    if len == 0 {
        return Ok(());
    }
    let end = at.checked_add(len).ok_or_else(|| error("range overflow"))?;
    if ranges.iter().any(|&(start, stop)| at < stop && start < end) {
        return Err(error(format!("overlapping {label}")));
    }
    ranges.push((at, end));
    Ok(())
}

fn decode_self(bytes: &[u8]) -> Result<(Vec<u8>, SelfHeader), String> {
    let raw = span(bytes, 0, 128)?;
    if raw.get(..4) != Some(b"SCE\0") || word32(raw, 4)? != 3 {
        return Err(error("expected version-3 Vita SELF"));
    }
    let elf_at = bounded_usize(word64(raw, 64)?, "ELF header offset")?;
    let program_at = bounded_usize(word64(raw, 72)?, "SELF program offset")?;
    let info_at = bounded_usize(word64(raw, 88)?, "SELF segment-info offset")?;
    let elf_size = bounded_usize(word64(raw, 24)?, "declared ELF size")?;
    let elf_header = read_header(bytes, elf_at)?;
    let count = usize::from(elf_header.program_count);
    let programs = read_programs(bytes, program_at, count)?;
    span(bytes, info_at, count_bytes(count, 32)?)?;
    let ph_destination = elf_header.program_table_offset as usize;
    let table_bytes = count_bytes(count, 32)?;
    if elf_size < 52 || ph_destination < 52 {
        return Err(error("invalid reconstructed ELF header extent"));
    }
    let mut elf = vec![0; elf_size];
    span(&elf, ph_destination, table_bytes)?;
    elf[..52].copy_from_slice(span(bytes, elf_at, 52)?);
    elf[ph_destination..ph_destination + table_bytes].copy_from_slice(span(
        bytes,
        program_at,
        table_bytes,
    )?);
    let mut destination_ranges = vec![(0, 52), (ph_destination, ph_destination + table_bytes)];
    let mut stored_ranges = Vec::new();
    let mut segments = Vec::with_capacity(count);
    for (index, program) in programs.iter().enumerate() {
        let entry = span(bytes, info_at + index * 32, 32)?;
        let stored_offset = word64(entry, 0)?;
        let stored_bytes = word64(entry, 8)?;
        let compression = word64(entry, 16)?;
        let encryption = word64(entry, 24)?;
        let at = bounded_usize(stored_offset, "stored segment offset")?;
        let length = bounded_usize(stored_bytes, "stored segment length")?;
        let source = span(bytes, at, length)?;
        if encryption != 2 {
            return Err(error(format!(
                "segment {index} is encrypted or has an unknown encryption marker"
            )));
        }
        if !matches!(compression, 1 | 2) {
            return Err(error(format!(
                "segment {index} has unsupported compression {compression}"
            )));
        }
        insert_range(&mut stored_ranges, at, length, "SELF segment payloads")?;
        let destination = program.file_offset as usize;
        let size = program.file_bytes as usize;
        span(&elf, destination, size)?;
        insert_range(
            &mut destination_ranges,
            destination,
            size,
            "ELF segment payloads",
        )?;
        let decoded = if compression == 1 {
            if source.len() != size {
                return Err(error(format!(
                    "segment {index} raw size differs from p_filesz"
                )));
            }
            source.to_vec()
        } else {
            let mut decoder = Decompress::new(true);
            let mut output = Vec::with_capacity(size + 1);
            let status = decoder
                .decompress_vec(source, &mut output, FlushDecompress::Finish)
                .map_err(|e| error(format!("segment {index} zlib: {e}")))?;
            if status != Status::StreamEnd
                || output.len() != size
                || decoder.total_in() as usize != source.len()
            {
                return Err(error(format!(
                    "segment {index} zlib extent/decoded length mismatch"
                )));
            }
            output
        };
        elf[destination..destination + size].copy_from_slice(&decoded);
        segments.push(SelfSegment {
            index,
            stored_offset,
            stored_bytes,
            compression,
            encryption,
            raw_record: entry.to_vec(),
        });
    }
    Ok((
        elf,
        SelfHeader {
            version: word32(raw, 4)?,
            header_length_word: word64(raw, 16)?,
            declared_elf_bytes: word64(raw, 24)?,
            size_word_at_32: word64(raw, 32)?,
            elf_header_offset: word64(raw, 64)?,
            program_table_offset: word64(raw, 72)?,
            segment_info_offset: word64(raw, 88)?,
            raw_header: raw.to_vec(),
            segments,
        },
    ))
}

/// Reconstruct plaintext raw/zlib SELF segments. Does not relocate or execute them.
pub fn reconstruct_self(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() > LIMIT {
        return Err(error("source exceeds 64 MiB inspection limit"));
    }
    decode_self(bytes).map(|(elf, _)| elf)
}

struct Image<'a> {
    bytes: &'a [u8],
    programs: &'a [ProgramHeader],
}

impl Image<'_> {
    fn va_offset(&self, address: u32, length: usize) -> Result<usize, String> {
        let length = u32::try_from(length).map_err(|_| error("address span too large"))?;
        let end = address
            .checked_add(length)
            .ok_or_else(|| error("address span overflow"))?;
        let mut result = None;
        for program in self.programs.iter().filter(|p| p.kind == PT_LOAD) {
            let limit = program
                .preferred_address
                .checked_add(program.file_bytes)
                .ok_or_else(|| error("file-backed segment address overflow"))?;
            if address >= program.preferred_address
                && end <= limit
                && (length != 0 || address < limit)
            {
                let at =
                    program.file_offset as usize + (address - program.preferred_address) as usize;
                span(self.bytes, at, length as usize)?;
                if result.replace(at).is_some() {
                    return Err(error("ambiguous overlapping load address ranges"));
                }
            }
        }
        result.ok_or_else(|| {
            error(format!(
                "address {address:#010x}+{length:#x} is not file-backed"
            ))
        })
    }

    fn words(&self, address: u32, count: usize) -> Result<Vec<u32>, String> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let at = self.va_offset(address, count_bytes(count, 4)?)?;
        (0..count).map(|i| word32(self.bytes, at + i * 4)).collect()
    }

    fn name(&self, address: u32) -> Result<Option<String>, String> {
        if address == 0 {
            return Ok(None);
        }
        let at = self.va_offset(address, 1)?;
        let mut raw = Vec::new();
        for index in 0..256u32 {
            let current = address
                .checked_add(index)
                .ok_or_else(|| error("name address overflow"))?;
            let offset = self.va_offset(current, 1)?;
            let value = self.bytes[offset];
            if value == 0 {
                return String::from_utf8(raw)
                    .map(Some)
                    .map_err(|_| error(format!("non-UTF8 library name at {at:#x}")));
            }
            raw.push(value);
        }
        Err(error(
            "library name exceeds 255 bytes or lacks a terminator",
        ))
    }

    fn executable_offset(&self, instruction_address: u32, width: usize) -> Result<usize, String> {
        let file_offset = self.va_offset(instruction_address, width)?;
        let valid = self.programs.iter().any(|p| {
            p.kind == PT_LOAD
                && p.flags & 1 != 0
                && instruction_address >= p.preferred_address
                && instruction_address < p.preferred_address.saturating_add(p.file_bytes)
        });
        if !valid {
            return Err(error(
                "function entry is outside an executable load segment",
            ));
        }
        Ok(file_offset)
    }

    fn code(&self, raw_address: u32) -> Result<CodeAddress, String> {
        let instruction_address = raw_address & !1;
        let thumb = raw_address & 1 != 0;
        if !thumb && instruction_address & 3 != 0 {
            return Err(error("ARM code pointer is not word-aligned"));
        }
        let file_offset = self.executable_offset(instruction_address, if thumb { 2 } else { 4 })?;
        Ok(CodeAddress {
            raw_address,
            instruction_address,
            thumb,
            file_offset,
        })
    }

    fn symbols(
        &self,
        nids: u32,
        entries: u32,
        counts: [usize; 3],
        imported: bool,
    ) -> Result<Vec<NativeSymbol>, String> {
        let count = counts.iter().try_fold(0usize, |a, &b| {
            a.checked_add(b)
                .ok_or_else(|| error("symbol count overflow"))
        })?;
        if count > SYMBOL_LIMIT {
            return Err(error("library symbol count exceeds 65536"));
        }
        let nids = self.words(nids, count)?;
        let entries = self.words(entries, count)?;
        nids.into_iter()
            .zip(entries)
            .enumerate()
            .map(|(index, (nid, entry_address))| {
                let function = index < counts[0];
                let kind = if function {
                    "function"
                } else if index < counts[0] + counts[1] {
                    "variable"
                } else {
                    "tlsVariable"
                };
                let code = if function {
                    Some(self.code(entry_address)?)
                } else {
                    None
                };
                let entry_file_offset = if imported || !function {
                    self.va_offset(entry_address, 1).ok()
                } else {
                    code.as_ref().map(|c| c.file_offset)
                };
                Ok(NativeSymbol {
                    kind: kind.to_string(),
                    nid,
                    entry_address,
                    entry_file_offset,
                    code,
                })
            })
            .collect()
    }
}

fn relative_range(
    program: &ProgramHeader,
    start: u32,
    end: u32,
    label: &str,
) -> Result<(usize, usize), String> {
    if start > end || end > program.file_bytes {
        return Err(error(format!(
            "{label} offsets outside module-info load segment"
        )));
    }
    let base = program.file_offset as usize;
    Ok((base + start as usize, base + end as usize))
}

fn read_info(image: &Image<'_>, header: &ElfHeader) -> Result<ModuleInfo, String> {
    let segment_index = (header.entry_raw >> 30) as usize;
    let relative = header.entry_raw & 0x3fff_ffff;
    let program = image
        .programs
        .get(segment_index)
        .ok_or_else(|| error("module-info segment index out of bounds"))?;
    if program.kind != PT_LOAD
        || relative
            .checked_add(92)
            .is_none_or(|end| end > program.file_bytes)
    {
        return Err(error(
            "module-info record is not within a file-backed load segment",
        ));
    }
    let at = program.file_offset as usize + relative as usize;
    let raw = span(image.bytes, at, 92)?;
    let name_end = raw[4..31]
        .iter()
        .position(|&x| x == 0)
        .ok_or_else(|| error("unterminated module name"))?;
    let name_bytes = &raw[4..4 + name_end];
    if name_bytes.is_empty() || name_bytes.iter().any(|&x| !(0x20..=0x7e).contains(&x)) {
        return Err(error("module name must be nonempty printable ASCII"));
    }
    let relative_code = |offset: u32| -> Result<Option<u32>, String> {
        if offset == 0 || offset == u32::MAX {
            return Ok(None);
        }
        let address = program
            .preferred_address
            .checked_add(offset)
            .ok_or_else(|| error("module callback address overflow"))?;
        // Module-info offsets can omit the Thumb tag. Check an executable
        // extent without interpreting an untagged metadata offset as A32.
        image.executable_offset(address & !1, 2)?;
        Ok(Some(address))
    };
    let info = ModuleInfo {
        segment_index,
        segment_relative_offset: relative,
        file_offset: at,
        preferred_address: program
            .preferred_address
            .checked_add(relative)
            .ok_or_else(|| error("module-info address overflow"))?,
        attributes: word16(raw, 0)?,
        version: word16(raw, 2)?,
        name: String::from_utf8(name_bytes.to_vec()).map_err(|_| error("invalid module name"))?,
        module_type: raw[31],
        gp_value: word32(raw, 32)?,
        export_top: word32(raw, 36)?,
        export_end: word32(raw, 40)?,
        import_top: word32(raw, 44)?,
        import_end: word32(raw, 48)?,
        module_nid: word32(raw, 52)?,
        tls_start: word32(raw, 56)?,
        tls_file_bytes: word32(raw, 60)?,
        tls_memory_bytes: word32(raw, 64)?,
        module_start_offset: word32(raw, 68)?,
        module_stop_offset: word32(raw, 72)?,
        start_preferred_address: relative_code(word32(raw, 68)?)?,
        stop_preferred_address: relative_code(word32(raw, 72)?)?,
        exidx_top: word32(raw, 76)?,
        exidx_end: word32(raw, 80)?,
        extab_top: word32(raw, 84)?,
        extab_end: word32(raw, 88)?,
        raw_record: raw.to_vec(),
    };
    relative_range(program, info.export_top, info.export_end, "export table")?;
    relative_range(program, info.import_top, info.import_end, "import table")?;
    relative_range(program, info.exidx_top, info.exidx_end, "EXIDX")?;
    relative_range(program, info.extab_top, info.extab_end, "EXTAB")?;
    if info.tls_file_bytes > info.tls_memory_bytes {
        return Err(error("TLS file size exceeds memory size"));
    }
    if info.tls_file_bytes != 0 {
        let end = info
            .tls_start
            .checked_add(info.tls_file_bytes)
            .ok_or_else(|| error("TLS range overflow"))?;
        relative_range(program, info.tls_start, end, "TLS template")?;
    }
    Ok(info)
}

fn read_exports(image: &Image<'_>, info: &ModuleInfo) -> Result<Vec<ExportLibrary>, String> {
    let program = &image.programs[info.segment_index];
    let (mut at, end) = relative_range(program, info.export_top, info.export_end, "exports")?;
    let mut result = Vec::new();
    let mut symbols = 0usize;
    while at < end {
        if result.len() == LIBRARY_LIMIT {
            return Err(error("too many export libraries"));
        }
        let raw = span(image.bytes, at, 32)?;
        if raw[0] != 32 || at + 32 > end {
            return Err(error("unsupported or truncated export descriptor"));
        }
        let counts = [
            usize::from(word16(raw, 6)?),
            word32(raw, 8)? as usize,
            word32(raw, 12)? as usize,
        ];
        let count = counts.iter().try_fold(0usize, |a, &b| {
            a.checked_add(b)
                .ok_or_else(|| error("export symbol count overflow"))
        })?;
        symbols = symbols
            .checked_add(count)
            .ok_or_else(|| error("export symbol count overflow"))?;
        if symbols > SYMBOL_LIMIT {
            return Err(error("total export symbols exceed 65536"));
        }
        let name_pointer = word32(raw, 20)?;
        let nids = word32(raw, 24)?;
        let entries = word32(raw, 28)?;
        result.push(ExportLibrary {
            file_offset: at,
            size: raw[0],
            version: word16(raw, 2)?,
            flags: word16(raw, 4)?,
            function_count: word16(raw, 6)?,
            variable_count: word32(raw, 8)?,
            tls_variable_count: word32(raw, 12)?,
            library_nid: word32(raw, 16)?,
            library_name_pointer: name_pointer,
            library_name: image.name(name_pointer)?,
            nid_table_pointer: nids,
            entry_table_pointer: entries,
            symbols: image.symbols(nids, entries, counts, false)?,
            raw_record: raw.to_vec(),
        });
        at += 32;
    }
    Ok(result)
}

fn read_imports(image: &Image<'_>, info: &ModuleInfo) -> Result<Vec<ImportLibrary>, String> {
    let program = &image.programs[info.segment_index];
    let (mut at, end) = relative_range(program, info.import_top, info.import_end, "imports")?;
    let mut result = Vec::new();
    let mut total_symbols = 0usize;
    while at < end {
        if result.len() == LIBRARY_LIMIT {
            return Err(error("too many import libraries"));
        }
        let size = *span(image.bytes, at, 1)?
            .first()
            .ok_or_else(|| error("missing import size"))?;
        if !matches!(size, 0x24 | 0x34) || at + usize::from(size) > end {
            return Err(error("unsupported or truncated import descriptor"));
        }
        let raw = span(image.bytes, at, usize::from(size))?;
        let functions = word16(raw, 6)?;
        let variables = word16(raw, 8)?;
        let tls = word16(raw, 10)?;
        if size == 0x24 && tls != 0 {
            return Err(error(
                "short import descriptor has TLS symbols without pointer tables",
            ));
        }
        total_symbols += usize::from(functions) + usize::from(variables) + usize::from(tls);
        if total_symbols > SYMBOL_LIMIT {
            return Err(error("total import symbols exceed 65536"));
        }
        let (library_at, name_at, fnids_at, fentries_at, vnids_at, ventries_at) = if size == 0x24 {
            (12, 16, 20, 24, 28, 32)
        } else {
            (16, 20, 28, 32, 36, 40)
        };
        let library_nid = word32(raw, library_at)?;
        let name_pointer = word32(raw, name_at)?;
        let fnids = word32(raw, fnids_at)?;
        let fentries = word32(raw, fentries_at)?;
        let vnids = word32(raw, vnids_at)?;
        let ventries = word32(raw, ventries_at)?;
        let tnids = if size == 0x34 { word32(raw, 44)? } else { 0 };
        let tentries = if size == 0x34 { word32(raw, 48)? } else { 0 };
        let mut symbols = image.symbols(fnids, fentries, [usize::from(functions), 0, 0], true)?;
        symbols.extend(image.symbols(vnids, ventries, [0, usize::from(variables), 0], true)?);
        symbols.extend(image.symbols(tnids, tentries, [0, 0, usize::from(tls)], true)?);
        result.push(ImportLibrary {
            file_offset: at,
            size,
            version: word16(raw, 2)?,
            flags: word16(raw, 4)?,
            function_count: functions,
            variable_count: variables,
            tls_variable_count: tls,
            library_nid,
            library_name_pointer: name_pointer,
            library_name: image.name(name_pointer)?,
            function_nid_table_pointer: fnids,
            function_entry_table_pointer: fentries,
            variable_nid_table_pointer: vnids,
            variable_entry_table_pointer: ventries,
            tls_nid_table_pointer: tnids,
            tls_entry_table_pointer: tentries,
            symbols,
            raw_record: raw.to_vec(),
        });
        at += usize::from(size);
    }
    Ok(result)
}

fn relocation_target(
    image: &Image<'_>,
    segment: usize,
    offset: u32,
    code: u8,
) -> Result<RelocationTarget, String> {
    let program = image
        .programs
        .get(segment)
        .ok_or_else(|| error("relocation patch segment out of bounds"))?;
    let width = if code == 8 { 1 } else { 4 };
    if program.kind != PT_LOAD
        || offset
            .checked_add(width)
            .is_none_or(|end| end > program.memory_bytes)
    {
        return Err(error("relocation target outside load memory"));
    }
    let address = program
        .preferred_address
        .checked_add(offset)
        .ok_or_else(|| error("relocation target address overflow"))?;
    Ok(RelocationTarget {
        code,
        segment_index: segment,
        segment_relative_offset: offset,
        preferred_address: address,
        file_offset: image.va_offset(address, width as usize).ok(),
    })
}

fn read_relocations(image: &Image<'_>) -> Result<Vec<RelocationRecord>, String> {
    let mut result = Vec::new();
    for program in image.programs.iter().filter(|p| p.kind == PT_SCE_RELA) {
        let mut at = program.file_offset as usize;
        let end = at + program.file_bytes as usize;
        while at < end {
            if result.len() == RELOCATION_LIMIT {
                return Err(error("too many relocation records"));
            }
            let first = word32(image.bytes, at)?;
            let format = (first & 15) as u8;
            let size = match format {
                0 => 12,
                1..=3 => 8,
                4..=9 => 4,
                _ => return Err(error(format!("unknown relocation format {format}"))),
            };
            if at + size > end {
                return Err(error("truncated relocation record"));
            }
            let raw_words: Vec<u32> = (0..size / 4)
                .map(|i| word32(image.bytes, at + i * 4))
                .collect::<Result<_, _>>()?;
            let mut record = RelocationRecord {
                relocation_program_index: program.index,
                file_offset: at,
                format,
                raw_words,
                symbol_segment: None,
                addend: None,
                primary: None,
                secondary: None,
            };
            if format == 0 {
                let symbol_segment = ((first >> 4) & 15) as u8;
                let patch_segment = ((first >> 16) & 15) as usize;
                if symbol_segment != 15
                    && image
                        .programs
                        .get(usize::from(symbol_segment))
                        .is_none_or(|p| p.kind != PT_LOAD)
                {
                    return Err(error("relocation symbol segment is not a load segment"));
                }
                let offset = record.raw_words[2];
                record.symbol_segment = Some(symbol_segment);
                record.addend = Some(record.raw_words[1]);
                record.primary = Some(relocation_target(
                    image,
                    patch_segment,
                    offset,
                    ((first >> 8) & 255) as u8,
                )?);
                let code2 = ((first >> 20) & 255) as u8;
                if code2 != 0 {
                    let offset2 = offset
                        .checked_add(((first >> 28) & 15) * 2)
                        .ok_or_else(|| error("secondary relocation offset overflow"))?;
                    record.secondary =
                        Some(relocation_target(image, patch_segment, offset2, code2)?);
                }
            }
            result.push(record);
            at += size;
        }
    }
    Ok(result)
}

/// Inspect a bounded plaintext Vita SELF or reconstructed ARM32 ET_SCE_RELEXEC.
pub fn inspect(bytes: &[u8]) -> Result<ForceNativeModule, String> {
    if bytes.len() > LIMIT {
        return Err(error("source exceeds 64 MiB inspection limit"));
    }
    let (owned, self_header) = if bytes.get(..4) == Some(b"SCE\0") {
        let (elf, header) = decode_self(bytes)?;
        (Some(elf), Some(header))
    } else {
        (None, None)
    };
    let elf = owned.as_deref().unwrap_or(bytes);
    let header = read_header(elf, 0)?;
    if header.program_table_offset < 52 {
        return Err(error("program table overlaps ELF header"));
    }
    let programs = read_programs(
        elf,
        header.program_table_offset as usize,
        usize::from(header.program_count),
    )?;
    let mut ranges = vec![
        (0, 52),
        (
            header.program_table_offset as usize,
            header.program_table_offset as usize + usize::from(header.program_count) * 32,
        ),
    ];
    let mut virtual_ranges = Vec::new();
    for program in &programs {
        span(
            elf,
            program.file_offset as usize,
            program.file_bytes as usize,
        )?;
        insert_range(
            &mut ranges,
            program.file_offset as usize,
            program.file_bytes as usize,
            "ELF file ranges",
        )?;
        if program.kind == PT_LOAD {
            insert_range(
                &mut virtual_ranges,
                program.preferred_address as usize,
                program.memory_bytes as usize,
                "load memory ranges",
            )?;
        }
    }
    let image = Image {
        bytes: elf,
        programs: &programs,
    };
    let info = read_info(&image, &header)?;
    let exports = read_exports(&image, &info)?;
    let imports = read_imports(&image, &info)?;
    let relocations = read_relocations(&image)?;
    Ok(ForceNativeModule {
        container: if self_header.is_some() {
            "vitaSelf"
        } else {
            "elf"
        }
        .to_string(),
        source_bytes: bytes.len(),
        elf_bytes: elf.len(),
        cpu: "ARM32 little-endian; ARM/Thumb code tags preserved".to_string(),
        address_semantics: "preferred link virtual addresses; not observed runtime load addresses"
            .to_string(),
        relocations_applied: false,
        behavior_analyzed: false,
        self_header,
        elf_header: header,
        programs,
        module_info: info,
        exports,
        imports,
        relocations,
    })
}

/// Read an explicitly identified table of ARM C++ member-function pointers.
/// The caller supplies the source-backed address/count; no table is guessed.
/// Input must be a reconstructed ELF, not a SELF wrapper. No function is called.
pub fn read_member_pointer_table(
    elf: &[u8],
    address: u32,
    count: usize,
) -> Result<Vec<MemberFunctionPointer>, String> {
    if elf.get(..4) != Some(b"\x7fELF") {
        return Err(error("member-pointer reader requires reconstructed ELF"));
    }
    if count > SYMBOL_LIMIT {
        return Err(error("member-pointer count exceeds 65536"));
    }
    let module = inspect(elf)?;
    let image = Image {
        bytes: elf,
        programs: &module.programs,
    };
    if count == 0 {
        return Ok(Vec::new());
    }
    let at = image.va_offset(address, count_bytes(count, 8)?)?;
    let mut result = Vec::with_capacity(count);
    for index in 0..count {
        let file_offset = at + index * 8;
        let pointer_word = word32(elf, file_offset)?;
        let adjustment_word = word32(elf, file_offset + 4)?;
        let is_virtual = adjustment_word & 1 != 0;
        let is_null = pointer_word == 0 && !is_virtual;
        result.push(MemberFunctionPointer {
            index,
            file_offset,
            pointer_word,
            adjustment_word,
            is_null,
            is_virtual,
            this_adjustment: (adjustment_word as i32) >> 1,
            vtable_byte_offset: if is_virtual { Some(pointer_word) } else { None },
            direct_code: if !is_null && !is_virtual {
                Some(image.code(pointer_word)?)
            } else {
                None
            },
        });
    }
    Ok(result)
}

/// Read an explicitly identified vtable/code-pointer array from link-time ELF.
pub fn read_code_pointer_table(
    elf: &[u8],
    address: u32,
    count: usize,
) -> Result<Vec<CodeAddress>, String> {
    if elf.get(..4) != Some(b"\x7fELF") {
        return Err(error("code-pointer reader requires reconstructed ELF"));
    }
    if count > SYMBOL_LIMIT {
        return Err(error("code-pointer count exceeds 65536"));
    }
    let module = inspect(elf)?;
    let image = Image {
        bytes: elf,
        programs: &module.programs,
    };
    image
        .words(address, count)?
        .into_iter()
        .map(|pointer| image.code(pointer))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn minimal_elf() -> Vec<u8> {
        let mut bytes = vec![0; 512];
        bytes[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
        put16(&mut bytes, 16, 0xfe04);
        put16(&mut bytes, 18, 40);
        put32(&mut bytes, 20, 1);
        put32(&mut bytes, 24, 0x20);
        put32(&mut bytes, 28, 52);
        put16(&mut bytes, 40, 52);
        put16(&mut bytes, 42, 32);
        put16(&mut bytes, 44, 1);
        for (index, value) in [1, 256, 0x8100_0000, 0, 256, 256, 5, 16]
            .into_iter()
            .enumerate()
        {
            put32(&mut bytes, 52 + index * 4, value);
        }
        put16(&mut bytes, 288 + 2, 0x0101);
        bytes[292..296].copy_from_slice(b"test");
        bytes[288 + 31] = 6;
        bytes
    }

    #[test]
    fn identifies_metadata_instead_of_executing_entry() {
        let parsed = inspect(&minimal_elf()).expect("minimal valid module");
        assert_eq!(parsed.module_info.name, "test");
        assert_eq!(parsed.module_info.file_offset, 288);
        assert_eq!(parsed.module_info.preferred_address, 0x8100_0020);
        assert!(!parsed.relocations_applied);
        assert!(!parsed.behavior_analyzed);
    }

    #[test]
    fn rejects_wrong_cpu_truncation_and_excessive_programs() {
        let mut wrong = minimal_elf();
        put16(&mut wrong, 18, 183);
        assert!(inspect(&wrong).is_err());
        assert!(inspect(&minimal_elf()[..300]).is_err());
        let mut huge = minimal_elf();
        put16(&mut huge, 44, u16::MAX);
        assert!(inspect(&huge).is_err());
    }

    #[test]
    fn rejects_invalid_module_segment_and_pointer_ranges() {
        let mut wrong = minimal_elf();
        put32(&mut wrong, 24, 3 << 30);
        assert!(inspect(&wrong).is_err());
        let mut range = minimal_elf();
        put32(&mut range, 288 + 44, 0xffff_fff0);
        put32(&mut range, 288 + 48, 0xffff_ffff);
        assert!(inspect(&range).is_err());
    }

    #[test]
    fn rejects_zero_size_and_excessive_symbol_descriptors() {
        let mut bytes = minimal_elf();
        put32(&mut bytes, 288 + 36, 128);
        put32(&mut bytes, 288 + 40, 160);
        assert!(inspect(&bytes).is_err());
        bytes[384] = 32;
        put32(&mut bytes, 384 + 8, u32::MAX);
        assert!(inspect(&bytes).is_err());
    }

    #[test]
    fn member_pointer_null_virtual_and_signed_adjustment_remain_distinct() {
        let mut bytes = minimal_elf();
        put32(&mut bytes, 416, 0x8100_0001);
        put32(&mut bytes, 420, (-8i32) as u32);
        put32(&mut bytes, 424, 0);
        put32(&mut bytes, 428, 1);
        let pointers =
            read_member_pointer_table(&bytes, 0x8100_00a0, 3).expect("bounded pointer table");
        assert!(!pointers[0].is_null);
        assert!(pointers[0]
            .direct_code
            .as_ref()
            .is_some_and(|code| code.thumb));
        assert_eq!(pointers[0].this_adjustment, -4);
        assert!(pointers[1].is_virtual);
        assert!(!pointers[1].is_null);
        assert_eq!(pointers[1].vtable_byte_offset, Some(0));
        assert!(pointers[2].is_null);
        assert!(read_member_pointer_table(&bytes, 0xffff_fff8, 3).is_err());
    }

    #[test]
    fn rejects_misaligned_arm_pointer_and_accepts_last_thumb_halfword() {
        let mut bytes = minimal_elf();
        put32(&mut bytes, 416, 0x8100_0002);
        assert!(read_code_pointer_table(&bytes, 0x8100_00a0, 1).is_err());
        put32(&mut bytes, 416, 0x8100_00ff);
        assert!(read_code_pointer_table(&bytes, 0x8100_00a0, 1).is_ok());
        put32(&mut bytes, 416, 0x8100_00fe);
        assert!(read_code_pointer_table(&bytes, 0x8100_00a0, 1).is_err());
    }

    #[test]
    fn untagged_module_start_does_not_claim_arm_instruction_state() {
        let mut bytes = minimal_elf();
        put32(&mut bytes, 288 + 68, 2);
        let module = inspect(&bytes).expect("metadata offset can name an untagged Thumb address");
        assert_eq!(
            module.module_info.start_preferred_address,
            Some(0x8100_0002)
        );
    }
}
