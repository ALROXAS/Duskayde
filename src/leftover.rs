//! A game that was closed but hangs in memory: it has said its last word (Windows holds its exit code), yet one thread waits for a lock that nobody gives back.
//! Other tools take it for closed and leave it. Half a minute without any work in it, and we end it.
use crate::{game, tune};
use std::{mem::zeroed, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, System::Threading::*};

pub static ON: AtomicBool = AtomicBool::new(true);
const PATIENCE: Duration = Duration::from_secs(30);

/// What it did so far: time on the processor, bytes read and written
type Work = [u64; 4];
/// Closed, but not gone: how much it has done. None = it lives, or is gone
unsafe fn stuck(h: HANDLE) -> Option<Work> {
    let mut code = 0;
    if GetExitCodeProcess(h, &mut code) == 0 || code == STILL_ACTIVE as u32 || WaitForSingleObject(h, 0) == WAIT_OBJECT_0 { return None; }
    let (mut a, mut b, mut c, mut d): (FILETIME, FILETIME, FILETIME, FILETIME) = zeroed();
    let mut io: IO_COUNTERS = zeroed();
    if GetProcessTimes(h, &mut a, &mut b, &mut c, &mut d) == 0 { return None; }
    GetProcessIoCounters(h, &mut io);
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Some([n(c), n(d), io.ReadTransferCount, io.WriteTransferCount])
}
struct Seen { pid: u32, work: Work, since: Instant }
/// Long enough without any work?
fn old(l: &mut Vec<Seen>, pid: u32, work: Work, now: Instant, patience: Duration) -> bool {
    match l.iter_mut().find(|x| x.pid == pid) {
        Some(x) if x.work == work => now - x.since >= patience,
        Some(x) => { (x.work, x.since) = (work, now); false }
        None => { l.push(Seen { pid, work, since: now }); false }
    }
}
pub fn start(dir: std::path::PathBuf) {
    std::thread::spawn(move || unsafe {
        // a test looks only at the program it names, never at real games
        let named = || tune::test().map(|d| std::fs::read_to_string(d.join("leftover.txt")).unwrap_or_default().split_whitespace().filter_map(|x| x.parse::<u32>().ok()).collect::<Vec<_>>());
        let (pause, patience) = if tune::test().is_some() { (Duration::from_millis(500), Duration::from_secs(3)) } else { (Duration::from_secs(10), PATIENCE) };
        let mut l: Vec<Seen> = vec![];
        loop {
            std::thread::sleep(pause);
            if !ON.load(Relaxed) { l.clear(); continue; }
            let only = named();
            let all = match &only { Some(v) => v.iter().map(|p| (*p, String::new())).collect(), None => game::running() };
            let mut still = vec![];
            for (pid, name) in all {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, pid);
                if h.is_null() { continue; }
                if let Some(w) = stuck(h) {
                    if only.is_some() || game::of_games(&name) || game::is_game(&game::path_of(pid)) {
                        still.push(pid);
                        if old(&mut l, pid, w, Instant::now(), patience) {
                            // the same program still: h holds its number for us
                            let k = OpenProcess(PROCESS_TERMINATE, 0, pid);
                            let done = !k.is_null() && TerminateProcess(k, 1) != 0;
                            if !k.is_null() { CloseHandle(k); }
                            crate::start::wrote(&dir, &format!("a closed game hung in memory: {name} {pid}, ended: {done}"));
                            l.retain(|x| x.pid != pid);
                            if !done { l.push(Seen { pid, work: w, since: Instant::now() + Duration::from_secs(600) }) } // Windows says no: not every ten seconds
                        }
                    }
                }
                CloseHandle(h);
            }
            l.retain(|x| still.contains(&x.pid));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_after_a_while_without_work() {
        let (mut l, t) = (vec![], Instant::now());
        let at = |s| t + Duration::from_secs(s);
        assert!(!old(&mut l, 7, [1; 4], at(0), PATIENCE));
        assert!(!old(&mut l, 7, [1; 4], at(20), PATIENCE));
        assert!(!old(&mut l, 7, [2; 4], at(29), PATIENCE)); // it still does something: from the start
        assert!(!old(&mut l, 7, [2; 4], at(50), PATIENCE));
        assert!(old(&mut l, 7, [2; 4], at(60), PATIENCE));
        l[0].since = at(660); // later than now
        assert!(!old(&mut l, 7, [2; 4], at(100), PATIENCE));
    }
    #[test]
    fn what_lives_is_left_alone() { unsafe { assert!(stuck(GetCurrentProcess()).is_none()) } }
}
