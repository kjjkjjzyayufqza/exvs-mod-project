//! Original canonical OB draw programs remain external private fixtures.
#![cfg(windows)]
use app_lib::format::{force_effect_draw::*, force_software_worker::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const VS_SHA: &str = "fb0c8f2943086e2906efb31be57a1dcc4e1c7ae55f487f36f01d33cca55ce069";
const PS_SHA: &str = "030e4e46131a88fb0f33325b9df8a86e1411d93525546b670ccd6c18a0147296";
const CB0: usize = 0;
const CB7: usize = 1;
const CB8: usize = 2;
const INST: usize = 5;
const ARGS: usize = 6;
const CLEAR: [f32; 4] = [-0.25, -0.5, -0.75, -1.0];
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
    let mut f = File::open(path).unwrap();
    let mut h = Sha256::new();
    let mut b = [0; 65536];
    loop {
        let n = f.read(&mut b).unwrap();
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    format!("{:x}", h.finalize())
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
fn put(b: &mut [u8], at: usize, x: u32) {
    b[at..at + 4].copy_from_slice(&x.to_le_bytes());
}
fn float(b: &mut [u8], at: usize, x: f32) {
    put(b, at, x.to_bits());
}
fn floats(b: &mut [u8], at: usize, x: &[f32]) {
    for (i, x) in x.iter().enumerate() {
        float(b, at + 4 * i, *x);
    }
}
fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn identity(b: &mut [u8], at: usize) {
    for i in 0..16 {
        float(b, at + i * 4, if i % 5 == 0 { 1.0 } else { 0.0 });
    }
}
fn texture(width: u32, height: u32, pixels: &[[f32; 4]]) -> DrawTexture {
    DrawTexture {
        width,
        height,
        format: TextureFormat::Rgba32Float,
        bytes: pixels
            .iter()
            .flatten()
            .flat_map(|f| f.to_le_bytes())
            .collect(),
    }
}
fn vertex(position: [f32; 3], uv: [f32; 2], color: [f32; 4]) -> Vec<u8> {
    let mut b = vec![0; 72];
    floats(&mut b, 0, &position);
    floats(&mut b, 12, &[0.0, 0.0, 1.0]);
    floats(&mut b, 24, &[0.0, 1.0, 0.0]);
    floats(&mut b, 36, &[1.0, 0.0, 0.0]);
    floats(&mut b, 48, &uv);
    floats(&mut b, 56, &color);
    b
}
fn triangle(p: &mut DrawPlan, r: f32, color: [f32; 4]) {
    p.vertex_count = 3;
    p.vertex_bytes = [
        vertex([-r, -r, 0.0], [0.25, 0.25], color),
        vertex([0.0, r, 0.0], [0.25, 0.25], color),
        vertex([r, -r, 0.0], [0.25, 0.25], color),
    ]
    .concat();
}
fn bind(kind: BindingKind, slot: u32, resource: ResourceRef) -> DrawBinding {
    DrawBinding {
        kind,
        slot,
        resource,
    }
}
fn constant(size: usize) -> DrawBuffer {
    DrawBuffer {
        kind: DrawBufferKind::Constant,
        bytes: vec![0; size],
    }
}
fn model_range(p: &mut DrawPlan) -> Result<(), String> {
    let base = if word(&p.buffers[CB7].bytes, 20) != 0 {
        word(&p.buffers[ARGS].bytes, 20)
    } else {
        word(&p.buffers[CB8].bytes, 0)
    };
    let end = base
        .checked_add(p.instance_count)
        .ok_or("model instance addition overflow")?;
    if end as usize > p.buffers[INST].bytes.len() / 144 {
        return Err("model instance branch exceeds actual144-byte records".into());
    }
    p.read_extents
        .iter_mut()
        .find(|e| e.stage == DrawStage::Vertex && e.slot == 13)
        .unwrap()
        .first_element = base;
    p.read_extents
        .iter_mut()
        .find(|e| e.stage == DrawStage::Vertex && e.slot == 13)
        .unwrap()
        .element_count = p.instance_count;
    Ok(())
}
fn fixture() -> (DrawPlan, Vec<Value>) {
    let vs_path = root().join("tmp/efxbn-preview/efxDrawModelVS.dxbc");
    let ps_path = root().join("tmp/efxbn-preview/efxDrawModelPS.dxbc");
    let vs = fs::read(&vs_path).expect("required original ModelVS");
    let ps = fs::read(&ps_path).expect("required original ModelPS");
    assert_eq!(sha(&vs), VS_SHA);
    assert_eq!(sha(&ps), PS_SHA);
    let member_path = root().join("tmp/force-v27-shader-identity/0xA9CF7488-verified/1.nushdb");
    let member = fs::read(&member_path).unwrap();
    assert_eq!(
        sha(&member),
        "900b2f59bb9e1639aa1f842a64ddb2d9ca6e3143b11456437e3b0a701366306f"
    );
    assert_eq!(&member[0x5a00..0x5a00 + vs.len()], vs.as_slice());
    let audit: Value = serde_json::from_slice(
        &fs::read(evidence().join("shader-ob-draw-blob-audit.json")).unwrap(),
    )
    .unwrap();
    let row = audit["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "efxDrawModelPS")
        .unwrap();
    for offset in row["exact_container_offsets"].as_array().unwrap() {
        let at = offset.as_u64().unwrap() as usize;
        assert_eq!(&member[at..at + ps.len()], ps.as_slice());
    }
    let mut sources = vec![
        json!({"path":vs_path,"sha256":VS_SHA}),
        json!({"path":ps_path,"sha256":PS_SHA}),
        json!({"path":member_path,"sha256":sha(&member)}),
    ];
    for (path, compiled) in [
        (
            "src-tauri/src/format/force_effect_draw.rs",
            include_bytes!("../src/format/force_effect_draw.rs").as_slice(),
        ),
        (
            "src-tauri/src/format/force_dxbc.rs",
            include_bytes!("../src/format/force_dxbc.rs").as_slice(),
        ),
        (
            "src-tauri/src/format/force_software_worker.rs",
            include_bytes!("../src/format/force_software_worker.rs").as_slice(),
        ),
        (
            "src-tauri/tests/force_effect_draw_test.rs",
            include_bytes!("force_effect_draw_test.rs").as_slice(),
        ),
    ] {
        let path = root().join(path);
        assert_eq!(file_sha(&path), sha(compiled), "source changed since build");
        sources.push(json!({"path":path,"sha256":sha(compiled)}));
    }
    let mut buffers = vec![
        constant(272),
        constant(160),
        constant(16),
        constant(32),
        constant(352),
        DrawBuffer {
            kind: DrawBufferKind::Structured { stride: 144 },
            bytes: vec![0; 288],
        },
        DrawBuffer {
            kind: DrawBufferKind::TypedU32,
            bytes: vec![0; 24],
        },
    ];
    for at in [0, 64, 128, 192] {
        identity(&mut buffers[CB0].bytes, at);
    }
    put(&mut buffers[CB7].bytes, 16, 0x40000);
    identity(&mut buffers[CB7].bytes, 96);
    float(&mut buffers[CB7].bytes, 32, 1.0);
    floats(&mut buffers[CB7].bytes, 64, &[1.0; 4]);
    floats(&mut buffers[CB7].bytes, 80, &[1.0; 4]);
    float(&mut buffers[3].bytes, 4, 1.0);
    float(&mut buffers[4].bytes, 256, 1.0);
    float(&mut buffers[4].bytes, 260, 1.0);
    float(&mut buffers[4].bytes, 276, 1.0);
    for at in [0, 144] {
        floats(&mut buffers[INST].bytes, at, &[1.0; 4]);
        identity(&mut buffers[INST].bytes, at + 16);
        float(&mut buffers[INST].bytes, at + 72, 0.5);
        for uv in [80, 96, 112, 128] {
            floats(&mut buffers[INST].bytes, at + uv, &[0.0, 0.0, 1.0, 1.0]);
        }
    }
    let vertex_shader = DrawShader {
        bytecode: vs,
        bindings: vec![
            bind(BindingKind::Constant, 0, ResourceRef::Buffer(0)),
            bind(BindingKind::Constant, 7, ResourceRef::Buffer(1)),
            bind(BindingKind::Constant, 8, ResourceRef::Buffer(2)),
            bind(BindingKind::Constant, 12, ResourceRef::Buffer(3)),
            bind(BindingKind::Constant, 13, ResourceRef::Buffer(4)),
            bind(BindingKind::Read, 12, ResourceRef::Texture(1)),
            bind(BindingKind::Read, 13, ResourceRef::Buffer(INST)),
            bind(BindingKind::Read, 14, ResourceRef::Buffer(ARGS)),
        ],
        samplers: vec![DrawSampler {
            slot: 6,
            filter: SamplerFilter::Point,
            address: SamplerAddress::Clamp,
        }],
    };
    let pixel_shader = DrawShader {
        bytecode: ps,
        bindings: vec![
            bind(BindingKind::Constant, 7, ResourceRef::Buffer(1)),
            bind(BindingKind::Read, 0, ResourceRef::Texture(0)),
        ],
        samplers: vec![DrawSampler {
            slot: 0,
            filter: SamplerFilter::Point,
            address: SamplerAddress::Clamp,
        }],
    };
    let mut p = DrawPlan {
        vertex_shader,
        pixel_shader,
        buffers,
        textures: vec![texture(1, 1, &[[1.0; 4]]), texture(1, 1, &[[0.0; 4]])],
        vertex_bytes: vec![],
        vertex_stride: 72,
        attributes: [
            ("POSITION", VertexFormat::Float3, 0),
            ("NORMAL", VertexFormat::Float3, 12),
            ("BINORMAL", VertexFormat::Float3, 24),
            ("TANGENT", VertexFormat::Float3, 36),
            ("TEXCOORD", VertexFormat::Float2, 48),
            ("COLOR", VertexFormat::Float4, 56),
        ]
        .into_iter()
        .map(|(semantic, format, offset)| DrawAttribute {
            semantic: semantic.into(),
            semantic_index: 0,
            format,
            offset,
        })
        .collect(),
        vertex_count: 3,
        instance_count: 1,
        read_extents: vec![
            DrawReadExtent {
                stage: DrawStage::Vertex,
                slot: 13,
                first_element: 0,
                element_count: 1,
            },
            DrawReadExtent {
                stage: DrawStage::Vertex,
                slot: 14,
                first_element: 0,
                element_count: 6,
            },
        ],
        width: 64,
        height: 64,
        target_format: DrawTargetFormat::Rgba32Float,
        clear_rgba: CLEAR,
        pipeline: DrawPipeline {
            cull: DrawCull::None,
            front_counter_clockwise: false,
            depth_enabled: false,
            blend_enabled: false,
            blend: None,
        },
    };
    triangle(&mut p, 0.75, [0.75, 0.5, 0.25, 1.0]);
    model_range(&mut p).unwrap();
    (p, sources)
}
#[derive(Serialize, Deserialize)]
struct Request {
    nonce: String,
    parent_pid: u32,
    worker_exe_sha256: String,
    planarray_sha256: String,
    program_sha256: Vec<[String; 2]>,
    program_files: [PathBuf; 2],
    source_identities: Vec<Value>,
    plans: Vec<DrawPlan>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Check {
    case: String,
    pixel: [u32; 2],
    rgba: [f32; 4],
}
fn scenarios(base: &DrawPlan) -> (Vec<DrawPlan>, Vec<Check>) {
    let mut plans = Vec::new();
    let mut checks = Vec::new();
    let mut add = |name: &str, p: DrawPlan, points: Vec<([u32; 2], [f32; 4])>| {
        validate_draw_plan(&p).unwrap();
        plans.push(p);
        for (pixel, rgba) in points {
            checks.push(Check {
                case: name.into(),
                pixel,
                rgba,
            });
        }
    };
    add(
        "baseline",
        base.clone(),
        vec![([32, 40], [0.75, 0.5, 0.25, 1.0]), ([4, 4], CLEAR)],
    );
    let mut half = base.clone();
    put(&mut half.buffers[CB7].bytes, 16, 0);
    add(
        "half-rgb",
        half,
        vec![([32, 40], [0.375, 0.25, 0.125, 1.0])],
    );
    for (name, bits, discard) in [
        ("alpha-below", 0x3c23d709, true),
        ("alpha-equal", 0x3c23d70a, false),
        ("alpha-above", 0x3c23d70b, false),
    ] {
        let mut p = base.clone();
        put(&mut p.textures[0].bytes, 12, bits);
        add(
            name,
            p,
            vec![(
                [32, 40],
                if discard {
                    CLEAR
                } else {
                    [0.75, 0.5, 0.25, f32::from_bits(bits)]
                },
            )],
        );
    }
    for (indirect, index) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
        let mut p = base.clone();
        triangle(&mut p, 0.25, [1.0; 4]);
        floats(&mut p.buffers[INST].bytes, 0, &[1.0, 0.0, 0.0, 1.0]);
        floats(&mut p.buffers[INST].bytes, 144, &[0.0, 1.0, 0.0, 1.0]);
        float(&mut p.buffers[INST].bytes, 64, -0.5);
        float(&mut p.buffers[INST].bytes, 208, 0.5);
        put(&mut p.buffers[CB7].bytes, 20, u32::from(indirect));
        put(
            &mut p.buffers[CB8].bytes,
            0,
            if indirect { 1 - index } else { index },
        );
        put(&mut p.buffers[ARGS].bytes, 20, index);
        model_range(&mut p).unwrap();
        let color = if index == 0 {
            [1.0, 0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0, 1.0]
        };
        let (x, other) = if index == 0 { (16, 48) } else { (48, 16) };
        add(
            &format!("{}-{index}", if indirect { "indirect" } else { "direct" }),
            p,
            vec![([x, 34], color), ([other, 34], CLEAR)],
        );
    }
    for (name, mirror) in [("uv-base", 0), ("uv-mirror-u", 1), ("uv-mirror-v", 2)] {
        let mut p = base.clone();
        p.vertex_count = 6;
        p.vertex_bytes = [
            vertex([-0.75, 0.75, 0.0], [0.0, 0.0], [1.0; 4]),
            vertex([0.75, 0.75, 0.0], [1.0, 0.0], [1.0; 4]),
            vertex([-0.75, -0.75, 0.0], [0.0, 1.0], [1.0; 4]),
            vertex([-0.75, -0.75, 0.0], [0.0, 1.0], [1.0; 4]),
            vertex([0.75, 0.75, 0.0], [1.0, 0.0], [1.0; 4]),
            vertex([0.75, -0.75, 0.0], [1.0, 1.0], [1.0; 4]),
        ]
        .concat();
        let colors = [
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 1.0, 0.0, 1.0],
        ];
        p.textures[0] = texture(2, 2, &colors);
        if mirror == 1 {
            float(&mut p.buffers[INST].bytes, 88, -1.0);
        }
        if mirror == 2 {
            float(&mut p.buffers[INST].bytes, 92, -1.0);
        }
        let order = match mirror {
            1 => [1, 0, 3, 2],
            2 => [2, 3, 0, 1],
            _ => [0, 1, 2, 3],
        };
        add(
            name,
            p,
            [[20, 20], [44, 20], [20, 44], [44, 44]]
                .into_iter()
                .zip(order)
                .map(|(pixel, i)| (pixel, colors[i]))
                .collect(),
        );
    }
    let mut matrix = base.clone();
    triangle(&mut matrix, 0.25, [0.75, 0.5, 0.25, 1.0]);
    float(&mut matrix.buffers[CB7].bytes, 96, 0.5);
    float(&mut matrix.buffers[INST].bytes, 64, 0.5);
    add(
        "pose-before-world",
        matrix,
        vec![([48, 34], [0.75, 0.5, 0.25, 1.0]), ([40, 34], CLEAR)],
    );
    (plans, checks)
}
#[test]
fn original_model_draw_admission_rejects_invalid_contracts_before_device() {
    let (base, _) = fixture();
    validate_draw_plan(&base).unwrap();
    let mut bad = Vec::new();
    let mut p = base.clone();
    p.width = 65;
    bad.push(p);
    let mut p = base.clone();
    p.vertex_stride = 71;
    bad.push(p);
    let mut p = base.clone();
    p.attributes[1].offset = 0;
    bad.push(p);
    let mut p = base.clone();
    p.attributes[0].format = VertexFormat::Uint3;
    bad.push(p);
    let mut p = base.clone();
    p.buffers[0].bytes.truncate(256);
    bad.push(p);
    let mut p = base.clone();
    p.buffers[INST].kind = DrawBufferKind::Structured { stride: 16 };
    bad.push(p);
    let mut p = base.clone();
    p.read_extents[0].element_count = 3;
    bad.push(p);
    let mut p = base.clone();
    p.vertex_shader.samplers.clear();
    bad.push(p);
    let mut p = base.clone();
    p.pixel_shader.bytecode = base.vertex_shader.bytecode.clone();
    bad.push(p);
    let mut p = base.clone();
    p.textures[0].bytes.clear();
    bad.push(p);
    let mut p = base.clone();
    p.instance_count = 17;
    bad.push(p);
    let mut p = base.clone();
    p.pipeline.blend_enabled = true;
    bad.push(p);
    let mut p = base.clone();
    p.buffers.push(DrawBuffer {
        kind: DrawBufferKind::TypedU32,
        bytes: vec![0; 33 * 1024 * 1024],
    });
    bad.push(p);
    for (i, p) in bad.iter().enumerate() {
        assert!(validate_draw_plan(p).is_err(), "bad admission{i}");
    }
    for indirect in [false, true] {
        let mut p = base.clone();
        put(&mut p.buffers[CB7].bytes, 20, u32::from(indirect));
        put(&mut p.buffers[CB8].bytes, 0, 2);
        put(&mut p.buffers[ARGS].bytes, 20, 2);
        assert!(model_range(&mut p).is_err());
    }
}
#[test]
fn original_model_shaders_match_predeclared_offscreen_relations() {
    let (base, mut sources) = fixture();
    let (plans, checks) = scenarios(&base);
    let nonce = format!(
        "draw-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = evidence().join(&nonce);
    fs::create_dir_all(&dir).unwrap();
    let request = dir.join("request.json");
    let output = dir.join("draw-result.json");
    let exe = std::env::current_exe().unwrap();
    let exe_sha = file_sha(&exe);
    sources.push(json!({"path":exe,"sha256":exe_sha}));
    let plan_sha = sha(&serde_json::to_vec(&plans).unwrap());
    let program_sha: Vec<[String; 2]> = plans
        .iter()
        .map(|p| {
            [
                sha(&p.vertex_shader.bytecode),
                sha(&p.pixel_shader.bytecode),
            ]
        })
        .collect();
    let envelope = Request {
        nonce: nonce.clone(),
        parent_pid: std::process::id(),
        worker_exe_sha256: exe_sha.clone(),
        planarray_sha256: plan_sha.clone(),
        program_sha256: program_sha.clone(),
        program_files: [
            root().join("tmp/efxbn-preview/efxDrawModelVS.dxbc"),
            root().join("tmp/efxbn-preview/efxDrawModelPS.dxbc"),
        ],
        source_identities: sources.clone(),
        plans,
    };
    let request_bytes = serde_json::to_vec(&envelope).unwrap();
    let request_sha = sha(&request_bytes);
    let names = [
        "baseline",
        "half-rgb",
        "alpha-below",
        "alpha-equal",
        "alpha-above",
        "direct-0",
        "direct-1",
        "indirect-0",
        "indirect-1",
        "uv-base",
        "uv-mirror-u",
        "uv-mirror-v",
        "pose-before-world",
    ];
    let predeclared = json!({"schema":1,"purpose":"Original target shader relation oracle; not Force material parity","nonce":nonce,"sources":sources,"cases":names,"checks":checks,"tolerance":0.00001,"pipeline":"RGBA32Float64x64,pointClamp,noBlend,noDepth,noCull","fullActualEffectsConverted":0});
    write_new(
        &dir.join("draw-predeclared-expectations.json"),
        &serde_json::to_vec_pretty(&predeclared).unwrap(),
    );
    write_new(&request, &request_bytes);
    let cmd = SoftwareWorkerCommand {
        executable: exe.clone(),
        arguments: vec![
            OsString::from("--ignored"),
            OsString::from("--exact"),
            OsString::from("force_draw_worker"),
            OsString::from("--nocapture"),
        ],
        environment: vec![
            ("FORCE_DRAW_REQUEST".into(), request.as_os_str().to_owned()),
            ("FORCE_DRAW_OUTPUT".into(), output.as_os_str().to_owned()),
            ("FORCE_DRAW_NONCE".into(), nonce.clone().into()),
        ],
    };
    let receipt = supervise_software_worker(cmd, &dir, &nonce).unwrap();
    assert_eq!(receipt.deadline_seconds, 30);
    assert_eq!(receipt.job_process_memory_limit_bytes, 512 * 1024 * 1024);
    assert_eq!(receipt.job_active_process_limit, 1);
    assert!(receipt.release_after_job_assignment);
    assert!(receipt.memory.samples > 0 && receipt.memory.os_peak_working_set_bytes > 0);
    assert!(receipt.memory.os_peak_working_set_bytes <= 512 * 1024 * 1024);
    assert!(receipt.stop_reason.is_none() && receipt.memory_query_error.is_none());
    let results: Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    assert_eq!(results["nonce"], nonce);
    assert_eq!(results["request_sha256"], request_sha);
    assert_eq!(results["plan_sha256"], plan_sha);
    assert_eq!(results["worker_exe_sha256"], exe_sha);
    assert_eq!(
        results["program_sha256"],
        serde_json::to_value(&program_sha).unwrap()
    );
    assert_eq!(
        results["source_identities"],
        serde_json::to_value(&sources).unwrap()
    );
    assert_eq!(results["worker_pid"], receipt.owned_worker_pid);
    assert_eq!(results["parent_pid"], std::process::id());
    assert_ne!(receipt.owned_worker_pid, std::process::id());
    assert_eq!(
        file_sha(&exe),
        exe_sha,
        "worker executable changed during run"
    );
    assert_eq!(
        file_sha(&request),
        request_sha,
        "request changed during run"
    );
    for source in &sources {
        assert_eq!(
            file_sha(Path::new(source["path"].as_str().unwrap())),
            source["sha256"].as_str().unwrap()
        );
    }
    let captures = results["results"].as_array().unwrap();
    assert_eq!(captures.len(), names.len());
    for check in &checks {
        let index = names.iter().position(|n| *n == check.case).unwrap();
        assert_eq!(captures[index]["backend"], "D3D11 WARP");
        assert_eq!(captures[index]["feature_level"], 0xb000);
        let capture: DrawCapture =
            serde_json::from_value(captures[index]["capture"].clone()).unwrap();
        assert_eq!((capture.width, capture.height), (64, 64));
        assert_eq!(capture.rgba32_float_le.len(), 64 * 64 * 16);
        let at = ((check.pixel[1] * 64 + check.pixel[0]) * 16) as usize;
        for channel in 0..4 {
            let got = f32::from_bits(word(&capture.rgba32_float_le, at + 4 * channel));
            assert!(
                got.is_finite() && (got - check.rgba[channel]).abs() <= 0.00001,
                "{} {:?} channel{channel}: {got} expected{}",
                check.case,
                check.pixel,
                check.rgba[channel]
            );
        }
    }
    write_new(&dir.join("draw-verified-receipt.json"), &serde_json::to_vec_pretty(&json!({"schema":1,"nonce":nonce,"request_sha256":request_sha,"plan_sha256":plan_sha,"worker_exe_sha256":exe_sha,"program_sha256":program_sha,"source_identities":sources,"worker_pid":receipt.owned_worker_pid,"parent_pid":std::process::id(),"supervisor":receipt,"caseCount":names.len(),"checkedPixels":checks.len(),"checks":checks,"originalShaderRelationsPassed":true,"forceMaterialParity":false,"fullActualEffectsConverted":0})).unwrap());
    eprintln!("original draw WARP evidence: {}", dir.display());
}
#[test]
#[ignore]
fn force_draw_worker() {
    let nonce = await_software_worker_release().expect("supervisor release before any device");
    let job = inspect_software_worker_job().expect("owned worker's actual job");
    assert_eq!(job.process_memory_limit_bytes, 512 * 1024 * 1024);
    assert_eq!(job.active_process_limit, 1);
    assert!(job.kill_on_job_close);
    assert_eq!(std::env::var("FORCE_DRAW_NONCE").unwrap(), nonce);
    let path = PathBuf::from(std::env::var_os("FORCE_DRAW_REQUEST").unwrap());
    assert!(fs::metadata(&path).unwrap().len() <= 8 * 1024 * 1024);
    let request_bytes = fs::read(path).unwrap();
    assert!(request_bytes.len() <= 8 * 1024 * 1024);
    let request: Request = serde_json::from_slice(&request_bytes).unwrap();
    assert_eq!(request.nonce, nonce);
    assert_ne!(request.parent_pid, std::process::id());
    let exe_sha = file_sha(&std::env::current_exe().unwrap());
    assert_eq!(request.worker_exe_sha256, exe_sha);
    let plan_sha = sha(&serde_json::to_vec(&request.plans).unwrap());
    assert_eq!(request.planarray_sha256, plan_sha);
    assert!(!request.plans.is_empty() && request.plans.len() <= 16);
    let program_sha: Vec<[String; 2]> = request
        .plans
        .iter()
        .map(|p| {
            [
                sha(&p.vertex_shader.bytecode),
                sha(&p.pixel_shader.bytecode),
            ]
        })
        .collect();
    assert_eq!(request.program_sha256, program_sha);
    assert_eq!(
        request.program_files,
        [
            root().join("tmp/efxbn-preview/efxDrawModelVS.dxbc"),
            root().join("tmp/efxbn-preview/efxDrawModelPS.dxbc")
        ]
    );
    assert!(!request.source_identities.is_empty() && request.source_identities.len() <= 16);
    for source in &request.source_identities {
        let path = Path::new(source["path"].as_str().unwrap());
        assert!(path.is_absolute());
        assert_eq!(
            file_sha(path),
            source["sha256"].as_str().unwrap(),
            "worker current-file identity"
        );
    }
    let original_vs = fs::read(&request.program_files[0]).unwrap();
    let original_ps = fs::read(&request.program_files[1]).unwrap();
    assert_eq!(sha(&original_vs), VS_SHA);
    assert_eq!(sha(&original_ps), PS_SHA);
    for p in &request.plans {
        assert_eq!(p.vertex_shader.bytecode, original_vs);
        assert_eq!(p.pixel_shader.bytecode, original_ps);
        validate_draw_plan(p).unwrap();
    }
    let mut results = Vec::new();
    for p in &request.plans {
        results.push(run_software_draw(p).unwrap());
    }
    let output = PathBuf::from(std::env::var_os("FORCE_DRAW_OUTPUT").unwrap());
    write_new(&output, &serde_json::to_vec(&json!({"nonce":nonce,"job":job,"request_sha256":sha(&request_bytes),"plan_sha256":plan_sha,"worker_exe_sha256":exe_sha,"program_sha256":program_sha,"source_identities":request.source_identities,"worker_pid":std::process::id(),"parent_pid":request.parent_pid,"results":results})).unwrap());
}
