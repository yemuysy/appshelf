//! Only read-only WinGet exports belong in the job. An installer must finish on its own.
use crate::{manual_names, parse_inventory, read_text, unique, winget, Manifest, Result, MAX};
use std::{
    fs,
    io::{self, Read},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::{ChildExt, CommandExt},
    },
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::ERROR_BROKEN_PIPE,
    System::{
        JobObjects::*,
        Pipes::PeekNamedPipe,
        Threading::{ResumeThread, CREATE_NO_WINDOW, CREATE_SUSPENDED},
    },
};

const TIMEOUT: Duration = Duration::from_secs(100);

struct ExportFolder(PathBuf);
impl ExportFolder {
    fn new() -> Result<Self> {
        let dir = std::env::temp_dir().join(format!("appshelf-{}", unique()));
        fs::create_dir(&dir).map_err(|_| "write")?;
        Ok(Self(dir))
    }

    fn file(&self) -> PathBuf {
        self.0.join("packages.json")
    }

    fn clean(&self) -> bool {
        // Remove only our own output, never a directory tree.
        let _ = fs::remove_file(self.file());
        match fs::remove_dir(&self.0) {
            Ok(()) => true,
            Err(e) => e.kind() == io::ErrorKind::NotFound,
        }
    }
}
impl Drop for ExportFolder {
    fn drop(&mut self) {
        self.clean();
    }
}

pub(super) fn export(cancel: &AtomicBool) -> Result<(Manifest, Vec<String>)> {
    let mut cmd = Command::new(winget()?);
    let folder = ExportFolder::new()?;
    cmd.args([
        "export",
        "--source",
        "winget",
        "--include-versions",
        "--disable-interactivity",
        "--output",
    ])
    .arg(folder.file());
    let result = run(&mut cmd, cancel, TIMEOUT).and_then(|log| {
        let (mut manifest, multiple) = parse_inventory(&read_text(&folder.file())?)?;
        manifest.manual = manual_names(&String::from_utf8_lossy(&log));
        Ok((manifest, multiple))
    });
    // Antivirus or a terminating child can briefly keep an open handle.
    for _ in 0..10 {
        if folder.clean() {
            return result;
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err("scanCleanup")
}

fn job() -> Result<OwnedHandle> {
    // SAFETY: an unnamed, non-inheritable job has one owner. The size matches the
    // initialized structure that remains live until SetInformationJobObject returns.
    unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err("scanGuard");
        }
        let handle = OwnedHandle::from_raw_handle(raw);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
        {
            return Err("scanGuard");
        }
        Ok(handle)
    }
}

fn run(cmd: &mut Command, cancel: &AtomicBool, timeout: Duration) -> Result<Vec<u8>> {
    if cancel.load(Ordering::Acquire) {
        return Err("scanCancelled");
    }
    let job = job()?;
    let start = Instant::now();
    let mut child = cmd
        .creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "noWinget")?;
    // SAFETY: each handle stays owned for the call. Assign before the first
    // instruction so a fast child cannot spawn a descendant outside our job.
    let started = unsafe {
        AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) != 0
            && ResumeThread(child.main_thread_handle().as_raw_handle()) == 1
    };
    let result = if started {
        poll(&mut child, cancel, start, timeout)
    } else {
        Err("scanGuard")
    };
    drop(job);
    if result.is_err() {
        // Also covers assignment failure, when the suspended child has no job.
        let _ = child.kill();
    }
    child.wait().map_err(|_| "scanFailed")?;
    result
}

fn poll(
    child: &mut Child,
    cancel: &AtomicBool,
    start: Instant,
    timeout: Duration,
) -> Result<Vec<u8>> {
    let mut pipe = child.stdout.take().ok_or("scanFailed")?;
    let mut log = Vec::new();
    let mut buf = [0u8; 16384];
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err("scanCancelled");
        }
        if start.elapsed() >= timeout {
            return Err("timeout");
        }
        let exited = child.try_wait().map_err(|_| "scanFailed")?;
        let n = available(&pipe)?.min(buf.len());
        if n > 0 {
            // A single reader consumes only already-buffered bytes. Drain excess
            // output too, so a full pipe cannot block an otherwise valid export.
            pipe.read_exact(&mut buf[..n]).map_err(|_| "scanFailed")?;
            let keep = n.min(MAX as usize - log.len());
            log.extend_from_slice(&buf[..keep]);
        } else if let Some(status) = exited {
            return if status.success() {
                Ok(log)
            } else {
                Err("scanFailed")
            };
        } else {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn available(pipe: &ChildStdout) -> Result<usize> {
    let mut count = 0;
    // SAFETY: pipe owns a live read handle. No read buffer is requested.
    if unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut count,
            null_mut(),
        )
    } != 0
    {
        Ok(count as usize)
    } else if io::Error::last_os_error().raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) {
        Ok(0)
    } else {
        Err("scanFailed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn helper(mode: &str) -> Command {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "scan::tests::synthetic_child", "--nocapture"])
            .env("APPSHELF_TEST_CHILD", mode);
        cmd
    }

    #[test]
    fn synthetic_child() {
        match std::env::var("APPSHELF_TEST_CHILD").as_deref() {
            Ok("wait") => thread::sleep(Duration::from_secs(20)),
            Ok("pipe") => {
                // The job must reap this descendant even after the direct child exits.
                #[allow(clippy::zombie_processes)]
                let _child = helper("wait")
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .unwrap();
                println!("inherited");
            }
            Ok("volume") => {
                let mut out = std::io::stdout().lock();
                for _ in 0..320 {
                    out.write_all(&[b'x'; 16384]).unwrap();
                }
            }
            _ => (),
        }
    }

    #[test]
    fn bounded_output_and_inherited_stdout() {
        let flag = AtomicBool::new(false);
        let data = run(&mut helper("pipe"), &flag, Duration::from_secs(15)).unwrap();
        assert!(data.windows(9).any(|w| w == b"inherited"));
        let data = run(&mut helper("volume"), &flag, Duration::from_secs(30)).unwrap();
        assert_eq!(data.len(), MAX as usize);
    }

    #[test]
    fn cancel_timeout_and_cleanup() {
        let flag = AtomicBool::new(false);
        let folder = ExportFolder::new().unwrap();
        let output = folder.file();
        fs::write(&output, b"synthetic").unwrap();
        assert_eq!(
            run(&mut helper("wait"), &flag, Duration::from_millis(200)),
            Err("timeout")
        );
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(200));
                flag.store(true, Ordering::Release)
            });
            assert_eq!(
                run(&mut helper("wait"), &flag, Duration::from_secs(10)),
                Err("scanCancelled")
            );
        });
        assert_eq!(
            run(&mut helper("wait"), &flag, TIMEOUT),
            Err("scanCancelled")
        );
        drop(folder);
        assert!(!output.exists());
        assert!(!output.parent().unwrap().exists());
    }
}
