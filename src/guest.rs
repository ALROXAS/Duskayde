//! Another program that takes the desktop or the taskbar over for a while (a dock, another desktop). It may lie over us; when it goes, all is as it was.
//! Such programs make windows of the same names as Windows' own, so we always ask whose they are, and never hang on theirs.
use crate::{game, gfx::wide, panel::{keep_on_screen, Panel}, tune};
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::GetCapture, WindowsAndMessaging::*}};

const TRAY: &str = "Shell_TrayWnd";
const DESK: &str = "Progman";
static HERE: AtomicBool = AtomicBool::new(false);
static OURS: AtomicBool = AtomicBool::new(false); // we hide a window ourselves right now
/// Windows' own two, once found: window, process
static KNOWN: Mutex<[(usize, u32); 2]> = Mutex::new([(0, 0); 2]);

unsafe fn pid(h: HWND) -> u32 { let mut p = 0; GetWindowThreadProcessId(h, &mut p); p }
/// Does this process make Windows' desktop and taskbar? A test names its own
unsafe fn windows(p: u32) -> bool {
    if tune::test().is_some() { return std::env::var("DUSKAYDE_SHELL").ok().is_none_or(|x| x.parse() == Ok(p)); }
    game::path_of(p).to_lowercase().ends_with(r":\windows\explorer.exe")
}
unsafe fn all(class: &str) -> Vec<HWND> {
    let (n, mut h, mut v) = (wide(class), null_mut(), vec![]);
    while v.len() < 50 { h = FindWindowExW(null_mut(), h, n.as_ptr(), null()); if h.is_null() { break } v.push(h) }
    v
}
unsafe fn real(i: usize) -> HWND {
    let (h, p) = KNOWN.lock().unwrap()[i];
    if h != 0 && IsWindow(h as HWND) != 0 && pid(h as HWND) == p { return h as HWND; }
    let h = all([TRAY, DESK][i]).into_iter().find(|h| windows(pid(*h))).unwrap_or(null_mut());
    KNOWN.lock().unwrap()[i] = (h as usize, if h.is_null() { 0 } else { pid(h) });
    h
}
/// Windows' own taskbar on the first screen, and its desktop
pub unsafe fn tray() -> HWND { real(0) }
pub unsafe fn progman() -> HWND { real(1) }
/// The taskbars of the other screens
pub unsafe fn trays2() -> Vec<HWND> { all("Shell_SecondaryTrayWnd").into_iter().filter(|h| windows(pid(*h))).collect() }
/// The window of the desktop our own ones lie on: the one with the icons in it. On older Windows it lies over Progman once something draws behind the icons
pub unsafe fn desk() -> HWND {
    let (p, icons) = (progman(), wide("SHELLDLL_DefView"));
    let has = |h: HWND| !FindWindowExW(h, null_mut(), icons.as_ptr(), null()).is_null();
    if p.is_null() || has(p) { return p; }
    let me = pid(p);
    all("WorkerW").into_iter().find(|h| IsWindowVisible(*h) != 0 && pid(*h) == me && has(*h)).unwrap_or(p)
}
/// Somebody has taken over: Windows' taskbar is hidden or gone, or there is a second one of its windows
unsafe fn look() -> bool {
    let t = tray();
    if t.is_null() { return tune::test().is_none() || std::env::var_os("DUSKAYDE_SHELL").is_some(); }
    IsWindowVisible(t) == 0 || [TRAY, DESK].iter().any(|c| all(c).into_iter().any(|h| !windows(pid(h))))
}
pub fn here() -> bool { HERE.load(Relaxed) }

/// Only we hide our windows on the desktop
pub unsafe fn hide(h: HWND) { OURS.store(true, Relaxed); ShowWindow(h, SW_HIDE); OURS.store(false, Relaxed) }
/// Another program wants to hide one of them: it stays
pub unsafe fn stays(w: &mut WINDOWPOS) { if w.flags & SWP_HIDEWINDOW != 0 && !OURS.load(Relaxed) && InSendMessage() != 0 { w.flags &= !SWP_HIDEWINDOW } }

#[derive(Clone, Copy)]
struct Spot { h: usize, r: RECT, screen: RECT }
struct Calm { good: Vec<Spot>, last: Vec<Spot>, same: u32, left: u32 }
/// Where everything was before the guest came
static CALM: Mutex<Calm> = Mutex::new(Calm { good: vec![], last: vec![], same: 0, left: 0 });
fn t(r: &RECT) -> [i32; 4] { [r.left, r.top, r.right, r.bottom] }
unsafe fn screen(r: &RECT) -> RECT { let mut m: MONITORINFO = zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut m); m.rcMonitor }
unsafe fn spot(h: HWND) -> Spot { let mut r = zeroed(); GetWindowRect(h, &mut r); Spot { h: h as usize, r, screen: screen(&r) } }
/// You moved one of them while a guest is there: that is its place now
pub unsafe fn moved(h: HWND) {
    if !here() { return; }
    let (s, mut c) = (spot(h), CALM.lock().unwrap());
    c.good.retain(|x| x.h != s.h);
    c.good.push(s);
}
/// Its place to be kept: while a guest is there the one before it
pub unsafe fn place(h: HWND) -> RECT {
    let old = CALM.lock().unwrap().good.iter().find(|x| x.h == h as usize).map(|x| x.r);
    old.filter(|_| here()).unwrap_or_else(|| spot(h).r)
}
/// Our windows stay at the bottom, whatever would bring them up from in here (a click, the keyboard). But they belong to Windows' desktop, and what
/// belongs to a window goes with it: Win + D lifts the desktop over a game that can't be made small, and one that insists on the bottom would hold it
/// down there. That comes from Explorer, so from outside
pub unsafe fn low(w: &mut WINDOWPOS) {
    if InSendMessage() == 0 && !LIFTING.load(Relaxed) { w.hwndInsertAfter = HWND_BOTTOM }
}
static LIFTING: AtomicBool = AtomicBool::new(false);
static WRONG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Windows shows the desktop over what can't be made small: a window of another program lies under it
unsafe fn lifted(d: HWND) -> bool {
    if d.is_null() { return false; }
    let (mut x, mut n) = (GetWindow(d, GW_HWNDNEXT), 0);
    while !x.is_null() && n < 2000 {
        if IsWindowVisible(x) != 0 && IsIconic(x) == 0 && GetWindow(x, GW_OWNER) != d && !matches!(crate::start::class_of(x).as_str(), "WorkerW" | "Progman") {
            let r = spot(x).r;
            if r.right - r.left > 200 && r.bottom - r.top > 200 { return true; }
        }
        x = GetWindow(x, GW_HWNDNEXT);
        n += 1;
    }
    false
}
/// Some window lies between the desktop and ours: another program brought ours up alone
unsafe fn too_high(h: HWND, d: HWND) -> bool {
    let (mut x, mut n) = (GetWindow(h, GW_HWNDNEXT), 0);
    while !x.is_null() && x != d && n < 2000 {
        if IsWindowVisible(x) != 0 && IsIconic(x) == 0 && GetWindow(x, GW_OWNER) != d && pid(x) != pid(h) && !crate::start::class_of(x).starts_with("WorkerW") { return true; }
        x = GetWindow(x, GW_HWNDNEXT);
        n += 1;
    }
    false
}
/// On the desktop, over it and not under it, and not minimized
unsafe fn settle(h: HWND) {
    let d = desk();
    if d.is_null() { return; }
    if GetWindow(h, GW_OWNER) != d { crate::own(h) }
    if IsIconic(h) != 0 { ShowWindow(h, SW_SHOWNOACTIVATE); }
    // Windows does it with the desktop in front, and takes it down itself when you go to a window. Up while you are in another program: somebody
    // brought up one of ours alone, and the desktop came with it. That would lie over your game
    let up = lifted(d);
    let wrong = up && {
        let f = GetForegroundWindow();
        if f.is_null() { tune::test().is_some() } else { pid(f) != pid(h) && pid(f) != pid(d) }
    };
    let n = if wrong { WRONG.fetch_add(1, Relaxed) + 1 } else { WRONG.store(0, Relaxed); 0 };
    if up && n < 6 { // ours lie on it there too; nothing may pull it down
        if IsWindowVisible(h) != 0 && !crate::start::over(h, d) {
            let up = GetWindow(d, GW_HWNDPREV);
            LIFTING.store(true, Relaxed);
            SetWindowPos(h, if up.is_null() { HWND_TOPMOST } else { up }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            LIFTING.store(false, Relaxed);
        }
        return;
    }
    if IsWindowVisible(h) != 0 && (up || !crate::start::over(h, d) || too_high(h, d)) { SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
}

impl Panel {
    unsafe fn on_desk(&self) -> Vec<HWND> {
        let mut v = vec![];
        if !self.raised && !self.float { v.push(self.h) }
        if let Some(w) = &self.widget { v.push(w.h) }
        if let Some(x) = &self.pixel { v.extend(x.l.iter().filter(|b| !b.over()).map(|b| b.h)) }
        v
    }
    /// Once a second
    pub unsafe fn guest_step(&mut self) {
        let now = look();
        let was = HERE.swap(now, Relaxed);
        let l = self.on_desk();
        if !GetCapture().is_null() { return; } // you are moving one
        for h in &l { settle(*h) }
        let step = {
            let mut c = CALM.lock().unwrap();
            if now { c.left = 0; c.same = 0; if !was && self.testing { crate::start::wrote(&self.s.dir, "guest: came") } return; }
            if was { c.left = 4 }
            c.left = c.left.saturating_sub(1);
            if was || c.left > 0 { c.left } else {
                let new: Vec<Spot> = l.iter().map(|h| spot(*h)).collect();
                let same = new.len() == c.last.len() && new.iter().zip(&c.last).all(|(a, b)| a.h == b.h && t(&a.r) == t(&b.r));
                c.same = if same { c.same + 1 } else { 0 };
                if c.same >= 3 { c.good.clone_from(&new) }
                c.last = new;
                return;
            }
        };
        match step { 3 => self.guest_gone(&l, true), 1 => self.guest_gone(&l, false), _ => {} }
    }
    /// It went. Twice: Windows itself needs a moment until its taskbar and the room beside it are back
    unsafe fn guest_gone(&mut self, l: &[HWND], first: bool) {
        let good = CALM.lock().unwrap().good.clone();
        for h in l {
            if let Some(s) = good.iter().find(|x| x.h == *h as usize) {
                let r = spot(*h).r;
                if t(&screen(&s.r)) == t(&s.screen) && t(&r) != t(&s.r) { // its screen is still the same one
                    let size = if *h == self.h { 0 } else { SWP_NOSIZE }; // the others are as big as what is in them
                    SetWindowPos(*h, null_mut(), s.r.left, s.r.top, s.r.right - s.r.left, s.r.bottom - s.r.top, size | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            keep_on_screen(*h);
            settle(*h);
        }
        crate::bar::fresh();
        crate::logo::fresh();
        if self.logo.is_some() { crate::logo::hook(self.h) }
        self.taskbar();
        self.tray_icon();
        self.keep_keys();
        // the ears for the Windows key anew: those of the other one were before ours
        crate::start::listen(self.h, !first && self.s.on("st"));
        if !first { crate::pxwall::again(); crate::stage::again(); self.save() }
        if self.testing { crate::start::wrote(&self.s.dir, if first { "guest: went" } else { "guest: all back" }) }
    }
}
