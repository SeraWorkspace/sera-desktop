use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, Once},
    thread,
    time::{Duration, Instant},
};

const EVERY: Duration = Duration::from_millis(25);
const KEPT: usize = 2400;

#[cfg(windows)]
mod os {
    use std::{mem, time::Duration};

    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
    };

    pub fn resident() -> Option<u64> {
        let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { mem::zeroed() };
        let size = mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let read = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
        (read != 0).then_some(counters.WorkingSetSize as u64)
    }

    fn ticks(time: &FILETIME) -> u64 {
        (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
    }

    pub fn cpu() -> Option<Duration> {
        let mut times: [FILETIME; 4] = unsafe { mem::zeroed() };
        let [created, exited, kernel, user] = &mut times;
        let read = unsafe { GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user) };
        (read != 0).then(|| Duration::from_nanos((ticks(kernel) + ticks(user)) * 100))
    }
}

#[cfg(unix)]
mod os {
    use std::{mem, time::Duration};

    pub fn cpu() -> Option<Duration> {
        let mut usage: libc::rusage = unsafe { mem::zeroed() };
        let read = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
        let seconds = |time: libc::timeval| {
            Duration::from_secs(time.tv_sec.max(0) as u64)
                + Duration::from_micros(time.tv_usec.max(0) as u64)
        };
        (read == 0).then(|| seconds(usage.ru_utime) + seconds(usage.ru_stime))
    }

    #[cfg(target_os = "macos")]
    pub fn resident() -> Option<u64> {
        let mut info: libc::proc_taskinfo = unsafe { mem::zeroed() };
        let size = mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        let read = unsafe {
            libc::proc_pidinfo(
                libc::getpid(),
                libc::PROC_PIDTASKINFO,
                0,
                (&mut info as *mut libc::proc_taskinfo).cast(),
                size,
            )
        };
        (read == size).then_some(info.pti_resident_size)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn resident() -> Option<u64> {
        let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
        let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
        let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        (size > 0).then(|| pages * size as u64)
    }
}

#[cfg(not(any(windows, unix)))]
mod os {
    use std::time::Duration;

    pub fn resident() -> Option<u64> {
        None
    }

    pub fn cpu() -> Option<Duration> {
        None
    }
}

pub use os::{cpu, resident};

static SAMPLES: Mutex<VecDeque<(Instant, u64)>> = Mutex::new(VecDeque::new());
static SAMPLER: Once = Once::new();

fn samples() -> MutexGuard<'static, VecDeque<(Instant, u64)>> {
    SAMPLES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn sample() {
    if let Some(bytes) = resident() {
        let mut samples = samples();
        samples.push_back((Instant::now(), bytes));
        while samples.len() > KEPT {
            samples.pop_front();
        }
    }
}

pub fn watch() {
    SAMPLER.call_once(|| {
        let _ = thread::Builder::new()
            .name("sera-memory".into())
            .spawn(|| loop {
                sample();
                thread::sleep(EVERY);
            });
    });
}

pub fn peak(began: Instant, ended: Instant) -> Option<u64> {
    sample();
    samples()
        .iter()
        .filter(|(at, _)| *at >= began && *at <= ended + EVERY)
        .map(|(_, bytes)| *bytes)
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_memory_and_cpu_and_keeps_the_peak_of_a_window() {
        let resident = resident().unwrap();
        assert!(resident > 1 << 20);
        let began = Instant::now();
        watch();
        let held: Vec<u8> = vec![1; 64 << 20];
        let spent = (0..5_000_000u64).fold(0u64, |sum, n| sum.wrapping_add(n * n));
        thread::sleep(EVERY * 2);
        let peak = peak(began, Instant::now()).unwrap();
        assert!(peak >= resident + (16 << 20), "{peak} {resident}");
        assert!(cpu().unwrap() > Duration::ZERO);
        assert!(held.len() as u64 + spent > 0);
    }
}
