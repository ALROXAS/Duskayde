//! HOME is for the notch. What else comes up with that press (Steam's Big Picture, the Xbox app, Game Bar) is closed again, the way it is closed by hand.
//! Only what was not there before the press: who sits in Big Picture or in the Xbox app stays there.
use crate::{game, joy, steam, tune};
use std::{sync::Mutex, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Big, Xbox, Bar }
/// Steam's usual window is called only "Steam" and never fills the screen
fn what(exe: &str, title: &str, full: bool) -> Option<What> {
    match exe {
        "steamwebhelper.exe" | "steam.exe" if full && !title.is_empty() && title != "Steam" => Some(What::Big),
        "xboxpcapp.exe" | "xboxapp.exe" => Some(What::Xbox),
        "applicationframehost.exe" if title == "Xbox" => Some(What::Xbox),
        "gamebar.exe" => Some(What::Bar),
        _ => None,
    }
}
/// down = also what you put down to the taskbar: before the press that was there too, and may come up again
unsafe fn there(down: bool) -> Vec<(usize, What)> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 { if IsWindowVisible(h) != 0 && IsIconic(h) == 0 && !game::hides(h) { (*(l as *mut Vec<HWND>)).push(h) } 1 }
    unsafe extern "system" fn low(h: HWND, l: LPARAM) -> i32 { if IsIconic(h) != 0 { (*(l as *mut Vec<HWND>)).push(h) } 1 }
    let mut all: Vec<HWND> = vec![];
    EnumWindows(Some(each), &mut all as *mut _ as LPARAM);
    if down { EnumWindows(Some(low), &mut all as *mut _ as LPARAM); }
    all.into_iter().filter_map(|h| {
        let f = game::about(h)?;
        let mut b = [0u16; 128];
        let n = GetWindowTextW(h, b.as_mut_ptr(), 128).max(0) as usize;
        let t = String::from_utf16_lossy(&b[..n]);
        let (exe, t) = if tune::test().is_some() { t.split_once('|').map(|(a, b)| (a.to_string(), b.to_string()))? } else { (f.exe, t) }; // a test has no Steam: its windows say who they play
        Some((h as usize, what(&exe, &t, f.full || IsIconic(h) != 0)?))
    }).collect()
}
unsafe fn close(h: HWND, w: What) {
    if w == What::Big { return steam::small(); }
    PostMessageW(h, WM_CLOSE, 0, 0);
    if w != What::Bar { return; }
    std::thread::sleep(Duration::from_millis(500));
    if tune::test().is_none() && IsWindowVisible(h) != 0 && !game::hides(h) && GetForegroundWindow() == h { for up in [0, KEYEVENTF_KEYUP] { keybd_event(VK_ESCAPE as u8, 1, up, 0) } }
}
static UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
/// HOME was pressed: watch for a few seconds. tell, m: who hears afterwards that something was closed
pub fn home(tell: isize, m: u32) {
    let end = Instant::now() + Duration::from_secs(6);
    if UNTIL.lock().unwrap().replace(end).is_some() { return; } // it watches already
    std::thread::spawn(move || unsafe {
        let mut old: Vec<usize> = there(true).iter().map(|x| x.0).collect();
        loop {
            std::thread::sleep(Duration::from_millis(150));
            let mut did = false;
            for (h, w) in there(false) { if !old.contains(&h) { old.push(h); did = true; close(h as HWND, w) } }
            if did { std::thread::sleep(Duration::from_millis(700)); PostMessageW(tell as HWND, m, joy::BACK, 0); }
            let mut u = UNTIL.lock().unwrap();
            if u.is_none_or(|u| Instant::now() > u) { *u = None; return; }
        }
    });
}

#[test]
fn only_these() {
    assert_eq!([what("steamwebhelper.exe", "Steam", true), what("steamwebhelper.exe", "Steam Big Picture Mode", false), what("steamwebhelper.exe", "Steam Big Picture Mode", true)], [None, None, Some(What::Big)]);
    assert_eq!([what("gamebar.exe", "", false), what("applicationframehost.exe", "Xbox", false), what("applicationframehost.exe", "Calculator", true), what("game.exe", "Steam Big Picture Mode", true)], [Some(What::Bar), Some(What::Xbox), None, None]);
}
