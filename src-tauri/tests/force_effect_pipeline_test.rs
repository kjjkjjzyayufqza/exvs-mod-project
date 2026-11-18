//! Current original-compute outputs are re-executed and transferred to original draw.
#![cfg(windows)]
use app_lib::format::{
    force_effect_compute::{BufferKind, ComputePlan},
    force_effect_draw::{DrawBufferKind, DrawPlan, DrawStage},
    force_effect_pipeline::*,
    force_software_worker::*,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const INST: usize = 17;
const COUNT: usize = 4;
const OBJECT: usize = 8;
const ELEMENT: usize = 5;
const DRAW_INST: usize = 5;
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
fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
fn write_new(path: &Path, b: &[u8]) {
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .unwrap();
    f.write_all(b).unwrap();
    f.sync_all().unwrap();
}
fn snapshot_ledger(bytes: &[u8]) -> PathBuf {
    static SNAPSHOT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = SNAPSHOT_LOCK.lock().unwrap();
    let directory = evidence().join("pipeline-input-ledgers");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join(format!("{}.json", sha(bytes)));
    match OpenOptions::new().create_new(true).write(true).open(&path) {
        Ok(mut file) => {
            file.write_all(bytes).unwrap();
            file.sync_all().unwrap();
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            assert_eq!(
                fs::read(&path).unwrap(),
                bytes,
                "existing ledger snapshot differs"
            );
        }
        Err(error) => panic!("immutable ledger snapshot: {error}"),
    }
    path
}
fn put(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn float(b: &mut [u8], at: usize, v: f32) {
    put(b, at, v.to_bits());
}
fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
#[derive(Clone, Serialize, Deserialize)]
struct Identity {
    path: PathBuf,
    sha256: String,
}
#[derive(Serialize, Deserialize)]
struct Request {
    nonce: String,
    parent_pid: u32,
    worker_exe_sha256: String,
    plan_sha256: String,
    program_sha256: Vec<Vec<String>>,
    files: Vec<Identity>,
    plans: Vec<PipelinePlan>,
}
fn programs(p: &PipelinePlan) -> Vec<String> {
    p.compute
        .shaders
        .iter()
        .map(|s| sha(&s.bytecode))
        .chain([
            sha(&p.draw.vertex_shader.bytecode),
            sha(&p.draw.pixel_shader.bytecode),
        ])
        .collect()
}
fn fixture() -> (PipelinePlan, Vec<Identity>) {
    let compute_gate_path = evidence().join("force-original-compute-supervised-gate.json");
    let draw_gate_path = evidence().join("force-original-draw-supervised-gate.json");
    let compute_gate_bytes = fs::read(&compute_gate_path).unwrap();
    let draw_gate_bytes = fs::read(&draw_gate_path).unwrap();
    let compute_gate: Value = serde_json::from_slice(&compute_gate_bytes).unwrap();
    let draw_gate: Value = serde_json::from_slice(&draw_gate_bytes).unwrap();
    let compute_gate_snapshot = snapshot_ledger(&compute_gate_bytes);
    let draw_gate_snapshot = snapshot_ledger(&draw_gate_bytes);
    assert_eq!(compute_gate["status"], "PASS");
    assert_eq!(draw_gate["status"], "PASS");
    let c = compute_gate["receipts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["case"] == "model-extract-construct-pipeline")
        .unwrap();
    let d = &draw_gate["receipts"][0];
    let cp = evidence()
        .join(c["folder"].as_str().unwrap())
        .join("request.json");
    let dp = evidence()
        .join(d["folder"].as_str().unwrap())
        .join("request.json");
    assert_eq!(
        file_sha(&cp),
        c["files_sha256"]["request.json"].as_str().unwrap()
    );
    assert_eq!(
        file_sha(&dp),
        d["files_sha256"]["request.json"].as_str().unwrap()
    );
    let cq = read_json(&cp);
    let dq = read_json(&dp);
    let mut compute: ComputePlan = serde_json::from_value(cq["plan"].clone()).unwrap();
    let mut draw: DrawPlan = serde_json::from_value(dq["plans"][0].clone()).unwrap();
    assert_eq!(
        sha(&serde_json::to_vec(&compute).unwrap()),
        cq["plan_sha256"].as_str().unwrap()
    );
    for (index, shader) in compute.shaders.iter().enumerate() {
        assert_eq!(
            sha(&shader.bytecode),
            c["program_sha256"][index].as_str().unwrap()
        );
    }
    assert_eq!(
        sha(&draw.vertex_shader.bytecode),
        draw_gate["executed_programs"]["efxDrawModelVS"]
            .as_str()
            .unwrap()
    );
    assert_eq!(
        sha(&draw.pixel_shader.bytecode),
        draw_gate["executed_programs"]["efxDrawModelPS"]
            .as_str()
            .unwrap()
    );
    let mut files = BTreeMap::new();
    for value in cq["files"]
        .as_array()
        .unwrap()
        .iter()
        .chain(dq["source_identities"].as_array().unwrap())
    {
        let f: Identity = serde_json::from_value(value.clone()).unwrap();
        if f.path.extension().is_some_and(|x| {
            let extension = x.to_string_lossy();
            extension.eq_ignore_ascii_case("exe") || extension.eq_ignore_ascii_case("rs")
        }) {
            // Historical requests establish input provenance. Current compiled
            // implementation sources are authenticated independently below.
            continue;
        }
        assert_eq!(file_sha(&f.path), f.sha256);
        files.insert(f.path.clone(), f);
    }
    for path in [cp, dp, compute_gate_snapshot, draw_gate_snapshot] {
        files.insert(
            path.clone(),
            Identity {
                sha256: file_sha(&path),
                path,
            },
        );
    }
    for (path, compiled) in [
        (
            "src-tauri/src/format/force_effect_pipeline.rs",
            include_bytes!("../src/format/force_effect_pipeline.rs").as_slice(),
        ),
        (
            "src-tauri/src/format/force_effect_compute.rs",
            include_bytes!("../src/format/force_effect_compute.rs").as_slice(),
        ),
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
            "src-tauri/tests/force_effect_pipeline_test.rs",
            include_bytes!("force_effect_pipeline_test.rs").as_slice(),
        ),
    ] {
        let path = root().join(path);
        let hash = sha(compiled);
        assert_eq!(file_sha(&path), hash, "compiled source identity");
        files.insert(path.clone(), Identity { path, sha256: hash });
    }
    assert_eq!(compute.steps.len(), 3);
    assert!(compute.steps.iter().all(|s| s.updates.is_empty()));
    assert_eq!(compute.buffers[INST].bytes.len(), 432);
    assert_eq!(compute.buffers[OBJECT].bytes.len(), 1920);
    assert_eq!(compute.buffers[COUNT].bytes.len(), 20);
    // These are controlled original-target inputs, not a Force actor fixture.
    for (i, x) in [-0.5f32, 0.5].into_iter().enumerate() {
        let at = i * 640;
        for lane in 0..4 {
            float(&mut compute.buffers[OBJECT].bytes, at + 144 + lane * 4, 0.0);
        }
        for (lane, v) in [x, 0.0, 0.5, 0.0].into_iter().enumerate() {
            float(&mut compute.buffers[OBJECT].bytes, at + 160 + lane * 4, v);
        }
    }
    for (key, value) in [(160, 0.25), (168, 0.5), (176, 1.0)] {
        assert_eq!(word(&compute.buffers[ELEMENT].bytes, key), 1);
        float(&mut compute.buffers[ELEMENT].bytes, key + 4, value);
    }
    draw.buffers[DRAW_INST].bytes.resize(432, 0xe9);
    assert!(matches!(
        draw.buffers[DRAW_INST].kind,
        DrawBufferKind::Structured { stride: 144 }
    ));
    draw.instance_count = 2;
    let extent = draw
        .read_extents
        .iter_mut()
        .find(|e| e.stage == DrawStage::Vertex && e.slot == 13)
        .unwrap();
    extent.first_element = 0;
    extent.element_count = 2;
    assert_eq!(word(&draw.buffers[1].bytes, 16), 0x40000);
    assert_eq!(word(&draw.buffers[1].bytes, 20), 0);
    assert_eq!(word(&draw.buffers[2].bytes, 0), 0);
    let p = PipelinePlan {
        compute,
        draw,
        transfers: vec![PipelineTransfer {
            step: 2,
            source_buffer: INST,
            destination_buffer: DRAW_INST,
        }],
        count: Some(PipelineCount {
            step: 2,
            buffer: COUNT,
            byte_offset: 16,
            max_count: 2,
        }),
        extent_counts: vec![PipelineExtentCount {
            stage: DrawStage::Vertex,
            slot: 13,
        }],
    };
    validate_pipeline_plan(&p).unwrap();
    (p, files.into_values().collect())
}

#[test]
fn pipeline_rejects_invalid_handoffs_before_any_device() {
    let (base, _) = fixture();
    let mut bad = Vec::new();
    let mut p = base.clone();
    p.compute.buffers[INST].capture = false;
    bad.push(p);
    let mut p = base.clone();
    p.transfers[0].step = 3;
    bad.push(p);
    let mut p = base.clone();
    p.draw.buffers[DRAW_INST].bytes.resize(288, 0);
    bad.push(p);
    let mut p = base.clone();
    p.transfers.push(p.transfers[0].clone());
    bad.push(p);
    let mut p = base.clone();
    p.compute.buffers[INST].kind = BufferKind::Structured {
        stride: 16,
        counter: app_lib::format::force_effect_compute::CounterMode::None,
    };
    bad.push(p);
    let mut p = base.clone();
    p.count.as_mut().unwrap().byte_offset = 17;
    bad.push(p);
    let mut p = base.clone();
    p.count.as_mut().unwrap().byte_offset = 20;
    bad.push(p);
    let mut p = base.clone();
    p.count.as_mut().unwrap().max_count = 17;
    bad.push(p);
    let mut p = base.clone();
    p.extent_counts.push(p.extent_counts[0].clone());
    bad.push(p);
    let mut p = base.clone();
    p.extent_counts[0].slot = 14;
    bad.push(p);
    let mut p = base.clone();
    p.draw
        .buffers
        .push(app_lib::format::force_effect_draw::DrawBuffer {
            kind: DrawBufferKind::TypedU32,
            bytes: vec![0; 22 * 1024 * 1024],
        });
    bad.push(p);
    for (i, p) in bad.iter().enumerate() {
        assert!(validate_pipeline_plan(p).is_err(), "invalid handoff{i}");
    }
}

#[test]
fn original_compute_capture_feeds_original_draw_with_actual_gpu_count() {
    let (live, mut files) = fixture();
    let mut zero = live.clone();
    put(&mut zero.compute.buffers[COUNT].bytes, 4, 0);
    validate_pipeline_plan(&zero).unwrap();
    let mut over = live.clone();
    over.draw.instance_count = 1;
    over.count.as_mut().unwrap().max_count = 1;
    over.draw
        .read_extents
        .iter_mut()
        .find(|e| e.stage == DrawStage::Vertex && e.slot == 13)
        .unwrap()
        .element_count = 1;
    validate_pipeline_plan(&over).unwrap();
    let plans = vec![live, zero, over];
    let nonce = format!(
        "pipeline-{}-{}",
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
    let program_sha = plans.iter().map(programs).collect::<Vec<_>>();
    let plan_sha = sha(&serde_json::to_vec(&plans).unwrap());
    let request = Request {
        nonce: nonce.clone(),
        parent_pid: std::process::id(),
        worker_exe_sha256: exe_sha.clone(),
        plan_sha256: plan_sha.clone(),
        program_sha256: program_sha.clone(),
        files: files.clone(),
        plans,
    };
    let bytes = serde_json::to_vec(&request).unwrap();
    let request_sha = sha(&bytes);
    let request_path = dir.join("request.json");
    let output = dir.join("pipeline-result.json");
    let checks = json!([{"pixel":[16,34],"rgba":[0.75,0.25,0.0625,1.0]},{"pixel":[48,34],"rgba":[0.75,0.25,0.0625,1.0]},{"pixel":[32,34],"rgba":[-0.25,-0.5,-0.75,-1.0]},{"pixel":[4,4],"rgba":[-0.25,-0.5,-0.75,-1.0]}]);
    write_new(&dir.join("pipeline-predeclared-expectations.json"),&serde_json::to_vec_pretty(&json!({"schema":1,"nonce":nonce,"files":files,"program_sha256":program_sha,"request_sha256":request_sha,"plan_sha256":plan_sha,"cases":["actual-two","actual-zero-skip","actual-two-over-max-one"],"controlledPositions":[[-0.5,0.0,0.5],[0.5,0.0,0.5]],"rotation":[0,0,0],"scale":[0.25,0.5,1.0],"checks":checks,"countCapture":{"step":2,"buffer":4,"offset":16},"transfer":{"step":2,"sourceBuffer":17,"destinationBuffer":5,"bytes":432},"noOldOutputUsed":true,"fullActualEffectsConverted":0})).unwrap());
    write_new(&request_path, &bytes);
    let receipt = supervise_software_worker(
        SoftwareWorkerCommand {
            executable: exe.clone(),
            arguments: vec![
                "--ignored".into(),
                "--exact".into(),
                "force_pipeline_worker".into(),
                "--nocapture".into(),
            ],
            environment: vec![
                (
                    "FORCE_PIPELINE_REQUEST".into(),
                    request_path.as_os_str().to_owned(),
                ),
                (
                    "FORCE_PIPELINE_OUTPUT".into(),
                    output.as_os_str().to_owned(),
                ),
                ("FORCE_PIPELINE_NONCE".into(), OsString::from(&nonce)),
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
        receipt.memory.samples > 0
            && receipt.memory.os_peak_working_set_bytes > 0
            && receipt.memory.os_peak_working_set_bytes <= 512 * 1024 * 1024
    );
    let result = read_json(&output);
    assert_eq!(result["nonce"], nonce);
    assert_eq!(result["worker_pid"], receipt.owned_worker_pid);
    assert_eq!(result["parent_pid"], std::process::id());
    assert_eq!(result["request_sha256"], request_sha);
    assert_eq!(result["plan_sha256"], plan_sha);
    assert_eq!(
        result["program_sha256"],
        serde_json::to_value(&program_sha).unwrap()
    );
    assert_eq!(result["worker_exe_sha256"], exe_sha);
    assert_eq!(result["files"], serde_json::to_value(&files).unwrap());
    assert_eq!(file_sha(&exe), exe_sha);
    assert_eq!(file_sha(&request_path), request_sha);
    for f in &files {
        assert_eq!(file_sha(&f.path), f.sha256);
    }
    let outcomes = result["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 3);
    let live = &outcomes[0]["result"];
    assert_eq!(live["count"]["actual_count"], 2);
    assert_eq!(live["draw_status"], "Executed");
    assert_eq!(live["draw"]["backend"], "D3D11 WARP");
    assert_eq!(live["draw"]["feature_level"], 0xb000);
    assert_eq!(live["draw"]["admission"]["vertex_invocations"], 6);
    let capture = live["compute"]["captures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["step"] == 2)
        .unwrap()["buffers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["buffer"] == INST)
        .unwrap();
    assert_eq!(live["transfers"][0]["bytes"], capture["bytes"]);
    let transferred: Vec<u8> = serde_json::from_value(capture["bytes"].clone()).unwrap();
    assert_eq!(transferred.len(), 432);
    assert!(
        transferred[288..].iter().all(|&b| b == 0xe9),
        "unused third row remains canary and must not be drawn"
    );
    let pixels: Vec<u8> =
        serde_json::from_value(live["draw"]["capture"]["rgba32_float_le"].clone()).unwrap();
    assert_eq!(pixels.len(), 64 * 64 * 16);
    for check in checks.as_array().unwrap() {
        let x = check["pixel"][0].as_u64().unwrap() as usize;
        let y = check["pixel"][1].as_u64().unwrap() as usize;
        for lane in 0..4 {
            let actual = f32::from_bits(word(&pixels, (y * 64 + x) * 16 + lane * 4));
            let expected = check["rgba"][lane].as_f64().unwrap() as f32;
            assert!(
                actual.is_finite() && (actual - expected).abs() <= 0.00001,
                "coupled pixel{x},{y} lane{lane}: {actual} expected{expected}"
            );
        }
    }
    let zero = &outcomes[1]["result"];
    assert_eq!(zero["count"]["actual_count"], 0);
    assert_eq!(zero["draw_status"], "SkippedZeroCount");
    assert!(zero["draw"].is_null());
    assert_eq!(zero["transfers"][0]["bytes"].as_array().unwrap().len(), 432);
    assert!(outcomes[2]["error"]
        .as_str()
        .unwrap()
        .contains("actual GPU count 2 exceeds declared maximum 1; no clamp applied"));
    write_new(&dir.join("pipeline-verified-receipt.json"),&serde_json::to_vec_pretty(&json!({"schema":1,"nonce":nonce,"request_sha256":request_sha,"plan_sha256":plan_sha,"program_sha256":program_sha,"worker_exe_sha256":exe_sha,"files":files,"worker_pid":receipt.owned_worker_pid,"parent_pid":std::process::id(),"supervisor":receipt,"cases":3,"successfulPipelines":2,"originalComputeDispatches":9,"originalDrawCalls":1,"checkedPixels":4,"checkedChannels":16,"actualCount":2,"transferBytes":432,"zeroCountDrawSkipped":true,"overMaxCountRejected":true,"readbackReupload":true,"liveNativeBindingProved":false,"fullActualEffectsConverted":0})).unwrap());
    eprintln!("original compute-to-draw WARP evidence: {}", dir.display());
}

#[test]
#[ignore]
fn force_pipeline_worker() {
    let nonce = await_software_worker_release().expect("release before any device");
    let job = inspect_software_worker_job().unwrap();
    assert_eq!(job.process_memory_limit_bytes, 512 * 1024 * 1024);
    assert_eq!(job.active_process_limit, 1);
    assert!(job.kill_on_job_close);
    assert_eq!(std::env::var("FORCE_PIPELINE_NONCE").unwrap(), nonce);
    let path = PathBuf::from(std::env::var_os("FORCE_PIPELINE_REQUEST").unwrap());
    assert!(fs::metadata(&path).unwrap().len() <= 8 * 1024 * 1024);
    let bytes = fs::read(path).unwrap();
    assert!(bytes.len() <= 8 * 1024 * 1024);
    let r: Request = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(r.nonce, nonce);
    assert_ne!(r.parent_pid, std::process::id());
    let exe_sha = file_sha(&std::env::current_exe().unwrap());
    assert_eq!(r.worker_exe_sha256, exe_sha);
    let plan_sha = sha(&serde_json::to_vec(&r.plans).unwrap());
    assert_eq!(r.plan_sha256, plan_sha);
    assert!(!r.plans.is_empty() && r.plans.len() <= 4);
    let hashes = r.plans.iter().map(programs).collect::<Vec<_>>();
    assert_eq!(hashes, r.program_sha256);
    assert!(!r.files.is_empty() && r.files.len() <= 64);
    let mut attested = BTreeSet::new();
    for f in &r.files {
        assert!(f.path.is_absolute());
        assert_eq!(file_sha(&f.path), f.sha256);
        attested.insert(f.sha256.clone());
    }
    for p in &r.plans {
        for hash in programs(p) {
            assert!(
                attested.contains(&hash),
                "every program equals an attested original file hash"
            );
        }
        validate_pipeline_plan(p).unwrap();
    }
    let mut outcomes = Vec::new();
    for p in &r.plans {
        outcomes.push(match run_software_pipeline(p) {
            Ok(result) => json!({"result":result}),
            Err(error) => json!({"error":error}),
        });
    }
    let output = PathBuf::from(std::env::var_os("FORCE_PIPELINE_OUTPUT").unwrap());
    write_new(&output,&serde_json::to_vec(&json!({"nonce":nonce,"job":job,"worker_pid":std::process::id(),"parent_pid":r.parent_pid,"request_sha256":sha(&bytes),"plan_sha256":plan_sha,"program_sha256":hashes,"worker_exe_sha256":exe_sha,"files":r.files,"outcomes":outcomes})).unwrap());
}
