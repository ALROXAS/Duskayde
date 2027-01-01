//! The backgrounds of the full themes (EMBER ...), behind the icons of the desktop. What stands still is drawn once in the size of the screen; what moves are small
//! pictures the graphics card shifts, thirty times a second, and only while you see the desktop. Your own wallpaper stays as it is under it.
//! A thread of its own, like pxwall.rs: a window inside the desktop's window shares the pace of Explorer.
use crate::{gfx::*, pxwall::{behind, open, screen}};
use std::{ptr::{null, null_mut}, mem::zeroed, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{HiDpi::*, WindowsAndMessaging::*}};

/// What the settings say. kind: 1 = EMBER, 2 = INK, 3 = STAINED, 4 = UPROAR, 5 = GALAXY, 6 = AFTERGLOW. ring: 0 as it is, 1 a clock, 2 your picture, 3 your games, 4 signs. on: the extras of the theme, each scene says which
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Look { pub kind: u8, pub all: bool, pub ring: u8, pub on: [bool; 6], pub pick: u8, pub more: u8, pub moves: bool, pub pic: String, pub ink: u32 }
pub trait Scene {
    /// A switch or a task changed
    unsafe fn turn(&mut self, g: &Gfx, look: &Look, tasks: &[bool]);
    /// One picture later. t: seconds, always going on
    unsafe fn step(&mut self, g: &Gfx, t: f64, dt: f32, look: &Look);
}
static LOOK: Mutex<Option<Look>> = Mutex::new(None);
/// The tasks of TO DO: done or not
static TASKS: Mutex<Vec<bool>> = Mutex::new(vec![]);
static RUNS: AtomicBool = AtomicBool::new(false);
static CALM: Mutex<Option<Instant>> = Mutex::new(None); // only the colours changed: once they rest, not at every step of a slider
static ROUND: AtomicU32 = AtomicU32::new(0); // the windows are made anew
static TOLD: AtomicU32 = AtomicU32::new(0); // only a switch or a task changed
/// How long one step took on average, in microseconds (tests)
pub static COST: AtomicU32 = AtomicU32::new(0);
static SMALL: Mutex<Vec<(RECT, Vec<u8>)>> = Mutex::new(vec![]);
/// For whoever wants the colours of the background: 96 x 54 dots, blue, green, red, nothing
pub fn small(r: &RECT) -> Option<Vec<u8>> { SMALL.lock().unwrap().iter().find(|x| (x.0.left, x.0.top) == (r.left, r.top)).map(|x| x.1.clone()) }

/// Another one when another background is there
pub fn seen() -> String { format!("{} {}", ROUND.load(Relaxed), SMALL.lock().unwrap().len()) }
pub fn set(l: Option<Look>, test: bool) {
    let on = l.is_some();
    let was = std::mem::replace(&mut *LOOK.lock().unwrap(), l.clone());
    if was != l {
        let main = |w: &Look| (w.kind, w.all, w.pic.clone(), w.kind == 2 && w.more == 1, if w.kind == 6 { w.pick } else { 0 });
        let ink = |w: &Option<Look>| w.as_ref().map(|w| w.ink);
        if was.as_ref().map(main) != l.as_ref().map(main) { *CALM.lock().unwrap() = None; ROUND.fetch_add(1, Relaxed); }
        else if ink(&was) != ink(&l) { *CALM.lock().unwrap() = Some(Instant::now() + Duration::from_millis(350)); ROUND.fetch_add(1, Relaxed); }
        TOLD.fetch_add(1, Relaxed);
    }
    if on && !RUNS.swap(true, Relaxed) { std::thread::spawn(move || unsafe { live(test) }); }
}
pub fn tasks(l: Vec<(bool, String)>) {
    let (l, n): (Vec<bool>, Vec<String>) = l.into_iter().unzip();
    let same = std::mem::replace(&mut *NAMES.lock().unwrap(), n.clone()) == n;
    let mut t = TASKS.lock().unwrap();
    if *t != l || !same { *t = l; TOLD.fetch_add(1, Relaxed); }
}
/// What the tasks are called, and the pictures of the games you play most
static NAMES: Mutex<Vec<String>> = Mutex::new(vec![]);
static ICONS: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn names() -> Vec<String> { NAMES.lock().unwrap().clone() }
pub fn list() -> Vec<(bool, String)> { TASKS.lock().unwrap().iter().copied().zip(names()).collect() }
pub fn icons() -> Vec<String> { ICONS.lock().unwrap().clone() }
pub fn give_icons(l: Vec<String>) { let mut i = ICONS.lock().unwrap(); if *i != l { *i = l; TOLD.fetch_add(1, Relaxed); } }
/// The desktop was in other hands: behind the icons once more
pub fn again() { ROUND.fetch_add(1, Relaxed); }
pub fn close() { *LOOK.lock().unwrap() = None; ROUND.fetch_add(1, Relaxed); for _ in 0..40 { if !RUNS.load(Relaxed) { break } std::thread::sleep(Duration::from_millis(15)) } }

struct Win { h: HWND, at: RECT, _target: Com, _root: Visual, scene: Box<dyn Scene>, seen: bool }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_ERASEBKGND => 1,
        WM_DISPLAYCHANGE => { ROUND.fetch_add(1, Relaxed); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
unsafe fn window(g: &Gfx, class: &[u16], at: RECT, home: Option<(HWND, HWND)>, look: &Look, tasks: &[bool]) -> Win {
    let (w, h) = (at.right - at.left, at.bottom - at.top);
    let (x, style, parent, after) = match home { Some((p, a)) => { let mut o = POINT { x: at.left, y: at.top }; ScreenToClient(p, &mut o); (o, WS_CHILD, p, a) } None => (POINT { x: at.left, y: at.top }, WS_POPUP, null_mut(), HWND_BOTTOM) };
    let win = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class.as_ptr(), wide("Duskayde Background").as_ptr(), style, x.x, x.y, w, h, parent, null_mut(), GetModuleHandleW(null()), null());
    SetLayeredWindowAttributes(win, 0, 255, LWA_ALPHA);
    let root = g.visual();
    let (fw, fh) = (w as f32, h as f32);
    let scene: Box<dyn Scene> = match look.kind {
        2 => Box::new(crate::ink::Ink::new(g, &root, fw, fh, look, tasks)),
        3 => Box::new(crate::glass::Glass::new(g, &root, fw, fh, look, tasks)),
        4 => Box::new(crate::uproar::Uproar::new(g, &root, fw, fh, look, tasks)),
        6 => Box::new(crate::afterglow::Afterglow::new(g, &root, fw, fh, look, tasks)),
        5 => Box::new(crate::galaxy::Galaxy::new(g, &root, fw, fh, look, tasks)),
        _ => Box::new(crate::ember::Ember::new(g, &root, fw, fh, look, tasks)),
    };
    let target = g.attach(win, &root);
    g.commit();
    g.wait(); // the picture is there before the window is
    SetWindowPos(win, after, x.x, x.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    Win { h: win, at, _target: target, _root: root, scene, seen: true }
}
unsafe fn live(test: bool) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    let class = wide(if test { "DuskaydeStageTest" } else { "DuskaydeStage" });
    let mut wc: WNDCLASSW = zeroed();
    (wc.hInstance, wc.lpszClassName) = (GetModuleHandleW(null()), class.as_ptr());
    wc.lpfnWndProc = Some(proc);
    RegisterClassW(&wc);
    let start = Instant::now();
    'whole: loop {
        let g = Gfx::new();
        let (mut wins, mut round, mut told, mut beat): (Vec<Win>, u32, u32, u32) = (vec![], ROUND.load(Relaxed).wrapping_sub(1), 0, 0);
        let mut look = Look::default();
        let mut last = Instant::now();
        let mut due = Instant::now();
        loop {
            let mut m: MSG = zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); }
            let new = told != TOLD.load(Relaxed);
            told = TOLD.load(Relaxed);
            let tasks = TASKS.lock().unwrap().clone();
            let later = !wins.is_empty() && CALM.lock().unwrap().is_some_and(|t| t > Instant::now());
            if round != ROUND.load(Relaxed) && !later || wins.iter().any(|w| IsWindow(w.h) == 0) { // or Explorer started again
                round = ROUND.load(Relaxed);
                let mut old = std::mem::take(&mut wins); // they stay until the new ones are painted, so your wallpaper does not flash through
                let gone = |l: &mut Vec<Win>| for w in l.drain(..) { let h = w.h; drop(w); if IsWindow(h) != 0 { DestroyWindow(h); } };
                if LOOK.lock().unwrap().is_none() { gone(&mut old) }
                SMALL.lock().unwrap().clear();
                let Some(l) = LOOK.lock().unwrap().clone() else {
                    drop(g);
                    RUNS.store(false, Relaxed);
                    if LOOK.lock().unwrap().is_none() || RUNS.swap(true, Relaxed) { return; }
                    continue 'whole;
                };
                look = l;
                g.tint.set(crate::tint::of(look.kind as usize + 1, crate::tint::WALL));
                let home = if test { None } else { behind() };
                if home.is_none() && !test { gone(&mut old); round = round.wrapping_sub(1); std::thread::sleep(Duration::from_millis(1500)); continue; } // no desktop yet
                let mut l: Vec<RECT> = vec![];
                EnumDisplayMonitors(null_mut(), null(), Some(screen), &mut l as *mut _ as LPARAM);
                l.sort_by_key(|r| (r.left != 0 || r.top != 0, r.left));
                if !look.all { l.truncate(1) }
                for r in l {
                    let w = window(&g, &class, r, home, &look, &tasks);
                    let few = match look.kind { 2 => crate::ink::tiny(look.more == 1), 3 => crate::glass::tiny(), 4 => crate::uproar::tiny(), 5 => crate::galaxy::tiny(), 6 => crate::afterglow::tiny(look.pick as usize), _ => crate::ember::tiny() };
                    SMALL.lock().unwrap().push((r, match g.tint.get() { Some(t) => t.dots(&few), None => few }));
                    wins.push(w);
                }
                gone(&mut old);
                last = Instant::now();
            } else if new {
                if let Some(l) = LOOK.lock().unwrap().clone() { look = l }
                for w in &mut wins { w.scene.turn(&g, &look, &tasks) }
                g.commit();
            }
            if beat % 30 == 0 { g.alive(); for w in &mut wins { w.seen = test || open(w.h, &w.at) } }
            let any = wins.iter().any(|w| w.seen);
            if any {
                let n = Instant::now();
                let dt = n.duration_since(last).as_secs_f32().min(0.2);
                last = n;
                for w in wins.iter_mut().filter(|w| w.seen) { w.scene.step(&g, start.elapsed().as_secs_f64() + 40.0, dt, &look) }
                g.commit();
                let c = n.elapsed().as_micros() as u32;
                COST.store((COST.load(Relaxed) * 31 + c) / 32, Relaxed);
                beat = beat.wrapping_add(1);
            } else { beat = 0 }
            // the next picture on time; standing still or covered: twice a second is enough
            let gap = Duration::from_millis(if !any || !look.moves { beat = 0; 500 } else { 33 });
            due = (due + gap).max(Instant::now());
            rest(due);
        }
    }
}
/// Until then, or until a message comes
unsafe fn rest(till: Instant) {
    let ms = till.saturating_duration_since(Instant::now()).as_millis() as u32;
    if ms > 60 { MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE); return; }
    std::thread::sleep(till.saturating_duration_since(Instant::now())); // exact on Windows 10 and later
}

// ---------------------------------------------------------------- what the pictures are made of: the same numbers as in the drafts of the themes
pub struct Dice(pub u64);
impl Dice {
    pub fn to(&mut self, a: f64, b: f64) -> f64 { self.0 = self.0 * 16807 % 2147483647; b + (a - b) * self.0 as f64 / 2147483647.0 }
    pub fn one(&mut self) -> f64 { self.to(1.0, 0.0) }
}
pub struct Grain([u8; 512]);
impl Grain {
    pub fn new() -> Grain {
        let (mut d, mut a) = (Dice(77), [0u8; 256]);
        for i in 0..256 { a[i] = i as u8 }
        for i in (1..256).rev() { let j = d.to(i as f64 + 1.0, 0.0) as usize; a.swap(i, j) }
        Grain(std::array::from_fn(|i| a[i & 255]))
    }
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let (a, b) = (x.floor(), y.floor());
        let (u, v) = (x - a, y - b);
        let (f, g) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
        let (a, b) = (a as i64, b as i64);
        let h = |i: i64, j: i64| self.0[(self.0[((a + i) & 255) as usize] as i64 + b + j & 255) as usize] as f64 / 255.0;
        (h(0, 0) * (1.0 - f) + h(1, 0) * f) * (1.0 - g) + (h(0, 1) * (1.0 - f) + h(1, 1) * f) * g
    }
    pub fn fbm(&self, mut x: f64, mut y: f64, o: u32) -> f64 {
        let (mut s, mut a) = (0.0, 0.5);
        for _ in 0..o { s += a * self.at(x, y); x = x * 2.03 + 9.0; y = y * 2.03 + 4.0; a *= 0.5 }
        s
    }
}
pub type C = [f64; 3];
pub fn ramp(l: &[(f64, C)], t: f64) -> C {
    for i in 1..l.len() { if t <= l[i].0 { let (a, b) = (l[i - 1], l[i]); return mix(a.1, b.1, ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)) } }
    l[l.len() - 1].1
}
pub fn mix(a: C, b: C, t: f64) -> C { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
/// A picture made dot by dot, by several cores: blue, green, red, how solid
pub fn raw(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4] + Sync) -> Pix {
    let mut d = vec![0u8; (w * h * 4) as usize];
    let n = if w * h < 60_000 { 1 } else { std::thread::available_parallelism().map_or(2, |x| x.get() / 2).clamp(1, 6) as u32 };
    let rows = h.div_ceil(n).max(1);
    std::thread::scope(|s| for (p, part) in d.chunks_mut((rows * w * 4) as usize).enumerate() {
        let f = &f;
        let mut work = move || for (k, q) in part.chunks_exact_mut(4).enumerate() { q.copy_from_slice(&f(k as u32 % w, p as u32 * rows + k as u32 / w)) };
        if n == 1 { work() } else { s.spawn(move || { unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); } work() }); }
    });
    Pix { w, h, d }
}
/// Red, green, blue, 0 - 255, and how solid, 0 - 1
pub fn dots(w: u32, h: u32, f: impl Fn(f64, f64) -> (C, f64) + Sync) -> Pix {
    raw(w, h, |i, j| {
        let (c, a) = f(i as f64 / w as f64, j as f64 / h as f64);
        let a = a.clamp(0.0, 1.0);
        let b = |k: usize| (c[k].clamp(0.0, 255.0) * a).round() as u8;
        [b(2), b(1), b(0), (a * 255.0).round() as u8]
    })
}
/// Pure light: it covers nothing, it only makes what is under it brighter
pub fn shine(w: u32, h: u32, f: impl Fn(f64, f64) -> C + Sync) -> Pix {
    raw(w, h, |i, j| { let c = f((i as f64 + 0.5) / w as f64, (j as f64 + 0.5) / h as f64); let b = |k: usize| c[k].clamp(0.0, 255.0).round() as u8; [b(2), b(1), b(0), 0] })
}
/// The soft light of glow() as pure light, ready to show; z = its side in pixels
pub unsafe fn lamp(g: &Gfx, z: f64, c: C, a: f64) -> Com {
    let n = (z.ceil() as u32).clamp(8, 420);
    let b = g.bitmap(&shine(n, n, |u, v| { let r = ((u * 2.0 - 1.0).hypot(v * 2.0 - 1.0)).min(1.0); let k = a * if r < 0.35 { 1.0 - r / 0.35 * 0.65 } else { 0.35 * (1.0 - (r - 0.35) / 0.65) }; [c[0] * k, c[1] * k, c[2] * k] }));
    g.sheet(z as f32, z as f32, 1.0, |p| if let Some(b) = &b { p.image(b, rect(0.0, 0.0, z as f32, z as f32), 1.0) })
}
/// A visual whose picture has its middle at m (in pixels of it), turned by a, sx and sy as big, so that the middle comes to x, y
pub unsafe fn lay(v: &Visual, m: (f64, f64), a: f64, sx: f64, sy: f64, x: f64, y: f64) {
    let (s, c) = a.sin_cos();
    v.matrix([(c * sx) as f32, (s * sy) as f32, (-s * sx) as f32, (c * sy) as f32, (x - (c * m.0 - s * m.1) * sx) as f32, (y - (s * m.0 + c * m.1) * sy) as f32])
}
/// The hour as 0 - 12 and the minutes, both with what has passed of them, the seconds
pub fn clock() -> (f64, f64, f64) {
    let mut d: SYSTEMTIME = unsafe { zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut d) };
    let s = d.wSecond as f64 + d.wMilliseconds as f64 / 1000.0;
    let m = d.wMinute as f64 + s / 60.0;
    ((d.wHour % 12) as f64 + m / 60.0, m, s)
}
/// Outlines with curves
#[derive(Default)]
pub struct Path { pub l: Vec<Vec<[f32; 2]>> }
impl Path {
    pub fn go(&mut self, x: f64, y: f64) -> &mut Self { self.l.push(vec![[x as f32, y as f32]]); self }
    pub fn to(&mut self, x: f64, y: f64) -> &mut Self { self.l.last_mut().unwrap().push([x as f32, y as f32]); self }
    fn end(&self) -> (f64, f64) { let p = self.l.last().unwrap().last().unwrap(); (p[0] as f64, p[1] as f64) }
    pub fn bow(&mut self, a: f64, b: f64, x: f64, y: f64) -> &mut Self { let (p, q) = self.end(); self.curve(p + (a - p) * 2.0 / 3.0, q + (b - q) * 2.0 / 3.0, x + (a - x) * 2.0 / 3.0, y + (b - y) * 2.0 / 3.0, x, y) }
    pub fn curve(&mut self, a: f64, b: f64, c: f64, d: f64, x: f64, y: f64) -> &mut Self {
        let (p, q) = self.end();
        for i in 1..=16 { let t = i as f64 / 16.0; let s = 1.0 - t; let k = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]; self.to(k[0] * p + k[1] * a + k[2] * c + k[3] * x, k[0] * q + k[1] * b + k[2] * d + k[3] * y); }
        self
    }
}
pub fn rgb(r: i32, g: i32, b: i32, a: f64) -> Color { Color(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32) }
/// One soft light, round, gone at its edge
pub unsafe fn glow(p: &Pen, x: f64, y: f64, r: f64, c: Color, a: f64) {
    p.glow(rect((x - r) as f32, (y - r) as f32, r as f32 * 2.0, r as f32 * 2.0), &[(0.0, c.a(a as f32)), (0.35, c.a(a as f32 * 0.35)), (1.0, c.a(0.0))])
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same as in the drafts, to the last dot: worked out there
    #[test]
    fn the_same_numbers() {
        let g = Grain::new();
        assert!(g.0[..256].iter().map(|x| *x as u32).sum::<u32>() == 255 * 128);
        for (a, b) in [(g.fbm(1.25, 2.5, 6), 0.6963084880220021), (g.fbm(-3.7, 8.1, 4), 0.3544510724522827), (g.at(40.3, -2.2), 0.7477978352941186)] { assert!((a - b).abs() < 1e-9, "{a} {b}") }
        assert!((0..500).all(|i| (0.0..=1.0).contains(&g.fbm(i as f64 * 0.37, i as f64 * -0.21, 6))));
        let mut p = Path::default();
        p.go(0.0, 0.0).bow(5.0, 10.0, 10.0, 0.0);
        assert!((p.l[0][8][1] - 5.0).abs() < 0.01 && p.l[0].len() == 17);
    }
}
