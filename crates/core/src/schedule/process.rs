use std::{
    fs::{self, File},
    io,
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

const POLL: Duration = Duration::from_millis(20);

#[cfg(windows)]
mod tree {
    use std::{
        ffi::c_void,
        mem::{size_of, zeroed},
        os::windows::{io::AsRawHandle, process::CommandExt},
        process::{Child, Command},
        ptr::{from_ref, null},
    };

    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
                SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            },
            Threading::CREATE_NO_WINDOW,
        },
    };

    pub struct Tree(HANDLE);

    pub fn prepare(command: &mut Command) {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    impl Tree {
        pub fn around(child: &Child) -> Self {
            unsafe {
                let job = CreateJobObjectW(null(), null());
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();

                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

                SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    from_ref(&limits).cast::<c_void>(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE);

                Self(job)
            }
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            unsafe {
                TerminateJobObject(self.0, 1);
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(unix)]
mod tree {
    use std::{
        os::unix::process::CommandExt,
        process::{Child, Command},
    };

    pub struct Tree(libc::pid_t);

    pub fn prepare(command: &mut Command) {
        command.process_group(0);
    }

    impl Tree {
        pub fn around(child: &Child) -> Self {
            Self(child.id() as libc::pid_t)
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            unsafe {
                libc::killpg(self.0, libc::SIGKILL);
            }
        }
    }
}

use tree::{prepare, Tree};

pub struct Ended {
    pub status: Option<ExitStatus>,
    pub printed: String,
    pub errors: String,
}

fn wait(child: &mut Child, limit: Duration) -> io::Result<Option<ExitStatus>> {
    let clock = Instant::now();

    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }

        if clock.elapsed() >= limit {
            return Ok(None);
        }

        thread::sleep(POLL);
    }
}

fn text(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    let _ = fs::remove_file(path);

    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn bounded(
    command: &mut Command,
    limit: Duration,
    [printed, errors]: [&Path; 2],
) -> io::Result<Ended> {
    prepare(command);

    command
        .stdin(Stdio::null())
        .stdout(File::create(printed)?)
        .stderr(File::create(errors)?);

    let ended = command.spawn().and_then(|mut child| {
        let tree = Tree::around(&child);
        let status = wait(&mut child, limit);

        if !matches!(status, Ok(Some(_))) {
            let _ = child.kill();
        }

        drop(tree);

        let _ = child.wait();

        status
    });

    let (printed, errors) = (text(printed), text(errors));

    ended.map(|status| Ended {
        status,
        printed,
        errors,
    })
}
