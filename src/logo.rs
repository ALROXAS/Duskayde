//! The Windows logo on the taskbar in your colours. Nothing is put into Windows: we ask where the Start button is
//! (UI Automation) and lay our own four squares right over Windows' blue ones. Clicks go through to the button.
use crate::{bar::{CLSID_UIA, IID_UIA}, deck, game::Front, gfx::*, vc};
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::{CoCreateInstance, CoInitializeEx}, LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64},
    UI::WindowsAndMessaging::*};

/// The Start button moved: draw again
pub const MOVED: u32 = WM_APP + 6;
static ON: AtomicBool = AtomicBool::new(false);
static ALL: AtomicBool = AtomicBool::new(false); // the other screens too
static GAME: AtomicBool = AtomicBool::new(false);
/// The screen a full-screen game fills: only that taskbar is left alone
static GAME_AT: Mutex<Option<RECT>> = Mutex::new(None);
static RUNS: AtomicBool = AtomicBool::new(false);
/// Which look is the one that counts, and when it last came round: one that hangs in Windows is left behind for a new one
static GEN: AtomicU64 = AtomicU64::new(0);
static BEAT: AtomicU64 = AtomicU64::new(0);
static FAST: AtomicU64 = AtomicU64::new(0); // look often until then: a program opened or closed, the icons move
static FINE: AtomicU64 = AtomicU64::new(0); // and all the time until then: they move right now
static BELL: deck::Bell = deck::Bell::new();
static STEADY: AtomicU64 = AtomicU64::new(0); // our logo is on its way until then: never hidden meanwhile
static PANEL: AtomicU64 = AtomicU64::new(0);
/// Each taskbar and its Start button, on the screen
static FOUND: Mutex<Vec<(usize, RECT, Option<i32>)>> = Mutex::new(vec![]); // on its way: how far it still goes
/// One button as Windows tells of it. When the icons slide, Windows first says where they will be, a moment later where they are, step by step
struct Track { boxed: i32, bar: usize, now: RECT, told: RECT, goal: Option<(i32, Instant)>, moved: Instant }
impl Track {
    fn new(bar: usize, q: RECT) -> Track { Track { boxed: q.left, bar, now: q, told: q, goal: None, moved: Instant::now() - Duration::from_secs(9) } }
    fn hear(&mut self, q: RECT, t: Instant, slides: bool) {
        let news = !same(&q, &self.told);
        if news { self.moved = t }
        let far = (q.left - self.now.left).abs() > 8 && (q.top, q.bottom) == (self.now.top, self.now.bottom);
        // a big step on the way to the goal it told is no new goal
        let first = self.goal.is_none_or(|g| q.left < g.0.min(self.now.left) || q.left > g.0.max(self.now.left)) && same(&self.now, &self.told);
        if news && far && first { self.goal = Some((q.left, t)); self.told = q; return; }
        // When a program closes its icon fades first, a quarter of a second, before the others move. Much longer at the goal: there it is, without a slide
        if same(&self.now, &q) || news || self.goal.is_some_and(|g| t - g.1 > Duration::from_millis(if slides { 450 } else { 0 })) { self.now = q }
        self.told = q;
        if same(&self.now, &q) && self.goal.is_some_and(|g| t - g.1 > Duration::from_millis(150)) && t - self.moved > Duration::from_millis(150) { self.goal = None }
    }
    /// How far the box around it has to grow or shrink on this side, told once. It grows ahead of the icons, and shrinks when they are on their way
    fn leans(&mut self) -> Option<i32> {
        let (to, going) = (self.goal?.0, self.now.left != self.boxed);
        let by = to - self.boxed;
        if by == 0 || (by > 0 && !going) { return None; }
        self.boxed = to;
        Some(by)
    }
    fn says(&self) -> (usize, RECT, Option<i32>) { (self.bar, self.now, self.goal.map(|g| g.0 - self.now.left)) }
}
/// The windows of the pixel taskbar, looked after like the logo
pub static MORE: Mutex<Vec<(usize, usize)>> = Mutex::new(vec![]);
/// Our windows and where the logo in them is, so the taskbar can never lie over them
static WINS: Mutex<Vec<(usize, usize, RECT)>> = Mutex::new(vec![]);

fn same(a: &RECT, b: &RECT) -> bool { (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom) }

unsafe fn taskbars() -> Vec<HWND> {
    let mut v = vec![];
    let h = crate::guest::tray();
    if !h.is_null() { v.push(h) }
    if ALL.load(Relaxed) {
        v.extend(crate::guest::trays2())
    }
    v
}

/// How far Windows' own logo stands from the middle of its button, for each taskbar. With the icons on the left the button goes on to the edge of the screen, so its logo is not in the middle
static ASIDE: Mutex<Vec<(usize, i32)>> = Mutex::new(vec![]);
/// The button, the picture in it if Windows tells of one, and the taskbar
fn aside(b: &RECT, icon: Option<RECT>, bar: &RECT) -> i32 {
    let (mid, wide) = ((b.left + b.right) / 2, b.right - b.left);
    let plain = (bar.bottom - bar.top) * 45 / 48;
    match icon.filter(|i| i.right - i.left > 6 && i.left >= b.left && i.right <= b.right) {
        Some(i) => (i.left + i.right) / 2 - mid,
        None if b.left <= bar.left + 2 && wide > plain + 2 && wide < plain * 2 => (wide - plain) / 2, // it does not tell: what the button has more is at the edge of the screen
        None => 0,
    }
}
/// The picture inside the button
unsafe fn icon_of(walk: &Com, b: &Com) -> Option<RECT> {
    let (mut i, mut r): (Ptr, RECT) = (null_mut(), zeroed());
    if vc!(walk.0, 4, (Ptr, *mut Ptr) -> i32; b.0, &mut i) < 0 || i.is_null() { return None; }
    let i = Com(i);
    (vc!(i.0, 43, (*mut RECT) -> i32; &mut r) >= 0 && r.right > r.left).then_some(r)
}

/// It follows the Start buttons
pub fn on() -> bool { ON.load(Relaxed) }
pub unsafe fn fresh() { FAST.store(GetTickCount64() + 4000, Relaxed); BELL.ring() }
/// The icons are about to move: look at once, and again and again
pub unsafe fn soon() { let t = GetTickCount64(); FAST.store(t + 2500, Relaxed); FINE.store(t + 900, Relaxed); if ON.load(Relaxed) { BELL.ring() } }
unsafe fn look(me: u64) {
    // not at the same moment as the other askers of Duskayde: Windows may hang when they all start at once
    BEAT.store(GetTickCount64() + 3000, Relaxed);
    std::thread::sleep(Duration::from_millis(1200));
    CoInitializeEx(null(), 0);
    let (mut u, mut c) = (null_mut(), null_mut());
    if CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u) < 0 { return; }
    let u = Com(u);
    #[repr(C)] struct Variant { kind: u64, v: *const u16, more: u64 }
    let id = Variant { kind: 8, v: windows_sys::Win32::Foundation::SysAllocString(wide("StartButton").as_ptr()), more: 0 };
    if vc!(u.0, 23, (i32, *const Variant, *mut Ptr) -> i32; 30011, &id, &mut c) < 0 { return; }
    let c = Com(c);
    let mut walk = null_mut();
    if vc!(u.0, 16, (*mut Ptr) -> i32; &mut walk) < 0 || walk.is_null() { return; }
    let walk = Com(walk);
    let mut tracks: Vec<Track> = vec![];
    let mut known: Vec<(usize, Com)> = vec![]; // each taskbar and its button: to ask that one where it is costs next to nothing
    let mut round = 0u32;
    loop {
        let t = GetTickCount64();
        BELL.wait(if t < FINE.load(Relaxed) { 12 } else if t < FAST.load(Relaxed) { 100 } else { 1000 });
        round = round.wrapping_add(1);
        let whole = GetTickCount64() >= FINE.load(Relaxed) || round % 10 == 0;
        if GEN.load(Relaxed) != me { return; }
        BEAT.store(GetTickCount64(), Relaxed);
        if !ON.load(Relaxed) { continue; }
        let game = *GAME_AT.lock().unwrap();
        let mut l = vec![];
        let mut asides = ASIDE.lock().unwrap().clone();
        let mut put = |h: HWND, by: i32| { asides.retain(|x| x.0 != h as usize); asides.push((h as usize, by)) };
        for h in taskbars() {
            let mut m: MONITORINFO = zeroed();
            m.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
            // a game fills that screen and lies over the taskbar: nothing to look for there
            let old = FOUND.lock().unwrap().iter().find(|x| x.0 == h as usize).map(|x| x.1);
            if game.is_some_and(|g| same(&g, &m.rcMonitor)) && !seen(&old.unwrap_or_else(|| { let mut r: RECT = zeroed(); GetWindowRect(h, &mut r); r })) {
                if let Some(b) = old { l.push((h as usize, b)) }
                continue;
            }
            // a test has its own taskbar, without a button Windows could tell of
            if let Some(v) = crate::tune::test().and_then(|d| std::fs::read_to_string(d.join("button.txt")).ok().or_else(|| std::env::var("DUSKAYDE_BUTTON").ok())).map(|t| t.split(' ').filter_map(|x| x.parse::<i32>().ok()).collect::<Vec<_>>()).filter(|v| matches!(v.len(), 4 | 6)) { // and from where to where its picture is
                let (b, mut bar) = (RECT { left: v[0], top: v[1], right: v[2], bottom: v[3] }, zeroed());
                GetWindowRect(h, &mut bar);
                put(h, aside(&b, v.get(4).map(|x| RECT { left: *x, right: v[5], ..b }), &bar));
                l.push((h as usize, b));
                continue;
            }
            let (mut e, mut b, mut q): (Ptr, Ptr, RECT) = (null_mut(), null_mut(), zeroed());
            if let Some(k) = known.iter().find(|k| k.0 == h as usize).filter(|_| !whole) {
                if vc!(k.1.0, 43, (*mut RECT) -> i32; &mut q) >= 0 && q.right > q.left { l.push((h as usize, q)); continue; }
            }
            known.retain(|k| k.0 != h as usize);
            if vc!(u.0, 6, (HWND, *mut Ptr) -> i32; h, &mut e) < 0 || e.is_null() { continue; }
            let e = Com(e);
            if vc!(e.0, 5, (i32, Ptr, *mut Ptr) -> i32; 4, c.0, &mut b) < 0 || b.is_null() { // a menu of the taskbar is open: Windows tells of no button then. It is where it was
                if let Some(b) = old { l.push((h as usize, b)) }
                continue;
            }
            let b = Com(b);
            if vc!(b.0, 43, (*mut RECT) -> i32; &mut q) >= 0 && q.right > q.left {
                let mut bar: RECT = zeroed();
                GetWindowRect(h, &mut bar);
                // read while it slides, the two would not belong together: then the last one stays
                let icon = icon_of(&walk, &b);
                let mut again: RECT = zeroed();
                if vc!(b.0, 43, (*mut RECT) -> i32; &mut again) >= 0 && same(&again, &q) { put(h, aside(&q, icon, &bar)) }
                l.push((h as usize, q));
                known.push((h as usize, b))
            }
        }
        let t = Instant::now();
        let mut slides = 1i32; // the animations of Windows
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut slides as *mut _ as _, 0);
        let slides = slides != 0;
        tracks.retain(|x| l.iter().any(|y| y.0 == x.bar));
        let l: Vec<_> = l.into_iter().map(|(h, q)| {
            let i = tracks.iter().position(|x| x.bar == h).unwrap_or_else(|| { tracks.push(Track::new(h, q)); tracks.len() - 1 });
            tracks[i].hear(q, t, slides);
            let (x, at) = (tracks[i].boxed, tracks[i].now.left);
            if let Some(by) = tracks[i].leans() { crate::bar::lean(h, x, by) } else if tracks[i].goal.is_none() && x != at { tracks[i].boxed = at; crate::bar::soon() }
            tracks[i].says()
        }).collect();
        if l.iter().any(|x| x.2.is_some()) { let t = GetTickCount64(); STEADY.store(t + 400, Relaxed); FINE.fetch_max(t + 300, Relaxed); crate::bar::slide() }
        asides.sort();
        let other = { let mut a = ASIDE.lock().unwrap(); let o = *a != asides; if o { *a = asides } o };
        let mut f = FOUND.lock().unwrap();
        if other || f.len() != l.len() || f.iter().zip(&l).any(|(a, b)| a.0 != b.0 || a.2 != b.2 || !same(&a.1, &b.1)) {
            *f = l;
            drop(f);
            PostMessageW(PANEL.load(Relaxed) as HWND, MOVED, 0, 0);
        }
    }
}
/// Over the taskbar again, if it came up over us; and our boxes right under it
pub unsafe fn raise() {
    crate::bar::under();
    let mut l: Vec<_> = WINS.lock().unwrap().iter().map(|w| (w.0, w.1, Some(w.2))).collect();
    l.extend(MORE.lock().unwrap().iter().map(|w| (w.0, w.1, None)));
    let steady = GetTickCount64() < STEADY.load(Relaxed);
    for (bar, h, at) in &l {
        let h = *h as HWND;
        let mut r: RECT = zeroed();
        if let Some(a) = at { r = *a } else if IsWindowVisible(h) != 0 && crate::bar::covered(*bar as HWND) { ShowWindow(h, SW_HIDE); continue; } // the whole bar: only what fills the screen hides it
        if IsWindowVisible(h) == 0 { // the taskbar is back: with it at once
            if at.is_none() || IsWindowVisible(*bar as HWND) == 0 || !seen(&r) { continue; }
            ShowWindow(h, SW_SHOWNOACTIVATE);
        } else if at.is_some() && !steady && !seen(&r) { ShowWindow(h, SW_HIDE); continue; } // the taskbar went under something: never alone up there
        let (mut x, mut n) = (GetWindow(h, GW_HWNDNEXT), 0);
        while !x.is_null() && x as usize != *bar && n < 200 { x = GetWindow(x, GW_HWNDNEXT); n += 1 }
        if x as usize != *bar { SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER); } // without the last word its taskbar would come up with it, over a game
    }
}

/// The taskbar itself is what you see at the middle of this place
/// Is the taskbar what you see there? A menu, tip or list of the taskbar itself lies over it without hiding it (right click on Start), a game or another window does.
pub unsafe fn seen(r: &RECT) -> bool {
    let h = GetAncestor(WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }), GA_ROOT);
    let (mut b, mut p, mut shell) = ([0u16; 40], 0, 0);
    let n = GetClassNameW(h, b.as_mut_ptr(), 40);
    GetWindowThreadProcessId(h, &mut p);
    GetWindowThreadProcessId(crate::guest::tray(), &mut shell);
    is_shell(&String::from_utf16_lossy(&b[..n.max(0) as usize]), p != 0 && p == shell)
}
/// Its class, and whether it belongs to the program of the taskbar. That one also shows the desktop and folders.
fn is_shell(class: &str, same: bool) -> bool {
    matches!(class, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "DuskaydeHands" | "DuskaydeHandsTest") || (same && !matches!(class, "Progman" | "WorkerW" | "CabinetWClass" | "ExploreWClass"))
}
/// The shapes the logo can have, in a box of 1 x 1: outlines filled every other one, so one inside another is a hole
pub const SHAPES: [(&str, &str); 13] = [("", "DUSKAYDE"), ("gate", "NEON GATE"), ("munch", "CYCLOPS MUNCH"), ("spook", "SPOOK"), ("phantom", "PHANTOM"), ("blade", "TRI BLADE"),
    ("orb", "ORB"), ("capsule", "CAPSULE"), ("royal", "ROYAL"), ("king", "FALLEN KING"), ("heart", "HEART"), ("star", "STAR"), ("pic", "PICTURE / GIF")];
/// Shapes of earlier versions, and what stands in for each now
pub const GONE: [(&str, &str); 12] = [("pacman", "munch"), ("ghost", "spook"), ("triforce", "blade"), ("ball", "orb"), ("crown", "royal"), ("bolt", "munch"), ("moon", "spook"), ("gem", "blade"), ("core", "orb"), ("tiles", ""), ("bite", "munch"), ("trinity", "blade")];
/// Our own drawings: a name, then its outlines in a box of 1200 x 1200
const DRAWN: &str = include_str!("fx/logos.txt");
type Fig = Vec<[f32; 2]>;
pub fn shape(k: &str) -> Vec<Fig> {
    match k {
        "" => sunset_small(),
        "heart" => vec![(0..72).map(|i| { let a = i as f32 / 72.0 * std::f32::consts::TAU; let (s, c) = a.sin_cos();
            [0.5 + 0.48 * s * s * s, 0.5 - 0.033 * (13.0 * c - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos() + 2.5)] }).collect()],
        "star" => vec![(0..10).map(|i| { let a = (-90.0 + 36.0 * i as f32).to_radians(); let r = if i % 2 == 0 { 0.52 } else { 0.22 }; [0.5 + r * a.cos(), 0.55 + r * a.sin()] }).collect()],
        _ => DRAWN.lines().filter_map(|l| l.split_once(' ')).find(|l| l.0 == k).map_or(vec![], |l| l.1.split('|').map(|f| f.split(',').filter_map(|p| {
            let (x, y) = p.split_once(' ')?;
            Some([x.parse::<f32>().ok()? / 1200.0, y.parse::<f32>().ok()? / 1200.0])
        }).collect()).collect()),
    }
}
/// Its colours, from where to where. The D of Duskayde goes down like the sun: light, your colour, the other one
pub fn shades(k: &str, c1: Color, c2: Color, at: (f32, f32), n: f32) -> ((f32, f32), (f32, f32), Vec<(f32, Color)>) {
    if !k.is_empty() { return (at, (at.0 + n, at.1 + n), vec![(0.0, c1), (1.0, c2)]); }
    (at, (at.0, at.1 + n), vec![(0.0, lighter(c2)), (0.5, c2), (1.0, c1)])
}
/// A GIF of yours, ready to be shown: which file, and its pictures
type Film = (String, Vec<(Pix, u32)>);
static FILM: Mutex<Option<Film>> = Mutex::new(None);
/// The clock of the GIF, on the window of the panel
pub const TURN: usize = 8;
/// What has to be covered while the logo is there and still goes so far: all of the way before it, and a little more to the right, where the icons keep a gap.
/// Windows' own is always a little ahead of what Windows tells
fn covered(at: &RECT, goes: Option<i32>) -> (i32, i32) {
    match goes { None => (at.left, at.right), Some(d) => (at.left + d.min(0), at.right + if d > 0 { d.min((at.right - at.left) / 3) } else { 0 }) }
}
/// What is around the button right now, row by row (just left of us, just right of us): a shape stands on it, so Windows' own logo is gone and the rest looks empty
unsafe fn backdrop(at: &RECT) -> Vec<[Color; 2]> {
    let (w, h) = (at.right - at.left + 2, at.bottom - at.top);
    let scr = GetDC(null_mut());
    let dc = CreateCompatibleDC(scr);
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let mut v = vec![];
    if !bmp.is_null() {
        let old = SelectObject(dc, bmp);
        BitBlt(dc, 0, 0, w, h, scr, at.left - 1, at.top, SRCCOPY);
        let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
        let col = |p: u32| Color((p >> 16 & 255) as f32 / 255.0, (p >> 8 & 255) as f32 / 255.0, (p & 255) as f32 / 255.0, 1.0);
        v = (0..h).map(|y| [col(px[(y * w) as usize]), col(px[(y * w + w - 1) as usize])]).collect();
        SelectObject(dc, old);
        DeleteObject(bmp);
    }
    DeleteDC(dc);
    ReleaseDC(null_mut(), scr);
    if crate::bar::tiled_now() { if let Some(m) = v.get(v.len() / 2).copied() { v.fill(m) } } // a small tile: at its round corners you see the background already
    v
}
fn far(a: &[[Color; 2]], b: &[[Color; 2]]) -> bool {
    a.len() != b.len() || a.iter().zip(b).any(|(x, y)| (0..2).any(|i| (x[i].0 - y[i].0).abs() + (x[i].1 - y[i].1).abs() + (x[i].2 - y[i].2).abs() > 0.05))
}

/// Its window is wider than the logo and stays where it is: what moves is only the picture in it, so nothing of Windows' logo shows for a moment
struct Win { bar: usize, h: HWND, _target: Com, _root: Visual, body: Visual, mark: Visual, room: RECT, at: RECT, goes: Option<i32>, x: f32, step: Instant, edge: i32, cols: [Color; 2], back: Vec<[Color; 2]> } // edge: where the box around it begins, nothing of the taskbar is seen before it
pub struct Logo { wins: Vec<Win>, class: Vec<u16>, shape: String, pic: Option<(String, Option<(Com, Rect)>)>, film: Vec<(Com, u32)>, film_size: (f32, f32), at: usize, due: Instant, moves: bool, runs: bool }

/// Listens to the taskbar: when it lifts itself (the mouse over a button) we go over it again at once
pub unsafe fn hook(panel: HWND) {
    PANEL.store(panel as u64, Relaxed);
    deck::ear();
}

impl Logo {
    pub unsafe fn new(panel: HWND, test: bool) -> Logo {
        PANEL.store(panel as u64, Relaxed);
        ON.store(true, Relaxed);
        FAST.store(GetTickCount64() + 2500, Relaxed);
        if !RUNS.swap(true, Relaxed) { BEAT.store(GetTickCount64() + 3000, Relaxed); std::thread::spawn(|| look(0)); } // it counts as alive from now on: a second one at the same moment makes both hang
        hook(panel);
        let class = wide(if test { "DuskaydeLogoTest" } else { "DuskaydeLogo" });
        let mut wc: WNDCLASSW = zeroed();
        (wc.hInstance, wc.lpszClassName) = (GetModuleHandleW(null()), class.as_ptr());
        wc.lpfnWndProc = Some(DefWindowProcW);
        RegisterClassW(&wc);
        Logo { wins: vec![], class, shape: String::new(), pic: None, film: vec![], film_size: (1.0, 1.0), at: 0, due: Instant::now(), moves: true, runs: false }
    }
    pub fn other_screens(on: bool) { if ALL.swap(on, Relaxed) != on { FAST.store(unsafe { GetTickCount64() } + 1500, Relaxed) } }
    pub unsafe fn close(&mut self) {
        self.stop();
        ON.store(false, Relaxed);
        FOUND.lock().unwrap().clear();
        WINS.lock().unwrap().clear();
        for w in self.wins.drain(..) { deck::close(w.h) }
    }
    /// Our logo over each Start button, in the two colours that one gets
    pub unsafe fn draw(&mut self, g: &Gfx, shape: &str, pic: &str, moves: bool, colours: impl Fn(usize) -> [Color; 2]) {
        self.shape = if shape == "pic" && pic.is_empty() { String::new() } else { shape.into() };
        if self.shape == "pic" {
            let key = std::fs::metadata(pic).map_or(pic.into(), |m| format!("{pic}|{}|{:?}", m.len(), m.modified().ok())); // another one may lie under the same name
            if self.pic.as_ref().is_none_or(|p| p.0 != key) {
                self.pic = Some((key.clone(), g.load_trim(pic))); // without the empty room around it
                (self.film, self.at) = (vec![], 0);
                let f = std::path::PathBuf::from(pic);
                std::thread::spawn(move || { let l = crate::photo::small(&f, 96); if l.len() > 1 { *FILM.lock().unwrap() = Some((key, l)); PostMessageW(PANEL.load(Relaxed) as HWND, MOVED, 0, 0); } });
            }
            let mut f = FILM.lock().unwrap();
            if f.as_ref().is_some_and(|f| self.pic.as_ref().is_some_and(|p| p.0 == f.0)) {
                let l = f.take().unwrap().1;
                self.film_size = (l[0].0.w as f32, l[0].0.h as f32);
                self.film = l.iter().filter_map(|(p, ms)| Some((g.bitmap(p)?, *ms))).collect();
                (self.at, self.due) = (0, Instant::now());
            }
        }
        if !moves { self.at = 0 }
        self.moves = moves;
        let found = FOUND.lock().unwrap().clone();
        self.wins.retain(|w| { let keep = found.iter().any(|f| f.0 == w.bar) && IsWindow(w.h) != 0; if !keep { deck::close(w.h) } keep });
        for (bar, b, goes) in found {
            if !self.wins.iter().any(|w| w.bar == bar) {
                let h = deck::make(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, &self.class, "Duskayde Logo", bar as HWND);
                SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
                let (root, body, mark) = (g.visual(), g.visual(), g.visual());
                root.add(&body);
                root.add(&mark);
                self.wins.push(Win { bar, h, _target: g.attach(h, &root), _root: root, body, mark, room: zeroed(), at: zeroed(), goes: None, x: 0.0, step: Instant::now(), edge: i32::MIN, cols: [Color(0.0, 0.0, 0.0, 1.0); 2], back: vec![] });
            }
            let mut r: RECT = zeroed();
            GetWindowRect(bar as HWND, &mut r);
            let k = (r.bottom - r.top) as f32 / 48.0; // Windows' logo: 23 px at 100 %, ours one more on each side
            // ours is drawn bigger than Windows' squares, for detail: still inside the button
            let n = ((25.0 * k).round() as i32).max(((30.0 * k).round() as i32).min(b.right - b.left - 8).min(b.bottom - b.top - 8));
            let by = ASIDE.lock().unwrap().iter().find(|a| a.0 == bar).map_or(0, |a| a.1);
            let (x, y) = ((b.left + b.right) / 2 + by - n / 2, (b.top + b.bottom) / 2 - n / 2); // where Windows' own is
            let i = self.wins.iter().position(|w| w.bar == bar).unwrap();
            let w = &mut self.wins[i];
            let (old, at) = (w.at, RECT { left: x, top: y, right: x + n, bottom: y + n });
            w.cols = colours(bar);
            // small steps are walked, picture by picture; the first time and to another height it is there at once
            if old.right == 0 || old.top != at.top || old.bottom != at.bottom || (w.x - at.left as f32).abs() > 200.0 { w.x = at.left as f32 }
            if w.x != at.left as f32 { if old.left == w.x as i32 { w.step = Instant::now() } deck::beat(PANEL.load(Relaxed) as HWND, 80) }
            (w.at, w.goes) = (at, goes);
            // on its way it keeps the ground it had: what is around it right now are other icons
            if w.back.is_empty() || goes.is_none() || old.top != at.top || old.bottom != at.bottom { w.back = backdrop(&w.at) }
            w.edge = crate::bar::edge(bar, (at.left + at.right) / 2);
            let (a, b) = covered(&at, goes);
            if (w.room.top, w.room.bottom) != (at.top, at.bottom) || a < w.room.left || b > w.room.right {
                let far = (360.0 * k) as i32;
                w.room = RECT { left: (x - far).max(r.left).min(a), top: y, right: (x + n + far).min(r.right).max(b), bottom: y + n };
                SetWindowPos(w.h, null_mut(), w.room.left, y, w.room.right - w.room.left, n, SWP_NOACTIVATE | SWP_NOZORDER);
            }
            self.paint(g, i);
        }
        *WINS.lock().unwrap() = self.wins.iter().map(|w| (w.bar, w.h as usize, w.at)).collect();
        g.commit();
        let f = crate::game::front();
        self.step(g, f.as_ref());
    }
    /// One step on its way: soft, a hundredth of a second behind what Windows tells. True: something changed
    pub unsafe fn flow(&mut self, g: &Gfx) -> bool {
        let mut new = false;
        for i in 0..self.wins.len() {
            let w = &mut self.wins[i];
            let to = w.at.left as f32;
            if w.x != to {
                let by = w.step.elapsed().as_secs_f32().min(0.05);
                w.step = Instant::now();
                w.x += (to - w.x) * (1.0 - (-by / 0.010).exp());
                if (to - w.x).abs() < 0.3 { w.x = to } else { deck::beat(PANEL.load(Relaxed) as HWND, 60) }
                w.mark.at(w.x.round() - w.room.left as f32, 0.0);
                new = true;
            }
            let e = crate::bar::edge(w.bar, (w.at.left + w.at.right) / 2);
            if e != w.edge { w.edge = e; self.ground(g, i); new = true } // the box around it grows
        }
        new
    }
    /// What was around it, across: Windows' squares gone, nothing seen behind
    unsafe fn ground(&self, g: &Gfx, i: usize) {
        let w = &self.wins[i];
        let (a, b) = covered(&w.at, w.goes);
        let a = a.max(w.edge).min(w.at.left);
        let wide = (b - a) as f32;
        w.body.at((a - w.room.left) as f32, 0.0);
        g.paint(&w.body, wide, (w.at.bottom - w.at.top) as f32, 1.0, |q| for (y, [l, r]) in w.back.iter().enumerate() { let y = y as f32; q.gradient(rect(0.0, y, wide, 1.0), 0.0, (0.0, y), (wide, y), &[(0.0, *l), (1.0, *r)]) });
    }
    unsafe fn paint(&self, g: &Gfx, i: usize) { self.ground(g, i); self.sign(g, i) }
    unsafe fn sign(&self, g: &Gfx, i: usize) {
        let w = &self.wins[i];
        let [c1, c2] = w.cols;
        let nf = (w.at.right - w.at.left) as f32;
        let pic = self.pic.as_ref().and_then(|p| p.1.as_ref());
        w.mark.at(w.x.round() - w.room.left as f32, 0.0);
        g.paint(&w.mark, nf, nf, 1.0, |q| {
            match self.shape.as_str() {
                "pic" if !self.film.is_empty() => { let b = &self.film[self.at % self.film.len()].0; let (bw, bh) = self.film_size; let s = (nf / bw).min(nf / bh); q.image(b, rect((nf - bw * s) / 2.0, (nf - bh * s) / 2.0, bw * s, bh * s), 1.0) }
                "pic" => if let Some((b, p)) = pic { let (bw, bh) = (p.r - p.l, p.b - p.t); let s = (nf / bw).min(nf / bh); q.image_part(b, rect((nf - bw * s) / 2.0, (nf - bh * s) / 2.0, bw * s, bh * s), *p, 1.0) },
                k => {
                    let m = nf - 2.0; // one pixel free on each side, so its edge stays soft
                    let figs: Vec<Fig> = shape(k).iter().map(|f| f.iter().map(|p| [1.0 + p[0] * m, 1.0 + p[1] * m]).collect()).collect();
                    let (a, b, l) = shades(k, c1, c2, (0.0, 0.0), nf);
                    q.polys(&figs, a, b, &l);
                }
            }
        });
    }
    unsafe fn stop(&mut self) { if self.runs { self.runs = false; KillTimer(PANEL.load(Relaxed) as HWND, TURN); } }
    /// The next picture of the GIF. It rests while nobody sees it, and while a game or a film fills a screen
    pub unsafe fn turn(&mut self, g: &Gfx) {
        if !self.moves || self.shape != "pic" || self.film.len() < 2 || GAME.load(Relaxed) || !self.wins.iter().any(|w| IsWindowVisible(w.h) != 0) { return self.stop(); }
        let now = Instant::now();
        if now >= self.due || !self.runs {
            if self.runs { self.at = (self.at + 1) % self.film.len() }
            let ms = Duration::from_millis(self.film[self.at].1.clamp(20, 60_000) as u64);
            self.due = if now.saturating_duration_since(self.due).as_millis() > 200 { now } else { self.due } + ms;
            for i in 0..self.wins.len() { if IsWindowVisible(self.wins[i].h) != 0 { self.sign(g, i) } }
            g.commit();
        }
        self.runs = true;
        SetTimer(PANEL.load(Relaxed) as HWND, TURN, (self.due.saturating_duration_since(Instant::now()).as_millis() as u32).max(10), None);
    }
    /// Twice a second: there over its taskbar, gone while a game fills that screen or the taskbar hides
    pub unsafe fn step(&mut self, g: &Gfx, f: Option<&Front>) {
        if GAME.swap(f.is_some_and(|f| f.full), Relaxed) && !f.is_some_and(|f| f.full) { soon() }
        *GAME_AT.lock().unwrap() = f.filter(|f| f.full).map(|f| f.screen);
        if self.wins.iter().any(|w| IsWindow(w.h) == 0) { PostMessageW(PANEL.load(Relaxed) as HWND, MOVED, 0, 0); } // it went with its taskbar: a new one
        let steady = GetTickCount64() < STEADY.load(Relaxed);
        for w in &self.wins {
            let bar = w.bar as HWND;
            let (mut r, mut m): (RECT, MONITORINFO) = (zeroed(), zeroed());
            m.cbSize = size_of::<MONITORINFO>() as u32;
            GetWindowRect(bar, &mut r);
            GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut m);
            // the taskbar slid away (hides by itself), or the button is not on it right now
            // a full-screen window covers the taskbar (a game): what lies over its button is not the taskbar
            let hidden = IsWindowVisible(bar) == 0 || r.top >= m.rcMonitor.bottom - 4 || w.at.top < r.top || w.at.bottom > r.bottom
                || !steady && !seen(&w.at);
            if hidden { ShowWindow(w.h, SW_HIDE); continue; }
            if IsWindowVisible(w.h) == 0 { ShowWindow(w.h, SW_SHOWNOACTIVATE); }
        }
        // a shape stands on the colour around it: when that changes (the mouse over the button, another background), again
        let mut again = false;
        for i in 0..self.wins.len() {
            if IsWindowVisible(self.wins[i].h) == 0 || self.wins[i].goes.is_some() { continue; }
            let c = backdrop(&self.wins[i].at);
            if far(&c, &self.wins[i].back) { self.wins[i].back = c; self.ground(g, i); again = true }
        }
        if again { g.commit() }
        if !self.runs { self.turn(g) }
        raise();
        // the look has not come round for long: it hangs in Windows, a new one takes over
        if ON.load(Relaxed) && GetTickCount64() > BEAT.load(Relaxed) + 10_000 {
            let me = GEN.fetch_add(1, Relaxed) + 1;
            BEAT.store(GetTickCount64(), Relaxed);
            std::thread::spawn(move || look(me));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_are_drawn_and_old_ones_have_a_new_one() {
        for (k, _) in super::SHAPES.iter().filter(|x| x.0 != "pic") {
            let f = super::shape(k);
            assert!(!f.is_empty() && f.iter().all(|g| g.len() > 2 && g.iter().flatten().all(|v| (-0.03..=1.03).contains(v))), "{k}");
        }
        for (old, new) in super::GONE { assert!(super::SHAPES.iter().all(|x| x.0 != old) && !super::shape(new).is_empty()) }
    }
    #[test]
    fn it_stands_on_windows_own() {
        let r = |l, rr| RECT { left: l, top: 1392, right: rr, bottom: 1440 };
        let bar = r(0, 2560);
        assert_eq!(super::aside(&r(1082, 1127), Some(r(1093, 1117)), &bar), 1); // in the middle: 1105, the button 1104
        assert_eq!(super::aside(&r(0, 57), Some(r(23, 47)), &bar), 7); // on the left the button goes on to the edge of the screen
        assert_eq!(super::aside(&r(0, 57), None, &bar), 6);
        assert_eq!(super::aside(&r(12, 57), None, &bar), 0);
        assert_eq!(super::aside(&r(1082, 1127), Some(r(0, 24)), &bar), 0); // not in it: nothing to go by
    }
    /// Looks at the real Start button for some seconds, changes nothing: where Windows says it is, every 4 ms
    #[test]
    #[ignore]
    fn watch_start() { unsafe {
        CoInitializeEx(null(), 0);
        let (mut u, mut c, mut e, mut b) = (null_mut(), null_mut(), null_mut(), null_mut());
        CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u);
        let u = Com(u);
        #[repr(C)] struct Variant { kind: u64, v: *const u16, more: u64 }
        let id = Variant { kind: 8, v: windows_sys::Win32::Foundation::SysAllocString(wide("StartButton").as_ptr()), more: 0 };
        vc!(u.0, 23, (i32, *const Variant, *mut Ptr) -> i32; 30011, &id, &mut c);
        vc!(u.0, 6, (HWND, *mut Ptr) -> i32; crate::guest::tray(), &mut e);
        let (c, e) = (Com(c), Com(e));
        vc!(e.0, 5, (i32, Ptr, *mut Ptr) -> i32; 4, c.0, &mut b);
        let b = Com(b);
        let base = std::time::SystemTime::UNIX_EPOCH;
        let (t, mut old, mut n, mut worst) = (Instant::now(), 0, 0, 0.0f32);
        while t.elapsed().as_secs() < 8 {
            let a = Instant::now();
            let mut q: RECT = zeroed();
            vc!(b.0, 43, (*mut RECT) -> i32; &mut q);
            worst = worst.max(a.elapsed().as_secs_f32() * 1000.0);
            n += 1;
            if q.left != old { old = q.left; println!("START {:.3} {} {}", base.elapsed().unwrap().as_secs_f64(), q.left, q.right) }
            std::thread::sleep(Duration::from_millis(4));
        }
        println!("START asked {n} times, slowest {worst} ms");
    } }
    #[test]
    fn it_goes_with_the_button() {
        let r = |x: i32| RECT { left: x, top: 0, right: x + 45, bottom: 48 };
        let (mut k, t0) = (Track::new(1, r(1104)), Instant::now());
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // as measured on a real taskbar: first the goal, then step by step
        k.hear(r(1104), at(0), true);
        k.hear(r(1082), at(12), true);
        assert!(k.now.left == 1104 && k.says().2 == Some(-22) && covered(&k.now, k.says().2) == (1082, 1149)); // all of the way covered, nothing jumps
        assert!(k.leans() == Some(-22) && k.leans().is_none());
        for (i, x) in [1103, 1102, 1095, 1090, 1085, 1083, 1082].into_iter().enumerate() { k.hear(r(x), at(24 + i as u64 * 12), true); assert!(k.now.left == x && k.says().2 == Some(1082 - x)) }
        for ms in [120, 200, 400] { k.hear(r(1082), at(ms), true) }
        assert!(k.says().1.left == 1082 && k.says().2.is_none());
        // back again: the goal lies to the right
        k.hear(r(1104), at(500), true);
        assert!(k.now.left == 1082 && covered(&k.now, k.says().2) == (1082, 1127 + 15));
        // a program closed: it stays at the goal for a quarter of a second, then it starts from where it was
        for ms in [512, 600, 750] { k.hear(r(1104), at(ms), true); assert!(k.now.left == 1082 && k.says().2 == Some(22) && k.leans().is_none()) }
        for (i, x) in [1083, 1090, 1100, 1104].into_iter().enumerate() { k.hear(r(x), at(762 + i as u64 * 12), true); assert_eq!(k.now.left, x); assert_eq!(k.leans(), (i == 0).then_some(22)) }
        for ms in [900, 1000] { k.hear(r(1104), at(ms), true) }
        assert!(k.says().2.is_none());
        // no animations in Windows: it is there with the next look
        k.hear(r(1060), at(1100), false);
        k.hear(r(1060), at(1112), false);
        assert!(k.now.left == 1060);
    }
    #[test]
    fn what_hides_the_taskbar() {
        assert!(is_shell("Shell_TrayWnd", true) && is_shell("Shell_SecondaryTrayWnd", false));
        assert!(is_shell("Microsoft.UI.Content.PopupWindowSiteBridge", true) && is_shell("XamlExplorerHostIslandWindow", true));
        assert!(!is_shell("UnityWndClass", false) && !is_shell("CabinetWClass", true) && !is_shell("WorkerW", true));
    }
}
