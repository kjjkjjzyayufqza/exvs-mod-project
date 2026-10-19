//! ALE effect definitions (`ALEO`, MB big-endian; `OELA`, MBON little-endian) read field by field.
//!
//! Layout: `docs/olea-effect-research/aleo-format.md`. The reader claims every byte it reads and
//! rejects a definition whose structures overlap, point outside the file, or leave bytes the
//! layout does not explain (MB: any gap must be zero padding shorter than 32 bytes that ends on a
//! 32-byte boundary; MBON: any gap must be shorter than 32 bytes, its content is exporter
//! leftovers).

use std::collections::BTreeMap;

/// Number of 32-bit words in an MB element (`0x1F8` bytes).
pub const ELEMENT_WORDS: usize = 126;

/// Element words that hold a file offset (relocated at load). MBON widens each to 64 bits.
const POINTER_WORDS: [usize; 29] = [
    8, 31, 32, 33, 37, 38, 39, 60, 61, 64, 65, 68, 70, 72, 74, 81, 85, 87, 90, 94, 95, 96, 100, 101,
    102, 106, 107, 108, 125,
];

/// The only definition versions in the MB corpus; older ones need loader fix-ups.
const SUPPORTED_VERSIONS: [u32; 2] = [108, 109];

const NAME_LEN: usize = 32;
const KEY_LEN: usize = 8;
const COLOR_KEY_LEN: usize = 16;
const UV_KEY_LEN: usize = 12;
const LOD_RECORD_LEN: usize = 12;
const BLOCK_ALIGN: usize = 32;
const MBON_PAD_BYTE: u8 = 0xCD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Maxi Boost (PS3): big-endian, 32-bit offsets, tag `ALEO`.
    Mb,
    /// Maxi Boost ON (PS4): little-endian, 64-bit offsets, tag bytes `OELA`.
    Mbon,
}

impl Profile {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "mb" => Ok(Self::Mb),
            "mbon" => Ok(Self::Mbon),
            other => Err(format!("unknown ALE profile '{other}' (expected mb or mbon)")),
        }
    }

    fn big_endian(self) -> bool {
        self == Self::Mb
    }

    fn pointer_size(self) -> usize {
        match self {
            Self::Mb => 4,
            Self::Mbon => 8,
        }
    }

    fn tag(self) -> &'static [u8; 4] {
        match self {
            Self::Mb => b"ALEO",
            Self::Mbon => b"OELA",
        }
    }

    fn header_size(self) -> usize {
        match self {
            Self::Mb => 0x60,
            Self::Mbon => 0x6C,
        }
    }

    /// `(element count, element offset, texture count, texture offset, model count, model offset)`.
    fn header_tables(self) -> [usize; 6] {
        match self {
            Self::Mb => [0x3C, 0x40, 0x44, 0x48, 0x4C, 0x50],
            Self::Mbon => [0x3C, 0x40, 0x48, 0x4C, 0x54, 0x58],
        }
    }

    pub fn element_size(self) -> usize {
        4 * ELEMENT_WORDS + (self.pointer_size() - 4) * POINTER_WORDS.len()
    }

    /// Byte offset of MB word `word` inside an element of this profile.
    pub fn word_offset(self, word: usize) -> usize {
        let widened = POINTER_WORDS.iter().filter(|pointer| **pointer < word).count();
        4 * word + (self.pointer_size() - 4) * widened
    }

    fn texture_record_size(self) -> usize {
        match self {
            Self::Mb => 0x80,
            Self::Mbon => 0x8C,
        }
    }

    /// `(count offset, pointer offset)` of the cell, UV-scroll and UV-offset key arrays.
    fn texture_key_arrays(self) -> [(usize, usize); 3] {
        match self {
            Self::Mb => [(0x64, 0x68), (0x70, 0x74), (0x78, 0x7C)],
            Self::Mbon => [(0x64, 0x68), (0x74, 0x78), (0x80, 0x84)],
        }
    }

    /// Offset of the u32 after the cell-key pointer (always 0 in the corpus).
    fn texture_reserved_word(self) -> usize {
        match self {
            Self::Mb => 0x6C,
            Self::Mbon => 0x70,
        }
    }

    fn child_record_size(self) -> usize {
        self.pointer_size() + 16
    }

    /// `{u32 kind, ptr block}` and `{u32 n, ptr keys}`.
    fn force_record_size(self) -> usize {
        4 + self.pointer_size()
    }

    /// Block size and `(count, pointer)` offsets of the curves of spawn shapes 2 and 3.
    fn shape_layout(self, shape: u32) -> Option<(usize, [(usize, usize); 2])> {
        match (self, shape) {
            (Self::Mb, 2) => Some((20, [(4, 8), (0xC, 0x10)])),
            (Self::Mb, 3) => Some((24, [(8, 0xC), (0x10, 0x14)])),
            (Self::Mbon, 2) => Some((28, [(4, 8), (0x10, 0x14)])),
            (Self::Mbon, 3) => Some((32, [(8, 0xC), (0x14, 0x18)])),
            _ => None,
        }
    }
}

/// One `(frame, value)` key; ALE curves are clamped and linear between keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key<T> {
    pub frame: u32,
    pub value: T,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Force {
    /// 1 gravity, 2 acceleration along the particle axis (`aleo-format.md` §5.2).
    pub kind: u32,
    pub keys: Vec<Key<f32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildRecord {
    /// Index of the started element in the same definition.
    pub element: usize,
    /// 0 when the owner ends, 1 repeat every interval, 2 once.
    pub mode: u32,
    pub interval: u32,
    pub delay: u32,
    /// 1: the child stays linked to the owner.
    pub attach: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodRecord {
    pub distance: f32,
    pub percent: u32,
    pub extra_interval: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellKey {
    pub hold: u32,
    pub u: f32,
    pub v: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextureRecord {
    pub name: String,
    /// 0 wrap, 1 clamp, 2 mirror, 3 border.
    pub addressing: u32,
    pub flip_u: u32,
    pub flip_v: u32,
    /// Corner coordinates in pixels.
    pub corner_u: [u32; 4],
    pub corner_v: [u32; 4],
    pub width: u32,
    pub height: u32,
    /// 0 scroll, 1 cell sequence, 2 random cell at spawn, 3 static.
    pub uv_mode: u32,
    /// Pixels per frame.
    pub scroll_speed: f32,
    /// Wrap length in pixels.
    pub scroll_wrap: u32,
    /// Degrees.
    pub scroll_angle: i32,
    pub cells: Vec<CellKey>,
    /// Model UV scroll speed keys `(frame, [u, v])` over particle age.
    pub scroll_keys: Vec<Key<[f32; 2]>>,
    /// Emitter-level UV offset keys `(frame, [u, v])` over emitter time.
    pub offset_keys: Vec<Key<[f32; 2]>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Point,
    /// Segment along local Y.
    Line { length: f32 },
    /// Random radius between two curves over emitter time; `lead` (an f32) is not read by the
    /// spawn-shape code (MBON `sub_AC8220`).
    Sphere { lead: u32, inner: Vec<Key<f32>>, outer: Vec<Key<f32>> },
    /// Arc of a cylinder: fixed `radius`, random height within ±`height` / 2, random angle
    /// between the two curves (radians over emitter time; 0 → 2π on 563 of 582 elements).
    Ring { radius: f32, height: f32, angle_from: Vec<Key<f32>>, angle_to: Vec<Key<f32>> },
    Box { extent: [f32; 3] },
}

/// One element. Scalar words are kept raw; pointer words are resolved into the typed lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub index: usize,
    words: [u32; ELEMENT_WORDS],
    pub spawn_count: Vec<Key<i32>>,
    /// Size multipliers X / Y / Z over particle life (`w28..w33`).
    pub size_curves: [Vec<Key<f32>>; 3],
    /// Velocity X / Y / Z over particle life (`w34..w39`).
    pub velocity: [Vec<Key<f32>>; 3],
    /// Emission spread X / Y over emitter time (`w58..w61`).
    pub spread: [Vec<Key<f32>>; 2],
    /// Emission direction angles X / Y over emitter time (`w62..w65`).
    pub direction: [Vec<Key<f32>>; 2],
    pub forces: Vec<Force>,
    pub emitter_children: Vec<ChildRecord>,
    pub colors: Vec<Key<[u32; 3]>>,
    pub alphas: Vec<Key<u32>>,
    pub lod: Vec<LodRecord>,
    pub textures: Vec<TextureRecord>,
    pub distortion_textures: Vec<TextureRecord>,
    pub shape: Shape,
    pub emitter_offset: [Vec<Key<f32>>; 3],
    pub emitter_rotation: [Vec<Key<f32>>; 3],
    pub emitter_scale: [Vec<Key<f32>>; 3],
    pub model_name: String,
    pub null_children: Vec<ChildRecord>,
}

impl Element {
    pub fn word(&self, word: usize) -> u32 {
        self.words[word]
    }

    pub fn float(&self, word: usize) -> f32 {
        f32::from_bits(self.words[word])
    }

    pub fn kind(&self) -> u32 {
        self.words[0]
    }

    pub fn flags(&self) -> u32 {
        self.words[16]
    }

    pub fn end_mode(&self) -> u32 {
        self.words[17]
    }

    pub fn render_flags(&self) -> u32 {
        self.words[76]
    }

    /// `w110`: only started through a child record.
    pub fn child_only(&self) -> bool {
        self.words[110] != 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub profile: Profile,
    pub version: u32,
    pub secondary_camera: bool,
    pub effect_scale: f32,
    pub effect_loop: bool,
    pub life: u32,
    pub life_random: u32,
    pub elements: Vec<Element>,
    pub texture_names: Vec<String>,
    pub model_names: Vec<String>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    profile: Profile,
    claims: BTreeMap<usize, (usize, String)>,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], profile: Profile) -> Self {
        Self { bytes, profile, claims: BTreeMap::new() }
    }

    fn slice(&self, offset: usize, len: usize) -> Result<&'a [u8], String> {
        offset
            .checked_add(len)
            .and_then(|end| self.bytes.get(offset..end))
            .ok_or_else(|| format!("0x{offset:X}+0x{len:X} is outside the definition (0x{:X})", self.bytes.len()))
    }

    fn u8_at(&self, offset: usize) -> Result<u8, String> {
        Ok(self.slice(offset, 1)?[0])
    }

    fn u32_at(&self, offset: usize) -> Result<u32, String> {
        let raw: [u8; 4] = self.slice(offset, 4)?.try_into().expect("four bytes");
        Ok(if self.profile.big_endian() { u32::from_be_bytes(raw) } else { u32::from_le_bytes(raw) })
    }

    fn f32_at(&self, offset: usize) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32_at(offset)?))
    }

    fn pointer_at(&self, offset: usize) -> Result<usize, String> {
        let value = match self.profile {
            Profile::Mb => u64::from(self.u32_at(offset)?),
            Profile::Mbon => {
                let raw: [u8; 8] = self.slice(offset, 8)?.try_into().expect("eight bytes");
                u64::from_le_bytes(raw)
            }
        };
        usize::try_from(value).map_err(|_| format!("pointer 0x{value:X} at 0x{offset:X} does not fit"))
    }

    fn name_at(&self, offset: usize) -> Result<String, String> {
        let raw = self.slice(offset, NAME_LEN)?;
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(NAME_LEN);
        let text = std::str::from_utf8(&raw[..end]).map_err(|_| format!("name at 0x{offset:X} is not ASCII"))?;
        if !text.is_ascii() {
            return Err(format!("name at 0x{offset:X} is not ASCII"));
        }
        Ok(text.to_string())
    }

    fn claim(&mut self, offset: usize, len: usize, label: impl Into<String>) -> Result<(), String> {
        if len == 0 {
            return Ok(());
        }
        self.slice(offset, len)?;
        let label = label.into();
        if let Some((start, (size, other))) = self.claims.range(..offset + len).next_back() {
            if start + size > offset {
                return Err(format!(
                    "{label} at 0x{offset:X}+0x{len:X} overlaps {other} at 0x{start:X}+0x{size:X}"
                ));
            }
        }
        self.claims.insert(offset, (len, label));
        Ok(())
    }

    /// Every byte outside the claims must be padding of the profile.
    fn finish(&self) -> Result<(), String> {
        let mut cursor = 0usize;
        let mut gaps = Vec::new();
        for (start, (size, _)) in &self.claims {
            if *start > cursor {
                gaps.push((cursor, *start));
            }
            cursor = start + size;
        }
        if cursor < self.bytes.len() {
            gaps.push((cursor, self.bytes.len()));
        }
        for (start, end) in gaps {
            if end - start >= BLOCK_ALIGN {
                return Err(format!("unexplained bytes 0x{start:X}..0x{end:X}"));
            }
            if self.profile == Profile::Mb {
                if end % BLOCK_ALIGN != 0 {
                    return Err(format!("gap 0x{start:X}..0x{end:X} does not end on a 32-byte boundary"));
                }
                if self.bytes[start..end].iter().any(|byte| *byte != 0) {
                    return Err(format!("gap 0x{start:X}..0x{end:X} holds non-zero bytes"));
                }
            }
        }
        Ok(())
    }
}

/// Parse and validate one definition.
pub fn parse(bytes: &[u8], profile: Profile) -> Result<Definition, String> {
    let mut reader = Reader::new(bytes, profile);
    if reader.slice(4, 4)? != profile.tag() {
        return Err(format!(
            "definition tag is {:?}, expected {:?} for this profile",
            String::from_utf8_lossy(reader.slice(4, 4)?),
            String::from_utf8_lossy(profile.tag())
        ));
    }
    let file_size = reader.u32_at(0)? as usize;
    if file_size != bytes.len() {
        return Err(format!("definition size word is 0x{file_size:X}, payload is 0x{:X}", bytes.len()));
    }
    let version = reader.u32_at(8)?;
    if !SUPPORTED_VERSIONS.contains(&version) {
        return Err(format!("definition version {version} is not supported (108 and 109 only)"));
    }
    reader.claim(0, profile.header_size(), "header")?;
    let [element_count_at, element_at, texture_count_at, texture_at, model_count_at, model_at] =
        profile.header_tables();
    if profile == Profile::Mbon {
        for count_at in [element_count_at, texture_count_at, model_count_at] {
            let pad = reader.slice(count_at + 1, 3)?;
            if pad.iter().any(|byte| *byte != MBON_PAD_BYTE && *byte != 0) {
                return Err(format!("count pad at 0x{:X} is {pad:02X?}", count_at + 1));
            }
        }
    }
    let element_count = usize::from(reader.u8_at(element_count_at)?);
    let element_base = reader.pointer_at(element_at)?;
    reader.claim(element_base, element_count * profile.element_size(), "elements")?;
    let mut elements = Vec::with_capacity(element_count);
    for index in 0..element_count {
        let base = element_base + index * profile.element_size();
        elements.push(parse_element(&mut reader, index, base, element_base, element_count)?);
    }
    let texture_names = name_table(&mut reader, texture_count_at, texture_at, "texture names")?;
    let model_names = name_table(&mut reader, model_count_at, model_at, "model names")?;
    reader.finish()?;
    Ok(Definition {
        profile,
        version,
        secondary_camera: reader.u8_at(0x0C)? != 0,
        effect_scale: reader.f32_at(0x1C)?,
        effect_loop: reader.u8_at(0x20)? != 0,
        life: reader.u32_at(0x24)?,
        life_random: reader.u32_at(0x28)?,
        elements,
        texture_names,
        model_names,
    })
}

fn name_table(reader: &mut Reader, count_at: usize, pointer_at: usize, label: &str) -> Result<Vec<String>, String> {
    let count = usize::from(reader.u8_at(count_at)?);
    if count == 0 {
        return Ok(Vec::new());
    }
    let base = reader.pointer_at(pointer_at)?;
    reader.claim(base, count * NAME_LEN, label)?;
    (0..count).map(|index| reader.name_at(base + index * NAME_LEN)).collect()
}

fn parse_element(
    reader: &mut Reader,
    index: usize,
    base: usize,
    element_base: usize,
    element_count: usize,
) -> Result<Element, String> {
    let profile = reader.profile;
    let mut words = [0u32; ELEMENT_WORDS];
    for (word, slot) in words.iter_mut().enumerate() {
        if !POINTER_WORDS.contains(&word) {
            *slot = reader.u32_at(base + profile.word_offset(word))?;
        }
    }
    let label = |what: &str| format!("element {index} {what}");
    let pointer = |reader: &Reader, word: usize| reader.pointer_at(base + profile.word_offset(word));
    let count = |word: usize| words[word] as usize;

    let float_curve = |reader: &mut Reader, count_word: usize, pointer_word: usize| -> Result<Vec<Key<f32>>, String> {
        let offset = pointer(reader, pointer_word)?;
        read_keys(reader, words[count_word] as usize, offset, &label(&format!("w{pointer_word} keys")), |r, at| r.f32_at(at))
    };
    let spawn_count = {
        let offset = pointer(reader, 8)?;
        read_keys(reader, count(7), offset, &label("w8 keys"), |r, at| Ok(r.u32_at(at)? as i32))?
    };
    let size_curves = [float_curve(reader, 28, 31)?, float_curve(reader, 29, 32)?, float_curve(reader, 30, 33)?];
    let velocity = [float_curve(reader, 34, 37)?, float_curve(reader, 35, 38)?, float_curve(reader, 36, 39)?];
    let spread = [float_curve(reader, 58, 60)?, float_curve(reader, 59, 61)?];
    let direction = [float_curve(reader, 62, 64)?, float_curve(reader, 63, 65)?];
    let forces = read_forces(reader, count(67), pointer(reader, 68)?, index)?;
    let emitter_children =
        read_children(reader, count(69), pointer(reader, 70)?, element_base, element_count, &label("w70 child records"))?;
    let colors = {
        let offset = pointer(reader, 72)?;
        let len = count(71) * COLOR_KEY_LEN;
        if count(71) > 0 {
            reader.claim(offset, len, label("w72 colour keys"))?;
        }
        (0..count(71))
            .map(|key| {
                let at = offset + key * COLOR_KEY_LEN;
                Ok(Key { frame: reader.u32_at(at)?, value: [reader.u32_at(at + 4)?, reader.u32_at(at + 8)?, reader.u32_at(at + 12)?] })
            })
            .collect::<Result<Vec<_>, String>>()?
    };
    let alphas = {
        let offset = pointer(reader, 74)?;
        read_keys(reader, count(73), offset, &label("w74 alpha keys"), |r, at| r.u32_at(at))?
    };
    let lod = {
        let offset = pointer(reader, 81)?;
        if count(80) > 0 {
            reader.claim(offset, count(80) * LOD_RECORD_LEN, label("w81 LOD records"))?;
        }
        (0..count(80))
            .map(|record| {
                let at = offset + record * LOD_RECORD_LEN;
                Ok(LodRecord { distance: reader.f32_at(at)?, percent: reader.u32_at(at + 4)?, extra_interval: reader.u32_at(at + 8)? })
            })
            .collect::<Result<Vec<_>, String>>()?
    };
    let textures = read_texture_records(reader, count(84), pointer(reader, 85)?, &label("w85 texture records"))?;
    let distortion_textures = read_texture_records(reader, count(86), pointer(reader, 87)?, &label("w87 texture records"))?;
    let shape = read_shape(reader, words[89], pointer(reader, 90)?, &label("w90 shape"))?;
    let emitter_offset = [float_curve(reader, 91, 94)?, float_curve(reader, 92, 95)?, float_curve(reader, 93, 96)?];
    let emitter_rotation = [float_curve(reader, 97, 100)?, float_curve(reader, 98, 101)?, float_curve(reader, 99, 102)?];
    let emitter_scale = [float_curve(reader, 103, 106)?, float_curve(reader, 104, 107)?, float_curve(reader, 105, 108)?];
    let model_name = reader.name_at(base + profile.word_offset(111))?;
    let null_children =
        read_children(reader, count(124), pointer(reader, 125)?, element_base, element_count, &label("w125 child records"))?;
    // The relocator replaces the model name by its CRC; the remaining words of the name field
    // are the name text, not separate values.
    for word in 111..119 {
        words[word] = 0;
    }
    Ok(Element {
        index,
        words,
        spawn_count,
        size_curves,
        velocity,
        spread,
        direction,
        forces,
        emitter_children,
        colors,
        alphas,
        lod,
        textures,
        distortion_textures,
        shape,
        emitter_offset,
        emitter_rotation,
        emitter_scale,
        model_name,
        null_children,
    })
}

fn read_keys<T>(
    reader: &mut Reader,
    count: usize,
    offset: usize,
    label: &str,
    value: impl Fn(&Reader, usize) -> Result<T, String>,
) -> Result<Vec<Key<T>>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    reader.claim(offset, count * KEY_LEN, label)?;
    (0..count)
        .map(|key| {
            let at = offset + key * KEY_LEN;
            Ok(Key { frame: reader.u32_at(at)?, value: value(reader, at + 4)? })
        })
        .collect()
}

fn read_forces(reader: &mut Reader, count: usize, offset: usize, element: usize) -> Result<Vec<Force>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let record_size = reader.profile.force_record_size();
    reader.claim(offset, count * record_size, format!("element {element} w68 force records"))?;
    let mut forces = Vec::with_capacity(count);
    for record in 0..count {
        let at = offset + record * record_size;
        let kind = reader.u32_at(at)?;
        if kind != 1 && kind != 2 {
            return Err(format!("element {element} force record {record} has kind {kind} (only 1 and 2 are known)"));
        }
        let block = reader.pointer_at(at + 4)?;
        reader.claim(block, record_size, format!("element {element} force block {record}"))?;
        let keys_count = reader.u32_at(block)? as usize;
        let keys_at = reader.pointer_at(block + 4)?;
        let keys = read_keys(reader, keys_count, keys_at, &format!("element {element} force keys {record}"), |r, at| r.f32_at(at))?;
        forces.push(Force { kind, keys });
    }
    Ok(forces)
}

fn read_children(
    reader: &mut Reader,
    count: usize,
    offset: usize,
    element_base: usize,
    element_count: usize,
    label: &str,
) -> Result<Vec<ChildRecord>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let profile = reader.profile;
    let record_size = profile.child_record_size();
    reader.claim(offset, count * record_size, label)?;
    (0..count)
        .map(|record| {
            let at = offset + record * record_size;
            let target = reader.pointer_at(at)?;
            let relative = target
                .checked_sub(element_base)
                .filter(|relative| relative % profile.element_size() == 0)
                .ok_or_else(|| format!("{label} {record}: 0x{target:X} is not an element of this definition"))?;
            let element = relative / profile.element_size();
            if element >= element_count {
                return Err(format!("{label} {record}: element {element} does not exist"));
            }
            let fields = at + profile.pointer_size();
            Ok(ChildRecord {
                element,
                mode: reader.u32_at(fields)?,
                interval: reader.u32_at(fields + 4)?,
                delay: reader.u32_at(fields + 8)?,
                attach: reader.u32_at(fields + 12)?,
            })
        })
        .collect()
}

fn read_texture_records(reader: &mut Reader, count: usize, offset: usize, label: &str) -> Result<Vec<TextureRecord>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let profile = reader.profile;
    let record_size = profile.texture_record_size();
    reader.claim(offset, count * record_size, label)?;
    let mut records = Vec::with_capacity(count);
    for record in 0..count {
        let at = offset + record * record_size;
        let reserved = reader.u32_at(at + profile.texture_reserved_word())?;
        if reserved != 0 {
            return Err(format!("{label} {record}: reserved word is {reserved}"));
        }
        let [cells_at, scroll_at, offsets_at] = profile.texture_key_arrays();
        let cell_count = reader.u32_at(at + cells_at.0)? as usize;
        let cell_offset = reader.pointer_at(at + cells_at.1)?;
        if cell_count > 0 {
            reader.claim(cell_offset, cell_count * UV_KEY_LEN, format!("{label} {record} cell keys"))?;
        }
        let cells = (0..cell_count)
            .map(|key| {
                let key_at = cell_offset + key * UV_KEY_LEN;
                Ok(CellKey { hold: reader.u32_at(key_at)?, u: reader.f32_at(key_at + 4)?, v: reader.f32_at(key_at + 8)? })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut uv_keys = |(count_at, pointer_at): (usize, usize), what: &str| -> Result<Vec<Key<[f32; 2]>>, String> {
            let key_count = reader.u32_at(at + count_at)? as usize;
            let key_offset = reader.pointer_at(at + pointer_at)?;
            if key_count > 0 {
                reader.claim(key_offset, key_count * UV_KEY_LEN, format!("{label} {record} {what}"))?;
            }
            (0..key_count)
                .map(|key| {
                    let key_at = key_offset + key * UV_KEY_LEN;
                    Ok(Key { frame: reader.u32_at(key_at)?, value: [reader.f32_at(key_at + 4)?, reader.f32_at(key_at + 8)?] })
                })
                .collect()
        };
        let scroll_keys = uv_keys(scroll_at, "scroll keys")?;
        let offset_keys = uv_keys(offsets_at, "offset keys")?;
        let quad = |start: usize| -> Result<[u32; 4], String> {
            Ok([reader.u32_at(start)?, reader.u32_at(start + 4)?, reader.u32_at(start + 8)?, reader.u32_at(start + 12)?])
        };
        records.push(TextureRecord {
            name: reader.name_at(at)?,
            addressing: reader.u32_at(at + 0x20)?,
            flip_u: reader.u32_at(at + 0x24)?,
            flip_v: reader.u32_at(at + 0x28)?,
            corner_u: quad(at + 0x2C)?,
            corner_v: quad(at + 0x3C)?,
            width: reader.u32_at(at + 0x4C)?,
            height: reader.u32_at(at + 0x50)?,
            uv_mode: reader.u32_at(at + 0x54)?,
            scroll_speed: reader.f32_at(at + 0x58)?,
            scroll_wrap: reader.u32_at(at + 0x5C)?,
            scroll_angle: reader.u32_at(at + 0x60)? as i32,
            cells,
            scroll_keys,
            offset_keys,
        });
    }
    Ok(records)
}

fn read_shape(reader: &mut Reader, shape: u32, offset: usize, label: &str) -> Result<Shape, String> {
    match shape {
        0 => {
            if offset != 0 {
                return Err(format!("{label}: point shape with a block at 0x{offset:X}"));
            }
            Ok(Shape::Point)
        }
        1 => {
            reader.claim(offset, 4, label)?;
            Ok(Shape::Line { length: reader.f32_at(offset)? })
        }
        4 => {
            reader.claim(offset, 12, label)?;
            Ok(Shape::Box { extent: [reader.f32_at(offset)?, reader.f32_at(offset + 4)?, reader.f32_at(offset + 8)?] })
        }
        2 | 3 => {
            let (size, curves) = reader.profile.shape_layout(shape).expect("shape 2 and 3 have layouts");
            reader.claim(offset, size, label)?;
            let mut read_curve = |(count_at, pointer_at): (usize, usize), what: &str| -> Result<Vec<Key<f32>>, String> {
                let count = reader.u32_at(offset + count_at)? as usize;
                let keys_at = reader.pointer_at(offset + pointer_at)?;
                read_keys(reader, count, keys_at, &format!("{label} {what}"), |r, at| r.f32_at(at))
            };
            let first = read_curve(curves[0], "first curve")?;
            let second = read_curve(curves[1], "second curve")?;
            if shape == 2 {
                Ok(Shape::Sphere { lead: reader.u32_at(offset)?, inner: first, outer: second })
            } else {
                Ok(Shape::Ring { radius: reader.f32_at(offset)?, height: reader.f32_at(offset + 4)?, angle_from: first, angle_to: second })
            }
        }
        other => Err(format!("{label}: unknown spawn shape {other}")),
    }
}

