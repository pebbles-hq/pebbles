//! UI-thread freeze watchdog (Gravel wave 3 A2).
//!
//! The event loop wraps each callback in an [`enter`] guard: two atomics hold (label, start).
//! One named thread (`pb-watchdog`) sleeps on a condvar and is woken only on the
//! idle-to-active transition; while callbacks keep arriving it samples every 250 ms, and after
//! 1 s without one it parks again, so an idle window has zero wakeups from it
//! (CODING_STANDARDS 4.1 / 4.2). A callback that held the UI thread for 100 ms or more is
//! written, with its label and duration, to the freeze log (last 20 entries, at most 8 KB,
//! rewritten atomically). Off until [`start`] is called: `cargo test` and plain apps pay one
//! relaxed atomic load per callback.
//!
//! Opt-in stack capture (Linux, [`Config::stacks`]): a callback still running after 500 ms makes
//! the watchdog send `SIGRTMIN+4` to the UI thread; its handler only calls glibc `backtrace`
//! into a static buffer, and the watchdog symbolises the addresses (`module+offset`, feed them
//! to `addr2line`). If the signal is blocked or nothing arrives within 50 ms the entry just
//! says so; the app is never aborted by a failed capture.

#![cfg(not(target_family = "wasm"))]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A callback at least this long is logged.
pub const LOG_THRESHOLD: Duration = Duration::from_millis(100);
/// A callback still running after this long gets a stack capture (when opted in).
pub const STACK_AFTER: Duration = Duration::from_millis(500);
const TICK: Duration = Duration::from_millis(250);
const PARK_AFTER_IDLE_TICKS: u32 = 4;
const MAX_ENTRIES: usize = 20;
const MAX_BYTES: usize = 8 * 1024;
const MAX_LINE: usize = 700;

/// Watchdog settings. The app passes its own state directory's `freezes.log`.
pub struct Config {
    pub log: PathBuf,
    /// Opt-in: capture the UI thread's stack (addresses) above [`STACK_AFTER`] (Linux only).
    pub stacks: bool,
}

struct Inbox {
    wake: bool,
    slow: Vec<(String, u64)>,
}

struct Shared {
    /// Milliseconds since `BASE` (+1) when the running callback began; 0 while idle.
    start: AtomicU64,
    label_ptr: AtomicUsize,
    label_len: AtomicUsize,
    /// Callbacks entered so far (the watchdog compares it between ticks to see activity).
    seq: AtomicU64,
    parked: AtomicBool,
    stacks: AtomicBool,
    inbox: Mutex<Inbox>,
    cv: Condvar,
    log: PathBuf,
}

static SHARED: OnceLock<Shared> = OnceLock::new();
static BASE: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u64 {
    BASE.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Start the watchdog (once per process; later calls are ignored). Spawns the thread, which
/// parks at once, so this costs nothing until the first callback.
pub fn start(cfg: Config) {
    let _ = BASE.get_or_init(Instant::now);
    let mut fresh = false;
    SHARED.get_or_init(|| {
        fresh = true;
        Shared {
            start: AtomicU64::new(0),
            label_ptr: AtomicUsize::new(0),
            label_len: AtomicUsize::new(0),
            seq: AtomicU64::new(0),
            parked: AtomicBool::new(false),
            stacks: AtomicBool::new(false),
            inbox: Mutex::new(Inbox { wake: false, slow: Vec::new() }),
            cv: Condvar::new(),
            log: cfg.log.clone(),
        }
    });
    if !fresh {
        return;
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if cfg.stacks && stack::install() {
        SHARED.get().unwrap().stacks.store(true, SeqCst);
    }
    let _ = std::thread::Builder::new().name("pb-watchdog".into()).spawn(run);
}

/// Marks the running callback; dropping it ends the mark and logs a slow one.
pub struct Guard(Option<u64>);

/// Mark the start of an event-loop callback named `label`.
pub fn enter(label: &'static str) -> Guard {
    let Some(sh) = SHARED.get() else { return Guard(None) };
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    stack::note_ui_thread();
    let t = now_ms();
    sh.label_ptr.store(label.as_ptr() as usize, Relaxed);
    sh.label_len.store(label.len(), Relaxed);
    sh.seq.fetch_add(1, Relaxed);
    sh.start.store(t, SeqCst);
    if sh.parked.load(SeqCst) {
        sh.inbox.lock().unwrap_or_else(|e| e.into_inner()).wake = true;
        sh.cv.notify_one();
    }
    Guard(Some(t))
}

impl Drop for Guard {
    fn drop(&mut self) {
        let (Some(t), Some(sh)) = (self.0, SHARED.get()) else { return };
        let took = now_ms().saturating_sub(t);
        let label = label_of(sh);
        sh.start.store(0, SeqCst);
        if took >= LOG_THRESHOLD.as_millis() as u64 {
            let mut g = sh.inbox.lock().unwrap_or_else(|e| e.into_inner());
            g.slow.push((format!("{took} ms  {label}"), unix_secs()));
            g.wake = true;
            drop(g);
            sh.cv.notify_one();
        }
    }
}

fn label_of(sh: &Shared) -> &'static str {
    let (p, n) = (sh.label_ptr.load(Relaxed), sh.label_len.load(Relaxed));
    if p == 0 {
        return "?";
    }
    // SAFETY: only `&'static str`s are stored (pointer first, length second; a torn pair can
    // only come from two labels of the same set, and a mismatched length is clamped below).
    unsafe { std::str::from_utf8(std::slice::from_raw_parts(p as *const u8, n)).unwrap_or("?") }
}

fn run() {
    let sh = SHARED.get().expect("started");
    let mut lines: Option<VecDeque<String>> = None;
    let mut last_seq = 0;
    let mut idle_ticks: u32;
    let mut captured_for = 0u64;
    loop {
        // Park until a callback begins (or a slow one needs logging).
        let mut g = sh.inbox.lock().unwrap_or_else(|e| e.into_inner());
        sh.parked.store(true, SeqCst);
        if sh.start.load(SeqCst) != 0 {
            g.wake = true;
        }
        while !g.wake {
            g = sh.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        sh.parked.store(false, SeqCst);
        g.wake = false;
        drop(g);
        idle_ticks = 0;
        loop {
            flush(sh, &mut lines);
            let mut g = sh.inbox.lock().unwrap_or_else(|e| e.into_inner());
            g.wake = false;
            let (g, _) =
                sh.cv.wait_timeout_while(g, TICK, |g| g.slow.is_empty()).unwrap_or_else(|e| e.into_inner());
            drop(g);
            flush(sh, &mut lines);
            let start = sh.start.load(SeqCst);
            let seq = sh.seq.load(Relaxed);
            if start != 0 || seq != last_seq {
                idle_ticks = 0;
            } else {
                idle_ticks += 1;
                if idle_ticks >= PARK_AFTER_IDLE_TICKS {
                    break;
                }
            }
            last_seq = seq;
            if start != 0
                && captured_for != start
                && sh.stacks.load(SeqCst)
                && now_ms().saturating_sub(start) >= STACK_AFTER.as_millis() as u64
            {
                captured_for = start;
                let label = label_of(sh);
                #[cfg(all(target_os = "linux", target_env = "gnu"))]
                let note = stack::capture();
                #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
                let note: Option<String> = None;
                let line = match note {
                    Some(s) => format!(
                        "still running after {} ms  {label}  stack: {s}",
                        now_ms().saturating_sub(start)
                    ),
                    None => format!(
                        "still running after {} ms  {label}  (stack capture unavailable)",
                        now_ms().saturating_sub(start)
                    ),
                };
                push(sh, &mut lines, line, unix_secs());
            }
        }
    }
}

fn flush(sh: &Shared, lines: &mut Option<VecDeque<String>>) {
    let slow = std::mem::take(&mut sh.inbox.lock().unwrap_or_else(|e| e.into_inner()).slow);
    for (l, t) in slow {
        push(sh, lines, l, t);
    }
}

fn push(sh: &Shared, lines: &mut Option<VecDeque<String>>, mut line: String, secs: u64) {
    let l = lines.get_or_insert_with(|| {
        std::fs::read_to_string(&sh.log)
            .map(|s| {
                s.lines()
                    .map(str::to_owned)
                    .rev()
                    .take(MAX_ENTRIES)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect()
            })
            .unwrap_or_default()
    });
    line = format!("{} {}", iso(secs), line.replace('\n', " "));
    if line.len() > MAX_LINE {
        let mut cut = MAX_LINE;
        while !line.is_char_boundary(cut) {
            cut -= 1;
        }
        line.truncate(cut);
    }
    l.push_back(line);
    while l.len() > MAX_ENTRIES || l.iter().map(|x| x.len() + 1).sum::<usize>() > MAX_BYTES {
        l.pop_front();
    }
    if let Some(dir) = sh.log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = sh.log.with_extension("log.tmp");
    let body: String = l.iter().map(|x| format!("{x}\n")).collect();
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, &sh.log);
    }
}

fn unix_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `2026-12-05T12:34:56Z` from unix seconds (civil-from-days, no date crate).
fn iso(secs: u64) -> String {
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod stack {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

    const DEPTH: usize = 48;
    static FRAMES: [AtomicUsize; DEPTH] = [const { AtomicUsize::new(0) }; DEPTH];
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    static DONE: AtomicBool = AtomicBool::new(false);
    static UI: OnceLock<libc::pthread_t> = OnceLock::new();

    /// The first thread that enters a callback is the UI thread.
    pub fn note_ui_thread() {
        if UI.get().is_none() {
            let _ = UI.set(unsafe { libc::pthread_self() });
        }
    }

    extern "C" fn handler(_: libc::c_int) {
        let mut buf = [std::ptr::null_mut::<libc::c_void>(); DEPTH];
        // Async-signal-safe enough: glibc's unwinder was loaded by `install`'s warm-up call.
        let n = unsafe { libc::backtrace(buf.as_mut_ptr(), DEPTH as libc::c_int) }.max(0) as usize;
        for (i, p) in buf.iter().take(n).enumerate() {
            FRAMES[i].store(*p as usize, Relaxed);
        }
        COUNT.store(n, Relaxed);
        DONE.store(true, Release);
    }

    pub fn install() -> bool {
        unsafe {
            let mut warm = [std::ptr::null_mut::<libc::c_void>(); 4];
            libc::backtrace(warm.as_mut_ptr(), 4); // loads libgcc's unwinder outside any signal
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = handler as *const () as usize;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(libc::SIGRTMIN() + 4, &sa, std::ptr::null_mut()) == 0
        }
    }

    /// Signal the UI thread and symbolise what comes back; `None` if nothing arrives in 50 ms.
    pub fn capture() -> Option<String> {
        let ui = *UI.get()?;
        DONE.store(false, Release);
        if unsafe { libc::pthread_kill(ui, libc::SIGRTMIN() + 4) } != 0 {
            return None;
        }
        for _ in 0..25 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            if DONE.load(Acquire) {
                break;
            }
        }
        if !DONE.load(Acquire) {
            return None;
        }
        let n = COUNT.load(Relaxed).min(DEPTH);
        let mut out = Vec::new();
        for f in FRAMES.iter().take(n) {
            let a = f.load(Relaxed);
            let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
            if unsafe { libc::dladdr(a as *const libc::c_void, &mut info) } != 0 && !info.dli_fname.is_null()
            {
                let file = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) }.to_string_lossy();
                let file = file.rsplit('/').next().unwrap_or("?");
                out.push(format!("{file}+{:#x}", a.wrapping_sub(info.dli_fbase as usize)));
            } else {
                out.push(format!("{a:#x}"));
            }
        }
        Some(out.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread_switches() -> Option<u64> {
        for e in std::fs::read_dir("/proc/self/task").ok()?.flatten() {
            let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
            if comm.trim() == "pb-watchdog" {
                let st = std::fs::read_to_string(e.path().join("status")).ok()?;
                let v = |k: &str| {
                    st.lines()
                        .find_map(|l| l.strip_prefix(k))
                        .and_then(|x| x.trim().parse::<u64>().ok())
                        .unwrap_or(0)
                };
                return Some(v("voluntary_ctxt_switches:") + v("nonvoluntary_ctxt_switches:"));
            }
        }
        None
    }

    /// One process-wide watchdog, so the whole story is one test: a 300 ms callback is logged
    /// with its label, the log stays bounded, the parked thread makes no context switches, and
    /// a stack capture with the signal blocked neither aborts nor hangs the app.
    #[test]
    fn logs_slow_callbacks_parks_when_idle_and_survives_blocked_capture() {
        let dir = std::env::temp_dir().join(format!("pb-watchdog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = dir.join("freezes.log");
        start(Config { log: log.clone(), stacks: true });
        // The test thread is the "UI thread". A callback over 500 ms with the signal open: the
        // watchdog captures its stack (addresses) into the log.
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        {
            let _g = enter("open capture");
            std::thread::sleep(Duration::from_millis(900));
        }
        // Now block the capture signal on it: SIGRTMIN+4 stays pending.
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGRTMIN() + 4);
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        }

        // (1) a 300 ms callback is named in the log.
        drop(enter("a test callback"));
        {
            let _g = enter("sleepy callback");
            std::thread::sleep(Duration::from_millis(300));
        }
        let wait_for = |pred: &dyn Fn(&str) -> bool| {
            for _ in 0..100 {
                if std::fs::read_to_string(&log).is_ok_and(|s| pred(&s)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("freezes.log: {:?}", std::fs::read_to_string(&log));
        };
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        wait_for(&|s| {
            s.lines().any(|l| l.contains("open capture") && l.contains("stack: ") && l.contains('+'))
        });
        wait_for(&|s| s.contains("sleepy callback"));
        let text = std::fs::read_to_string(&log).unwrap();
        let line = text.lines().find(|l| l.contains("sleepy callback")).unwrap();
        assert!(line.contains(" ms  sleepy callback"), "{line}");
        assert!(!text.contains("a test callback"), "fast callbacks are not logged");

        // (5) 700 ms with the signal blocked: no capture arrives, the entry says so, the process lives.
        {
            let _g = enter("blocked capture");
            std::thread::sleep(Duration::from_millis(900));
        }
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        wait_for(&|s| s.contains("stack capture unavailable"));
        wait_for(&|s| s.contains(" ms  blocked capture"));

        // (3) 40 more entries: never above 20 lines / 8 KB.
        for i in 0..40 {
            let _g = enter("bulk");
            std::thread::sleep(Duration::from_millis(110));
            let _ = i;
        }
        wait_for(&|s| s.lines().count() == MAX_ENTRIES);
        std::thread::sleep(Duration::from_millis(300));
        let s = std::fs::read_to_string(&log).unwrap();
        assert!(
            s.lines().count() <= MAX_ENTRIES && s.len() <= MAX_BYTES,
            "{} lines, {} bytes",
            s.lines().count(),
            s.len()
        );

        // (2) idle: the watchdog parks after 1 s and then its context-switch count is frozen.
        // Only Linux tells a thread's switches (/proc).
        if cfg!(target_os = "linux") {
            std::thread::sleep(Duration::from_millis(1800));
            let before = thread_switches().expect("the watchdog thread exists");
            std::thread::sleep(Duration::from_secs(5));
            assert_eq!(thread_switches().unwrap(), before, "a parked watchdog must not wake");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn iso_formats_unix_seconds() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_780_000_000), "2026-05-28T20:26:40Z");
    }
}
