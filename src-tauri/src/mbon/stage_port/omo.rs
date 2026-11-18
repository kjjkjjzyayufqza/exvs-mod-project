//! OMO 1.0 motion decoder (MB / MBON stage objects) for EXVS Mod Project, by kjjkjjzyayufqza.
//!
//! Layout and channel codecs follow the MBON decoder (CUSA15006 `Omo_DecodeNodeFrame`
//! 0xF27730, vector channels 0xF27BF0, quaternion channels 0xF28260); MB opens the same 1.0
//! header in `Omo_AccessorOpen` 0xCC4480. Big-endian. See docs/mbon-gvs/stage-port.md 5.5a.
//!
//! ```text
//! 0x00 "OMO\0"  0x04 u16 1  0x06 u16 0  0x0C u16 rig flags (= VBN flags)  0x0E u16 nodes
//! 0x10 u16 frames  0x12 u16 frame stride  0x14 u32 node table  0x18 u32 parameters  0x1C u32 keys
//! node (12 bytes): u32 flags, u32 parameter offset (into 0x18), u32 key offset (inside a frame)
//! flags: bit 24 translation, bit 25 rotation, bit 26 scale; codecs T bits 18..23, R bits 12..17
//! ```
//!
//! Codecs used by the stage corpus: T 2 (3 x u16 over min / range), R 5 (same, W rebuilt),
//! R 6 (X, Y constant, Z over min / range, W rebuilt), R 7 (constant X, Y, Z, W rebuilt). Any
//! other codec and any scale channel is rejected.

use glam::{Quat, Vec3};

const HEADER_SIZE: usize = 0x20;
const NODE_SIZE: usize = 12;
/// 1 / 65535 as the native decoders store it (0x37800080 at 0xFD3BFC / 0xFD3C10).
const UNIT_BITS: u32 = 0x3780_0080;
const TRANSLATION_PRESENT: u32 = 1 << 24;
const ROTATION_PRESENT: u32 = 1 << 25;
const SCALE_PRESENT: u32 = 1 << 26;

/// One node sample: the translation when the node carries one, and the rotation (identity when
/// the node has no rotation channel, as the native decoder writes).
#[derive(Clone, Copy, Debug)]
pub struct NodeSample {
    pub translation: Option<Vec3>,
    pub rotation: Quat,
}

#[derive(Clone, Copy, Debug)]
enum Channel {
    /// Codecs 2 and 5: three u16 keys over per-axis min and range.
    Quantized { min: [f32; 3], range: [f32; 3], key: usize },
    /// Codec 6: X and Y constant, Z quantized.
    QuantizedZ { x: f32, y: f32, z_min: f32, z_range: f32, key: usize },
    /// Codec 7: constant X, Y, Z.
    Constant([f32; 3]),
}

#[derive(Clone, Copy, Debug)]
struct Node {
    translation: Option<Channel>,
    rotation: Option<Channel>,
}

/// A parsed OMO 1.0 file.
pub struct Omo<'a> {
    bytes: &'a [u8],
    pub rig_flags: u16,
    pub frames: usize,
    stride: usize,
    keys: usize,
    nodes: Vec<Node>,
}

fn be16(bytes: &[u8], at: usize) -> Result<u16, String> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or_else(|| format!("OMO truncated at 0x{at:X}"))
}

fn be32(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| format!("OMO truncated at 0x{at:X}"))
}

fn floats<const N: usize>(bytes: &[u8], at: usize) -> Result<[f32; N], String> {
    let mut out = [0.0; N];
    for (index, value) in out.iter_mut().enumerate() {
        *value = f32::from_bits(be32(bytes, at + index * 4)?);
        if !value.is_finite() {
            return Err(format!("non-finite OMO parameter at 0x{:X}", at + index * 4));
        }
    }
    Ok(out)
}

/// W of a unit quaternion from X, Y, Z; zero when the remainder is not positive (native cases
/// 5 / 6 / 7 of 0xF28260).
fn rebuilt(x: f32, y: f32, z: f32) -> Quat {
    let remainder = 1.0 - (x * x + (y * y + z * z));
    Quat::from_xyzw(x, y, z, remainder.max(0.0).sqrt())
}

impl<'a> Omo<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.get(..4) != Some(b"OMO\0") {
            return Err("missing OMO magic".into());
        }
        if be16(bytes, 4)? != 1 || be16(bytes, 6)? != 0 {
            return Err(format!("OMO version {}.{} is not 1.0", be16(bytes, 4)?, be16(bytes, 6)?));
        }
        let rig_flags = be16(bytes, 0x0C)?;
        let node_count = usize::from(be16(bytes, 0x0E)?);
        let frames = usize::from(be16(bytes, 0x10)?);
        let stride = usize::from(be16(bytes, 0x12)?);
        let node_table = be32(bytes, 0x14)? as usize;
        let parameters = be32(bytes, 0x18)? as usize;
        let keys = be32(bytes, 0x1C)? as usize;
        if frames == 0 || node_count == 0 {
            return Err("OMO without frames or nodes".into());
        }
        if node_table != HEADER_SIZE || parameters != node_table + node_count * NODE_SIZE || keys < parameters {
            return Err(format!("unexpected OMO sections 0x{node_table:X} / 0x{parameters:X} / 0x{keys:X}"));
        }
        if keys + frames * stride != bytes.len() {
            return Err(format!("OMO keys 0x{keys:X} + {frames} x {stride} do not end the file (0x{:X})", bytes.len()));
        }
        let mut nodes = Vec::with_capacity(node_count);
        for index in 0..node_count {
            let at = node_table + index * NODE_SIZE;
            let flags = be32(bytes, at)?;
            let mut parameter = parameters + be32(bytes, at + 4)? as usize;
            let mut key = be32(bytes, at + 8)? as usize;
            if flags & SCALE_PRESENT != 0 {
                return Err(format!("OMO node {index} has a scale channel (flags 0x{flags:08X})"));
            }
            let mut channel = |codec: u32, rotation: bool| -> Result<Channel, String> {
                let (parameter_size, key_size, value) = match (codec, rotation) {
                    (2, false) | (5, true) => {
                        let bounds: [f32; 6] = floats(bytes, parameter)?;
                        let min = [bounds[0], bounds[1], bounds[2]];
                        let range = [bounds[3], bounds[4], bounds[5]];
                        (24, 6, Channel::Quantized { min, range, key })
                    }
                    (6, true) => {
                        let [x, y, z_min, z_range]: [f32; 4] = floats(bytes, parameter)?;
                        (16, 2, Channel::QuantizedZ { x, y, z_min, z_range, key })
                    }
                    (7, true) => (12, 0, Channel::Constant(floats(bytes, parameter)?)),
                    _ => {
                        let kind = if rotation { "rotation" } else { "translation" };
                        return Err(format!("OMO node {index}: unsupported {kind} codec {codec} (flags 0x{flags:08X})"));
                    }
                };
                if parameter + parameter_size > keys || key + key_size > stride {
                    return Err(format!("OMO node {index} channel runs past its section (flags 0x{flags:08X})"));
                }
                parameter += parameter_size;
                key += key_size;
                Ok(value)
            };
            let translation = if flags & TRANSLATION_PRESENT != 0 { Some(channel((flags >> 18) & 0x3F, false)?) } else { None };
            let rotation = if flags & ROTATION_PRESENT != 0 { Some(channel((flags >> 12) & 0x3F, true)?) } else { None };
            nodes.push(Node { translation, rotation });
        }
        Ok(Self { bytes, rig_flags, frames, stride, keys, nodes })
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    fn quantized(&self, at: usize, min: f32, range: f32) -> Result<f32, String> {
        let unit = f32::from_bits(UNIT_BITS);
        Ok((range * unit) * f32::from(be16(self.bytes, at)?) + min)
    }

    fn vector(&self, channel: &Channel, frame_base: usize) -> Result<[f32; 3], String> {
        match *channel {
            Channel::Quantized { min, range, key } => {
                let mut out = [0.0; 3];
                for axis in 0..3 {
                    out[axis] = self.quantized(frame_base + key + axis * 2, min[axis], range[axis])?;
                }
                Ok(out)
            }
            Channel::QuantizedZ { x, y, z_min, z_range, key } => Ok([x, y, self.quantized(frame_base + key, z_min, z_range)?]),
            Channel::Constant(xyz) => Ok(xyz),
        }
    }

    /// Sample `node` at `frame` (no interpolation: the stage programs step whole frames).
    pub fn sample(&self, frame: usize, node: usize) -> Result<NodeSample, String> {
        if frame >= self.frames {
            return Err(format!("OMO frame {frame} out of {}", self.frames));
        }
        let entry = self.nodes.get(node).ok_or_else(|| format!("OMO node {node} out of {}", self.nodes.len()))?;
        let frame_base = self.keys + frame * self.stride;
        let translation = match &entry.translation {
            Some(channel) => Some(Vec3::from_array(self.vector(channel, frame_base)?)),
            None => None,
        };
        let rotation = match &entry.rotation {
            Some(channel) => {
                let [x, y, z] = self.vector(channel, frame_base)?;
                rebuilt(x, y, z)
            }
            None => Quat::IDENTITY,
        };
        Ok(NodeSample { translation, rotation })
    }
}
