//! Bounded original-bytecode offscreen draw service for EXVS Mod Project.
//! kjjkjjzyayufqza's OB-or-earlier tree retains AGENTS.md and LICENSE.
//! Caller-declared read extents are not a proof of arbitrary shader indexing.

use super::force_dxbc::{parse_dxbc, parse_dxbc_signatures, DxbcStage};
pub use super::force_effect_compute::{
    BindingKind, ComputeBinding as DrawBinding, ComputeSampler as DrawSampler,
    ComputeShader as DrawShader, ComputeTexture as DrawTexture, ResourceRef, SamplerAddress,
    SamplerFilter, TextureFormat,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const DRAW_DATA_BUDGET: u64 = 64 * 1024 * 1024;
fn fail(value: impl std::fmt::Display) -> String {
    format!("Force software draw: {value}")
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum DrawBufferKind {
    Constant,
    TypedU32,
    Structured { stride: u32 },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawBuffer {
    pub kind: DrawBufferKind,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum VertexFormat {
    Float1,
    Float2,
    Float3,
    Float4,
    Uint1,
    Uint2,
    Uint3,
    Uint4,
    Unorm8x4,
}
impl VertexFormat {
    fn shape(self) -> (u32, u32, u32) {
        match self {
            Self::Float1 => (4, 1, 3),
            Self::Float2 => (8, 2, 3),
            Self::Float3 => (12, 3, 3),
            Self::Float4 => (16, 4, 3),
            Self::Uint1 => (4, 1, 1),
            Self::Uint2 => (8, 2, 1),
            Self::Uint3 => (12, 3, 1),
            Self::Uint4 => (16, 4, 1),
            Self::Unorm8x4 => (4, 4, 3),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawAttribute {
    pub semantic: String,
    pub semantic_index: u32,
    pub format: VertexFormat,
    pub offset: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DrawStage {
    Vertex,
    Pixel,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawReadExtent {
    pub stage: DrawStage,
    pub slot: u32,
    pub first_element: u32,
    pub element_count: u32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum DrawCull {
    None,
    Front,
    Back,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub enum DrawTargetFormat {
    #[default]
    Rgba32Float,
    Rgba8Unorm,
}
impl DrawTargetFormat {
    fn bytes(self) -> u32 {
        match self {
            Self::Rgba32Float => 16,
            Self::Rgba8Unorm => 4,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum DrawBlendFactor {
    Zero,
    One,
    SourceColor,
    InverseSourceColor,
    SourceAlpha,
    InverseSourceAlpha,
    DestinationAlpha,
    InverseDestinationAlpha,
    DestinationColor,
    InverseDestinationColor,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum DrawBlendOperation {
    Add,
    Subtract,
    ReverseSubtract,
    Minimum,
    Maximum,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawBlendState {
    pub source_rgb: DrawBlendFactor,
    pub destination_rgb: DrawBlendFactor,
    pub rgb_operation: DrawBlendOperation,
    pub source_alpha: DrawBlendFactor,
    pub destination_alpha: DrawBlendFactor,
    pub alpha_operation: DrawBlendOperation,
    pub write_mask: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawPipeline {
    pub cull: DrawCull,
    pub front_counter_clockwise: bool,
    /// Depth remains outside the current explicit profile.
    pub depth_enabled: bool,
    pub blend_enabled: bool,
    #[serde(default)]
    pub blend: Option<DrawBlendState>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawPlan {
    pub vertex_shader: DrawShader,
    pub pixel_shader: DrawShader,
    pub buffers: Vec<DrawBuffer>,
    pub textures: Vec<DrawTexture>,
    pub vertex_bytes: Vec<u8>,
    pub vertex_stride: u32,
    pub attributes: Vec<DrawAttribute>,
    pub vertex_count: u32,
    pub instance_count: u32,
    /// Caller-supplied resource extents, not shader-instruction-level proofs.
    pub read_extents: Vec<DrawReadExtent>,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub target_format: DrawTargetFormat,
    pub clear_rgba: [f32; 4],
    pub pipeline: DrawPipeline,
}
#[derive(Debug, Serialize)]
pub struct DrawAdmission {
    pub input_bytes: u64,
    pub device_data_bytes: u64,
    pub readback_bytes: u64,
    pub result_bytes: u64,
    pub accounted_bytes: u64,
    pub vertex_invocations: u64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct DrawCapture {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub format: DrawTargetFormat,
    #[serde(default)]
    pub raw_bytes: Vec<u8>,
    pub rgba32_float_le: Vec<u8>,
}
#[derive(Debug, Serialize)]
pub struct DrawResult {
    pub backend: &'static str,
    pub feature_level: u32,
    pub admission: DrawAdmission,
    pub capture: DrawCapture,
}

fn add(sum: &mut u64, size: u64) -> Result<(), String> {
    *sum = sum
        .checked_add(size)
        .filter(|&n| n <= DRAW_DATA_BUDGET)
        .ok_or_else(|| fail("aggregate explicit data exceeds64MiB"))?;
    Ok(())
}
fn pixel_bytes(format: TextureFormat) -> u32 {
    match format {
        TextureFormat::Rgba32Float => 16,
        TextureFormat::Rgba16Float => 8,
        _ => 4,
    }
}
fn elements(buffer: &DrawBuffer) -> usize {
    buffer.bytes.len()
        / match buffer.kind {
            DrawBufferKind::Structured { stride } => stride as usize,
            _ => 4,
        }
}

/// Checks declarations and explicit extents before creating any device. It does
/// not symbolically execute arbitrary shader address arithmetic or assert parity.
pub fn validate_draw_plan(plan: &DrawPlan) -> Result<DrawAdmission, String> {
    if !(1..=64).contains(&plan.width)
        || !(1..=64).contains(&plan.height)
        || plan.buffers.len() > 64
        || plan.textures.len() > 16
        || plan.attributes.is_empty()
        || plan.attributes.len() > 16
        || plan.vertex_count == 0
        || plan.vertex_count > 1024
        || plan.vertex_count % 3 != 0
        || !(1..=16).contains(&plan.instance_count)
        || !(1..=2048).contains(&plan.vertex_stride)
        || plan.pipeline.depth_enabled
        || !plan.clear_rgba.iter().all(|x| x.is_finite())
    {
        return Err(fail(
            "target, resource, triangle, pipeline or clear-value profile differs",
        ));
    }
    if plan.pipeline.blend_enabled != plan.pipeline.blend.is_some() {
        return Err(fail(
            "enabled blending requires one explicit blend descriptor",
        ));
    }
    if let Some(blend) = &plan.pipeline.blend {
        if blend.write_mask == 0 || blend.write_mask & !15 != 0 {
            return Err(fail("blend write mask outsideRGBA"));
        }
        if [blend.source_alpha, blend.destination_alpha]
            .iter()
            .any(|f| {
                matches!(
                    f,
                    DrawBlendFactor::SourceColor
                        | DrawBlendFactor::InverseSourceColor
                        | DrawBlendFactor::DestinationColor
                        | DrawBlendFactor::InverseDestinationColor
                )
            })
        {
            return Err(fail(
                "color-vector factors are invalid in the alpha blend equation",
            ));
        }
    }
    let invocations = u64::from(plan.vertex_count) * u64::from(plan.instance_count);
    if invocations > 65_536
        || u64::from(plan.vertex_count) * u64::from(plan.vertex_stride)
            != plan.vertex_bytes.len() as u64
    {
        return Err(fail("vertex fetch extent differs"));
    }
    let pixels = u64::from(plan.width) * u64::from(plan.height);
    let target = pixels * u64::from(plan.target_format.bytes());
    let mut a = DrawAdmission {
        input_bytes: plan.vertex_bytes.len() as u64,
        device_data_bytes: plan.vertex_bytes.len() as u64,
        readback_bytes: target,
        result_bytes: target + pixels * 16,
        accounted_bytes: 0,
        vertex_invocations: invocations,
    };
    add(&mut a.device_data_bytes, target)?;
    for b in &plan.buffers {
        let n = b.bytes.len() as u64;
        if n == 0 || n > DRAW_DATA_BUDGET || n % 4 != 0 {
            return Err(fail("empty, unaligned or oversized buffer"));
        }
        match b.kind {
            DrawBufferKind::Constant if n > 65_536 || n % 16 != 0 => {
                return Err(fail("constant-buffer size"))
            }
            DrawBufferKind::Structured { stride }
                if stride == 0
                    || stride > 2048
                    || stride % 4 != 0
                    || n % u64::from(stride) != 0 =>
            {
                return Err(fail("structured stride"))
            }
            _ => {}
        }
        add(&mut a.input_bytes, n)?;
        add(&mut a.device_data_bytes, n)?;
    }
    for t in &plan.textures {
        let n = u64::from(t.width) * u64::from(t.height) * u64::from(pixel_bytes(t.format));
        if !(1..=256).contains(&t.width)
            || !(1..=256).contains(&t.height)
            || n != t.bytes.len() as u64
        {
            return Err(fail("single-mip texture extent"));
        }
        add(&mut a.input_bytes, n)?;
        add(&mut a.device_data_bytes, n)?;
    }
    let mut extents = BTreeMap::new();
    if plan.read_extents.len() > 128 {
        return Err(fail("read extent count"));
    }
    for e in &plan.read_extents {
        if e.element_count == 0
            || e.first_element.checked_add(e.element_count).is_none()
            || extents.insert((e.stage, e.slot), e).is_some()
        {
            return Err(fail("duplicate, empty or overflowing read extent"));
        }
    }
    let mut signatures = Vec::new();
    for (stage, shader, expected) in [
        (DrawStage::Vertex, &plan.vertex_shader, DxbcStage::Vertex),
        (DrawStage::Pixel, &plan.pixel_shader, DxbcStage::Pixel),
    ] {
        if shader.bytecode.len() > 128 * 1024
            || shader.bindings.len() > 64
            || shader.samplers.len() > 16
        {
            return Err(fail("shader/binding budget"));
        }
        add(&mut a.input_bytes, shader.bytecode.len() as u64)?;
        let r = parse_dxbc(&shader.bytecode)?;
        if r.stage != expected || r.major != 5 || r.minor != 0 {
            return Err(fail("only SM5.0 VS/PS admitted"));
        }
        signatures.push(parse_dxbc_signatures(&shader.bytecode)?);
        let mut bindings = BTreeMap::new();
        for b in &shader.bindings {
            let limit = match b.kind {
                BindingKind::Constant => 14,
                BindingKind::Read => 128,
                BindingKind::Write => return Err(fail("graphics UAV unsupported")),
            };
            if b.slot >= limit || bindings.insert((b.kind, b.slot), b).is_some() {
                return Err(fail("duplicate/out-of-range binding"));
            }
        }
        let mut samplers = BTreeSet::new();
        for s in &shader.samplers {
            if s.slot >= 16 || !samplers.insert(s.slot) {
                return Err(fail("duplicate/out-of-range sampler"));
            }
        }
        for rsrc in &r.resources {
            if rsrc.bind_count != 1 {
                return Err(fail("resource arrays unsupported"));
            }
            if rsrc.input_type == 3 {
                if !samplers.remove(&rsrc.bind_point) {
                    return Err(fail("missing sampler"));
                }
                continue;
            }
            let kind = match rsrc.input_type {
                0 => BindingKind::Constant,
                2 | 5 => BindingKind::Read,
                _ => return Err(fail("unsupported reflected resource class")),
            };
            let b = bindings
                .remove(&(kind, rsrc.bind_point))
                .ok_or_else(|| fail(format!("missing resource {}", rsrc.name)))?;
            let valid = match b.resource {
                ResourceRef::Texture(i) => plan.textures.get(i).is_some_and(|t| {
                    kind == BindingKind::Read
                        && rsrc.input_type == 2
                        && rsrc.dimension == 4
                        && rsrc.return_type
                            == if t.format == TextureFormat::R32Uint {
                                4
                            } else {
                                5
                            }
                }),
                ResourceRef::Buffer(i) => {
                    let buffer = plan.buffers.get(i).ok_or_else(|| fail("buffer index"))?;
                    if kind == BindingKind::Read {
                        let e = extents
                            .remove(&(stage, rsrc.bind_point))
                            .ok_or_else(|| fail("missing caller read extent"))?;
                        if u64::from(e.first_element) + u64::from(e.element_count)
                            > elements(buffer) as u64
                        {
                            return Err(fail("caller read extent exceeds buffer"));
                        }
                    }
                    match (rsrc.input_type, buffer.kind) {
                        (0, DrawBufferKind::Constant) => r.constant_buffers.iter().any(|cb| {
                            cb.buffer_type == 0
                                && cb.name == rsrc.name
                                && cb.size as usize == buffer.bytes.len()
                        }),
                        (2, DrawBufferKind::TypedU32) => {
                            rsrc.dimension == 1 && rsrc.return_type == 4
                        }
                        (5, DrawBufferKind::Structured { stride }) => {
                            rsrc.dimension == 1 && rsrc.return_type == 6 && rsrc.samples == stride
                        }
                        _ => false,
                    }
                }
            };
            if !valid {
                return Err(fail(format!("resource contract differs: {}", rsrc.name)));
            }
        }
        if !bindings.is_empty() || !samplers.is_empty() {
            return Err(fail("undeclared extra binding/sampler"));
        }
    }
    if !extents.is_empty() {
        return Err(fail("read extent has no buffer binding"));
    }
    let mut attrs = BTreeMap::new();
    let mut spans = Vec::new();
    for attr in &plan.attributes {
        if attr.semantic.is_empty()
            || attr.semantic.len() > 128
            || !attr
                .semantic
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return Err(fail("invalid semantic string"));
        }
        let (bytes, _, _) = attr.format.shape();
        let end = attr
            .offset
            .checked_add(bytes)
            .filter(|&v| v <= plan.vertex_stride)
            .ok_or_else(|| fail("attribute outside stride"))?;
        if spans
            .iter()
            .any(|&(start, stop)| attr.offset < stop && start < end)
            || attrs
                .insert(
                    (attr.semantic.to_ascii_uppercase(), attr.semantic_index),
                    attr,
                )
                .is_some()
        {
            return Err(fail("overlapping/duplicate attributes"));
        }
        spans.push((attr.offset, end));
    }
    for input in &signatures[0].input {
        if input.system_value != 0 {
            continue;
        }
        let attr = attrs.remove(&(input.semantic.to_ascii_uppercase(), input.semantic_index));
        let Some(attr) = attr else {
            if input.read_write_mask == 0 {
                continue;
            }
            return Err(fail("missing consumed vertex semantic"));
        };
        let (_, components, ty) = attr.format.shape();
        let available = ((1u32 << components) - 1) as u8;
        if input.component_type != ty || available & input.read_write_mask != input.read_write_mask
        {
            return Err(fail("vertex format/type/mask mismatch"));
        }
    }
    if !attrs.is_empty() {
        return Err(fail("extra vertex semantic"));
    }
    for input in &signatures[1].input {
        if input.read_write_mask == 0 {
            continue;
        }
        if !signatures[0].output.iter().any(|o| {
            o.semantic.eq_ignore_ascii_case(&input.semantic)
                && o.semantic_index == input.semantic_index
                && o.system_value == input.system_value
                && o.component_type == input.component_type
                && (o.mask & !o.read_write_mask & input.read_write_mask) == input.read_write_mask
        }) {
            return Err(fail("VS output/PS consumed-input mismatch"));
        }
    }
    for n in [
        a.input_bytes,
        a.device_data_bytes,
        a.readback_bytes,
        a.result_bytes,
    ] {
        add(&mut a.accounted_bytes, n)?;
    }
    Ok(a)
}

/// In-process execution only. The caller must use the shared owned worker's
/// deadline/job-memory supervision; this function is not a wall-clock sandbox.
pub fn run_software_draw(plan: &DrawPlan) -> Result<DrawResult, String> {
    let admission = validate_draw_plan(plan)?;
    #[cfg(windows)]
    {
        native::run(plan, admission)
    }
    #[cfg(not(windows))]
    {
        let _ = admission;
        Err(fail("D3D11 WARP requires Windows"))
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::ffi::CString;
    use windows::{
        core::PCSTR,
        Win32::{
            Foundation::HMODULE,
            Graphics::{
                Direct3D::*,
                Direct3D11::*,
                Dxgi::{Common::*, IDXGIAdapter},
            },
        },
    };
    fn check<T>(v: windows::core::Result<T>, op: &str) -> Result<T, String> {
        v.map_err(|e| fail(format!("{op}: {e}")))
    }
    fn buffer(
        device: &ID3D11Device,
        desc: D3D11_BUFFER_DESC,
        bytes: &[u8],
    ) -> Result<ID3D11Buffer, String> {
        let init = D3D11_SUBRESOURCE_DATA {
            pSysMem: bytes.as_ptr().cast(),
            ..Default::default()
        };
        let mut out = None;
        unsafe {
            check(
                device.CreateBuffer(&desc, Some(&init), Some(&mut out)),
                "CreateBuffer",
            )?;
        }
        out.ok_or_else(|| fail("missing buffer"))
    }
    fn format(f: TextureFormat) -> DXGI_FORMAT {
        match f {
            TextureFormat::Rgba32Float => DXGI_FORMAT_R32G32B32A32_FLOAT,
            TextureFormat::Rgba16Float => DXGI_FORMAT_R16G16B16A16_FLOAT,
            TextureFormat::R32Float => DXGI_FORMAT_R32_FLOAT,
            TextureFormat::Rgba8Unorm => DXGI_FORMAT_R8G8B8A8_UNORM,
            TextureFormat::Rgba8Srgb => DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            TextureFormat::R32Uint => DXGI_FORMAT_R32_UINT,
        }
    }
    fn vertex_format(f: VertexFormat) -> DXGI_FORMAT {
        match f {
            VertexFormat::Float1 => DXGI_FORMAT_R32_FLOAT,
            VertexFormat::Float2 => DXGI_FORMAT_R32G32_FLOAT,
            VertexFormat::Float3 => DXGI_FORMAT_R32G32B32_FLOAT,
            VertexFormat::Float4 => DXGI_FORMAT_R32G32B32A32_FLOAT,
            VertexFormat::Uint1 => DXGI_FORMAT_R32_UINT,
            VertexFormat::Uint2 => DXGI_FORMAT_R32G32_UINT,
            VertexFormat::Uint3 => DXGI_FORMAT_R32G32B32_UINT,
            VertexFormat::Uint4 => DXGI_FORMAT_R32G32B32A32_UINT,
            VertexFormat::Unorm8x4 => DXGI_FORMAT_R8G8B8A8_UNORM,
        }
    }
    fn blend_factor(f: DrawBlendFactor) -> D3D11_BLEND {
        match f {
            DrawBlendFactor::Zero => D3D11_BLEND_ZERO,
            DrawBlendFactor::One => D3D11_BLEND_ONE,
            DrawBlendFactor::SourceColor => D3D11_BLEND_SRC_COLOR,
            DrawBlendFactor::InverseSourceColor => D3D11_BLEND_INV_SRC_COLOR,
            DrawBlendFactor::SourceAlpha => D3D11_BLEND_SRC_ALPHA,
            DrawBlendFactor::InverseSourceAlpha => D3D11_BLEND_INV_SRC_ALPHA,
            DrawBlendFactor::DestinationAlpha => D3D11_BLEND_DEST_ALPHA,
            DrawBlendFactor::InverseDestinationAlpha => D3D11_BLEND_INV_DEST_ALPHA,
            DrawBlendFactor::DestinationColor => D3D11_BLEND_DEST_COLOR,
            DrawBlendFactor::InverseDestinationColor => D3D11_BLEND_INV_DEST_COLOR,
        }
    }
    fn blend_operation(op: DrawBlendOperation) -> D3D11_BLEND_OP {
        match op {
            DrawBlendOperation::Add => D3D11_BLEND_OP_ADD,
            DrawBlendOperation::Subtract => D3D11_BLEND_OP_SUBTRACT,
            DrawBlendOperation::ReverseSubtract => D3D11_BLEND_OP_REV_SUBTRACT,
            DrawBlendOperation::Minimum => D3D11_BLEND_OP_MIN,
            DrawBlendOperation::Maximum => D3D11_BLEND_OP_MAX,
        }
    }
    struct Reset(ID3D11DeviceContext);
    impl Drop for Reset {
        fn drop(&mut self) {
            unsafe {
                self.0.ClearState();
                self.0.Flush();
            }
        }
    }
    pub(super) fn run(p: &DrawPlan, admission: DrawAdmission) -> Result<DrawResult, String> {
        let (mut device, mut context, mut level) = (None, None, D3D_FEATURE_LEVEL_11_0);
        unsafe {
            check(
                D3D11CreateDevice(
                    None::<&IDXGIAdapter>,
                    D3D_DRIVER_TYPE_WARP,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_SINGLETHREADED
                        | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                    Some(&[D3D_FEATURE_LEVEL_11_0]),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    Some(&mut level),
                    Some(&mut context),
                ),
                "CreateWARP",
            )?;
        }
        let d = device.ok_or_else(|| fail("missing device"))?;
        let c = context.ok_or_else(|| fail("missing context"))?;
        let _reset = Reset(c.clone());
        let mut buffers = Vec::new();
        let mut buffer_views = Vec::new();
        for b in &p.buffers {
            let (constant, stride, misc, fmt) = match b.kind {
                DrawBufferKind::Constant => (true, 0, 0, DXGI_FORMAT_UNKNOWN),
                DrawBufferKind::TypedU32 => (false, 0, 0, DXGI_FORMAT_R32_UINT),
                DrawBufferKind::Structured { stride } => (
                    false,
                    stride,
                    D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
                    DXGI_FORMAT_UNKNOWN,
                ),
            };
            let gpu = buffer(
                &d,
                D3D11_BUFFER_DESC {
                    ByteWidth: b.bytes.len() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: if constant {
                        D3D11_BIND_CONSTANT_BUFFER.0 as u32
                    } else {
                        D3D11_BIND_SHADER_RESOURCE.0 as u32
                    },
                    MiscFlags: misc,
                    StructureByteStride: stride,
                    ..Default::default()
                },
                &b.bytes,
            )?;
            let mut view = None;
            if !constant {
                let mut desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                    Format: fmt,
                    ViewDimension: D3D_SRV_DIMENSION_BUFFER,
                    ..Default::default()
                };
                desc.Anonymous.Buffer = D3D11_BUFFER_SRV {
                    Anonymous1: D3D11_BUFFER_SRV_0 { FirstElement: 0 },
                    Anonymous2: D3D11_BUFFER_SRV_1 {
                        NumElements: elements(b) as u32,
                    },
                };
                unsafe {
                    check(
                        d.CreateShaderResourceView(&gpu, Some(&desc), Some(&mut view)),
                        "BufferSRV",
                    )?;
                }
            }
            buffers.push(gpu);
            buffer_views.push(view);
        }
        let mut textures = Vec::new();
        for t in &p.textures {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: t.width,
                Height: t.height,
                MipLevels: 1,
                ArraySize: 1,
                Format: format(t.format),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let init = D3D11_SUBRESOURCE_DATA {
                pSysMem: t.bytes.as_ptr().cast(),
                SysMemPitch: t.width * pixel_bytes(t.format),
                ..Default::default()
            };
            let (mut tex, mut view) = (None, None);
            unsafe {
                check(
                    d.CreateTexture2D(&desc, Some(&init), Some(&mut tex)),
                    "Texture",
                )?;
                check(
                    d.CreateShaderResourceView(
                        &tex.ok_or_else(|| fail("missing texture"))?,
                        None,
                        Some(&mut view),
                    ),
                    "TextureSRV",
                )?;
            }
            textures.push(view.ok_or_else(|| fail("missing texture view"))?);
        }
        let (mut vs, mut ps, mut layout) = (None, None, None);
        let names: Vec<_> = p
            .attributes
            .iter()
            .map(|a| CString::new(a.semantic.as_bytes()).map_err(fail))
            .collect::<Result<_, _>>()?;
        let attrs: Vec<_> = p
            .attributes
            .iter()
            .zip(&names)
            .map(|(a, n)| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(n.as_ptr().cast()),
                SemanticIndex: a.semantic_index,
                Format: vertex_format(a.format),
                InputSlot: 0,
                AlignedByteOffset: a.offset,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            })
            .collect();
        unsafe {
            check(
                d.CreateVertexShader(
                    &p.vertex_shader.bytecode,
                    None::<&ID3D11ClassLinkage>,
                    Some(&mut vs),
                ),
                "VertexShader",
            )?;
            check(
                d.CreatePixelShader(
                    &p.pixel_shader.bytecode,
                    None::<&ID3D11ClassLinkage>,
                    Some(&mut ps),
                ),
                "PixelShader",
            )?;
            check(
                d.CreateInputLayout(&attrs, &p.vertex_shader.bytecode, Some(&mut layout)),
                "InputLayout",
            )?;
        }
        let vb = buffer(
            &d,
            D3D11_BUFFER_DESC {
                ByteWidth: p.vertex_bytes.len() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                ..Default::default()
            },
            &p.vertex_bytes,
        )?;
        for (vertex, shader) in [(true, &p.vertex_shader), (false, &p.pixel_shader)] {
            let (mut cb, mut srv, mut samplers) = (vec![None; 14], vec![None; 128], vec![None; 16]);
            for b in &shader.bindings {
                match (b.kind, b.resource) {
                    (BindingKind::Constant, ResourceRef::Buffer(i)) => {
                        cb[b.slot as usize] = Some(buffers[i].clone())
                    }
                    (BindingKind::Read, ResourceRef::Buffer(i)) => {
                        srv[b.slot as usize] = buffer_views[i].clone()
                    }
                    (BindingKind::Read, ResourceRef::Texture(i)) => {
                        srv[b.slot as usize] = Some(textures[i].clone())
                    }
                    _ => return Err(fail("validated binding changed")),
                }
            }
            for s in &shader.samplers {
                let addr = match s.address {
                    SamplerAddress::Clamp => D3D11_TEXTURE_ADDRESS_CLAMP,
                    SamplerAddress::Wrap => D3D11_TEXTURE_ADDRESS_WRAP,
                };
                let desc = D3D11_SAMPLER_DESC {
                    Filter: match s.filter {
                        SamplerFilter::Point => D3D11_FILTER_MIN_MAG_MIP_POINT,
                        SamplerFilter::Linear => D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    },
                    AddressU: addr,
                    AddressV: addr,
                    AddressW: addr,
                    MaxAnisotropy: 1,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                };
                let mut out = None;
                unsafe {
                    check(d.CreateSamplerState(&desc, Some(&mut out)), "Sampler")?;
                }
                samplers[s.slot as usize] = Some(out.ok_or_else(|| fail("missing sampler"))?);
            }
            unsafe {
                if vertex {
                    c.VSSetConstantBuffers(0, Some(&cb));
                    c.VSSetShaderResources(0, Some(&srv));
                    c.VSSetSamplers(0, Some(&samplers));
                } else {
                    c.PSSetConstantBuffers(0, Some(&cb));
                    c.PSSetShaderResources(0, Some(&srv));
                    c.PSSetSamplers(0, Some(&samplers));
                }
            }
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: p.width,
            Height: p.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: match p.target_format {
                DrawTargetFormat::Rgba32Float => DXGI_FORMAT_R32G32B32A32_FLOAT,
                DrawTargetFormat::Rgba8Unorm => DXGI_FORMAT_R8G8B8A8_UNORM,
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            ..Default::default()
        };
        let (mut target, mut staging, mut rt) = (None, None, None);
        unsafe {
            check(
                d.CreateTexture2D(&desc, None, Some(&mut target)),
                "RenderTarget",
            )?;
            check(
                d.CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Usage: D3D11_USAGE_STAGING,
                        BindFlags: 0,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..desc
                    },
                    None,
                    Some(&mut staging),
                ),
                "ReadbackTexture",
            )?;
        }
        let target = target.ok_or_else(|| fail("missing render target"))?;
        let staging = staging.ok_or_else(|| fail("missing staging"))?;
        let (mut raster, mut depth, mut blend) = (None, None, None);
        let raster_desc = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: match p.pipeline.cull {
                DrawCull::None => D3D11_CULL_NONE,
                DrawCull::Front => D3D11_CULL_FRONT,
                DrawCull::Back => D3D11_CULL_BACK,
            },
            FrontCounterClockwise: p.pipeline.front_counter_clockwise.into(),
            DepthClipEnable: true.into(),
            ..Default::default()
        };
        let depth_desc = D3D11_DEPTH_STENCIL_DESC {
            DepthEnable: false.into(),
            DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
            DepthFunc: D3D11_COMPARISON_ALWAYS,
            FrontFace: D3D11_DEPTH_STENCILOP_DESC {
                StencilFailOp: D3D11_STENCIL_OP_KEEP,
                StencilDepthFailOp: D3D11_STENCIL_OP_KEEP,
                StencilPassOp: D3D11_STENCIL_OP_KEEP,
                StencilFunc: D3D11_COMPARISON_ALWAYS,
            },
            BackFace: D3D11_DEPTH_STENCILOP_DESC {
                StencilFailOp: D3D11_STENCIL_OP_KEEP,
                StencilDepthFailOp: D3D11_STENCIL_OP_KEEP,
                StencilPassOp: D3D11_STENCIL_OP_KEEP,
                StencilFunc: D3D11_COMPARISON_ALWAYS,
            },
            ..Default::default()
        };
        let mut blend_desc = D3D11_BLEND_DESC::default();
        blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: false.into(),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_ZERO,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_ZERO,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        if let Some(b) = &p.pipeline.blend {
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: blend_factor(b.source_rgb),
                DestBlend: blend_factor(b.destination_rgb),
                BlendOp: blend_operation(b.rgb_operation),
                SrcBlendAlpha: blend_factor(b.source_alpha),
                DestBlendAlpha: blend_factor(b.destination_alpha),
                BlendOpAlpha: blend_operation(b.alpha_operation),
                RenderTargetWriteMask: b.write_mask,
            };
        }
        unsafe {
            check(
                d.CreateRenderTargetView(&target, None, Some(&mut rt)),
                "TargetView",
            )?;
            check(
                d.CreateRasterizerState(&raster_desc, Some(&mut raster)),
                "RasterState",
            )?;
            check(
                d.CreateDepthStencilState(&depth_desc, Some(&mut depth)),
                "DepthState",
            )?;
            check(
                d.CreateBlendState(&blend_desc, Some(&mut blend)),
                "BlendState",
            )?;
            let rt = rt.ok_or_else(|| fail("missing target view"))?;
            let layout = layout.ok_or_else(|| fail("missing input layout"))?;
            let vs = vs.ok_or_else(|| fail("missing vertex shader"))?;
            let ps = ps.ok_or_else(|| fail("missing pixel shader"))?;
            let raster = raster.ok_or_else(|| fail("missing raster state"))?;
            let depth = depth.ok_or_else(|| fail("missing depth state"))?;
            let blend = blend.ok_or_else(|| fail("missing blend state"))?;
            c.IASetInputLayout(&layout);
            c.IASetVertexBuffers(
                0,
                1,
                Some([Some(vb)].as_ptr()),
                Some(&p.vertex_stride),
                Some(&0),
            );
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&vs, None);
            c.PSSetShader(&ps, None);
            c.RSSetState(&raster);
            c.OMSetDepthStencilState(&depth, 0);
            c.OMSetBlendState(&blend, None, u32::MAX);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: p.width as f32,
                Height: p.height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            c.OMSetRenderTargets(Some(&[Some(rt.clone())]), None::<&ID3D11DepthStencilView>);
            c.ClearRenderTargetView(&rt, &p.clear_rgba);
            c.DrawInstanced(p.vertex_count, p.instance_count, 0, 0);
            c.ClearState();
            c.CopyResource(&staging, &target);
        }
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            check(
                c.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)),
                "MapTarget",
            )?;
        }
        let row_bytes = p.width * p.target_format.bytes();
        if mapped.pData.is_null() || mapped.RowPitch < row_bytes {
            unsafe {
                c.Unmap(&staging, 0);
            }
            return Err(fail("invalid mapped target pitch/pointer"));
        }
        let mut raw_bytes =
            Vec::with_capacity((p.width * p.height * p.target_format.bytes()) as usize);
        for y in 0..p.height {
            let row = unsafe {
                std::slice::from_raw_parts(
                    mapped
                        .pData
                        .cast::<u8>()
                        .add(y as usize * mapped.RowPitch as usize),
                    row_bytes as usize,
                )
            };
            raw_bytes.extend_from_slice(row);
        }
        unsafe {
            c.Unmap(&staging, 0);
        }
        let pixels = match p.target_format {
            DrawTargetFormat::Rgba32Float => raw_bytes.clone(),
            DrawTargetFormat::Rgba8Unorm => raw_bytes
                .iter()
                .flat_map(|b| (*b as f32 / 255.0).to_le_bytes())
                .collect(),
        };
        Ok(DrawResult {
            backend: "D3D11 WARP",
            feature_level: level.0 as u32,
            admission,
            capture: DrawCapture {
                width: p.width,
                height: p.height,
                format: p.target_format,
                raw_bytes,
                rgba32_float_le: pixels,
            },
        })
    }
}
