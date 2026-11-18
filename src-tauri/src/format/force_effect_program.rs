//! Bounded software-worker HLSL generation for EXVS Mod Project's OB adapters.
//! kjjkjjzyayufqza's in-tree work retains AGENTS.md and LICENSE.
//! Source-reference programs do not establish physical PSV or full-effect parity.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ProgramStage {
    Vertex,
    Pixel,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ProgramOptimization {
    Disabled,
    Level1,
    Level2,
    Level3,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ProgramOptions {
    pub optimization: ProgramOptimization,
    pub debug: bool,
    pub ieee_strict: bool,
}
impl ProgramOptions {
    pub fn flags(self) -> u32 {
        1 << 11
            | if self.debug { 1 } else { 0 }
            | if self.ieee_strict { 1 << 13 } else { 0 }
            | match self.optimization {
                ProgramOptimization::Disabled => (1 << 2) | (1 << 14),
                ProgramOptimization::Level1 => 0,
                ProgramOptimization::Level2 => (1 << 14) | (1 << 15),
                ProgramOptimization::Level3 => 1 << 15,
            }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProgramRequest {
    pub source: String,
    pub entry: String,
    pub stage: ProgramStage,
    pub options: ProgramOptions,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompilerIdentity {
    pub path: std::path::PathBuf,
    pub sha256: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct CompiledProgram {
    pub bytecode: Vec<u8>,
    pub diagnostics: String,
    pub diagnostics_truncated: bool,
    pub flags: u32,
    pub compiler: CompilerIdentity,
    pub worker_nonce: String,
}

pub fn validate_program_request(request: &ProgramRequest) -> Result<(), String> {
    if request.source.is_empty()
        || request.source.len() > 65536
        || !request.source.is_ascii()
        || request.source.bytes().any(|c| c == 0 || c == b'#')
    {
        return Err(
            "Program source requires1..65536 ASCII bytes without NUL/preprocessor directives"
                .into(),
        );
    }
    if request.entry.is_empty()
        || request.entry.len() > 64
        || !request
            .entry
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        || request.entry.as_bytes()[0].is_ascii_digit()
    {
        return Err("Program entry requires a bounded HLSL identifier".into());
    }
    Ok(())
}

/// Compiler execution is admitted only after the shared worker release and actual
/// Job limits. A caller cannot turn this into an unsupervised main-process compiler.
pub fn compile_sm5_program(request: &ProgramRequest) -> Result<CompiledProgram, String> {
    validate_program_request(request)?;
    #[cfg(windows)]
    {
        native::compile(request)
    }
    #[cfg(not(windows))]
    {
        Err("SM5 compiler requires a supervised Windows worker".into())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum U8RoundPolicy {
    /// Explicit software reference. Cached GLSL450 Round does not settle ties.
    NearestEvenReference,
    /// Explicit alternate software reference; never asserted as physical parity.
    HalfUpReference,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceUnlitU8Config {
    pub color_scale: [f32; 4],
    pub rounding: U8RoundPolicy,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceUnlitU8Program {
    pub request: ProgramRequest,
    pub constant_bytes: Vec<u8>,
    pub reference_boundary: String,
}

/// Program4's admitted unlit arithmetic: ordered ColorScale*COLOR*texture,
/// clamp and quantize to U8 before the independently supplied RGB blend state.
/// No alpha-test, texture/sampler defaults, native installation or target routing
/// are inferred. C10/MSAA/sRGB and unspecified half-ties remain caller obligations.
pub fn generate_source_unlit_u8(
    config: &SourceUnlitU8Config,
) -> Result<SourceUnlitU8Program, String> {
    if !config.color_scale.iter().all(|v| v.is_finite()) {
        return Err("ColorScale requires finite components".into());
    }
    let round = match config.rounding {
        U8RoundPolicy::NearestEvenReference => "round(scaled_u8)",
        U8RoundPolicy::HalfUpReference => {
            "floor(scaled_u8) + step(0.5, scaled_u8 - floor(scaled_u8))"
        }
    };
    let source=format!("cbuffer SourceColorScale : register(b0) {{ float4 source_color_scale; }};\nTexture2D<float4> source_texture : register(t0);\nSamplerState source_sampler : register(s0);\nstruct Input {{ float4 position : SV_POSITION; float4 color : TEXCOORD0; float4 uv : TEXCOORD1; }};\nfloat4 main(Input input) : SV_TARGET {{\n precise float4 first_product = source_color_scale * input.color;\n precise float4 sampled = source_texture.Sample(source_sampler, input.uv.xy);\n precise float4 source_product = first_product * sampled;\n precise float4 bounded = clamp(source_product, 0.0, 1.0);\n precise float4 scaled_u8 = bounded * 255.0;\n precise float4 rounded_u8 = {round};\n return rounded_u8 / 255.0;\n}}\n");
    let request = ProgramRequest {
        source,
        entry: "main".into(),
        stage: ProgramStage::Pixel,
        options: ProgramOptions {
            optimization: ProgramOptimization::Disabled,
            debug: false,
            ieee_strict: true,
        },
    };
    validate_program_request(&request)?;
    Ok(SourceUnlitU8Program{request,constant_bytes:config.color_scale.iter().flat_map(|v|v.to_le_bytes()).collect(),reference_boundary:"Emulator-derived U8 reference with explicit tie policy; not physical PSV/C10/MSAA/active-target or complete Force parity".into()})
}

#[cfg(windows)]
mod native {
    use super::super::force_dxbc::{parse_dxbc, DxbcStage};
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{
        ffi::{c_void, CString},
        fs::File,
        io::Read,
        path::PathBuf,
    };
    use windows::{core::Interface, Win32::Graphics::Direct3D::ID3DBlob};
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        fn LoadLibraryExW(path: *const u16, file: isize, flags: u32) -> isize;
        fn GetProcAddress(module: isize, name: *const u8) -> *mut c_void;
        fn GetModuleFileNameW(module: isize, path: *mut u16, size: u32) -> u32;
        fn FreeLibrary(module: isize) -> i32;
    }
    struct Module(isize);
    impl Drop for Module {
        fn drop(&mut self) {
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }
    type Compile = unsafe extern "system" fn(
        *const c_void,
        usize,
        *const u8,
        *const c_void,
        *mut c_void,
        *const u8,
        *const u8,
        u32,
        u32,
        *mut *mut c_void,
        *mut *mut c_void,
    ) -> i32;
    fn file_sha(path: &std::path::Path) -> Result<String, String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() > 64 * 1024 * 1024 {
            return Err("Compiler DLL exceeds64MiB".into());
        }
        let mut hash = Sha256::new();
        let mut block = [0; 65536];
        loop {
            let n = file.read(&mut block).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hash.update(&block[..n]);
        }
        Ok(format!("{:x}", hash.finalize()))
    }
    pub(super) fn compile(r: &ProgramRequest) -> Result<CompiledProgram, String> {
        let nonce = super::super::force_software_worker::await_software_worker_release()?;
        let job = super::super::force_software_worker::inspect_software_worker_job()?;
        if job.process_memory_limit_bytes != 512 * 1024 * 1024
            || job.active_process_limit != 1
            || !job.kill_on_job_close
        {
            return Err("Compiler requires the shared bounded owned-worker Job".into());
        }
        let mut path = vec![0u16; 32768];
        let n = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32) } as usize;
        if n == 0 || n >= path.len() {
            return Err("System directory unavailable".into());
        }
        let dll = PathBuf::from(String::from_utf16(&path[..n]).map_err(|e| e.to_string())?)
            .join("d3dcompiler_47.dll");
        let wide: Vec<_> = dll
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain([0])
            .collect();
        let module = Module(unsafe { LoadLibraryExW(wide.as_ptr(), 0, 0x800) });
        if module.0 == 0 {
            return Err("System32 d3dcompiler_47.dll unavailable".into());
        }
        let n =
            unsafe { GetModuleFileNameW(module.0, path.as_mut_ptr(), path.len() as u32) } as usize;
        if n == 0 || n >= path.len() {
            return Err("Loaded compiler identity unavailable".into());
        }
        let loaded = PathBuf::from(String::from_utf16(&path[..n]).map_err(|e| e.to_string())?);
        let identity = CompilerIdentity {
            sha256: file_sha(&loaded)?,
            path: loaded,
        };
        let address = unsafe { GetProcAddress(module.0, b"D3DCompile\0".as_ptr()) };
        if address.is_null() {
            return Err("D3DCompile export absent".into());
        }
        let compile: Compile = unsafe { std::mem::transmute(address) };
        let entry = CString::new(r.entry.as_bytes()).map_err(|e| e.to_string())?;
        let target = match r.stage {
            ProgramStage::Vertex => b"vs_5_0\0",
            ProgramStage::Pixel => b"ps_5_0\0",
        };
        let (mut code, mut errors) = (std::ptr::null_mut(), std::ptr::null_mut());
        let status = unsafe {
            compile(
                r.source.as_ptr().cast(),
                r.source.len(),
                b"in-memory-reference.hlsl\0".as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                entry.as_ptr().cast(),
                target.as_ptr(),
                r.options.flags(),
                0,
                &mut code,
                &mut errors,
            )
        };
        let diagnostics = if errors.is_null() {
            None
        } else {
            Some(unsafe { ID3DBlob::from_raw(errors) })
        };
        let code = if code.is_null() {
            None
        } else {
            Some(unsafe { ID3DBlob::from_raw(code) })
        };
        let (mut text, mut truncated) = (String::new(), false);
        if let Some(blob) = &diagnostics {
            let size = unsafe { blob.GetBufferSize() };
            let count = size.min(16384);
            let ptr = unsafe { blob.GetBufferPointer() };
            if ptr.is_null() && count != 0 {
                return Err("Null diagnostic blob".into());
            }
            if count != 0 {
                text = String::from_utf8_lossy(unsafe {
                    std::slice::from_raw_parts(ptr.cast::<u8>(), count)
                })
                .into_owned();
            }
            truncated = size > count;
        }
        if status < 0 {
            return Err(format!(
                "D3DCompile HRESULT0x{:08X}: {}{}",
                status as u32,
                text,
                if truncated {
                    " [diagnostics truncated]"
                } else {
                    ""
                }
            ));
        }
        let blob = code.ok_or("Compiler returned no bytecode")?;
        let size = unsafe { blob.GetBufferSize() };
        let ptr = unsafe { blob.GetBufferPointer() };
        if size == 0 || size > 128 * 1024 || ptr.is_null() {
            return Err("Compiler bytecode pointer/size outside128KiB".into());
        }
        let bytes = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), size) }.to_vec();
        let reflection = parse_dxbc(&bytes)?;
        let stage = match r.stage {
            ProgramStage::Vertex => DxbcStage::Vertex,
            ProgramStage::Pixel => DxbcStage::Pixel,
        };
        if reflection.stage != stage || reflection.major != 5 || reflection.minor != 0 {
            return Err("Compiled DXBC stage/profile differs".into());
        }
        if file_sha(&identity.path)? != identity.sha256 {
            return Err("Compiler DLL changed during compilation".into());
        }
        Ok(CompiledProgram {
            bytecode: bytes,
            diagnostics: text,
            diagnostics_truncated: truncated,
            flags: r.options.flags(),
            compiler: identity,
            worker_nonce: nonce,
        })
    }
}
