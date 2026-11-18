//! Bounded, windowless software execution of caller-supplied SM5 compute data.
//! EXVS Mod Project by kjjkjjzyayufqza; see AGENTS.md and LICENSE.
//! Asset provenance and in-game rendering acceptance are separate obligations.

use super::force_dxbc::{parse_dxbc, DxbcReflection, DxbcStage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const COMPUTE_DATA_BUDGET: u64 = 64 * 1024 * 1024;
const MAX_THREADS: u64 = 65_536;

fn fail(message: impl std::fmt::Display) -> String {
    format!("Force software compute: {message}")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum CounterMode {
    None,
    Append { initial_count: u32 },
    Counter { initial_count: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum BufferKind {
    Constant,
    TypedU32,
    Raw,
    Structured { stride: u32, counter: CounterMode },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputeBuffer {
    pub kind: BufferKind,
    pub bytes: Vec<u8>,
    /// Capture raw data, and a hidden counter where present, after every step.
    pub capture: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum TextureFormat {
    Rgba32Float,
    Rgba16Float,
    R32Float,
    Rgba8Unorm,
    Rgba8Srgb,
    R32Uint,
}

impl TextureFormat {
    fn pixel_bytes(self) -> u32 {
        match self {
            Self::Rgba32Float => 16,
            Self::Rgba16Float => 8,
            Self::R32Float | Self::Rgba8Unorm | Self::Rgba8Srgb | Self::R32Uint => 4,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputeTexture {
    pub width: u32,
    pub height: u32,
    pub format: TextureFormat,
    /// Exactly one tightly packed, single-sample, single-mip 2D image.
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ResourceRef {
    Buffer(usize),
    Texture(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum BindingKind {
    Constant,
    Read,
    Write,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputeBinding {
    pub kind: BindingKind,
    pub slot: u32,
    pub resource: ResourceRef,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum SamplerFilter {
    Point,
    Linear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum SamplerAddress {
    Clamp,
    Wrap,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputeSampler {
    pub slot: u32,
    pub filter: SamplerFilter,
    pub address: SamplerAddress,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputeShader {
    pub bytecode: Vec<u8>,
    pub bindings: Vec<ComputeBinding>,
    pub samplers: Vec<ComputeSampler>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BufferUpdate {
    pub buffer: usize,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CounterReset {
    pub buffer: usize,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CounterCopy {
    pub source: usize,
    pub destination: usize,
    pub byte_offset: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputeStep {
    pub shader: usize,
    pub groups: [u32; 3],
    pub updates: Vec<BufferUpdate>,
    pub reset_counters: Vec<CounterReset>,
    /// Copy actual hidden UAV counts after dispatch, before the next step.
    #[serde(default)]
    pub counter_copies: Vec<CounterCopy>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputePlan {
    pub buffers: Vec<ComputeBuffer>,
    pub textures: Vec<ComputeTexture>,
    pub shaders: Vec<ComputeShader>,
    pub steps: Vec<ComputeStep>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ComputeAdmission {
    pub device_data_bytes: u64,
    pub readback_bytes: u64,
    pub result_bytes: u64,
    pub input_bytes: u64,
    pub accounted_bytes: u64,
    pub dispatched_threads: u64,
}

#[derive(Debug, Serialize)]
pub struct BufferCapture {
    pub buffer: usize,
    pub bytes: Vec<u8>,
    pub counter: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct ComputeCapture {
    pub step: usize,
    pub buffers: Vec<BufferCapture>,
}

#[derive(Debug, Serialize)]
pub struct ComputeResult {
    pub backend: &'static str,
    pub feature_level: u32,
    pub admission: ComputeAdmission,
    pub captures: Vec<ComputeCapture>,
}

fn counter(buffer: &ComputeBuffer) -> Option<u32> {
    match buffer.kind {
        BufferKind::Structured {
            counter: CounterMode::Append { initial_count } | CounterMode::Counter { initial_count },
            ..
        } => Some(initial_count),
        _ => None,
    }
}

fn capacity(buffer: &ComputeBuffer) -> u32 {
    let stride = match buffer.kind {
        BufferKind::Structured { stride, .. } => stride,
        _ => 4,
    };
    buffer.bytes.len() as u32 / stride
}

fn add(total: &mut u64, value: u64) -> Result<(), String> {
    *total = total
        .checked_add(value)
        .filter(|value| *value <= COMPUTE_DATA_BUDGET)
        .ok_or_else(|| fail("aggregate data exceeds 64 MiB"))?;
    Ok(())
}

fn reflect(plan: &ComputePlan) -> Result<(ComputeAdmission, Vec<DxbcReflection>), String> {
    if plan.buffers.len() > 64
        || plan.textures.len() > 16
        || plan.shaders.is_empty()
        || plan.shaders.len() > 8
        || plan.steps.is_empty()
        || plan.steps.len() > 128
    {
        return Err(fail("resource, shader or step count exceeds profile"));
    }
    let mut admission = ComputeAdmission {
        device_data_bytes: 0,
        readback_bytes: 0,
        result_bytes: 0,
        input_bytes: 0,
        accounted_bytes: 0,
        dispatched_threads: 0,
    };
    for buffer in &plan.buffers {
        let size = u64::try_from(buffer.bytes.len()).map_err(fail)?;
        if size == 0 || size > COMPUTE_DATA_BUDGET || size % 4 != 0 {
            return Err(fail(
                "buffer size must be nonzero, word-aligned and bounded",
            ));
        }
        match buffer.kind {
            BufferKind::Constant if size > 65_536 || size % 16 != 0 => {
                return Err(fail(
                    "constant buffer size must be 16-aligned and at most 64 KiB",
                ));
            }
            BufferKind::Structured { stride, .. }
                if stride == 0
                    || stride > 2048
                    || stride % 4 != 0
                    || size % u64::from(stride) != 0 =>
            {
                return Err(fail("structured buffer stride is invalid"));
            }
            _ => {}
        }
        if counter(buffer).is_some_and(|value| value > capacity(buffer)) {
            return Err(fail("initial counter exceeds buffer capacity"));
        }
        add(&mut admission.device_data_bytes, size)?;
        add(&mut admission.input_bytes, size)?;
        if buffer.capture {
            add(
                &mut admission.readback_bytes,
                size + if counter(buffer).is_some() { 8 } else { 0 },
            )?;
            let result_size = (size + if counter(buffer).is_some() { 4 } else { 0 })
                .checked_mul(plan.steps.len() as u64)
                .ok_or_else(|| fail("capture size overflow"))?;
            add(&mut admission.result_bytes, result_size)?;
        }
    }
    for texture in &plan.textures {
        let expected = u64::from(texture.width)
            .checked_mul(u64::from(texture.height))
            .and_then(|size| size.checked_mul(u64::from(texture.format.pixel_bytes())))
            .ok_or_else(|| fail("texture size overflow"))?;
        if texture.width == 0
            || texture.height == 0
            || texture.width > 4096
            || texture.height > 4096
            || expected != texture.bytes.len() as u64
        {
            return Err(fail("single-mip texture dimensions/payload differ"));
        }
        add(&mut admission.device_data_bytes, expected)?;
        add(&mut admission.input_bytes, expected)?;
    }
    let mut reflections = Vec::with_capacity(plan.shaders.len());
    for shader in &plan.shaders {
        add(&mut admission.input_bytes, shader.bytecode.len() as u64)?;
        let reflection = parse_dxbc(&shader.bytecode)?;
        if reflection.stage != DxbcStage::Compute || reflection.major != 5 || reflection.minor != 0
        {
            return Err(fail("only original SM5.0 compute bytecode is accepted"));
        }
        if shader.bindings.len() > 64 || shader.samplers.len() > 16 {
            return Err(fail("binding count exceeds profile"));
        }
        let mut bindings = BTreeMap::new();
        let mut reads = BTreeSet::new();
        let mut writes = BTreeSet::new();
        for binding in &shader.bindings {
            let limit = match binding.kind {
                BindingKind::Constant => 14,
                BindingKind::Read => 128,
                BindingKind::Write => 8,
            };
            if binding.slot >= limit
                || bindings
                    .insert((binding.kind, binding.slot), binding)
                    .is_some()
            {
                return Err(fail("out-of-range or duplicate binding slot"));
            }
            match binding.resource {
                ResourceRef::Buffer(index) => {
                    let buffer = plan
                        .buffers
                        .get(index)
                        .ok_or_else(|| fail("buffer binding index"))?;
                    if (binding.kind == BindingKind::Constant)
                        != matches!(buffer.kind, BufferKind::Constant)
                    {
                        return Err(fail("constant/nonconstant buffer binding mismatch"));
                    }
                    match binding.kind {
                        BindingKind::Read => {
                            reads.insert(index);
                        }
                        BindingKind::Write if !writes.insert(index) => {
                            return Err(fail("one buffer bound to multiple UAV slots"));
                        }
                        _ => {}
                    }
                }
                ResourceRef::Texture(index) => {
                    if index >= plan.textures.len() || binding.kind != BindingKind::Read {
                        return Err(fail("texture index or binding kind is unsupported"));
                    }
                }
            }
        }
        if !reads.is_disjoint(&writes) {
            return Err(fail("simultaneous SRV/UAV aliasing is not accepted"));
        }
        let mut samplers = BTreeMap::new();
        for sampler in &shader.samplers {
            if sampler.slot >= 16 || samplers.insert(sampler.slot, sampler).is_some() {
                return Err(fail("out-of-range or duplicate sampler"));
            }
        }
        for resource in &reflection.resources {
            if resource.bind_count != 1 {
                return Err(fail(
                    "resource arrays are outside the current compute profile",
                ));
            }
            if resource.input_type == 3 {
                samplers
                    .remove(&resource.bind_point)
                    .ok_or_else(|| fail("missing reflected sampler"))?;
                continue;
            }
            let kind = match resource.input_type {
                0 => BindingKind::Constant,
                2 | 5 | 7 => BindingKind::Read,
                4 | 6 | 8 | 9 | 10 | 11 => BindingKind::Write,
                _ => return Err(fail("unsupported reflected resource class")),
            };
            let binding = bindings
                .remove(&(kind, resource.bind_point))
                .ok_or_else(|| fail(format!("missing reflected binding {}", resource.name)))?;
            let valid = match binding.resource {
                ResourceRef::Texture(index) => {
                    let format = plan.textures[index].format;
                    resource.input_type == 2
                        && resource.dimension == 4
                        && if format == TextureFormat::R32Uint {
                            resource.return_type == 4
                        } else {
                            resource.return_type == 5
                        }
                }
                ResourceRef::Buffer(index) => match (resource.input_type, plan.buffers[index].kind)
                {
                    (0, BufferKind::Constant) => reflection.constant_buffers.iter().any(|cb| {
                        cb.buffer_type == 0
                            && cb.name == resource.name
                            && cb.size as usize == plan.buffers[index].bytes.len()
                    }),
                    (2 | 4, BufferKind::TypedU32) => {
                        resource.dimension == 1 && resource.return_type == 4
                    }
                    (5, BufferKind::Structured { stride, .. }) => {
                        resource.dimension == 1
                            && resource.return_type == 6
                            && resource.samples == stride
                    }
                    (
                        6,
                        BufferKind::Structured {
                            stride,
                            counter: CounterMode::None,
                        },
                    ) => {
                        resource.dimension == 1
                            && resource.return_type == 6
                            && resource.samples == stride
                    }
                    (
                        9 | 10,
                        BufferKind::Structured {
                            stride,
                            counter: CounterMode::Append { .. },
                        },
                    ) => {
                        resource.dimension == 1
                            && resource.return_type == 6
                            && resource.samples == stride
                    }
                    (
                        11,
                        BufferKind::Structured {
                            stride,
                            counter: CounterMode::Counter { .. },
                        },
                    ) => {
                        resource.dimension == 1
                            && resource.return_type == 6
                            && resource.samples == stride
                    }
                    (7 | 8, BufferKind::Raw) => resource.dimension == 1,
                    _ => false,
                },
            };
            if !valid {
                return Err(fail(format!(
                    "reflected resource contract differs: {}",
                    resource.name
                )));
            }
        }
        if !bindings.is_empty() || !samplers.is_empty() {
            return Err(fail("binding has no matching reflection declaration"));
        }
        reflections.push(reflection);
    }
    let mut counter_copy_count = 0usize;
    for step in &plan.steps {
        let shader = plan
            .shaders
            .get(step.shader)
            .ok_or_else(|| fail("step shader index"))?;
        let group = reflections[step.shader]
            .thread_group
            .ok_or_else(|| fail("missing thread group"))?;
        let threads = step
            .groups
            .into_iter()
            .chain(group)
            .try_fold(1u64, |n, x| {
                if x == 0 || x > 65_535 {
                    None
                } else {
                    n.checked_mul(u64::from(x))
                }
            })
            .ok_or_else(|| fail("invalid dispatch dimensions"))?;
        admission.dispatched_threads = admission
            .dispatched_threads
            .checked_add(threads)
            .filter(|&value| value <= MAX_THREADS)
            .ok_or_else(|| fail("dispatch thread budget exceeded"))?;
        let mut updated = BTreeSet::new();
        for update in &step.updates {
            if !updated.insert(update.buffer)
                || plan
                    .buffers
                    .get(update.buffer)
                    .is_none_or(|buffer| buffer.bytes.len() != update.bytes.len())
            {
                return Err(fail("duplicate or invalid full-buffer update"));
            }
            add(&mut admission.input_bytes, update.bytes.len() as u64)?;
        }
        let mut reset = BTreeSet::new();
        for value in &step.reset_counters {
            let buffer = plan
                .buffers
                .get(value.buffer)
                .ok_or_else(|| fail("counter reset buffer"))?;
            if !reset.insert(value.buffer)
                || counter(buffer).is_none()
                || value.count > capacity(buffer)
                || !shader.bindings.iter().any(|b| {
                    b.kind == BindingKind::Write && b.resource == ResourceRef::Buffer(value.buffer)
                })
            {
                return Err(fail("invalid or unbound counter reset"));
            }
        }
        counter_copy_count = counter_copy_count
            .checked_add(step.counter_copies.len())
            .filter(|&n| n <= 1024)
            .ok_or_else(|| fail("counter copy command budget exceeded"))?;
        if step.counter_copies.len() > 64 {
            return Err(fail("counter copies per step exceed profile"));
        }
        let mut copied = BTreeSet::new();
        for copy in &step.counter_copies {
            let source = plan
                .buffers
                .get(copy.source)
                .ok_or_else(|| fail("counter copy source"))?;
            let destination = plan
                .buffers
                .get(copy.destination)
                .ok_or_else(|| fail("counter copy destination"))?;
            if counter(source).is_none()
                || !matches!(destination.kind, BufferKind::TypedU32 | BufferKind::Raw)
                || copy.byte_offset % 4 != 0
                || copy
                    .byte_offset
                    .checked_add(4)
                    .is_none_or(|end| end as usize > destination.bytes.len())
                || !copied.insert((copy.destination, copy.byte_offset))
            {
                return Err(fail("invalid, overlapping or out-of-range counter copy"));
            }
        }
    }
    for part in [
        admission.device_data_bytes,
        admission.readback_bytes,
        admission.result_bytes,
        admission.input_bytes,
    ] {
        add(&mut admission.accounted_bytes, part)?;
    }
    Ok((admission, reflections))
}

/// Validate every resource, reflection join and aggregate allocation before any
/// device is created. The budget covers explicit data, not driver/JIT overhead.
pub fn validate_compute_plan(plan: &ComputePlan) -> Result<ComputeAdmission, String> {
    reflect(plan).map(|value| value.0)
}

/// Run only a headless WARP FL11_0 device. Call from a supervised worker process
/// when shaders may contain data-dependent loops; this in-process API is not a
/// wall-clock sandbox. There is no hardware adapter or swap-chain fallback.
pub fn run_software_compute(plan: &ComputePlan) -> Result<ComputeResult, String> {
    let (admission, _) = reflect(plan)?;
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
    use windows::Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIAdapter},
        },
    };

    fn check<T>(value: windows::core::Result<T>, operation: &str) -> Result<T, String> {
        value.map_err(|error| fail(format!("{operation}: {error}")))
    }

    struct GpuBuffer {
        buffer: ID3D11Buffer,
        srv: Option<ID3D11ShaderResourceView>,
        uav: Option<ID3D11UnorderedAccessView>,
        readback: Option<ID3D11Buffer>,
        counter_copy: Option<ID3D11Buffer>,
        counter_readback: Option<ID3D11Buffer>,
    }

    fn create_buffer(
        device: &ID3D11Device,
        desc: D3D11_BUFFER_DESC,
        bytes: Option<&[u8]>,
    ) -> Result<ID3D11Buffer, String> {
        let initial = bytes.map(|bytes| D3D11_SUBRESOURCE_DATA {
            pSysMem: bytes.as_ptr().cast(),
            ..Default::default()
        });
        let mut value = None;
        // The checked descriptor width equals the live source slice length.
        unsafe {
            check(
                device.CreateBuffer(
                    &desc,
                    initial.as_ref().map(|v| v as *const _),
                    Some(&mut value),
                ),
                "CreateBuffer",
            )?;
        }
        value.ok_or_else(|| fail("CreateBuffer returned no interface"))
    }

    fn staging(device: &ID3D11Device, bytes: u32) -> Result<ID3D11Buffer, String> {
        create_buffer(
            device,
            D3D11_BUFFER_DESC {
                ByteWidth: bytes,
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            },
            None,
        )
    }

    fn make_buffer(device: &ID3D11Device, spec: &ComputeBuffer) -> Result<GpuBuffer, String> {
        let (format, misc, stride, uav_flags) = match spec.kind {
            BufferKind::Constant => (DXGI_FORMAT_UNKNOWN, 0, 0, 0),
            BufferKind::TypedU32 => (DXGI_FORMAT_R32_UINT, 0, 0, 0),
            BufferKind::Raw => (
                DXGI_FORMAT_R32_TYPELESS,
                D3D11_RESOURCE_MISC_BUFFER_ALLOW_RAW_VIEWS.0 as u32,
                0,
                D3D11_BUFFER_UAV_FLAG_RAW.0 as u32,
            ),
            BufferKind::Structured { stride, counter } => (
                DXGI_FORMAT_UNKNOWN,
                D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
                stride,
                match counter {
                    CounterMode::None => 0,
                    CounterMode::Append { .. } => D3D11_BUFFER_UAV_FLAG_APPEND.0 as u32,
                    CounterMode::Counter { .. } => D3D11_BUFFER_UAV_FLAG_COUNTER.0 as u32,
                },
            ),
        };
        let constant = matches!(spec.kind, BufferKind::Constant);
        let buffer = create_buffer(
            device,
            D3D11_BUFFER_DESC {
                ByteWidth: spec.bytes.len() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: if constant {
                    D3D11_BIND_CONSTANT_BUFFER.0 as u32
                } else {
                    (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_UNORDERED_ACCESS).0 as u32
                },
                MiscFlags: misc,
                StructureByteStride: stride,
                ..Default::default()
            },
            Some(&spec.bytes),
        )?;
        let mut srv = None;
        let mut uav = None;
        if !constant {
            let mut desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: D3D_SRV_DIMENSION_BUFFER,
                ..Default::default()
            };
            if matches!(spec.kind, BufferKind::Raw) {
                desc.ViewDimension = D3D_SRV_DIMENSION_BUFFEREX;
                desc.Anonymous.BufferEx = D3D11_BUFFEREX_SRV {
                    FirstElement: 0,
                    NumElements: capacity(spec),
                    Flags: D3D11_BUFFEREX_SRV_FLAG_RAW.0 as u32,
                };
            } else {
                desc.Anonymous.Buffer = D3D11_BUFFER_SRV {
                    Anonymous1: D3D11_BUFFER_SRV_0 { FirstElement: 0 },
                    Anonymous2: D3D11_BUFFER_SRV_1 {
                        NumElements: capacity(spec),
                    },
                };
            }
            let mut write = D3D11_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D11_UAV_DIMENSION_BUFFER,
                ..Default::default()
            };
            write.Anonymous.Buffer = D3D11_BUFFER_UAV {
                FirstElement: 0,
                NumElements: capacity(spec),
                Flags: uav_flags,
            };
            unsafe {
                check(
                    device.CreateShaderResourceView(&buffer, Some(&desc), Some(&mut srv)),
                    "CreateBufferSRV",
                )?;
                check(
                    device.CreateUnorderedAccessView(&buffer, Some(&write), Some(&mut uav)),
                    "CreateBufferUAV",
                )?;
            }
        }
        let readback = if spec.capture {
            Some(staging(device, spec.bytes.len() as u32)?)
        } else {
            None
        };
        let (counter_copy, counter_readback) = if spec.capture && counter(spec).is_some() {
            (
                Some(create_buffer(
                    device,
                    D3D11_BUFFER_DESC {
                        ByteWidth: 4,
                        Usage: D3D11_USAGE_DEFAULT,
                        ..Default::default()
                    },
                    None,
                )?),
                Some(staging(device, 4)?),
            )
        } else {
            (None, None)
        };
        Ok(GpuBuffer {
            buffer,
            srv,
            uav,
            readback,
            counter_copy,
            counter_readback,
        })
    }

    fn texture_format(format: TextureFormat) -> DXGI_FORMAT {
        match format {
            TextureFormat::Rgba32Float => DXGI_FORMAT_R32G32B32A32_FLOAT,
            TextureFormat::Rgba16Float => DXGI_FORMAT_R16G16B16A16_FLOAT,
            TextureFormat::R32Float => DXGI_FORMAT_R32_FLOAT,
            TextureFormat::Rgba8Unorm => DXGI_FORMAT_R8G8B8A8_UNORM,
            TextureFormat::Rgba8Srgb => DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            TextureFormat::R32Uint => DXGI_FORMAT_R32_UINT,
        }
    }

    fn make_texture(
        device: &ID3D11Device,
        spec: &ComputeTexture,
    ) -> Result<ID3D11ShaderResourceView, String> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: spec.width,
            Height: spec.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: texture_format(spec.format),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let initial = D3D11_SUBRESOURCE_DATA {
            pSysMem: spec.bytes.as_ptr().cast(),
            SysMemPitch: spec.width * spec.format.pixel_bytes(),
            SysMemSlicePitch: 0,
        };
        let mut texture = None;
        let mut view = None;
        unsafe {
            check(
                device.CreateTexture2D(&desc, Some(&initial), Some(&mut texture)),
                "CreateTexture2D",
            )?;
            let texture = texture.ok_or_else(|| fail("CreateTexture2D returned no interface"))?;
            check(
                device.CreateShaderResourceView(&texture, None, Some(&mut view)),
                "CreateTextureSRV",
            )?;
        }
        view.ok_or_else(|| fail("CreateTextureSRV returned no interface"))
    }

    fn read(
        context: &ID3D11DeviceContext,
        buffer: &ID3D11Buffer,
        size: usize,
    ) -> Result<Vec<u8>, String> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            check(
                context.Map(buffer, 0, D3D11_MAP_READ, 0, Some(&mut mapped)),
                "MapReadback",
            )?;
        }
        if mapped.pData.is_null() {
            unsafe {
                context.Unmap(buffer, 0);
            }
            return Err(fail("MapReadback returned a null data pointer"));
        }
        // Only the admitted descriptor's byte width is copied. No view escapes Map.
        let bytes = unsafe { std::slice::from_raw_parts(mapped.pData.cast::<u8>(), size).to_vec() };
        unsafe {
            context.Unmap(buffer, 0);
        }
        Ok(bytes)
    }

    struct ClearOnDrop(ID3D11DeviceContext);
    impl Drop for ClearOnDrop {
        fn drop(&mut self) {
            unsafe {
                self.0.ClearState();
                self.0.Flush();
            }
        }
    }

    pub(super) fn run(
        plan: &ComputePlan,
        admission: ComputeAdmission,
    ) -> Result<ComputeResult, String> {
        let mut device = None;
        let mut context = None;
        let mut level = D3D_FEATURE_LEVEL_11_0;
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
                "CreateWARPDevice",
            )?;
        }
        let device = device.ok_or_else(|| fail("WARP device interface missing"))?;
        let context = context.ok_or_else(|| fail("WARP context interface missing"))?;
        let _clear = ClearOnDrop(context.clone());
        let buffers: Vec<_> = plan
            .buffers
            .iter()
            .map(|b| make_buffer(&device, b))
            .collect::<Result<_, _>>()?;
        let textures: Vec<_> = plan
            .textures
            .iter()
            .map(|t| make_texture(&device, t))
            .collect::<Result<_, _>>()?;
        let mut shaders = Vec::new();
        let mut samplers = Vec::new();
        for spec in &plan.shaders {
            let mut shader = None;
            unsafe {
                check(
                    device.CreateComputeShader(
                        &spec.bytecode,
                        None::<&ID3D11ClassLinkage>,
                        Some(&mut shader),
                    ),
                    "CreateComputeShader",
                )?;
            }
            shaders.push(shader.ok_or_else(|| fail("compute shader interface missing"))?);
            let mut list = Vec::new();
            for sampler in &spec.samplers {
                let address = match sampler.address {
                    SamplerAddress::Clamp => D3D11_TEXTURE_ADDRESS_CLAMP,
                    SamplerAddress::Wrap => D3D11_TEXTURE_ADDRESS_WRAP,
                };
                let desc = D3D11_SAMPLER_DESC {
                    Filter: match sampler.filter {
                        SamplerFilter::Point => D3D11_FILTER_MIN_MAG_MIP_POINT,
                        SamplerFilter::Linear => D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    },
                    AddressU: address,
                    AddressV: address,
                    AddressW: address,
                    MaxAnisotropy: 1,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                };
                let mut value = None;
                unsafe {
                    check(
                        device.CreateSamplerState(&desc, Some(&mut value)),
                        "CreateSamplerState",
                    )?;
                }
                list.push((
                    sampler.slot,
                    value.ok_or_else(|| fail("sampler interface missing"))?,
                ));
            }
            samplers.push(list);
        }
        for (spec, gpu) in plan.buffers.iter().zip(&buffers) {
            if let Some(initial) = counter(spec) {
                let view = [gpu.uav.clone()];
                unsafe {
                    context.CSSetUnorderedAccessViews(0, 1, Some(view.as_ptr()), Some(&initial));
                    context.ClearState();
                }
            }
        }
        let mut captures = Vec::with_capacity(plan.steps.len());
        for (index, step) in plan.steps.iter().enumerate() {
            unsafe {
                context.ClearState();
            }
            for update in &step.updates {
                unsafe {
                    context.UpdateSubresource(
                        &buffers[update.buffer].buffer,
                        0,
                        None,
                        update.bytes.as_ptr().cast(),
                        0,
                        0,
                    );
                }
            }
            let mut srvs = vec![None; 128];
            let mut uavs = vec![None; 8];
            let mut constants = vec![None; 14];
            let mut initial = [u32::MAX; 8];
            for binding in &plan.shaders[step.shader].bindings {
                let slot = binding.slot as usize;
                match (binding.kind, binding.resource) {
                    (BindingKind::Constant, ResourceRef::Buffer(b)) => {
                        constants[slot] = Some(buffers[b].buffer.clone())
                    }
                    (BindingKind::Read, ResourceRef::Buffer(b)) => {
                        srvs[slot] = buffers[b].srv.clone()
                    }
                    (BindingKind::Read, ResourceRef::Texture(t)) => {
                        srvs[slot] = Some(textures[t].clone())
                    }
                    (BindingKind::Write, ResourceRef::Buffer(b)) => {
                        uavs[slot] = buffers[b].uav.clone();
                        if let Some(reset) =
                            step.reset_counters.iter().find(|reset| reset.buffer == b)
                        {
                            initial[slot] = reset.count;
                        }
                    }
                    _ => return Err(fail("validated binding changed before execution")),
                }
            }
            let mut states = vec![None; 16];
            for (slot, value) in &samplers[step.shader] {
                states[*slot as usize] = Some(value.clone());
            }
            unsafe {
                context.CSSetShaderResources(0, Some(&srvs));
                context.CSSetConstantBuffers(0, Some(&constants));
                context.CSSetSamplers(0, Some(&states));
                context.CSSetUnorderedAccessViews(
                    0,
                    8,
                    Some(uavs.as_ptr()),
                    Some(initial.as_ptr()),
                );
                context.CSSetShader(&shaders[step.shader], None);
                context.Dispatch(step.groups[0], step.groups[1], step.groups[2]);
                context.ClearState();
            }
            for copy in &step.counter_copies {
                let view = buffers[copy.source]
                    .uav
                    .as_ref()
                    .ok_or_else(|| fail("validated counter UAV is missing"))?;
                unsafe {
                    context.CopyStructureCount(
                        &buffers[copy.destination].buffer,
                        copy.byte_offset,
                        view,
                    );
                }
            }
            let mut snapshot = ComputeCapture {
                step: index,
                buffers: Vec::new(),
            };
            for (buffer_index, (spec, gpu)) in plan.buffers.iter().zip(&buffers).enumerate() {
                let Some(staging) = &gpu.readback else {
                    continue;
                };
                unsafe {
                    context.CopyResource(staging, &gpu.buffer);
                }
                let bytes = read(&context, staging, spec.bytes.len())?;
                let value = if let (Some(copy), Some(staging), Some(view)) =
                    (&gpu.counter_copy, &gpu.counter_readback, &gpu.uav)
                {
                    unsafe {
                        context.CopyStructureCount(copy, 0, view);
                        context.CopyResource(staging, copy);
                    }
                    let bytes = read(&context, staging, 4)?;
                    Some(u32::from_le_bytes(
                        bytes
                            .try_into()
                            .map_err(|_| fail("counter readback width"))?,
                    ))
                } else {
                    None
                };
                snapshot.buffers.push(BufferCapture {
                    buffer: buffer_index,
                    bytes,
                    counter: value,
                });
            }
            captures.push(snapshot);
        }
        Ok(ComputeResult {
            backend: "D3D11 WARP",
            feature_level: level.0 as u32,
            admission,
            captures,
        })
    }
}
