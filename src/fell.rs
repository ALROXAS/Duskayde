//! When Duskayde falls over (the graphics driver was replaced under it, a mistake of ours): why goes into data\crash.txt, and it comes back by itself.
use std::{fs, io::Write, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, sync::{atomic::{AtomicBool, Ordering::SeqCst}, OnceLock}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, WaitForSingleObject}};

pub const AFTER: &str = "--after";
pub const WHOLE: &str = "--whole"; // only gives Windows its whole taskbar back
const TIMES: u32 = 3; // so often in a row, then it stays away
const CALM: Duration = Duration::from_secs(300); // it ran this long: the next fall is a new story

struct Me { dir: PathBuf, since: Instant, times: u32, guarded: bool }
static ME: OnceLock<Me> = OnceLock::new();
static ONCE: AtomicBool = AtomicBool::new(false);

/// How often in a row it fell, with this fall. None = it stays away
fn again(times: u32, ran: Duration, guarded: bool) -> Option<u32> {
    if guarded && ran < Duration::from_secs(20) { return None; } // right after an update the version before watches, and takes its place again
    let n = if ran >= CALM { 1 } else { times + 1 };
    (n <= TIMES).then_some(n)
}
fn note(dir: &Path, why: &str) {
    let f = dir.join("crash.txt");
    if fs::metadata(&f).is_ok_and(|m| m.len() > 40_000) { let _ = fs::rename(&f, dir.join("crash-old.txt")); }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(f) { let _ = writeln!(f, "{}  {}  {why}", crate::shell::now(), crate::selfup::name(crate::selfup::VERSION)); }
}
fn fell(why: &str) {
    let Some(m) = ME.get() else { return };
    if ONCE.swap(true, SeqCst) { return; }
    let n = again(m.times, m.since.elapsed(), m.guarded);
    note(&m.dir, &format!("{why}  ran {} s, {}", m.since.elapsed().as_secs(), if n.is_some() { "comes back" } else { "stays away" }));
    let Ok(e) = std::env::current_exe() else { return };
    let mut c = Command::new(e);
    match n { Some(n) => c.args([AFTER, &std::process::id().to_string(), &n.to_string()]), None => c.arg(WHOLE) };
    let _ = c.creation_flags(0x0800_0000).spawn();
}
unsafe extern "system" fn fault(x: *const *const u32) -> i32 {
    #[link(name = "windows.0.52.0")]
    extern "system" { fn GetModuleHandleW(n: *const u16) -> isize; }
    let r = *x; // code, flags, next, address
    fell(&format!("fault {:#x} at {:#x}, we begin at {:#x}", *r, *(r as *const usize).add(2), GetModuleHandleW(std::ptr::null())));
    0 // Windows ends it and writes its own note
}
/// a = what we were started with
pub fn watch(dir: &Path, a: &[String]) {
    #[link(name = "windows.0.52.0")]
    extern "system" { fn SetUnhandledExceptionFilter(f: unsafe extern "system" fn(*const *const u32) -> i32) -> usize; }
    let _ = ME.set(Me { dir: dir.into(), since: Instant::now(), times: came(a).map_or(0, |x| x.1), guarded: a.iter().any(|a| a == "--updated") });
    std::panic::set_hook(Box::new(|i| fell(&i.to_string().replace('\n', " "))));
    unsafe { SetUnhandledExceptionFilter(fault); }
}
/// Started by one that fell: its process, how often in a row
fn came(a: &[String]) -> Option<(u32, u32)> { if a.len() == 4 && a[1] == AFTER { Some((a[2].parse().ok()?, a[3].parse().ok()?)) } else { None } }
/// Waits until the one that fell is gone. True = we come after one
pub fn after(a: &[String]) -> bool {
    let Some((pid, _)) = came(a) else { return false };
    unsafe { let h = OpenProcess(0x0010_0000, 0, pid); if !h.is_null() { WaitForSingleObject(h, 20_000); CloseHandle(h); } }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comes_back_but_not_for_ever() {
        let s = Duration::from_secs;
        assert_eq!((again(0, s(5), false), again(1, s(5), false), again(3, s(5), false)), (Some(1), Some(2), None));
        assert_eq!(again(3, s(900), false), Some(1)); // it ran well in between
        assert_eq!((again(0, s(3), true), again(0, s(60), true)), (None, Some(1))); // the update is watched already
        let a = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!((came(&a(&["x", AFTER, "12", "2"])), came(&a(&["x", AFTER, "12"])), came(&a(&["x"]))), (Some((12, 2)), None, None));
    }
}
