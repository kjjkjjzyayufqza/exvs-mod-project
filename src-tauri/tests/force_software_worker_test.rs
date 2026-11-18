//! Cooperating-worker OS job and failure receipts; no software device is created.
#![cfg(windows)]

use app_lib::format::force_software_worker::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static SERIAL: AtomicU64 = AtomicU64::new(0);
fn directory(case: &str) -> (PathBuf, String) {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .join("local-note/force-nz999-port/evidence")
        });
    let nonce = format!(
        "{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    );
    let directory = root.join(format!("software-worker-{case}-{nonce}"));
    fs::create_dir(&directory).unwrap();
    (directory, nonce)
}
fn command(directory: &std::path::Path, nonce: &str, case: &str) -> SoftwareWorkerCommand {
    SoftwareWorkerCommand {
        executable: std::env::current_exe().unwrap(),
        arguments: [
            "--ignored",
            "--exact",
            "software_worker_probe",
            "--nocapture",
            "--test-threads=1",
        ]
        .into_iter()
        .map(Into::into)
        .collect(),
        environment: vec![
            ("FORCE_WORKER_PROBE_NONCE".into(), nonce.into()),
            ("FORCE_WORKER_PROBE_CASE".into(), case.into()),
            (
                "FORCE_WORKER_PROBE_OUTPUT".into(),
                directory.join("probe.json").into_os_string(),
            ),
        ],
    }
}

#[test]
fn cooperating_worker_observes_hard_job_limits_before_work() {
    let (directory, nonce) = directory("job");
    let receipt =
        supervise_software_worker(command(&directory, &nonce, "pass"), &directory, &nonce).unwrap();
    assert!(receipt.release_after_job_assignment && receipt.memory.samples > 0);
    assert_eq!(
        receipt.job_process_memory_limit_bytes,
        SOFTWARE_WORKER_MEMORY_LIMIT
    );
    assert_eq!(receipt.job_active_process_limit, 1);
    assert!(
        receipt.seconds < SOFTWARE_WORKER_DEADLINE_SECONDS as f64 && receipt.stop_reason.is_none()
    );
    let probe: Value =
        serde_json::from_slice(&fs::read(directory.join("probe.json")).unwrap()).unwrap();
    assert_eq!(probe["nonce"], nonce);
    assert_eq!(probe["pid"], receipt.owned_worker_pid);
    assert_eq!(
        probe["job"]["process_memory_limit_bytes"],
        SOFTWARE_WORKER_MEMORY_LIMIT
    );
    assert_eq!(probe["job"]["active_process_limit"], 1);
    assert_eq!(probe["job"]["kill_on_job_close"], true);
    eprintln!("software worker evidence: {}", directory.display());
}

#[test]
fn worker_failure_keeps_logs_and_a_distinct_stopped_receipt() {
    let (directory, nonce) = directory("nonzero");
    let error = supervise_software_worker(command(&directory, &nonce, "fail"), &directory, &nonce)
        .unwrap_err();
    assert!(error.contains("evidence"));
    assert!(!directory.join("supervisor-result.json").exists());
    let receipt: SoftwareWorkerReceipt =
        serde_json::from_slice(&fs::read(directory.join("supervisor-stopped.json")).unwrap())
            .unwrap();
    assert_eq!(receipt.nonce, nonce);
    assert!(receipt.stop_reason.is_some() && receipt.release_after_job_assignment);
    assert!(fs::read_to_string(directory.join("worker-stderr.log"))
        .unwrap()
        .contains("controlled worker failure"));
    eprintln!("software worker evidence: {}", directory.display());
}

#[test]
fn invalid_or_stale_worker_contracts_fail_before_spawn() {
    let (directory, nonce) = directory("reject");
    let mut specification = command(&directory, &nonce, "pass");
    specification.executable = PathBuf::from("relative.exe");
    assert!(supervise_software_worker(specification, &directory, &nonce).is_err());
    let mut specification = command(&directory, &nonce, "pass");
    specification.environment.push((
        "force_software_worker_release_path".into(),
        "override".into(),
    ));
    assert!(supervise_software_worker(specification, &directory, &nonce).is_err());
    assert!(supervise_software_worker(
        command(&directory, &nonce, "pass"),
        &directory,
        "../invalid"
    )
    .is_err());
    fs::write(directory.join("worker-release.token"), "stale").unwrap();
    assert!(
        supervise_software_worker(command(&directory, &nonce, "pass"), &directory, &nonce)
            .unwrap_err()
            .contains("stale")
    );
    assert!(!directory.join("worker-stdout.log").exists());
    eprintln!("software worker evidence: {}", directory.display());
}

#[test]
#[ignore = "invoked only as a fresh cooperating child"]
fn software_worker_probe() {
    let released = await_software_worker_release().unwrap();
    assert_eq!(released, std::env::var("FORCE_WORKER_PROBE_NONCE").unwrap());
    let output = PathBuf::from(std::env::var_os("FORCE_WORKER_PROBE_OUTPUT").unwrap());
    let job = inspect_software_worker_job().unwrap();
    fs::write(
        output,
        serde_json::to_vec(&json!({"nonce":released,"pid":std::process::id(),"job":job})).unwrap(),
    )
    .unwrap();
    assert_ne!(
        std::env::var("FORCE_WORKER_PROBE_CASE").unwrap(),
        "fail",
        "controlled worker failure"
    );
}
