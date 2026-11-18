//! Original canonical OB shader oracle for the in-repository Force format work.
//! Game shader bytes remain in private local-note fixtures and are never embedded.
#![cfg(windows)]

use app_lib::format::force_effect_compute::*;
use app_lib::format::force_software_worker::{
    await_software_worker_release, supervise_software_worker, SoftwareWorkerCommand,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex, Once,
    },
    time::{SystemTime, UNIX_EPOCH},
};

const NULL_SHA: &str = "46d951e19a2a781ea1482a9424179fce5ff42c0f2dacc4898e1d2be7dffb9afc";
const ASM_SHA: &str = "a50a18d13d0e5da0cfbd610ac41849c9c90cd3e566b92fbc8999f435e6b1b0b3";
const ARCHIVE_SHA: &str = "1daf9f8b744c67cbac55025a3214affd36608554cacb54ea3455b53176aa33d7";
const MEMBER_SHA: &str = "86fd7d14f634e13c5e0b45fc12d07cf8bb19520d78dddf0b0f22652a10b63262";
const NULL_OFFSET: usize = 0x24f50;
const NULL_BYTES: usize = 35_732;
const MODEL_SHA: &str = "2c9b9f8c52a43164b655753a787304004eb90d2919d1904f43581602c42831b2";
const ROWS: usize = 2;
const ENV: usize = 0;
const SHARED: usize = 1;
const FIELD: usize = 2;
const USED: usize = 3;
const COUNTERS: usize = 4;
const ELEMENT: usize = 5;
const CPU_PARENT: usize = 6;
const MESH: usize = 7;
const OBJECT: usize = 8;
const MATRIX: usize = 9;
const SPAWN: usize = 10;
const FREE: usize = 11;
const NEXT: usize = 12;
const GPU_PARENT: usize = 13;
const MAX_REQUEST: u64 = 8 * 1024 * 1024;
static SERIAL: AtomicU64 = AtomicU64::new(0);
static CPU_GATE: Once = Once::new();
static WARP_SUPERVISOR: Mutex<()> = Mutex::new(());

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}
fn evidence() -> PathBuf {
    std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("local-note/force-nz999-port/evidence"))
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn file_sha(path: &Path) -> String {
    let mut file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut digest = Sha256::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let size = file.read(&mut chunk).unwrap();
        if size == 0 {
            break;
        }
        digest.update(&chunk[..size]);
    }
    format!("{:x}", digest.finalize())
}
fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn put_f32(bytes: &mut [u8], at: usize, value: f32) {
    put_u32(bytes, at, value.to_bits());
}
fn get_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
fn floats(bytes: &mut [u8], at: usize, values: &[f32]) {
    for (i, value) in values.iter().enumerate() {
        put_f32(bytes, at + i * 4, *value);
    }
}
fn identity(bytes: &mut [u8], at: usize) {
    for lane in 0..16 {
        put_f32(bytes, at + lane * 4, if lane % 5 == 0 { 1.0 } else { 0.0 });
    }
}
fn constant_key(bytes: &mut [u8], at: usize, value: f32) {
    put_u32(bytes, at, 1);
    put_f32(bytes, at + 4, value);
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct FileIdentity {
    path: PathBuf,
    sha256: String,
}
#[derive(Clone)]
struct Fixture {
    shader: Vec<u8>,
    files: Vec<FileIdentity>,
    oracle: Value,
}
fn fixtures() -> Option<Fixture> {
    let paths = [
        root().join("local-note/olea-research/ob/efx_hlsl/efxKineticParticleNull3rd.bin"),
        root().join("local-note/olea-research/ob/efx_asm/efxKineticParticleNull3rd.asm"),
        PathBuf::from("E:/OBHK0.3_v27/data/x64/dplcache_release/0xA9CF7488.fhm2d"),
        root().join("tmp/force-v27-shader-identity/0xA9CF7488-verified/0.nushdb"),
        root().join("local-note/force-nz999-port/evidence/shader-compute-null-oracle.json"),
        root().join("local-note/force-nz999-port/evidence/shader-v27-asset-identity.json"),
    ];
    if let Some(path) = paths.iter().find(|path| !path.is_file()) {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "required original fixture missing: {}",
            path.display()
        );
        eprintln!("SKIP original shader fixture missing: {}", path.display());
        return None;
    }
    let expected = [NULL_SHA, ASM_SHA, ARCHIVE_SHA, MEMBER_SHA];
    let mut files = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        let actual = file_sha(path);
        if i < expected.len() {
            assert_eq!(actual, expected[i], "fixture identity: {}", path.display());
        }
        files.push(FileIdentity {
            path: path.clone(),
            sha256: actual,
        });
    }
    let shader = fs::read(&paths[0]).unwrap();
    assert_eq!(shader.len(), NULL_BYTES);
    let member = fs::read(&paths[3]).unwrap();
    assert_eq!(
        &member[NULL_OFFSET..NULL_OFFSET + NULL_BYTES],
        shader.as_slice()
    );
    let oracle: Value = serde_json::from_slice(&fs::read(&paths[4]).unwrap()).unwrap();
    assert_eq!(oracle["shader_sha256"], NULL_SHA);
    assert_eq!(oracle["assembly_sha256"], ASM_SHA);
    // include_bytes records the sources incorporated into this test binary.
    let sources = [
        (
            root().join("src-tauri/src/format/force_software_worker.rs"),
            include_bytes!("../src/format/force_software_worker.rs").as_slice(),
        ),
        (
            root().join("src-tauri/src/format/force_effect_compute.rs"),
            include_bytes!("../src/format/force_effect_compute.rs").as_slice(),
        ),
        (
            root().join("src-tauri/tests/force_effect_compute_test.rs"),
            include_bytes!("force_effect_compute_test.rs").as_slice(),
        ),
    ];
    for (path, compiled) in sources {
        let compiled_hash = sha(compiled);
        assert_eq!(
            file_sha(&path),
            compiled_hash,
            "source changed after compilation: {}",
            path.display()
        );
        files.push(FileIdentity {
            path,
            sha256: compiled_hash,
        });
    }
    Some(Fixture {
        shader,
        files,
        oracle,
    })
}

fn model_fixtures() -> Option<Fixture> {
    let mut fixture = fixtures()?;
    let identity: Value = serde_json::from_slice(
        &fs::read(evidence().join("shader-v27-asset-identity.json")).unwrap(),
    )
    .unwrap();
    let row = identity["compute_programs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "efxKineticParticleModel3rd")
        .unwrap();
    let oracle_path = evidence().join("shader-compute-model-oracle.json");
    let oracle: Value = serde_json::from_slice(&fs::read(&oracle_path).unwrap()).unwrap();
    assert_eq!(row["sha256"], MODEL_SHA);
    assert_eq!(oracle["shader_sha256"], MODEL_SHA);
    let shader_path = PathBuf::from(row["source_path"].as_str().unwrap());
    let shader = fs::read(&shader_path).unwrap();
    assert_eq!(sha(&shader), MODEL_SHA);
    assert_eq!(shader.len(), 38_748);
    let member_path = PathBuf::from(
        identity["members"][row["canonical_member_index"].as_u64().unwrap() as usize]
            ["extracted_path"]
            .as_str()
            .unwrap(),
    );
    let member = fs::read(&member_path).unwrap();
    assert_eq!(sha(&member), MEMBER_SHA);
    for offset in row["all_exact_member_offsets"].as_array().unwrap() {
        let at = offset.as_u64().unwrap() as usize;
        assert_eq!(&member[at..at + shader.len()], shader);
    }
    let asm_path = PathBuf::from(oracle["assembly_path"].as_str().unwrap());
    assert_eq!(file_sha(&asm_path), oracle["assembly_sha256"]);
    for path in [shader_path, asm_path, oracle_path] {
        fixture.files.push(FileIdentity {
            sha256: file_sha(&path),
            path,
        });
    }
    fixture.shader = shader;
    fixture.oracle = oracle;
    Some(fixture)
}

fn fixture_program(fixture: &mut Fixture, name: &str) -> Vec<u8> {
    let identity: Value = serde_json::from_slice(
        &fs::read(evidence().join("shader-v27-asset-identity.json")).unwrap(),
    )
    .unwrap();
    let row = identity["compute_programs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap();
    let path = PathBuf::from(row["source_path"].as_str().unwrap());
    let bytes = fs::read(&path).unwrap();
    assert_eq!(sha(&bytes), row["sha256"]);
    let member_row = &identity["members"][row["canonical_member_index"].as_u64().unwrap() as usize];
    let member = fs::read(member_row["extracted_path"].as_str().unwrap()).unwrap();
    assert_eq!(sha(&member), member_row["sha256"]);
    for offset in row["all_exact_member_offsets"].as_array().unwrap() {
        let at = offset.as_u64().unwrap() as usize;
        assert_eq!(&member[at..at + bytes.len()], bytes);
    }
    fixture.files.push(FileIdentity {
        sha256: sha(&bytes),
        path,
    });
    bytes
}

fn buffer(kind: BufferKind, bytes: usize) -> ComputeBuffer {
    ComputeBuffer {
        kind,
        bytes: vec![0; bytes],
        capture: true,
    }
}
fn structured(stride: u32) -> ComputeBuffer {
    buffer(
        BufferKind::Structured {
            stride,
            counter: CounterMode::None,
        },
        stride as usize * ROWS,
    )
}
fn append(stride: u32) -> ComputeBuffer {
    buffer(
        BufferKind::Structured {
            stride,
            counter: CounterMode::Append { initial_count: 0 },
        },
        stride as usize * 64,
    )
}
fn initial_object() -> Vec<u8> {
    let mut bytes = vec![0u8; 368 * ROWS];
    put_u32(&mut bytes, 12, 9); // skip child creation and parent-matrix reload.
    put_f32(&mut bytes, 16, 8.0);
    put_f32(&mut bytes, 20, 1.0); // base / randomized lifetime, not reciprocal lifetime.
    put_f32(&mut bytes, 24, 2.0);
    floats(&mut bytes, 80, &[1.0; 4]);
    floats(&mut bytes, 96, &[2.0, 4.0, 8.0, 1.0]);
    floats(&mut bytes, 112, &[1.0, 0.5, 0.25, 1.0]);
    floats(&mut bytes, 128, &[1.0; 4]);
    identity(&mut bytes, 208);
    identity(&mut bytes, 272);
    put_u32(&mut bytes, 336, 0);
    put_u32(&mut bytes, 340, 4096);
    put_u32(&mut bytes, 356, 0);
    bytes[368..].fill(0x5a); // inactive second row is a write-boundary canary.
    bytes
}
fn parent_bytes(stop_request: u32, gpu: bool) -> Vec<u8> {
    let mut bytes = vec![0; 96 * ROWS];
    identity(&mut bytes, 0);
    put_u32(&mut bytes, 64, stop_request);
    put_f32(&mut bytes, 68, 1.0);
    put_u32(&mut bytes, 72, if gpu { 5 } else { 0 });
    bytes[96..].fill(0x3c);
    bytes
}
fn null_plan(shader: &[u8], active: bool) -> ComputePlan {
    let mut buffers = vec![
        buffer(BufferKind::Constant, 272),
        buffer(BufferKind::Constant, 16),
        buffer(BufferKind::Constant, 368),
        structured(4),
        buffer(BufferKind::TypedU32, 16),
        structured(880),
        structured(96),
        structured(72),
        structured(368),
        structured(64),
        append(64),
        append(4),
        append(4),
        structured(96),
    ];
    identity(&mut buffers[ENV].bytes, 0);
    identity(&mut buffers[ENV].bytes, 64);
    identity(&mut buffers[ENV].bytes, 128);
    floats(&mut buffers[ENV].bytes, 208, &[1.0; 4]);
    put_f32(&mut buffers[SHARED].bytes, 4, 1.0);
    put_f32(&mut buffers[SHARED].bytes, 12, 1.0);
    put_u32(&mut buffers[USED].bytes, 4, 1);
    put_u32(&mut buffers[COUNTERS].bytes, 4, u32::from(active));
    let element = &mut buffers[ELEMENT].bytes;
    put_f32(element, 44, 8.0);
    for offset in [136, 144, 152] {
        constant_key(element, offset, 0.0);
    }
    for (offset, value) in [
        (160, 2.0),
        (168, 4.0),
        (176, 8.0),
        (184, 1.0),
        (192, 0.5),
        (200, 0.25),
        (208, 1.0),
    ] {
        constant_key(element, offset, value);
    }
    put_u32(element, 220, 1);
    put_u32(element, 360, 0x001f_0002);
    put_f32(element, 364, 4.0);
    put_u32(element, 428, u32::MAX);
    buffers[OBJECT].bytes = initial_object();
    buffers[CPU_PARENT].bytes = parent_bytes(1, false);
    buffers[GPU_PARENT].bytes = parent_bytes(0, true);
    floats(&mut buffers[MESH].bytes, 32, &[1.0; 4]);
    identity(&mut buffers[MATRIX].bytes, 0);
    buffers[MATRIX].bytes[64..].fill(0x6d);
    let mut bindings = vec![
        ComputeBinding {
            kind: BindingKind::Constant,
            slot: 0,
            resource: ResourceRef::Buffer(ENV),
        },
        ComputeBinding {
            kind: BindingKind::Constant,
            slot: 11,
            resource: ResourceRef::Buffer(SHARED),
        },
        ComputeBinding {
            kind: BindingKind::Constant,
            slot: 13,
            resource: ResourceRef::Buffer(FIELD),
        },
    ];
    for (slot, index) in [
        (0, USED),
        (1, COUNTERS),
        (12, ELEMENT),
        (14, CPU_PARENT),
        (16, MESH),
    ] {
        bindings.push(ComputeBinding {
            kind: BindingKind::Read,
            slot,
            resource: ResourceRef::Buffer(index),
        });
    }
    for (slot, index) in [(11, 0), (13, 1)] {
        bindings.push(ComputeBinding {
            kind: BindingKind::Read,
            slot,
            resource: ResourceRef::Texture(index),
        });
    }
    for (slot, index) in [
        (0, OBJECT),
        (1, MATRIX),
        (2, SPAWN),
        (3, FREE),
        (4, NEXT),
        (6, GPU_PARENT),
    ] {
        bindings.push(ComputeBinding {
            kind: BindingKind::Write,
            slot,
            resource: ResourceRef::Buffer(index),
        });
    }
    ComputePlan {
        buffers,
        textures: (0..2)
            .map(|_| ComputeTexture {
                width: 1,
                height: 1,
                format: TextureFormat::Rgba32Float,
                bytes: vec![0; 16],
            })
            .collect(),
        shaders: vec![ComputeShader {
            bytecode: shader.to_vec(),
            bindings,
            samplers: vec![ComputeSampler {
                slot: 7,
                filter: SamplerFilter::Point,
                address: SamplerAddress::Clamp,
            }],
        }],
        steps: vec![step()],
    }
}
fn step() -> ComputeStep {
    ComputeStep {
        shader: 0,
        groups: [1, 1, 1],
        updates: vec![],
        reset_counters: [SPAWN, FREE, NEXT]
            .into_iter()
            .map(|buffer| CounterReset { buffer, count: 0 })
            .collect(),
        counter_copies: vec![],
    }
}
fn active_plan(shader: &[u8]) -> ComputePlan {
    let mut plan = null_plan(shader, true);
    plan.steps = (0..5).map(|_| step()).collect();
    for stop_request in [0, 2] {
        let mut control = step();
        control.updates = vec![
            BufferUpdate {
                buffer: OBJECT,
                bytes: initial_object(),
            },
            BufferUpdate {
                buffer: CPU_PARENT,
                bytes: parent_bytes(stop_request, false),
            },
            BufferUpdate {
                buffer: GPU_PARENT,
                bytes: parent_bytes(0, true),
            },
            BufferUpdate {
                buffer: MATRIX,
                bytes: plan.buffers[MATRIX].bytes.clone(),
            },
        ];
        plan.steps.push(control);
    }
    plan
}

fn model_object() -> Vec<u8> {
    let mut bytes = vec![0; 640 * ROWS];
    put_u32(&mut bytes, 12, 9);
    put_f32(&mut bytes, 16, 8.0);
    put_f32(&mut bytes, 20, 1.0);
    put_f32(&mut bytes, 24, 2.0);
    floats(&mut bytes, 176, &[1.0; 4]);
    floats(&mut bytes, 192, &[9.0, 9.0, 9.0, 1.0]);
    floats(&mut bytes, 208, &[0.125; 4]);
    floats(&mut bytes, 224, &[1.0; 4]);
    identity(&mut bytes, 320);
    identity(&mut bytes, 384);
    for lane in 0..4 {
        floats(&mut bytes, 576 + lane * 16, &[0.0, 0.0, 1.0, 1.0]);
    }
    bytes[640..].fill(0x5a);
    bytes
}

fn model_step() -> ComputeStep {
    let mut value = step();
    value.reset_counters = [FREE, NEXT]
        .into_iter()
        .map(|buffer| CounterReset { buffer, count: 0 })
        .collect();
    value
}

fn model_plan(shader: &[u8], active: bool) -> ComputePlan {
    let mut plan = null_plan(shader, active);
    plan.buffers[OBJECT] = structured(640);
    plan.buffers[OBJECT].bytes = model_object();
    // Model has group information at u4 rather than Null's spawn append stream.
    plan.buffers[SPAWN] = structured(96);
    put_u32(&mut plan.buffers[SPAWN].bytes, 4, 5);
    plan.buffers[SPAWN].bytes[96..].fill(0x71);
    plan.buffers[CPU_PARENT].bytes = parent_bytes(0, false);
    floats(&mut plan.buffers[ELEMENT].bytes, 240, &[1.0; 4]);
    for offset in [336, 340, 344, 348] {
        put_u32(&mut plan.buffers[ELEMENT].bytes, offset, u32::MAX);
    }
    let texture_parameters = plan.buffers.len();
    plan.buffers.push(structured(184));
    plan.shaders[0].bindings.push(ComputeBinding {
        kind: BindingKind::Read,
        slot: 15,
        resource: ResourceRef::Buffer(texture_parameters),
    });
    for binding in &mut plan.shaders[0].bindings {
        if binding.kind == BindingKind::Write {
            binding.resource = match binding.slot {
                2 => ResourceRef::Buffer(FREE),
                3 => ResourceRef::Buffer(NEXT),
                4 => ResourceRef::Buffer(SPAWN),
                _ => binding.resource,
            };
        }
    }
    plan.steps = vec![model_step()];
    plan
}

fn cpu_gate(valid: &ComputePlan) {
    CPU_GATE.call_once(|| {
        let admission = validate_compute_plan(valid).unwrap();
        assert_eq!(admission.dispatched_threads, 64);
        assert!(admission.accounted_bytes < 1024 * 1024);
        let reject = |plan: &ComputePlan, case: &str| {
            assert!(
                validate_compute_plan(plan).is_err(),
                "invalid {case} plan was admitted before device creation"
            );
        };
        let mut plan = valid.clone();
        plan.shaders[0].bindings.pop();
        reject(&plan, "binding");
        let mut plan = valid.clone();
        plan.shaders[0].samplers.clear();
        reject(&plan, "sampler");
        let mut plan = valid.clone();
        plan.buffers[OBJECT].kind = BufferKind::Structured {
            stride: 184,
            counter: CounterMode::None,
        };
        reject(&plan, "stride");
        let mut plan = valid.clone();
        plan.buffers[ENV].bytes.resize(256, 0);
        reject(&plan, "constant");
        let mut plan = valid.clone();
        plan.textures[0].format = TextureFormat::R32Uint;
        plan.textures[0].bytes.resize(4, 0);
        reject(&plan, "texture");
        let mut plan = valid.clone();
        let duplicate = plan.shaders[0].bindings[0].clone();
        plan.shaders[0].bindings.push(duplicate);
        reject(&plan, "duplicate binding");
        let mut plan = valid.clone();
        let duplicate = plan.shaders[0].samplers[0].clone();
        plan.shaders[0].samplers.push(duplicate);
        reject(&plan, "duplicate sampler");
        let mut plan = valid.clone();
        plan.shaders[0]
            .bindings
            .iter_mut()
            .find(|binding| binding.kind == BindingKind::Read && binding.slot == 0)
            .unwrap()
            .resource = ResourceRef::Buffer(OBJECT);
        reject(&plan, "SRV/UAV alias");
        let mut plan = valid.clone();
        plan.buffers[COUNTERS].kind = BufferKind::Structured {
            stride: 4,
            counter: CounterMode::None,
        };
        reject(&plan, "typed R32_UINT resource");
        let mut plan = valid.clone();
        plan.steps[0].groups = [1025, 1, 1];
        reject(&plan, "thread");
        let mut plan = valid.clone();
        plan.steps[0].reset_counters[0].count = 65;
        reject(&plan, "counter");
        let mut plan = valid.clone();
        plan.steps[0].reset_counters.push(CounterReset {
            buffer: OBJECT,
            count: 0,
        });
        reject(&plan, "counter");
        let mut plan = valid.clone();
        plan.buffers[OBJECT].bytes.resize(368 * 46_000, 0);
        reject(&plan, "64 MiB");
        let mut plan = valid.clone();
        plan.buffers[OBJECT].bytes.resize(368 * 2048, 0);
        plan.steps = (0..128).map(|_| step()).collect();
        reject(&plan, "64 MiB");
        let mut plan = valid.clone();
        plan.steps[0].updates.push(BufferUpdate {
            buffer: OBJECT,
            bytes: vec![0; 4],
        });
        reject(&plan, "update");
        let mut plan = valid.clone();
        plan.shaders[0].bytecode[0] = 0;
        reject(&plan, "DXBC");
        let copy = CounterCopy {
            source: NEXT,
            destination: COUNTERS,
            byte_offset: 8,
        };
        let mut plan = valid.clone();
        plan.steps[0].counter_copies = vec![copy.clone()];
        assert!(validate_compute_plan(&plan).is_ok());
        plan.steps[0].counter_copies[0].source = OBJECT;
        reject(&plan, "non-counter copy source");
        plan.steps[0].counter_copies = vec![CounterCopy {
            destination: ENV,
            ..copy.clone()
        }];
        reject(&plan, "constant destination");
        plan.steps[0].counter_copies = vec![CounterCopy {
            byte_offset: 3,
            ..copy.clone()
        }];
        reject(&plan, "unaligned count copy");
        plan.steps[0].counter_copies = vec![CounterCopy {
            byte_offset: u32::MAX - 3,
            ..copy.clone()
        }];
        reject(&plan, "wrapping count copy");
        plan.steps[0].counter_copies = vec![copy.clone(), copy.clone()];
        reject(&plan, "duplicate count copy destination");
        plan.steps[0].counter_copies = vec![CounterCopy {
            source: plan.buffers.len(),
            ..copy
        }];
        reject(&plan, "missing count copy source");
    });
}
#[test]
fn original_null_admission_rejects_invalid_binding_budget_and_amplification() {
    let Some(fixture) = fixtures() else {
        return;
    };
    cpu_gate(&null_plan(&fixture.shader, false));
}

#[derive(Serialize, Deserialize)]
struct WorkerRequest {
    nonce: String,
    case_name: String,
    parent_pid: u32,
    worker_exe_sha256: String,
    plan_sha256: String,
    shader_sha256: String,
    program_sha256: Vec<String>,
    files: Vec<FileIdentity>,
    plan: ComputePlan,
}
fn write_new(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}
fn supervised(plan: &ComputePlan, fixture: &Fixture, case_name: &str) -> Value {
    // Even the default parallel test harness must finish CPU-only rejection gates
    // before creating a device, and may supervise only one WARP worker at a time.
    let _serial = WARP_SUPERVISOR.lock().unwrap();
    if !CPU_GATE.is_completed() {
        let original_null = fixtures().expect("original Null CPU admission fixture is required");
        cpu_gate(&null_plan(&original_null.shader, false));
    }
    let admission = validate_compute_plan(plan).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let nonce = format!(
        "{}-{now}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    );
    let directory = evidence().join(format!("shader-compute-{case_name}-{nonce}"));
    fs::create_dir_all(directory.parent().unwrap()).unwrap();
    fs::create_dir(&directory).unwrap();
    let request_path = directory.join("request.json");
    let output_path = directory.join("worker-result.json");
    let exe = std::env::current_exe().unwrap();
    let request = WorkerRequest {
        nonce: nonce.clone(),
        case_name: case_name.into(),
        parent_pid: std::process::id(),
        worker_exe_sha256: file_sha(&exe),
        plan_sha256: sha(&serde_json::to_vec(plan).unwrap()),
        shader_sha256: sha(&fixture.shader),
        program_sha256: plan
            .shaders
            .iter()
            .map(|shader| sha(&shader.bytecode))
            .collect(),
        files: fixture.files.clone(),
        plan: plan.clone(),
    };
    let bytes = serde_json::to_vec(&request).unwrap();
    assert!(bytes.len() as u64 <= MAX_REQUEST);
    write_new(&request_path, &bytes);
    let process_receipt = supervise_software_worker(
        SoftwareWorkerCommand {
            executable: exe.clone(),
            arguments: [
                "--ignored",
                "--exact",
                "software_compute_worker",
                "--nocapture",
                "--test-threads=1",
            ]
            .into_iter()
            .map(Into::into)
            .collect(),
            environment: vec![
                (
                    "FORCE_COMPUTE_WORKER_INPUT".into(),
                    request_path.clone().into_os_string(),
                ),
                (
                    "FORCE_COMPUTE_WORKER_OUTPUT".into(),
                    output_path.clone().into_os_string(),
                ),
                ("FORCE_COMPUTE_WORKER_NONCE".into(), nonce.clone().into()),
            ],
        },
        &directory,
        &nonce,
    )
    .unwrap();
    assert!(process_receipt.release_after_job_assignment);
    let result: Value = serde_json::from_slice(&fs::read(&output_path).unwrap()).unwrap();
    assert_eq!(result["nonce"], nonce);
    assert_eq!(result["request_sha256"], sha(&bytes));
    assert_eq!(result["plan_sha256"], request.plan_sha256);
    assert_eq!(result["worker_exe_sha256"], request.worker_exe_sha256);
    assert_eq!(file_sha(&exe), request.worker_exe_sha256);
    assert_eq!(result["shader_sha256"], request.shader_sha256);
    assert_eq!(
        result["program_sha256"],
        serde_json::to_value(&request.program_sha256).unwrap()
    );
    assert!(
        result["error"].is_null(),
        "worker error: {}; evidence {}",
        result["error"],
        directory.display()
    );
    assert_eq!(result["result"]["backend"], "D3D11 WARP");
    assert_eq!(result["result"]["feature_level"], 0xb000);
    assert_eq!(
        result["result"]["admission"],
        serde_json::to_value(admission).unwrap()
    );
    assert_eq!(
        result["result"]["captures"].as_array().unwrap().len(),
        plan.steps.len()
    );
    eprintln!("original shader WARP evidence: {}", directory.display());
    result["result"].clone()
}

#[test]
#[ignore = "invoked only by the supervised parent with a fresh private request"]
fn software_compute_worker() {
    let released_nonce = await_software_worker_release().unwrap();
    let input =
        PathBuf::from(std::env::var_os("FORCE_COMPUTE_WORKER_INPUT").expect("worker input"));
    let output =
        PathBuf::from(std::env::var_os("FORCE_COMPUTE_WORKER_OUTPUT").expect("worker output"));
    let nonce = std::env::var("FORCE_COMPUTE_WORKER_NONCE").expect("worker nonce");
    assert_eq!(input.parent(), output.parent());
    assert_ne!(input, output);
    let mut bytes = Vec::new();
    File::open(&input)
        .unwrap()
        .take(MAX_REQUEST + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() as u64 <= MAX_REQUEST);
    let request: WorkerRequest = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(request.nonce, nonce);
    assert_eq!(request.nonce, released_nonce);
    assert_ne!(request.parent_pid, std::process::id());
    let exe_sha = file_sha(&std::env::current_exe().unwrap());
    assert_eq!(request.worker_exe_sha256, exe_sha);
    let plan_sha = sha(&serde_json::to_vec(&request.plan).unwrap());
    assert_eq!(request.plan_sha256, plan_sha);
    assert!(!request.plan.shaders.is_empty() && request.plan.shaders.len() <= 8);
    assert_eq!(
        sha(&request.plan.shaders[0].bytecode),
        request.shader_sha256
    );
    assert_eq!(request.program_sha256.len(), request.plan.shaders.len());
    for (program, expected) in request.plan.shaders.iter().zip(&request.program_sha256) {
        assert_eq!(sha(&program.bytecode), *expected);
        assert!(
            request.files.iter().any(|file| file.sha256 == *expected),
            "every shader must have an attested source file"
        );
    }
    for source in &request.files {
        assert_eq!(
            file_sha(&source.path),
            source.sha256,
            "worker source identity"
        );
    }
    let execution = run_software_compute(&request.plan);
    let (result, error) = match execution {
        Ok(value) => (serde_json::to_value(value).unwrap(), Value::Null),
        Err(error) => (Value::Null, Value::String(error)),
    };
    let envelope = json!({"schema":"force-original-compute-worker-v1","nonce":nonce,
        "case_name":request.case_name,"worker_pid":std::process::id(),"parent_pid":request.parent_pid,
        "request_sha256":sha(&bytes),"plan_sha256":plan_sha,"worker_exe_sha256":exe_sha,
        "shader_sha256":request.shader_sha256,"program_sha256":request.program_sha256,"source_files":request.files,"result":result,"error":error});
    write_new(&output, &serde_json::to_vec(&envelope).unwrap());
    assert!(envelope["error"].is_null(), "{}", envelope["error"]);
}

fn capture(result: &Value, step: usize, buffer: usize) -> (Vec<u8>, Option<u64>) {
    let snapshot = &result["captures"][step];
    assert_eq!(snapshot["step"], step);
    let records = snapshot["buffers"].as_array().unwrap();
    let matches: Vec<_> = records
        .iter()
        .filter(|record| record["buffer"].as_u64() == Some(buffer as u64))
        .collect();
    assert_eq!(matches.len(), 1);
    (
        serde_json::from_value(matches[0]["bytes"].clone()).unwrap(),
        matches[0]["counter"].as_u64(),
    )
}
fn exact_f32(bytes: &[u8], offset: usize, expected: f32, label: &str) {
    assert_eq!(
        get_u32(bytes, offset),
        expected.to_bits(),
        "{label} at byte {offset}"
    );
}

#[test]
fn original_null_zero_used_count_warp() {
    let Some(fixture) = fixtures() else {
        return;
    };
    let plan = null_plan(&fixture.shader, false);
    let result = supervised(&plan, &fixture, "null-zero-used");
    assert_eq!(result["admission"]["dispatched_threads"], 64);
    for (index, initial) in plan.buffers.iter().enumerate() {
        let (actual, counter) = capture(&result, 0, index);
        assert_eq!(
            actual, initial.bytes,
            "zero-used guard changed buffer {index}"
        );
        assert_eq!(
            counter,
            if [SPAWN, FREE, NEXT].contains(&index) {
                Some(0)
            } else {
                None
            }
        );
    }
}

#[test]
fn original_model_zero_used_count_warp() {
    let Some(fixture) = model_fixtures() else {
        return;
    };
    let plan = model_plan(&fixture.shader, false);
    let result = supervised(&plan, &fixture, "model-zero-used");
    assert_eq!(result["admission"]["dispatched_threads"], 64);
    for (index, initial) in plan.buffers.iter().enumerate() {
        let (actual, counter) = capture(&result, 0, index);
        assert_eq!(
            actual, initial.bytes,
            "Model zero-used changed buffer {index}"
        );
        assert_eq!(
            counter,
            if [FREE, NEXT].contains(&index) {
                Some(0)
            } else {
                None
            }
        );
    }
}

fn assert_model_vector(bytes: &[u8], offset: usize, expected: &[f32], label: &str) {
    for (lane, value) in expected.iter().enumerate() {
        exact_f32(bytes, offset + lane * 4, *value, label);
    }
}

#[test]
fn original_model_properties_matrix_wrap_and_hard_stop_warp() {
    let Some(fixture) = model_fixtures() else {
        return;
    };
    let mut plan = model_plan(&fixture.shader, true);
    let mut rotated = model_object();
    let theta = f32::from_bits(fixture.oracle["source_angle_word"].as_u64().unwrap() as u32);
    floats(&mut rotated, 144, &[0.0, 0.0, theta, 0.0]);
    floats(&mut rotated, 160, &[3.0, -5.0, 7.0, 0.0]);
    let mut wrapped = model_object();
    put_f32(&mut wrapped, 16, 4.0);
    put_f32(&mut wrapped, 24, 4.0);
    let mut wrap_element = plan.buffers[ELEMENT].bytes.clone();
    put_f32(&mut wrap_element, 44, 4.0);
    put_u32(&mut wrap_element, 64, 1);
    plan.steps = vec![model_step(), model_step(), model_step(), model_step()];
    plan.steps[1].updates.push(BufferUpdate {
        buffer: OBJECT,
        bytes: rotated,
    });
    plan.steps[2].updates = vec![
        BufferUpdate {
            buffer: OBJECT,
            bytes: wrapped,
        },
        BufferUpdate {
            buffer: ELEMENT,
            bytes: wrap_element,
        },
    ];
    plan.steps[3].updates = vec![
        BufferUpdate {
            buffer: OBJECT,
            bytes: model_object(),
        },
        BufferUpdate {
            buffer: ELEMENT,
            bytes: plan.buffers[ELEMENT].bytes.clone(),
        },
        BufferUpdate {
            buffer: CPU_PARENT,
            bytes: parent_bytes(2, false),
        },
    ];
    let result = supervised(&plan, &fixture, "model-properties-matrix-wrap-hard-stop");
    assert_eq!(result["admission"]["dispatched_threads"], 256);
    let diagonal = [
        2.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    for tick in 0..4 {
        let (object, _) = capture(&result, tick, OBJECT);
        let (matrix, _) = capture(&result, tick, MATRIX);
        assert_eq!(&object[640..], &plan.buffers[OBJECT].bytes[640..]);
        assert_eq!(&matrix[64..], &plan.buffers[MATRIX].bytes[64..]);
        let (groups, _) = capture(&result, tick, SPAWN);
        assert_eq!(&groups[96..], &plan.buffers[SPAWN].bytes[96..]);
        assert_eq!(get_u32(&groups, 4), if tick == 3 { 4 } else { 5 });
        assert_eq!(
            capture(&result, tick, GPU_PARENT).0,
            plan.buffers[GPU_PARENT].bytes
        );
        assert_eq!(capture(&result, tick, FREE).1, Some(u64::from(tick == 3)));
        assert_eq!(capture(&result, tick, NEXT).1, Some(u64::from(tick != 3)));
        let stream = capture(&result, tick, if tick == 3 { FREE } else { NEXT }).0;
        assert_eq!(get_u32(&stream, 0), 0);
        if tick == 3 {
            assert_eq!(get_u32(&object, 28), 3);
            assert_eq!(
                matrix,
                capture(&result, 2, MATRIX).0,
                "dead Model branch must not rebuild matrix"
            );
            assert_model_vector(
                &object,
                192,
                &[9.0, 9.0, 9.0, 1.0],
                "dead scale retains input",
            );
            continue;
        }
        assert_eq!(get_u32(&object, 28), 0);
        exact_f32(&object, 4, 0.0, "Model fade count");
        exact_f32(
            &object,
            24,
            if tick == 2 { 1.0 } else { 3.0 },
            "Model age/wrap",
        );
        assert_model_vector(&object, 192, &[2.0, 4.0, 8.0, 1.0], "Model constant scale");
        assert_model_vector(&object, 208, &[1.0, 0.5, 0.25, 1.0], "Model color");
        assert_model_vector(&object, 128, &[0.0, 0.0, 0.0, 1.0], "Model speed");
        assert_model_vector(
            &object,
            160,
            if tick == 1 {
                &[3.0, -5.0, 7.0, 1.0]
            } else {
                &[0.0, 0.0, 0.0, 1.0]
            },
            "Model position",
        );
        let expected: Vec<f32> = if tick == 1 {
            fixture.oracle["rotated_translated"]["matrix"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect()
        } else {
            diagonal.to_vec()
        };
        for (index, expected) in expected.iter().enumerate() {
            let actual = f32::from_bits(get_u32(&matrix, index * 4));
            let tolerance = if tick == 1 {
                fixture.oracle["rotated_translated"]["matrix_coefficient_tolerances"][index]
                    .as_f64()
                    .unwrap() as f32
            } else {
                0.0
            };
            assert!(
                actual.is_finite() && (actual - expected).abs() <= tolerance,
                "Model raw matrix tick{tick} lane{index}: actual{actual} expected{expected}"
            );
        }
    }
    for tick in 0..4 {
        for buffer in [
            ENV,
            SHARED,
            FIELD,
            USED,
            COUNTERS,
            MESH,
            plan.buffers.len() - 1,
        ] {
            assert_eq!(
                capture(&result, tick, buffer).0,
                plan.buffers[buffer].bytes,
                "read-only Model input {buffer}"
            );
        }
    }
}

#[test]
fn original_null_soft_stop_five_step_and_hard_stop_controls_warp() {
    let Some(fixture) = fixtures() else {
        return;
    };
    let plan = active_plan(&fixture.shader);
    let result = supervised(&plan, &fixture, "null-soft-hard-stop");
    assert_eq!(result["admission"]["dispatched_threads"], 448);
    let expected: Vec<_> = fixture.oracle["soft_stop"]
        .as_array()
        .unwrap()
        .iter()
        .chain(fixture.oracle["controls"].as_array().unwrap())
        .collect();
    for (frame, expected) in expected.into_iter().enumerate() {
        let (object, _) = capture(&result, frame, OBJECT);
        let (gpu, _) = capture(&result, frame, GPU_PARENT);
        exact_f32(
            &object,
            4,
            expected["fade_count"].as_f64().unwrap() as f32,
            "fadeCount",
        );
        exact_f32(
            &object,
            24,
            expected["life_count"].as_f64().unwrap() as f32,
            "lifeCount",
        );
        assert_eq!(
            get_u32(&object, 28),
            expected["status"].as_u64().unwrap() as u32,
            "status frame {frame}"
        );
        for axis in 0..3 {
            exact_f32(
                &object,
                96 + 4 * axis,
                expected["scale"][axis].as_f64().unwrap() as f32,
                "scale",
            );
        }
        exact_f32(
            &object,
            124,
            expected["alpha"].as_f64().unwrap() as f32,
            "alpha",
        );
        exact_f32(
            &object,
            344,
            expected["delete_start_ratio"].as_f64().unwrap() as f32,
            "deleteStartLifeRatio",
        );
        exact_f32(&object, 16, 8.0, "lifeTime");
        exact_f32(&object, 20, 1.0, "lifeTimeRatio");
        assert_eq!(
            &object[368..],
            &plan.buffers[OBJECT].bytes[368..],
            "inactive particle row changed"
        );
        assert_eq!(
            get_u32(&gpu, 64),
            if frame < 5 {
                1
            } else {
                expected["stop_request"].as_u64().unwrap() as u32
            },
            "GPU parent stop"
        );
        assert_eq!(
            get_u32(&gpu, 72),
            expected["parent_references"].as_u64().unwrap() as u32,
            "GPU references"
        );
        assert_eq!(
            get_u32(&gpu, 76),
            expected["status"].as_u64().unwrap() as u32,
            "GPU state"
        );
        assert_eq!(get_u32(&gpu, 80), 0);
        assert_eq!(get_u32(&gpu, 84), 0);
        exact_f32(
            &gpu,
            68,
            expected["alpha"].as_f64().unwrap() as f32,
            "GPU parent alpha",
        );
        assert_eq!(
            &gpu[96..],
            &plan.buffers[GPU_PARENT].bytes[96..],
            "inactive GPU parent row changed"
        );
        for (index, key) in [
            (SPAWN, "spawn_count"),
            (NEXT, "next_count"),
            (FREE, "free_count"),
        ] {
            let (bytes, count) = capture(&result, frame, index);
            let expected_count = expected[key].as_u64().unwrap();
            assert_eq!(
                count,
                Some(expected_count),
                "append counter {key} frame {frame}"
            );
            assert_eq!(get_u32(&bytes, 0), 0, "appended particle index");
            assert!(
                bytes[4..].iter().all(|value| *value == 0),
                "append wrote beyond the first index"
            );
        }
        for index in [ENV, SHARED, FIELD, USED, COUNTERS, ELEMENT, MESH] {
            let (actual, count) = capture(&result, frame, index);
            assert_eq!(
                actual, plan.buffers[index].bytes,
                "read-only source buffer {index}"
            );
            assert_eq!(count, None);
        }
        let (cpu, _) = capture(&result, frame, CPU_PARENT);
        assert_eq!(
            cpu,
            if frame < 5 {
                plan.buffers[CPU_PARENT].bytes.clone()
            } else {
                parent_bytes(expected["stop_request"].as_u64().unwrap() as u32, false)
            }
        );
        let (matrix, _) = capture(&result, frame, MATRIX);
        assert_eq!(
            &matrix[64..],
            &plan.buffers[MATRIX].bytes[64..],
            "inactive matrix row changed"
        );
    }
}

fn near_rational_component(
    bytes: &[u8],
    offset: usize,
    numerator: u32,
    denominator: u32,
    base: f64,
) {
    let actual = f32::from_bits(get_u32(bytes, offset)) as f64;
    // Mathematical rational derived from the original DIV/ADD/MAD sequence.
    // No converter, shader interpreter or production fade evaluator supplies it.
    let expected = base * f64::from(numerator) / f64::from(denominator);
    let tolerance = 2.0 * f64::from(f32::EPSILON) * base.abs().max(1.0);
    assert!(
        actual.is_finite() && (actual - expected).abs() <= tolerance,
        "field {offset}: original shader {actual}, rational {expected}, tolerance {tolerance}"
    );
}

#[test]
fn original_null_duration23_and_duration22_bias_limits_warp() {
    let Some(mut fixture) = fixtures() else {
        return;
    };
    let duration_path = root()
        .join("local-note/force-nz999-port/evidence/shader-compute-null-duration-oracle.json");
    let source_path =
        root().join("local-note/force-nz999-port/evidence/profile-fade-arm-oracle.json");
    let duration: Value = serde_json::from_slice(&fs::read(&duration_path).unwrap()).unwrap();
    let source: Value = serde_json::from_slice(&fs::read(&source_path).unwrap()).unwrap();
    assert_eq!(duration["shader_sha256"], NULL_SHA);
    assert_eq!(duration["assembly_sha256"], ASM_SHA);
    assert_eq!(
        source["imageSha256"],
        "a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337"
    );
    assert_eq!(source["nativeEntry"], "0x813363C6");
    assert_eq!(source["expectedOutputsFromRust"], false);
    let source_case = |name: &str| {
        source["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["name"] == name)
            .unwrap()
    };
    let source_first = source_case("fade_first");
    let source_last = source_case("fade_last_nonzero");
    assert_eq!(source_first["settings"]["fadeDuration"], 23);
    assert_eq!(source_first["stateAfter"]["fadeCounter"], 1);
    assert_eq!(
        source_first["stateAfter"]["alphaFactorBits"],
        1.0f32.to_bits()
    );
    assert_eq!(source_last["stateAfter"]["fadeCounter"], 23);
    assert_eq!(source_last["stateAfter"]["flags"].as_u64().unwrap() & 2, 2);
    assert_eq!(source_last["stateAfter"]["alphaFactorBits"], 0x3d32_1643u32);
    for path in [duration_path, source_path] {
        fixture.files.push(FileIdentity {
            sha256: file_sha(&path),
            path,
        });
    }
    let series = duration["series"].as_array().unwrap();
    assert_eq!(series.len(), 3);
    assert_eq!(series[0]["duration"], 23);
    assert_eq!(series[1]["duration"], 22);
    assert_eq!(series[2]["delete_settings"], 0x0001_0002);
    let mut plan = null_plan(&fixture.shader, true);
    plan.steps.clear();
    for (index, series) in series.iter().enumerate() {
        let mut element = plan.buffers[ELEMENT].bytes.clone();
        put_f32(
            &mut element,
            364,
            series["duration"].as_f64().unwrap() as f32,
        );
        put_u32(
            &mut element,
            360,
            series["delete_settings"].as_u64().unwrap() as u32,
        );
        for tick in 1..=series["dispatches"].as_u64().unwrap() {
            let mut dispatch = step();
            if tick == 1 {
                if index == 0 {
                    plan.buffers[ELEMENT].bytes = element.clone();
                } else {
                    dispatch.updates = vec![
                        BufferUpdate {
                            buffer: ELEMENT,
                            bytes: element.clone(),
                        },
                        BufferUpdate {
                            buffer: OBJECT,
                            bytes: initial_object(),
                        },
                        BufferUpdate {
                            buffer: CPU_PARENT,
                            bytes: parent_bytes(1, false),
                        },
                        BufferUpdate {
                            buffer: GPU_PARENT,
                            bytes: parent_bytes(0, true),
                        },
                        BufferUpdate {
                            buffer: MATRIX,
                            bytes: plan.buffers[MATRIX].bytes.clone(),
                        },
                    ];
                }
            }
            plan.steps.push(dispatch);
        }
    }
    assert_eq!(plan.steps.len(), 70);
    let result = supervised(&plan, &fixture, "null-duration23-duration22");
    assert_eq!(result["admission"]["dispatched_threads"], 4480);
    let mut frame = 0;
    for series in series {
        let duration = series["duration"].as_u64().unwrap() as u32;
        let enabled = series["factors_enabled"].as_bool().unwrap();
        for tick in 1..=duration + 1 {
            let (object, _) = capture(&result, frame, OBJECT);
            let (gpu, _) = capture(&result, frame, GPU_PARENT);
            let terminal = tick > duration;
            let status = if terminal { 3 } else { 2 };
            exact_f32(&object, 4, tick as f32, "duration fadeCount");
            exact_f32(&object, 24, tick as f32, "duration lifeCount");
            exact_f32(&object, 344, 0.25, "duration captured phase");
            assert_eq!(
                get_u32(&object, 28),
                status,
                "duration {duration}, tick {tick}"
            );
            assert_eq!(get_u32(&gpu, 64), 1);
            assert_eq!(get_u32(&gpu, 72), if terminal { 4 } else { 5 });
            assert_eq!(get_u32(&gpu, 76), status);
            assert_eq!(get_u32(&gpu, 80), 0);
            assert_eq!(get_u32(&gpu, 84), 0);
            let numerator = duration - tick.min(duration);
            if enabled {
                near_rational_component(&object, 124, numerator, duration, 1.0);
                near_rational_component(&gpu, 68, numerator, duration, 1.0);
                for (axis, base) in [2.0, 4.0, 8.0].into_iter().enumerate() {
                    near_rational_component(&object, 96 + axis * 4, numerator, duration, base);
                }
                if tick == 1 {
                    assert_ne!(
                        get_u32(&object, 124),
                        source_first["stateAfter"]["alphaFactorBits"]
                            .as_u64()
                            .unwrap() as u32,
                        "duration bias must not be promoted to matching source first factor"
                    );
                }
            } else {
                exact_f32(&object, 124, 1.0, "disabled alpha");
                exact_f32(&gpu, 68, 1.0, "disabled GPU alpha");
                for (axis, base) in [2.0, 4.0, 8.0].into_iter().enumerate() {
                    exact_f32(&object, 96 + axis * 4, base, "disabled scale");
                }
            }
            for (buffer, expected) in [
                (SPAWN, 0),
                (FREE, u64::from(terminal)),
                (NEXT, u64::from(!terminal)),
            ] {
                let (bytes, counter) = capture(&result, frame, buffer);
                assert_eq!(counter, Some(expected));
                assert_eq!(get_u32(&bytes, 0), 0);
                assert!(bytes[4..].iter().all(|byte| *byte == 0));
            }
            assert_eq!(&object[368..], &plan.buffers[OBJECT].bytes[368..]);
            assert_eq!(&gpu[96..], &plan.buffers[GPU_PARENT].bytes[96..]);
            let (matrix, _) = capture(&result, frame, MATRIX);
            assert_eq!(&matrix[64..], &plan.buffers[MATRIX].bytes[64..]);
            if tick == 23 {
                // The source native witness requests removal at23. OB23 is
                // still alive; OB22 releases here, with different enabled factors.
                assert_eq!(status, if duration == 23 { 2 } else { 3 });
            }
            frame += 1;
        }
    }
    assert_eq!(frame, 70);
}

#[test]
fn original_model_extract_construct_pipeline_warp() {
    let Some(mut fixture) = model_fixtures() else {
        return;
    };
    let extract = fixture_program(&mut fixture, "efxExtractDrawInfoModel3rd");
    let construct = fixture_program(&mut fixture, "efxConstructDrawBufferModel3rd");
    let expectations_path = evidence().join("model-render-control-packet-expectations.json");
    let expectations: Value =
        serde_json::from_slice(&fs::read(&expectations_path).unwrap()).unwrap();
    assert_eq!(expectations["reads_captured_gpu_outputs"], false);
    for path in [
        expectations_path,
        root().join("local-note/olea-research/ob/efx_asm/efxExtractDrawInfoModel3rd.asm"),
        root().join("local-note/olea-research/ob/efx_asm/efxConstructDrawBufferModel3rd.asm"),
    ] {
        fixture.files.push(FileIdentity {
            sha256: file_sha(&path),
            path,
        });
    }
    let mut plan = model_plan(&fixture.shader, true);
    let initial = model_object()[..640].to_vec();
    assert_eq!(fixture.oracle["source_angle_word"], 0x3f13_7207u32);
    plan.buffers[OBJECT].bytes = vec![0x5a; 640 * 3];
    for (index, position) in [[3.0, -5.0, 7.0, 0.0], [-7.0, 11.0, -13.0, 0.0]]
        .into_iter()
        .enumerate()
    {
        let at = index * 640;
        plan.buffers[OBJECT].bytes[at..at + 640].copy_from_slice(&initial);
        floats(&mut plan.buffers[OBJECT].bytes, at + 160, &position);
        for lane in 0..4 {
            floats(
                &mut plan.buffers[OBJECT].bytes,
                at + 576 + lane * 16,
                &[0.0, 0.0, 1.0, 1.0],
            );
        }
    }
    put_u32(&mut plan.buffers[OBJECT].bytes, 152, 0x3f13_7207);
    put_u32(&mut plan.buffers[USED].bytes, 0, 1);
    put_u32(&mut plan.buffers[USED].bytes, 4, 0);
    plan.buffers[COUNTERS].bytes.resize(20, 0);
    put_u32(&mut plan.buffers[COUNTERS].bytes, 4, 2);
    put_u32(&mut plan.buffers[COUNTERS].bytes, 12, 0);
    put_u32(&mut plan.buffers[COUNTERS].bytes, 16, 0);
    plan.buffers[MATRIX].bytes = vec![0x6d; 64 * 3];
    identity(&mut plan.buffers[MATRIX].bytes, 0);
    identity(&mut plan.buffers[MATRIX].bytes, 64);
    plan.buffers[NEXT].bytes = vec![0xa7; 4 * 3];
    let texture_parameters = plan.buffers.len() - 1;
    let draw = plan.buffers.len();
    plan.buffers.push(buffer(
        BufferKind::Structured {
            stride: 64,
            counter: CounterMode::Append { initial_count: 0 },
        },
        64 * 3,
    ));
    plan.buffers[draw].bytes.fill(0xd3);
    let sort = plan.buffers.len();
    plan.buffers.push(buffer(
        BufferKind::Structured {
            stride: 8,
            counter: CounterMode::None,
        },
        8 * 3,
    ));
    plan.buffers[sort].bytes.fill(0x8f);
    // Explicit identity order is a fixture, not the native Z-sort algorithm.
    put_u32(&mut plan.buffers[sort].bytes, 4, 0xa5a5_0000);
    put_u32(&mut plan.buffers[sort].bytes, 12, 0x5a5a_0001);
    let instance = plan.buffers.len();
    plan.buffers.push(buffer(
        BufferKind::Structured {
            stride: 144,
            counter: CounterMode::None,
        },
        144 * 3,
    ));
    plan.buffers[instance].bytes.fill(0xe9);
    let shader = |bytecode, source, sorted| {
        let mut bindings = vec![ComputeBinding {
            kind: BindingKind::Constant,
            slot: 0,
            resource: ResourceRef::Buffer(ENV),
        }];
        for (slot, index) in [
            (0, source),
            (1, COUNTERS),
            (3, OBJECT),
            (4, MATRIX),
            (12, ELEMENT),
        ] {
            bindings.push(ComputeBinding {
                kind: BindingKind::Read,
                slot,
                resource: ResourceRef::Buffer(index),
            });
        }
        if sorted {
            bindings.push(ComputeBinding {
                kind: BindingKind::Read,
                slot: 2,
                resource: ResourceRef::Buffer(sort),
            });
        }
        bindings.push(ComputeBinding {
            kind: BindingKind::Write,
            slot: 0,
            resource: ResourceRef::Buffer(if sorted { instance } else { draw }),
        });
        ComputeShader {
            bytecode,
            bindings,
            samplers: vec![],
        }
    };
    plan.shaders.push(shader(extract, NEXT, false));
    plan.shaders.push(shader(construct, draw, true));
    let mut kinetic = model_step();
    kinetic.counter_copies.push(CounterCopy {
        source: NEXT,
        destination: COUNTERS,
        byte_offset: 12,
    });
    plan.steps = vec![
        kinetic,
        ComputeStep {
            shader: 1,
            groups: [1, 1, 1],
            updates: vec![],
            reset_counters: vec![CounterReset {
                buffer: draw,
                count: 0,
            }],
            counter_copies: vec![CounterCopy {
                source: draw,
                destination: COUNTERS,
                byte_offset: 16,
            }],
        },
        ComputeStep {
            shader: 2,
            groups: [1, 1, 1],
            updates: vec![],
            reset_counters: vec![],
            counter_copies: vec![],
        },
    ];
    let result = supervised(&plan, &fixture, "model-extract-construct-pipeline");
    assert_eq!(result["admission"]["dispatched_threads"], 192);
    let (model_objects, _) = capture(&result, 0, OBJECT);
    let (model_matrices, _) = capture(&result, 0, MATRIX);
    let (draw_info, draw_counter) = capture(&result, 1, draw);
    let (instances, _) = capture(&result, 2, instance);
    assert_eq!(draw_counter, Some(2));
    let mut object_indices = Vec::new();
    for row in 0..2 {
        let object_index = get_u32(&draw_info, row * 64 + 52) as usize;
        assert!(object_index < 2);
        object_indices.push(object_index);
        let position = if object_index == 0 {
            [3.0, -5.0, 7.0, 0.0]
        } else {
            [-7.0, 11.0, -13.0, 0.0]
        };
        for (lane, expected) in position.into_iter().enumerate() {
            exact_f32(
                &draw_info,
                row * 64 + lane * 4,
                expected,
                "extracted position/w",
            );
            exact_f32(
                &draw_info,
                row * 64 + 16 + lane * 4,
                0.0,
                "extracted offset",
            );
            assert_eq!(
                get_u32(&draw_info, row * 64 + 32 + lane * 4),
                get_u32(&model_objects, object_index * 640 + 208 + lane * 4)
            );
            assert_eq!(
                get_u32(&instances, row * 144 + lane * 4),
                get_u32(&model_objects, object_index * 640 + 208 + lane * 4)
            );
        }
        for r in 0..4 {
            for c in 0..4 {
                assert_eq!(
                    get_u32(&instances, row * 144 + 16 + (r * 4 + c) * 4),
                    get_u32(&model_matrices, object_index * 64 + (c * 4 + r) * 4),
                    "exact original Model matrix transpose"
                );
            }
        }
        for at in [80, 96, 112, 128] {
            for (lane, expected) in [0.0, 0.0, 1.0, 1.0].into_iter().enumerate() {
                exact_f32(
                    &instances,
                    row * 144 + at + lane * 4,
                    expected,
                    "identity UV rectangle",
                );
            }
        }
    }
    object_indices.sort_unstable();
    assert_eq!(
        object_indices,
        [0, 1],
        "append order is intentionally unspecified"
    );
    for frame in 0..3 {
        let (counts, _) = capture(&result, frame, COUNTERS);
        assert_eq!(get_u32(&counts, 4), 2);
        assert_eq!(
            get_u32(&counts, 12),
            2,
            "Model append counter copied on GPU"
        );
        assert_eq!(get_u32(&counts, 16), if frame == 0 { 0 } else { 2 });
        assert_eq!(get_u32(&counts, 0), 0);
        assert_eq!(get_u32(&counts, 8), 0);
        let (next, next_count) = capture(&result, frame, NEXT);
        assert_eq!(next_count, Some(2));
        let mut active = vec![get_u32(&next, 0), get_u32(&next, 4)];
        active.sort_unstable();
        assert_eq!(active, [0, 1]);
        assert_eq!(&next[8..], &plan.buffers[NEXT].bytes[8..]);
        assert_eq!(
            &capture(&result, frame, OBJECT).0[1280..],
            &plan.buffers[OBJECT].bytes[1280..]
        );
        assert_eq!(
            &capture(&result, frame, MATRIX).0[128..],
            &plan.buffers[MATRIX].bytes[128..]
        );
        let (draw_bytes, count) = capture(&result, frame, draw);
        assert_eq!(count, Some(if frame == 0 { 0 } else { 2 }));
        assert_eq!(&draw_bytes[128..], &plan.buffers[draw].bytes[128..]);
        let (instance_bytes, _) = capture(&result, frame, instance);
        assert_eq!(&instance_bytes[288..], &plan.buffers[instance].bytes[288..]);
        if frame < 2 {
            assert_eq!(instance_bytes, plan.buffers[instance].bytes);
        }
        if frame > 0 {
            assert_eq!(capture(&result, frame, OBJECT).0, model_objects);
            assert_eq!(capture(&result, frame, MATRIX).0, model_matrices);
        }
        for index in [
            ENV,
            SHARED,
            FIELD,
            USED,
            ELEMENT,
            CPU_PARENT,
            MESH,
            sort,
            texture_parameters,
        ] {
            assert_eq!(
                capture(&result, frame, index).0,
                plan.buffers[index].bytes,
                "read-only pipeline input {index}"
            );
        }
    }
}
