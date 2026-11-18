//! Owned, hidden software-device workers for EXVS Mod Project.
//! The cooperating worker must await release before creating a software device.
//! See AGENTS.md and LICENSE; artifact and shader semantics remain caller-owned.

use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

pub const SOFTWARE_WORKER_MEMORY_LIMIT: usize = 512 * 1024 * 1024;
pub const SOFTWARE_WORKER_DEADLINE_SECONDS: u64 = 30;
const RELEASE_PATH_ENV: &str = "FORCE_SOFTWARE_WORKER_RELEASE_PATH";
const RELEASE_NONCE_ENV: &str = "FORCE_SOFTWARE_WORKER_RELEASE_NONCE";

#[derive(Clone, Debug)]
pub struct SoftwareWorkerCommand {
    pub executable: PathBuf,
    pub arguments: Vec<OsString>,
    pub environment: Vec<(OsString, OsString)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SoftwareWorkerMemory {
    pub samples: u64,
    pub sampled_private_bytes: usize,
    pub sampled_working_set_bytes: usize,
    pub os_peak_working_set_bytes: usize,
    pub os_peak_pagefile_bytes: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoftwareWorkerReceipt {
    pub nonce: String,
    pub owned_worker_pid: u32,
    pub seconds: f64,
    pub exit_status: String,
    pub deadline_seconds: u64,
    pub memory_limit_bytes: usize,
    pub memory: SoftwareWorkerMemory,
    pub job_process_memory_limit_bytes: usize,
    pub job_active_process_limit: u32,
    pub release_after_job_assignment: bool,
    pub semantic_assertions: String,
    pub memory_query_error: Option<String>,
    pub stop_reason: Option<String>,
    pub kill_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoftwareWorkerJob {
    pub process_memory_limit_bytes: usize,
    pub active_process_limit: u32,
    pub kill_on_job_close: bool,
}

/// Inspect only the calling worker's current innermost job, without PID lookup.
pub fn inspect_software_worker_job() -> Result<SoftwareWorkerJob, String> {
    #[cfg(windows)]
    {
        windows_backend::inspect_job()
    }
    #[cfg(not(windows))]
    {
        Err(fail("Windows job inspection is unavailable"))
    }
}

fn fail(message: impl std::fmt::Display) -> String {
    format!("Force software worker: {message}")
}

fn valid_nonce(nonce: &str) -> bool {
    !nonce.is_empty()
        && nonce.len() <= 128
        && nonce
            .bytes()
            .all(|value| value.is_ascii_alphanumeric() || value == b'-' || value == b'_')
}

/// Called by the cooperating child before any device or large fixture allocation.
/// The release token exists only after the parent assigned its hard memory job.
pub fn await_software_worker_release() -> Result<String, String> {
    use std::{
        fs::File,
        io::Read,
        thread,
        time::{Duration, Instant},
    };
    let path = PathBuf::from(
        std::env::var_os(RELEASE_PATH_ENV).ok_or_else(|| fail("release path is absent"))?,
    );
    let nonce = std::env::var(RELEASE_NONCE_ENV).map_err(fail)?;
    if !path.is_absolute() || !valid_nonce(&nonce) {
        return Err(fail("invalid release path or nonce"));
    }
    let started = Instant::now();
    loop {
        match File::open(&path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(129).read_to_end(&mut bytes).map_err(fail)?;
                if bytes != nonce.as_bytes() {
                    return Err(fail("release token differs from this worker nonce"));
                }
                return Ok(nonce);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(fail(error)),
        }
        if started.elapsed() >= Duration::from_secs(SOFTWARE_WORKER_DEADLINE_SECONDS) {
            return Err(fail("release deadline exceeded"));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Supervises one caller-selected cooperating worker, never an existing PID.
/// Inputs and semantic receipts must be authenticated separately by the caller.
pub fn supervise_software_worker(
    command: SoftwareWorkerCommand,
    directory: &Path,
    nonce: &str,
) -> Result<SoftwareWorkerReceipt, String> {
    if !command.executable.is_absolute()
        || !command.executable.is_file()
        || !directory.is_absolute()
        || !directory.is_dir()
        || !valid_nonce(nonce)
        || command.arguments.len() > 64
        || command.environment.len() > 64
        || command.arguments.iter().any(|value| value.len() > 4096)
        || command.environment.iter().any(|(key, value)| {
            key.len() > 256
                || value.len() > 4096
                || key.to_string_lossy().eq_ignore_ascii_case(RELEASE_PATH_ENV)
                || key
                    .to_string_lossy()
                    .eq_ignore_ascii_case(RELEASE_NONCE_ENV)
        })
    {
        return Err(fail(
            "invalid executable, evidence directory, nonce or command extent",
        ));
    }
    #[cfg(windows)]
    {
        windows_backend::run(command, directory, nonce)
    }
    #[cfg(not(windows))]
    {
        Err(fail("Windows process supervision is unavailable"))
    }
}

#[cfg(windows)]
mod windows_backend {
    use super::*;
    use std::{
        fs::{self, OpenOptions},
        io::Write,
        os::windows::{io::AsRawHandle, process::CommandExt},
        process::{Child, Command, Stdio},
        sync::Mutex,
        thread,
        time::{Duration, Instant},
    };
    use windows::Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            QueryInformationJobObject, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
        },
    };

    static SERIAL: Mutex<()> = Mutex::new(());

    struct Job(HANDLE);
    impl Drop for Job {
        fn drop(&mut self) {
            // This handle was created here, and no other process was assigned.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
    struct OwnedWorker(Child);
    impl Drop for OwnedWorker {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn K32GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            counters: *mut ProcessMemoryCounters,
            bytes: u32,
        ) -> i32;
    }
    impl SoftwareWorkerMemory {
        fn sample(&mut self, child: &Child) -> Result<(), String> {
            let mut counters = ProcessMemoryCounters {
                cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                ..Default::default()
            };
            let size = counters.cb;
            // The standard Child retains this owned process handle after exit.
            if unsafe { K32GetProcessMemoryInfo(child.as_raw_handle(), &mut counters, size) } == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            self.samples += 1;
            self.sampled_private_bytes = self.sampled_private_bytes.max(counters.private_usage);
            self.sampled_working_set_bytes = self
                .sampled_working_set_bytes
                .max(counters.working_set_size);
            self.os_peak_working_set_bytes = self
                .os_peak_working_set_bytes
                .max(counters.peak_working_set_size);
            self.os_peak_pagefile_bytes = self
                .os_peak_pagefile_bytes
                .max(counters.peak_pagefile_usage);
            Ok(())
        }
        fn exceeded(&self) -> bool {
            [
                self.sampled_private_bytes,
                self.sampled_working_set_bytes,
                self.os_peak_working_set_bytes,
                self.os_peak_pagefile_bytes,
            ]
            .into_iter()
            .any(|bytes| bytes > SOFTWARE_WORKER_MEMORY_LIMIT)
        }
    }
    fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(fail)?;
        file.write_all(bytes).map_err(fail)?;
        file.sync_all().map_err(fail)
    }
    pub(super) fn inspect_job() -> Result<SoftwareWorkerJob, String> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        unsafe {
            QueryInformationJobObject(
                None,
                JobObjectExtendedLimitInformation,
                &mut limits as *mut _ as *mut std::ffi::c_void,
                std::mem::size_of_val(&limits) as u32,
                None,
            )
        }
        .map_err(fail)?;
        if limits.BasicLimitInformation.LimitFlags & JOB_OBJECT_LIMIT_PROCESS_MEMORY
            != JOB_OBJECT_LIMIT_PROCESS_MEMORY
        {
            return Err(fail("calling worker has no process-memory job limit"));
        }
        Ok(SoftwareWorkerJob {
            process_memory_limit_bytes: limits.ProcessMemoryLimit,
            active_process_limit: if limits.BasicLimitInformation.LimitFlags
                & JOB_OBJECT_LIMIT_ACTIVE_PROCESS
                == JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            {
                limits.BasicLimitInformation.ActiveProcessLimit
            } else {
                0
            },
            kill_on_job_close: limits.BasicLimitInformation.LimitFlags
                & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                == JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        })
    }
    pub(super) fn run(
        command: SoftwareWorkerCommand,
        directory: &Path,
        nonce: &str,
    ) -> Result<SoftwareWorkerReceipt, String> {
        let _serial = SERIAL
            .lock()
            .map_err(|_| fail("supervisor lock poisoned"))?;
        let release = directory.join("worker-release.token");
        if fs::symlink_metadata(&release).is_ok() {
            return Err(fail("stale release token exists"));
        }
        let stdout = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join("worker-stdout.log"))
            .map_err(fail)?;
        let stderr = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join("worker-stderr.log"))
            .map_err(fail)?;
        let job = Job(unsafe { CreateJobObjectW(None, None) }.map_err(fail)?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.ProcessMemoryLimit = SOFTWARE_WORKER_MEMORY_LIMIT;
        unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const std::ffi::c_void,
                std::mem::size_of_val(&limits) as u32,
            )
        }
        .map_err(fail)?;
        let mut worker = OwnedWorker(
            Command::new(command.executable)
                .args(command.arguments)
                .envs(command.environment)
                .env(RELEASE_PATH_ENV, &release)
                .env(RELEASE_NONCE_ENV, nonce)
                .stdin(Stdio::null())
                .stdout(Stdio::from(stdout))
                .stderr(Stdio::from(stderr))
                .creation_flags(0x0800_0000 | 0x0000_4000)
                .spawn()
                .map_err(fail)?,
        );
        let started = Instant::now();
        let mut memory = SoftwareWorkerMemory::default();
        let assign_error =
            unsafe { AssignProcessToJobObject(job.0, HANDLE(worker.0.as_raw_handle())) }
                .err()
                .map(|error| error.to_string());
        let release_result = if assign_error.is_none() {
            // Publish only a complete token: a racing child must never read an
            // empty or partially written file and mistake it for a wrong nonce.
            let pending = directory.join("worker-release.pending");
            write_new(&pending, nonce.as_bytes())
                .and_then(|()| fs::rename(&pending, &release).map_err(fail))
        } else {
            Err(fail(assign_error.as_ref().unwrap()))
        };
        let released = release_result.is_ok();
        let mut stop_reason = release_result.err();
        let mut memory_error = None;
        let mut kill_error = None;
        let status = loop {
            if let Some(status) = worker.0.try_wait().map_err(fail)? {
                let _ = memory.sample(&worker.0);
                break status;
            }
            memory_error = memory.sample(&worker.0).err();
            if memory_error.is_some()
                || memory.exceeded()
                || started.elapsed() >= Duration::from_secs(SOFTWARE_WORKER_DEADLINE_SECONDS)
            {
                stop_reason
                    .get_or_insert_with(|| "memory query, memory budget or deadline failed".into());
            }
            if stop_reason.is_some() {
                kill_error = worker.0.kill().err().map(|error| error.to_string());
                break worker.0.wait().map_err(fail)?;
            }
            thread::sleep(Duration::from_millis(20));
        };
        if memory.samples == 0
            || memory.exceeded()
            || started.elapsed() >= Duration::from_secs(SOFTWARE_WORKER_DEADLINE_SECONDS)
            || !status.success()
        {
            stop_reason
                .get_or_insert_with(|| "worker did not complete within all process limits".into());
        }
        let receipt = SoftwareWorkerReceipt {
            nonce: nonce.into(),
            owned_worker_pid: worker.0.id(),
            seconds: started.elapsed().as_secs_f64(),
            exit_status: status.to_string(),
            deadline_seconds: SOFTWARE_WORKER_DEADLINE_SECONDS,
            memory_limit_bytes: SOFTWARE_WORKER_MEMORY_LIMIT,
            memory,
            job_process_memory_limit_bytes: SOFTWARE_WORKER_MEMORY_LIMIT,
            job_active_process_limit: 1,
            release_after_job_assignment: released,
            semantic_assertions: "performed separately by the parent".into(),
            memory_query_error: memory_error,
            stop_reason,
            kill_error,
        };
        let name = if receipt.stop_reason.is_none() {
            "supervisor-result.json"
        } else {
            "supervisor-stopped.json"
        };
        write_new(
            &directory.join(name),
            &serde_json::to_vec_pretty(&receipt).map_err(fail)?,
        )?;
        if let Some(reason) = &receipt.stop_reason {
            return Err(fail(format!("{reason}; evidence {}", directory.display())));
        }
        Ok(receipt)
    }
}
