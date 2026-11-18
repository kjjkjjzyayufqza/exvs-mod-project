//! Explicit software/emulator U8 reference; not complete physical Force parity.
#![cfg(windows)]
use app_lib::format::{
    force_effect_color::*, force_effect_draw::*, force_effect_program::*, force_software_worker::*,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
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
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn file_sha(p: &Path) -> String {
    let mut f = File::open(p).unwrap();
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
fn write_new(p: &Path, b: &[u8]) {
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(p)
        .unwrap();
    f.write_all(b).unwrap();
    f.sync_all().unwrap();
}
fn word(b: &mut [u8], at: usize, x: u32) {
    b[at..at + 4].copy_from_slice(&x.to_le_bytes());
}
#[derive(Clone, Serialize, Deserialize)]
struct Identity {
    path: PathBuf,
    sha256: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Case {
    name: String,
    plan: DrawPlan,
    config: SourceUnlitU8Config,
    tint: ForceColorPacket,
    native_input: Option<[u32; 4]>,
    source_u8: [u8; 4],
    destination: [u8; 4],
    expected: [u8; 4],
    fragments: u32,
}
#[derive(Serialize, Deserialize)]
struct Request {
    nonce: String,
    parent_pid: u32,
    worker_exe_sha256: String,
    cases_sha256: String,
    source_sha256: String,
    alternate_source_sha256: String,
    original_vs_sha256: String,
    compiler: Identity,
    files: Vec<Identity>,
    cases: Vec<Case>,
}
fn snapshot(bytes: &[u8]) -> PathBuf {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _lock = LOCK.lock().unwrap();
    let dir = evidence().join("u8-program-input-ledgers");
    fs::create_dir_all(&dir).unwrap();
    let p = dir.join(format!("{}.json", sha(bytes)));
    match OpenOptions::new().create_new(true).write(true).open(&p) {
        Ok(mut f) => {
            f.write_all(bytes).unwrap();
            f.sync_all().unwrap();
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            assert_eq!(fs::read(&p).unwrap(), bytes)
        }
        Err(e) => panic!("{e}"),
    };
    p
}
fn fixture() -> (DrawPlan, Vec<Identity>) {
    let bytes = fs::read(evidence().join("force-original-draw-supervised-gate.json")).unwrap();
    let gate: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(gate["status"], "PASS");
    let ledger = snapshot(&bytes);
    let receipt = &gate["receipts"][0];
    let req = evidence()
        .join(receipt["folder"].as_str().unwrap())
        .join("request.json");
    assert_eq!(
        file_sha(&req),
        receipt["files_sha256"]["request.json"].as_str().unwrap()
    );
    let q: Value = serde_json::from_slice(&fs::read(&req).unwrap()).unwrap();
    let plan: DrawPlan = serde_json::from_value(q["plans"][0].clone()).unwrap();
    assert_eq!(
        sha(&plan.vertex_shader.bytecode),
        gate["executed_programs"]["efxDrawModelVS"]
            .as_str()
            .unwrap()
    );
    let mut files = BTreeMap::new();
    for v in q["source_identities"].as_array().unwrap() {
        let f: Identity = serde_json::from_value(v.clone()).unwrap();
        if f.path.extension().is_some_and(|e| {
            ["rs", "exe"]
                .iter()
                .any(|x| e.to_string_lossy().eq_ignore_ascii_case(x))
        }) {
            continue;
        }
        assert_eq!(file_sha(&f.path), f.sha256);
        files.insert(f.path.clone(), f);
    }
    let spv = evidence().join("source-shader-cache-spirv.json");
    let spirv: Value = serde_json::from_slice(&fs::read(&spv).unwrap()).unwrap();
    let cached = PathBuf::from(spirv["source"]["path"].as_str().unwrap());
    assert_eq!(
        file_sha(&cached),
        spirv["source"]["sha256"].as_str().unwrap()
    );
    for p in [
        ledger,
        req,
        spv,
        cached,
        evidence().join("source-shader-cache-join.json"),
    ] {
        files.insert(
            p.clone(),
            Identity {
                sha256: file_sha(&p),
                path: p,
            },
        );
    }
    for (path, compiled) in [
        (
            "src-tauri/src/format/force_effect_program.rs",
            include_bytes!("../src/format/force_effect_program.rs").as_slice(),
        ),
        (
            "src-tauri/src/format/force_effect_draw.rs",
            include_bytes!("../src/format/force_effect_draw.rs").as_slice(),
        ),
        (
            "src-tauri/src/format/force_effect_color.rs",
            include_bytes!("../src/format/force_effect_color.rs").as_slice(),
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
            "src-tauri/tests/force_effect_program_test.rs",
            include_bytes!("force_effect_program_test.rs").as_slice(),
        ),
    ] {
        let path = root().join(path);
        let hash = sha(compiled);
        assert_eq!(file_sha(&path), hash);
        files.insert(path.clone(), Identity { path, sha256: hash });
    }
    (plan, files.into_values().collect())
}
fn rational_source(bytes: [u8; 4], scale: [u32; 4], texture_eighths: [u32; 4]) -> [u8; 4] {
    std::array::from_fn(|i| {
        let numerator = (u32::from(bytes[i]) * scale[i] * texture_eighths[i]).min(255 * 800);
        assert!(
            (numerator % 800).abs_diff(400) >= 80,
            "first quantization must stay0.1 away from half ties"
        );
        ((numerator + 400) / 800) as u8
    })
}
fn rational_blend(s: [u8; 4], d: [u8; 4], fragments: u32) -> [u8; 4] {
    let mut out = d;
    for _ in 0..fragments {
        for i in 0..3 {
            let product = u32::from(s[i]) * u32::from(s[3]);
            assert!(
                (2 * (product % 255)).abs_diff(255) >= 20,
                "second quantization stays away from half ties"
            );
            out[i] = (u32::from(out[i]) + (u32::from(s[i]) * u32::from(s[3]) + 127) / 255).min(255)
                as u8;
        }
    }
    out
}
fn cases(base: &DrawPlan) -> Vec<Case> {
    let controls = ForceColorCpuControls::default();
    let input = [1.0f32, 0.2, 0.0, 0.75].map(f32::to_bits);
    let main = pack_force_direct_color(input, controls).unwrap();
    assert_eq!(main.packed_rgba, [255, 51, 0, 191]);
    let low = decode_force_color_packet([255, 0, 0, 2], controls).unwrap();
    let full = decode_force_color_packet([255; 4], controls).unwrap();
    let first_quant = decode_force_color_packet([2, 0, 0, 191], controls).unwrap();
    let mut output: Vec<Case> = [
        (
            "main-add",
            main,
            Some(input),
            [33, 33, 33, 100],
            [10, 20, 30, 77],
            1,
            [8; 4],
        ),
        (
            "low-alpha",
            low,
            None,
            [33, 33, 33, 100],
            [0, 0, 0, 77],
            1,
            [8; 4],
        ),
        (
            "low-alpha-overlap",
            low,
            None,
            [33, 33, 33, 100],
            [0, 0, 0, 77],
            2,
            [8; 4],
        ),
        (
            "saturated",
            full,
            None,
            [200, 100, 33, 100],
            [10, 20, 30, 77],
            1,
            [8; 4],
        ),
        (
            "ordered-product",
            main,
            Some(input),
            [33, 33, 33, 200],
            [0, 23, 41, 73],
            1,
            [8, 8, 8, 5],
        ),
        (
            "source-quant-before-blend",
            first_quant,
            None,
            [33, 33, 33, 100],
            [0, 0, 0, 77],
            1,
            [8; 4],
        ),
    ]
    .into_iter()
    .map(
        |(name, tint, native_input, scale, destination, fragments, texture_eighths)| {
            let config = SourceUnlitU8Config {
                color_scale: scale.map(|n| n as f32 / 100.0),
                rounding: U8RoundPolicy::NearestEvenReference,
            };
            let generated = generate_source_unlit_u8(&config).unwrap();
            let s = rational_source(tint.packed_rgba, scale, texture_eighths);
            let expected = rational_blend(s, destination, fragments);
            let mut plan = base.clone();
            for (i, t) in texture_eighths.iter().enumerate() {
                word(
                    &mut plan.textures[0].bytes,
                    i * 4,
                    (*t as f32 / 8.0).to_bits(),
                );
            }
            for vertex in plan.vertex_bytes.chunks_exact_mut(72) {
                for c in 0..4 {
                    word(vertex, 56 + c * 4, 1.0f32.to_bits());
                }
            }
            for c in 0..4 {
                word(&mut plan.buffers[5].bytes, c * 4, tint.model_tint_bits[c]);
            }
            if fragments == 2 {
                let original = plan.vertex_bytes.clone();
                plan.vertex_bytes.extend_from_slice(&original);
                plan.vertex_count *= 2;
            }
            let constants = plan.buffers.len();
            plan.buffers.push(DrawBuffer {
                kind: DrawBufferKind::Constant,
                bytes: generated.constant_bytes,
            });
            plan.pixel_shader.bindings = vec![
                DrawBinding {
                    kind: BindingKind::Constant,
                    slot: 0,
                    resource: ResourceRef::Buffer(constants),
                },
                DrawBinding {
                    kind: BindingKind::Read,
                    slot: 0,
                    resource: ResourceRef::Texture(0),
                },
            ];
            plan.target_format = DrawTargetFormat::Rgba8Unorm;
            plan.clear_rgba = destination.map(|b| b as f32 / 255.0);
            plan.pipeline.blend_enabled = true;
            plan.pipeline.blend = Some(DrawBlendState {
                source_rgb: DrawBlendFactor::SourceAlpha,
                destination_rgb: DrawBlendFactor::One,
                rgb_operation: DrawBlendOperation::Add,
                source_alpha: DrawBlendFactor::One,
                destination_alpha: DrawBlendFactor::Zero,
                alpha_operation: DrawBlendOperation::Add,
                write_mask: 7,
            });
            Case {
                name: name.into(),
                plan,
                config,
                tint,
                native_input,
                source_u8: s,
                destination,
                expected,
                fragments,
            }
        },
    )
    .collect();
    let config = SourceUnlitU8Config {
        color_scale: [1.0; 4],
        rounding: U8RoundPolicy::HalfUpReference,
    };
    let generated = generate_source_unlit_u8(&config).unwrap();
    let mut plan = output[0].plan.clone();
    for vertex in plan.vertex_bytes.chunks_exact_mut(72) {
        for c in 0..4 {
            word(vertex, 56 + c * 4, 1.0f32.to_bits());
        }
    }
    for c in 0..4 {
        word(&mut plan.buffers[5].bytes, c * 4, full.model_tint_bits[c]);
    }
    for (i, bits) in [0x3b008080, 0, 0, 1.0f32.to_bits()].into_iter().enumerate() {
        word(&mut plan.textures[0].bytes, i * 4, bits);
    }
    plan.buffers.last_mut().unwrap().bytes = generated.constant_bytes;
    plan.clear_rgba = [0.0, 0.0, 0.0, 77.0 / 255.0];
    output.push(Case {
        name: "half-up-below-half-regression".into(),
        plan,
        config,
        tint: full,
        native_input: None,
        source_u8: [0, 0, 0, 255],
        destination: [0, 0, 0, 77],
        expected: [0, 0, 0, 77],
        fragments: 1,
    });
    output
}
#[test]
fn source_reference_program_admission_is_bounded_and_tie_policy_explicit() {
    let config = SourceUnlitU8Config {
        color_scale: [0.33, 0.33, 0.33, 1.0],
        rounding: U8RoundPolicy::NearestEvenReference,
    };
    let valid = generate_source_unlit_u8(&config).unwrap();
    validate_program_request(&valid.request).unwrap();
    assert!(valid.request.source.contains("round(scaled_u8)"));
    assert!(!valid.request.source.contains("discard"));
    assert_eq!(
        valid.request.options.flags(),
        (1 << 11) | (1 << 13) | (1 << 2) | (1 << 14)
    );
    for source in [
        "#include <file>".to_owned(),
        "#define X 1".into(),
        "x\0y".into(),
        "x".repeat(65537),
    ] {
        let mut r = valid.request.clone();
        r.source = source;
        assert!(validate_program_request(&r).is_err());
    }
    let mut bad = valid.request.clone();
    bad.entry = "0main".into();
    assert!(validate_program_request(&bad).is_err());
    let mut bad = config.clone();
    bad.color_scale[0] = f32::NAN;
    assert!(generate_source_unlit_u8(&bad).is_err());
    let mut alternate = config.clone();
    alternate.rounding = U8RoundPolicy::HalfUpReference;
    assert!(generate_source_unlit_u8(&alternate)
        .unwrap()
        .request
        .source
        .contains("step(0.5, scaled_u8 - floor(scaled_u8))"));
    let below_half = f32::from_bits(0x3effffff);
    assert_eq!(
        (below_half + 0.5).floor(),
        1.0,
        "adding half can round a non-tie upward"
    );
    assert_eq!(
        below_half.floor()
            + if below_half - below_half.floor() >= 0.5 {
                1.0
            } else {
                0.0
            },
        0.0
    );
    let (base, _) = fixture();
    let mut bad = base.clone();
    bad.pipeline.blend_enabled = true;
    assert!(validate_draw_plan(&bad).is_err());
    let mut bad = base;
    bad.pipeline.blend_enabled = true;
    bad.pipeline.blend = Some(DrawBlendState {
        source_rgb: DrawBlendFactor::SourceAlpha,
        destination_rgb: DrawBlendFactor::One,
        rgb_operation: DrawBlendOperation::Add,
        source_alpha: DrawBlendFactor::One,
        destination_alpha: DrawBlendFactor::Zero,
        alpha_operation: DrawBlendOperation::Add,
        write_mask: 16,
    });
    assert!(validate_draw_plan(&bad).is_err());
}
#[test]
fn compiled_source_u8_reference_matches_nontie_raw_rgba8_blends() {
    let (base, mut files) = fixture();
    let cases = cases(&base);
    assert_eq!(cases[0].source_u8, [84, 17, 0, 191]);
    assert_eq!(cases[0].expected, [73, 33, 30, 77]);
    assert_eq!(cases[1].expected, [1, 0, 0, 77]);
    assert_eq!(cases[2].expected, [2, 0, 0, 77]);
    assert_eq!(cases[3].expected, [255, 255, 114, 77]);
    assert_eq!(cases[4].source_u8, [84, 17, 0, 239]);
    assert_eq!(cases[4].expected, [79, 39, 41, 73]);
    assert_eq!(cases[5].source_u8, [1, 0, 0, 191]);
    assert_eq!(cases[5].expected, [1, 0, 0, 77]);
    assert_eq!(cases[6].expected, [0, 0, 0, 77]);
    let nonce = format!(
        "u8-program-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = evidence().join(&nonce);
    fs::create_dir_all(&dir).unwrap();
    let exe = std::env::current_exe().unwrap();
    let exe_sha = file_sha(&exe);
    files.push(Identity {
        path: exe.clone(),
        sha256: exe_sha.clone(),
    });
    let compiler_path = PathBuf::from(std::env::var_os("SystemRoot").expect("Windows system root"))
        .join("System32/d3dcompiler_47.dll");
    let compiler = Identity {
        sha256: file_sha(&compiler_path),
        path: compiler_path,
    };
    files.push(compiler.clone());
    let source = generate_source_unlit_u8(&cases[0].config)
        .unwrap()
        .request
        .source;
    let source_sha = sha(source.as_bytes());
    let source_path = dir.join("reference-source.hlsl");
    write_new(&source_path, source.as_bytes());
    files.push(Identity {
        path: source_path,
        sha256: source_sha.clone(),
    });
    let alternate_source = generate_source_unlit_u8(&cases[6].config)
        .unwrap()
        .request
        .source;
    let alternate_source_sha = sha(alternate_source.as_bytes());
    let alternate_source_path = dir.join("reference-half-up-source.hlsl");
    write_new(&alternate_source_path, alternate_source.as_bytes());
    files.push(Identity {
        path: alternate_source_path,
        sha256: alternate_source_sha.clone(),
    });
    let cases_sha = sha(&serde_json::to_vec(&cases).unwrap());
    let vs_sha = sha(&base.vertex_shader.bytecode);
    let request = Request {
        nonce: nonce.clone(),
        parent_pid: std::process::id(),
        worker_exe_sha256: exe_sha.clone(),
        cases_sha256: cases_sha.clone(),
        source_sha256: source_sha.clone(),
        alternate_source_sha256: alternate_source_sha.clone(),
        original_vs_sha256: vs_sha.clone(),
        compiler: compiler.clone(),
        files: files.clone(),
        cases,
    };
    let bytes = serde_json::to_vec(&request).unwrap();
    let request_sha = sha(&bytes);
    let request_path = dir.join("request.json");
    let output = dir.join("u8-program-result.json");
    write_new(&dir.join("u8-program-predeclared-expectations.json"),&serde_json::to_vec_pretty(&json!({"schema":1,"nonce":nonce,"files":files,"source_sha256":source_sha,"alternate_source_sha256":alternate_source_sha,"cases_sha256":cases_sha,"original_vs_sha256":vs_sha,"compiler":compiler,"rounding":"Six NearestEvenReference cases and one HalfUpReference below-half regression; cached Round ties unresolved","pixel":[32,40],"corner":[4,4],"cases":request.cases.iter().map(|c|json!({"name":c.name,"colorScale":c.config.color_scale,"rounding":c.config.rounding,"sourcePacket":c.tint,"source_u8":c.source_u8,"destination":c.destination,"expected":c.expected,"fragments":c.fragments})).collect::<Vec<_>>(),"writeMask":7,"target":"Rgba8Unorm","softwareEmulatorReferenceOnly":true,"fullActualEffectsConverted":0})).unwrap());
    write_new(&request_path, &bytes);
    let receipt = supervise_software_worker(
        SoftwareWorkerCommand {
            executable: exe.clone(),
            arguments: vec![
                "--ignored".into(),
                "--exact".into(),
                "force_u8_program_worker".into(),
                "--nocapture".into(),
            ],
            environment: vec![
                (
                    "FORCE_U8_REQUEST".into(),
                    request_path.as_os_str().to_owned(),
                ),
                ("FORCE_U8_OUTPUT".into(), output.as_os_str().to_owned()),
                ("FORCE_U8_NONCE".into(), OsString::from(&nonce)),
            ],
        },
        &dir,
        &nonce,
    )
    .unwrap();
    assert_eq!(receipt.deadline_seconds, 30);
    assert_eq!(receipt.job_process_memory_limit_bytes, 512 * 1024 * 1024);
    assert_eq!(receipt.job_active_process_limit, 1);
    assert!(
        receipt.release_after_job_assignment
            && receipt.stop_reason.is_none()
            && receipt.memory_query_error.is_none()
    );
    assert!(
        receipt.memory.os_peak_working_set_bytes > 0
            && receipt.memory.os_peak_working_set_bytes <= 512 * 1024 * 1024
    );
    let result: Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    for (key, expected) in [
        ("nonce", nonce.as_str()),
        ("request_sha256", request_sha.as_str()),
        ("cases_sha256", cases_sha.as_str()),
        ("source_sha256", source_sha.as_str()),
        ("worker_exe_sha256", exe_sha.as_str()),
        ("original_vs_sha256", vs_sha.as_str()),
    ] {
        assert_eq!(result[key], expected);
    }
    assert_eq!(result["worker_pid"], receipt.owned_worker_pid);
    assert_eq!(result["parent_pid"], std::process::id());
    assert_eq!(result["files"], serde_json::to_value(&files).unwrap());
    assert_eq!(file_sha(&exe), exe_sha);
    assert_eq!(file_sha(&request_path), request_sha);
    for f in &files {
        assert_eq!(file_sha(&f.path), f.sha256);
    }
    let compiled: CompiledProgram = serde_json::from_value(result["compiled"].clone()).unwrap();
    assert_eq!(compiled.worker_nonce, nonce);
    assert_eq!(compiled.compiler.sha256, compiler.sha256);
    assert_eq!(file_sha(&compiled.compiler.path), compiler.sha256);
    assert_eq!(
        sha(&compiled.bytecode),
        result["bytecode_sha256"].as_str().unwrap()
    );
    assert_eq!(
        file_sha(&dir.join("reference-pixel.dxbc")),
        sha(&compiled.bytecode)
    );
    assert_eq!(
        compiled.flags,
        generate_source_unlit_u8(&request.cases[0].config)
            .unwrap()
            .request
            .options
            .flags()
    );
    assert_eq!(result["alternate_source_sha256"], alternate_source_sha);
    let alternate_compiled: CompiledProgram =
        serde_json::from_value(result["alternate_compiled"].clone()).unwrap();
    assert_eq!(alternate_compiled.worker_nonce, nonce);
    assert_eq!(alternate_compiled.compiler.sha256, compiler.sha256);
    assert_eq!(file_sha(&alternate_compiled.compiler.path), compiler.sha256);
    assert_eq!(
        sha(&alternate_compiled.bytecode),
        result["alternate_bytecode_sha256"].as_str().unwrap()
    );
    assert_eq!(
        file_sha(&dir.join("reference-half-up-pixel.dxbc")),
        sha(&alternate_compiled.bytecode)
    );
    assert_eq!(alternate_compiled.flags, compiled.flags);
    let draws = result["draws"].as_array().unwrap();
    assert_eq!(draws.len(), 7);
    for (c, draw) in request.cases.iter().zip(draws) {
        assert_eq!(draw["backend"], "D3D11 WARP");
        assert_eq!(draw["feature_level"], 0xb000);
        let capture: DrawCapture = serde_json::from_value(draw["capture"].clone()).unwrap();
        assert!(matches!(capture.format, DrawTargetFormat::Rgba8Unorm));
        assert_eq!(capture.raw_bytes.len(), 64 * 64 * 4);
        assert_eq!(capture.rgba32_float_le.len(), 64 * 64 * 16);
        let at = (40 * 64 + 32) * 4;
        assert_eq!(
            &capture.raw_bytes[at..at + 4],
            &c.expected,
            "{} raw reference pixel",
            c.name
        );
        let corner = (4 * 64 + 4) * 4;
        assert_eq!(
            &capture.raw_bytes[corner..corner + 4],
            &c.destination,
            "{} unchanged background",
            c.name
        );
        for (raw, normalized) in capture
            .raw_bytes
            .iter()
            .zip(capture.rgba32_float_le.chunks_exact(4))
        {
            let f = f32::from_le_bytes(normalized.try_into().unwrap());
            assert_eq!(f.to_bits(), (*raw as f32 / 255.0).to_bits());
        }
    }
    write_new(&dir.join("u8-program-verified-receipt.json"),&serde_json::to_vec_pretty(&json!({"schema":1,"nonce":nonce,"request_sha256":request_sha,"cases_sha256":cases_sha,"source_sha256":source_sha,"alternate_source_sha256":alternate_source_sha,"original_vs_sha256":vs_sha,"bytecode_sha256":sha(&compiled.bytecode),"alternate_bytecode_sha256":sha(&alternate_compiled.bytecode),"compiler":compiled.compiler,"worker_exe_sha256":exe_sha,"files":files,"worker_pid":receipt.owned_worker_pid,"parent_pid":std::process::id(),"supervisor":receipt,"compiledPrograms":2,"drawCalls":7,"checkedPixels":14,"rawChannels":56,"nonTieRationalReferencePassed":true,"halfUpBelowHalfRegression":true,"sourceQuantBeforeBlendWitness":true,"orderedProductWitness":true,"perFragmentU8StorageWitness":true,"destinationAlphaPreserved":true,"softwareEmulatorReferenceOnly":true,"physicalForceParity":false,"fullActualEffectsConverted":0})).unwrap());
    eprintln!("source U8 program WARP evidence: {}", dir.display());
}
#[test]
#[ignore]
fn force_u8_program_worker() {
    let nonce = await_software_worker_release().expect("release before compiler/device");
    let job = inspect_software_worker_job().unwrap();
    assert_eq!(job.process_memory_limit_bytes, 512 * 1024 * 1024);
    assert_eq!(job.active_process_limit, 1);
    assert!(job.kill_on_job_close);
    assert_eq!(std::env::var("FORCE_U8_NONCE").unwrap(), nonce);
    let path = PathBuf::from(std::env::var_os("FORCE_U8_REQUEST").unwrap());
    assert!(fs::metadata(&path).unwrap().len() <= 8 * 1024 * 1024);
    let bytes = fs::read(path).unwrap();
    assert!(bytes.len() <= 8 * 1024 * 1024);
    let r: Request = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(r.nonce, nonce);
    assert_ne!(r.parent_pid, std::process::id());
    assert_eq!(
        file_sha(&std::env::current_exe().unwrap()),
        r.worker_exe_sha256
    );
    assert_eq!(sha(&serde_json::to_vec(&r.cases).unwrap()), r.cases_sha256);
    assert_eq!(r.cases.len(), 7);
    assert!(r.files.len() <= 48);
    for f in &r.files {
        assert!(f.path.is_absolute());
        assert_eq!(file_sha(&f.path), f.sha256);
    }
    let generated = generate_source_unlit_u8(&r.cases[0].config).unwrap();
    assert_eq!(sha(generated.request.source.as_bytes()), r.source_sha256);
    let compiled = compile_sm5_program(&generated.request).unwrap();
    assert_eq!(compiled.compiler.sha256, r.compiler.sha256);
    assert_eq!(compiled.worker_nonce, nonce);
    let alternate_generated = generate_source_unlit_u8(&r.cases[6].config).unwrap();
    assert_eq!(
        sha(alternate_generated.request.source.as_bytes()),
        r.alternate_source_sha256
    );
    let alternate_compiled = compile_sm5_program(&alternate_generated.request).unwrap();
    assert_eq!(alternate_compiled.compiler.sha256, r.compiler.sha256);
    assert_eq!(alternate_compiled.worker_nonce, nonce);
    let output = PathBuf::from(std::env::var_os("FORCE_U8_OUTPUT").unwrap());
    write_new(
        &output.parent().unwrap().join("reference-pixel.dxbc"),
        &compiled.bytecode,
    );
    write_new(
        &output
            .parent()
            .unwrap()
            .join("reference-half-up-pixel.dxbc"),
        &alternate_compiled.bytecode,
    );
    let mut plans = Vec::new();
    for c in &r.cases {
        assert_eq!(sha(&c.plan.vertex_shader.bytecode), r.original_vs_sha256);
        assert_eq!(
            decode_force_color_packet(c.tint.packed_rgba, ForceColorCpuControls::default())
                .unwrap(),
            c.tint
        );
        if let Some(input) = c.native_input {
            assert_eq!(
                pack_force_direct_color(input, ForceColorCpuControls::default()).unwrap(),
                c.tint
            );
        }
        let g = generate_source_unlit_u8(&c.config).unwrap();
        let (selected, selected_source) =
            if matches!(c.config.rounding, U8RoundPolicy::HalfUpReference) {
                (&alternate_compiled, &alternate_generated.request.source)
            } else {
                (&compiled, &generated.request.source)
            };
        assert_eq!(&g.request.source, selected_source);
        assert_eq!(c.plan.buffers.last().unwrap().bytes, g.constant_bytes);
        let mut p = c.plan.clone();
        p.pixel_shader.bytecode = selected.bytecode.clone();
        validate_draw_plan(&p).unwrap();
        plans.push(p);
    }
    let mut draws = Vec::new();
    for p in &plans {
        draws.push(run_software_draw(p).unwrap());
    }
    write_new(&output,&serde_json::to_vec(&json!({"nonce":nonce,"request_sha256":sha(&bytes),"cases_sha256":r.cases_sha256,"source_sha256":r.source_sha256,"alternate_source_sha256":r.alternate_source_sha256,"original_vs_sha256":r.original_vs_sha256,"worker_exe_sha256":r.worker_exe_sha256,"files":r.files,"worker_pid":std::process::id(),"parent_pid":r.parent_pid,"job":job,"bytecode_sha256":sha(&compiled.bytecode),"alternate_bytecode_sha256":sha(&alternate_compiled.bytecode),"compiled":compiled,"alternate_compiled":alternate_compiled,"draws":draws})).unwrap());
}
