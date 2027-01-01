//! FPS and readings in a corner over your game: a see-through window above it, clicks go through, nothing goes into the game.
use crate::{fps::{Frames, Stats}, game::Front, gfx::*, readings::{self, Now}, store::{hex, Ring, Store, Theme}};
use std::{mem::zeroed, ptr::{null, null_mut}, sync::atomic::Ordering::Relaxed, time::Instant};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Threading::OpenMutexW}, UI::{Shell::SHQueryUserNotificationState, WindowsAndMessaging::*}};

pub const PLACES: [&str; 4] = ["TOP LEFT", "TOP RIGHT", "BOTTOM LEFT", "BOTTOM RIGHT"];
const WHITE: Color = Color(1.0, 1.0, 1.0, 1.0);

pub struct Overlay {
    h: HWND, _target: Com, _root: Visual, body: Visual, frames: Frames, other: bool,
    pub test: bool, pub preview: bool, shown: bool, pub last: String, // last: the program it showed over
    pub plain: bool, pub dress: String, pub on: String, tell: Option<(String, Instant)>, // the usual look; or that of this game (settings); the game it is over; a word about a change
    pub known: crate::game::Known, in_game: bool, judge: u32, keep: Option<Front>, // the game it stays over while you use something else
    loose: Loose,
    full: Option<(String, HWND, Instant)>, // a game that owns the whole screen: did it stay up?
}

/// The game whose window was made one row taller. A game that takes that back at once, or makes a new window each time, does not want it:
/// asking again and again made it blink every second, at a handful of frames. Counted for the program, not for its window
#[derive(Default)]
struct Loose { pid: u32, times: u32, back: u32, last: Option<Instant> }
/// A main colour that is not the one of the theme: picked in the list, or the orange of NEON BURNER until you give it another
pub fn own_colour(s: &Store) -> Option<Color> {
    if s.on("au_ov") { return None; }
    u32::from_str_radix(s.text("ov_color"), 16).ok().or((s.text("ov_style") == "msi" && s.text("ov_follow") != "1").then_some(0xFF9C1A)).map(hex)
}
impl Loose {
    fn may(&mut self, pid: u32, now: Instant) -> bool {
        if self.pid != pid { *self = Loose { pid, ..Default::default() } }
        if self.back >= 2 || self.times >= 6 { return false; }
        if self.last.is_some_and(|t| now.duration_since(t).as_secs() < 15) { self.back += 1 }
        if self.back >= 2 { return false; } // it wants it like that
        (self.times, self.last) = (self.times + 1, Some(now));
        true
    }
}

/// The overlay of the Rainmeter version runs: this one waits, so you never see two.
pub fn old_one() -> bool {
    unsafe {
        let h = OpenMutexW(0x0010_0000, 0, wide(concat!("Local\\", old!(), "Overlay")).as_ptr());
        if h.is_null() { return false; }
        CloseHandle(h);
        true
    }
}

impl Overlay {
    pub unsafe fn new(g: &Gfx, test: bool) -> Overlay {
        readings::start();
        let cls = wide(if test { "DuskaydeOverlayTest" } else { "DuskaydeOverlay" });
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        (wc.hInstance, wc.lpszClassName) = (inst, cls.as_ptr());
        wc.lpfnWndProc = Some(DefWindowProcW);
        RegisterClassW(&wc); // the second time it is simply there already
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED,
            cls.as_ptr(), wide("Duskayde Overlay").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
        SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        let (root, mut body) = (g.visual(), g.visual());
        g.fade(&mut body);
        root.add(&body);
        let _target = g.attach(h, &root);
        Overlay { h, _target, _root: root, body, frames: Frames::new(if test { "DuskaydeFPSTest" } else { "DuskaydeFPS" }), other: !test,
            test: false, preview: false, plain: false, dress: String::new(), on: String::new(), tell: None, shown: false, last: String::new(), keep: None, loose: Loose::default(), full: None, known: crate::game::Known::new(), in_game: false, judge: 0 }
    }
    pub unsafe fn close(&mut self) {
        self.frames.stop();
        readings::OVER.store(false, Relaxed);
        DestroyWindow(self.h);
    }

    pub fn frames(&self) -> &Frames { &self.frames }
    pub fn say(&mut self, t: String) { self.tell = Some((t, Instant::now())) }
    /// Twice a second.
    pub unsafe fn step(&mut self, g: &Gfx, s: &mut Store, t: Theme, f: Option<&Front>) {
        let wait = self.other && old_one();
        let free = |f: &Front| !s.blocked().any(|b| b == f.exe);
        let known = &mut self.known;
        let test = self.test;
        let front = f;
        let mut f = f.filter(|f| test || (free(f) && (f.full || !s.on("ov_games") || known.game(s, f)))).cloned();
        if self.test {} else if f.is_some() { self.keep.clone_from(&f) }
        else if s.on("ov_stay") { f = self.keep.clone().filter(|k| free(k) && self.still_there(k, s)) }
        let unsure = front.filter(|x| f.is_none() && !wait && !self.preview && free(x) && self.known.unsure(x)).map_or(0, |x| x.pid);
        if unsure != 0 && self.known.watch(if self.judge == unsure { self.frames.own_rate() } else { 0 }) {
            if let Some(x) = front { let l: Vec<&str> = s.text("ov_found").split('|').filter(|n| !n.is_empty() && *n != x.exe).chain([x.exe.as_str()]).collect(); let l = l.join("|"); s.put("ov_found", l); }
        }
        self.judge = unsure;
        if f.is_none() && self.keep.as_ref().is_some_and(|k| IsWindow(k.hwnd) == 0) { self.keep = None }
        if f.is_none() && (self.test || self.preview) { // nothing in front: on the main screen
            f = Some(Front { hwnd: GetDesktopWindow(), pid: 0, exe: String::new(), screen: RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }, full: true });
        }
        let f = f.as_ref();
        self.watch_full(s);
        if let Some(f) = front.filter(|f| f.full && !s.blocked().any(|b| b == f.exe)) { self.loosen(s, f) }
        if self.tell.as_ref().is_some_and(|x| x.1.elapsed().as_millis() > 3000) { self.tell = None }
        // every game its own look; while you change the usual one you see that
        let exe = if self.preview && !self.dress.is_empty() { self.dress.clone() } else if self.preview && self.plain { String::new() } else { f.map_or(String::new(), |f| f.exe.clone()) };
        let own = s.dressed(&exe);
        let s: &Store = &own;
        let show = !wait && f.is_some_and(|f| self.test || self.preview || self.full_ok(s, f));
        readings::OVER.store(show, Relaxed);
        readings::NEED.store(needs(s), Relaxed);
        readings::PID.store(f.map_or(0, |f| f.pid), Relaxed);
        let Some(f) = f.filter(|_| show) else {
            if self.shown { ShowWindow(self.h, SW_HIDE); self.shown = false }
            self.on.clear();
            self.frames.target(unsure);
            return;
        };
        if !self.test && !f.exe.is_empty() { self.last.clone_from(&f.exe); self.on.clone_from(&f.exe) }
        self.in_game = !f.full && self.known.game(s, f);
        self.frames.target(if s.on("ov_fps") { f.pid } else { 0 });
        self.draw(g, s, t, f);
        self.shown = true;
    }

    /// Another program is in front: can you still see the game where the overlay is?
    unsafe fn still_there(&self, k: &Front, s: &Store) -> bool {
        if IsWindowVisible(k.hwnd) == 0 || IsIconic(k.hwnd) != 0 { return false; }
        let (mut r, c): (RECT, RECT) = (zeroed(), k.screen);
        GetWindowRect(k.hwnd, &mut r);
        let full = r.left <= c.left && r.top <= c.top && r.right >= c.right && r.bottom >= c.bottom;
        if k.full && !full { return false; }
        let s: &Store = &s.dressed(&k.exe);
        let at = s.num("ov_place", 0.0) as usize;
        let z = crate::scale(k.hwnd);
        let (dx, dy) = ((s.num("ov_offx", 0.0) * z) as i32 + 40, (s.num("ov_offy", 0.0) * z) as i32 + 40);
        let p = if full { POINT { x: if at % 2 == 0 { c.left + dx } else { c.right - dx }, y: if at < 2 { c.top + dy } else { c.bottom - dy } } }
            else { POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 } };
        GetAncestor(WindowFromPoint(p), GA_ROOT) == k.hwnd // our own window lets the question through
    }

    /// A game that owns the whole screen may drop to the taskbar because of a window over it. Twice in a row = not over that one.
    unsafe fn full_ok(&mut self, s: &Store, f: &Front) -> bool {
        let mut st = 0;
        if SHQueryUserNotificationState(&mut st) != 0 || st != 3 { return true; }
        if s.bad_full(&f.exe) >= 2 { return false; }
        if self.full.as_ref().is_none_or(|x| x.0 != f.exe) { self.full = Some((f.exe.clone(), f.hwnd, Instant::now())) }
        true
    }
    /// A Vulkan or OpenGL window that covers its screen exactly gets the screen for itself from the graphics driver: nothing over it is seen
    /// and screen sharing loses the picture again and again. One row more, below the screen, and it stays with all the others.
    unsafe fn loosen(&mut self, s: &Store, f: &Front) {
        if !s.on("ov_share") { return; }
        let (mut r, mut st, c): (RECT, i32, RECT) = (zeroed(), 0, f.screen);
        GetWindowRect(f.hwnd, &mut r);
        if !exact(&r, &c, GetWindowLongW(f.hwnd, GWL_STYLE) as u32) { return; }
        let fake = crate::tune::test().is_some_and(|d| d.join("alone.txt").exists());
        if !fake && (SHQueryUserNotificationState(&mut st) != 0 || st != 3) { return; }
        let direct = self.frames.stats().map(|x| x.direct);
        if !fake && (self.frames.of() != f.pid || direct != Some(false) || !matches!(crate::api::of(f.pid, direct), Some("VULKAN" | "OPENGL"))) { return; }
        if !self.loose.may(f.pid, Instant::now()) { return; }
        SetWindowPos(f.hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top + 1, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
    unsafe fn watch_full(&mut self, s: &mut Store) {
        let Some((exe, h, at)) = self.full.clone() else { return };
        let n = s.bad_full(&exe);
        if at.elapsed().as_secs() < 3 {
            if IsIconic(h) != 0 { s.set_bad_full(&exe, n + 1); self.full = None }
        } else if GetForegroundWindow() == h {
            if n > 0 { s.set_bad_full(&exe, 0) } // stayed up: all good
        } else { self.full = None }
    }
}

// ---------------------------------------------------------------- what it can show
/// key, name, unit, decimals, is a part of 100
pub const METRICS: &[(&str, &str, &str, usize, bool)] = &[
    ("fps", "FPS", "", 0, false), ("ft", "Frame time", "ms", 1, false), ("low1", "1% low", "", 0, false),
    ("gpu_load", "GPU load", "%", 0, true), ("gpu_temp", "GPU temperature", "°", 0, false), ("gpu_clock", "GPU clock", "MHz", 0, false), ("gpu_power", "GPU power", "W", 0, false),
    ("gpu_limit", "GPU power limit", "%", 0, true), ("gpu_fan", "GPU fan", "%", 0, true), ("gpu_memclock", "GPU memory clock", "MHz", 0, false), ("gpu_memload", "GPU memory load", "%", 0, true),
    ("vram_pct", "VRAM used", "%", 0, true), ("vram_used", "VRAM", "G", 1, false),
    ("cpu_load", "CPU load", "%", 0, true), ("cpu_temp", "CPU temperature", "°", 0, false), ("cpu_clock", "CPU clock", "GHz", 2, false), ("cpu_power", "CPU power", "W", 0, false), ("cpu_core", "Busiest core", "%", 0, true),
    ("ram_pct", "RAM used", "%", 0, true), ("ram_used", "RAM", "G", 1, false), ("ram_cache", "Cached RAM", "G", 1, false), ("ram_game", "RAM of the game", "G", 1, false),
];
/// What a ring can show: its own readings
pub fn ring_can(id: &str) -> Vec<&'static str> {
    let pre = match id { "FPS" => "", x => x };
    METRICS.iter().enumerate().filter(|(i, m)| if pre.is_empty() { *i < 3 } else { m.0.split('_').next().is_some_and(|p| p.eq_ignore_ascii_case(pre)) && *i >= 3 }).map(|m| m.1.0).collect()
}
/// Without a frame and exactly as big as its screen
fn exact(r: &RECT, c: &RECT, style: u32) -> bool { style & WS_CAPTION != WS_CAPTION && (r.left, r.top, r.right, r.bottom) == (c.left, c.top, c.right, c.bottom) }
/// What the bar of a line can follow: only what has an end, so full means full
pub fn line_can(id: &str) -> Vec<&'static str> {
    if id == "FPS" { return vec!["fps"]; }
    line_more(id).into_iter().filter(|k| METRICS.iter().any(|m| m.0 == *k && (m.4 || m.2 == "°")) || matches!(*k, "vram_used" | "ram_used")).collect()
}
/// What can stand on the right of a line
pub fn line_more(id: &str) -> Vec<&'static str> { if id == "FPS" { vec![] } else { ring_can(id.split(' ').next().unwrap_or("")) } }
/// How full the bar is: 0 - 1. Heat: 100 degrees is full.
fn part_of(k: &str, n: &Now, st: Option<&Stats>) -> Option<f32> {
    let of = |v: Option<(f32, f32)>| v.map(|v| v.0 / v.1.max(0.1));
    match k { "vram_used" => of(n.vram), "ram_used" => of(n.ram_gb), _ => value(k, n, st).map(|v| v / 100.0) }
}
pub fn metric_name(k: &str) -> &'static str { METRICS.iter().find(|m| m.0 == k).map_or("nothing", |m| m.1) }

fn value(k: &str, n: &Now, st: Option<&Stats>) -> Option<f32> {
    let pct = |v: Option<(f32, f32)>| v.map(|v| v.0 * 100.0 / v.1.max(0.1));
    match k {
        "fps" => st.map(|s| s.fps), "ft" => st.map(|s| s.ms), "low1" => st.map(|s| s.low),
        "gpu_load" => n.gpu, "gpu_temp" => n.gpu_temp, "gpu_clock" => n.gpu_mhz, "gpu_power" => n.gpu_watt, "gpu_limit" => n.gpu_limit, "gpu_fan" => n.gpu_fan,
        "gpu_memclock" => n.gpu_memclk, "gpu_memload" => n.gpu_memload, "vram_pct" => pct(n.vram), "vram_used" => n.vram.map(|v| v.0),
        "cpu_load" => n.cpu, "cpu_temp" => n.cpu_temp, "cpu_clock" => n.cpu_ghz, "cpu_power" => n.cpu_watt, "cpu_core" => n.cpu_core,
        "ram_pct" => n.ram, "ram_used" => n.ram_gb.map(|v| v.0), "ram_cache" => n.cache, "ram_game" => n.game_ram,
        _ => None,
    }
}
fn shown(k: &str, n: &Now, st: Option<&Stats>) -> String {
    let (Some(v), Some(m)) = (value(k, n, st), METRICS.iter().find(|m| m.0 == k)) else { return String::new() };
    format!("{v:.*}{}", m.3, if matches!(m.2, "°" | "G") { m.2 } else { "" })
}

/// What has to be read for what is on.
fn needs(s: &Store) -> u32 {
    use readings::*;
    let rings = match s.text("ov_style") { "neon" | "nline" | "msi" => vec![], "lines" => s.lines(), _ => s.rings() };
    let ring = |k: &str| rings.iter().any(|r| r.on && (r.mid == k || r.under == k));
    [(CLOCK, "ov_cpuclock", "cpu_clock"), (CORES, "ov_cpucore", "cpu_core"), (DISK, "ov_disk", "-"), (MEMORY, "ov_cache", "ram_cache"), (MEMORY, "ov_commit", "-"), (GAME, "ov_gameram", "ram_game"), (GAME, "ov_play", "-")]
        .iter().filter(|x| s.on(x.1) || ring(x.2)).fold(0, |a, x| a | x.0)
}

/// One line: group, label, (value, unit)...
type Line = (&'static str, &'static str, Vec<(String, String)>);
fn lines(s: &Store, n: &Now) -> Vec<Line> {
    let mut l: Vec<Line> = vec![];
    let f = |v: Option<f32>, d: usize| v.map_or(String::new(), |v| format!("{v:.d$}"));
    let mut add = |k: &str, g: &'static str, label: &'static str, have: bool, p: Vec<(String, &str)>| if s.on(k) && have { l.push((g, label, p.into_iter().filter(|x| !x.0.is_empty()).map(|x| (x.0, x.1.to_string())).collect())) };
    add("ov_gpu", "GPU", "GPU", n.gpu.is_some(), vec![(f(n.gpu, 0), "%"), (f(n.gpu_temp, 0), "°C")]);
    add("ov_gpuclock", "GPU", "", n.gpu_mhz.is_some(), vec![(f(n.gpu_mhz, 0), "MHz"), (f(n.gpu_watt, 0), "W")]);
    add("ov_gpulimit", "GPU", "LIMIT", n.gpu_limit.is_some(), vec![(f(n.gpu_limit, 0), "% power")]);
    add("ov_gpumem", "GPU", "MEM", n.gpu_memclk.is_some(), vec![(f(n.gpu_memclk, 0), "MHz"), (f(n.gpu_memload, 0), "% load")]);
    let all = |v: Option<(f32, f32)>| v.map_or(String::new(), |v| format!("/ {:.0} GB", v.1));
    let (a, b, c) = (all(n.vram), all(n.ram_gb), all(n.commit));
    add("ov_vram", "GPU", "VRAM", n.vram.is_some(), vec![(f(n.vram.map(|v| v.0), 1), &a)]);
    add("ov_fan", "GPU", "FAN", n.gpu_fan.is_some(), vec![(f(n.gpu_fan, 0), "%")]);
    add("ov_cpu", "CPU", "CPU", n.cpu.is_some(), vec![(f(n.cpu, 0), "%"), (f(n.cpu_temp, 0), "°C")]);
    add("ov_cpuclock", "CPU", "", n.cpu_ghz.is_some(), vec![(f(n.cpu_ghz, 2), "GHz")]);
    add("ov_cpupower", "CPU", "", n.cpu_watt.is_some(), vec![(f(n.cpu_watt, 0), "W")]);
    add("ov_cpucore", "CPU", "CORE", n.cpu_core.is_some(), vec![(f(n.cpu_core, 0), "% max")]);
    add("ov_ram", "RAM", "RAM", n.ram_gb.is_some(), vec![(f(n.ram_gb.map(|v| v.0), 1), &b)]);
    add("ov_cache", "RAM", "CACHE", n.cache.is_some(), vec![(f(n.cache, 1), "GB")]);
    add("ov_commit", "RAM", "COMMIT", n.commit.is_some(), vec![(f(n.commit.map(|v| v.0), 1), &c)]);
    add("ov_gameram", "RAM", "GAME", n.game_ram.is_some(), vec![(f(n.game_ram, 1), "GB")]);
    add("ov_disk", "SYS", "DISK", n.disk.is_some(), vec![(f(n.disk.map(|v| v.0), 1), "read"), (f(n.disk.map(|v| v.1), 1), "write MB/s")]);
    let mb = |v: f64| Some((v / 1_048_576.0) as f32);
    add("ov_net", "SYS", "NET", n.net.is_some(), vec![(f(n.net.and_then(|v| mb(v.0)), 1), "down"), (f(n.net.and_then(|v| mb(v.1)), 1), "up MB/s")]);
    add("ov_play", "SYS", "PLAY", n.session.is_some(), vec![(n.session.map_or(String::new(), |v| format!("{}:{:02}", v / 3600, v / 60 % 60)), "h")]);
    let t = crate::shell::now();
    add("ov_clock", "SYS", "TIME", true, vec![(t.get(11..16).unwrap_or("").into(), "")]);
    l
}

// ---------------------------------------------------------------- the picture: first a list, so its size is known
enum Op { Text(Rect, String, f32, bool, Color, Al), Ring(f32, f32, f32, f32, Option<f32>), Graph(Rect, Vec<[f32; 2]>), Bar(Rect, f32),
    /// Text of its own font: left side and base line
    Type(&'static str, f32, f32, String, f32, Color),
    /// The strip of NEON LINE; at the top of the screen?
    Strip(Rect, bool, Color), Slash(f32, f32, f32), Rule(Rect, Color) }

struct Sheet<'a> { g: &'a Gfx, font: &'static str, ops: Vec<Op>, r: Rect }
impl Sheet<'_> {
    fn grow(&mut self, r: Rect) { self.r = Rect { l: self.r.l.min(r.l), t: self.r.t.min(r.t), r: self.r.r.max(r.r), b: self.r.b.max(r.b) } }
    unsafe fn wide(&self, s: &str, size: f32, bold: bool) -> f32 { self.g.width_in(self.font, s, size, bold) }
    /// Text in this font, standing on this line; gives where it ends
    unsafe fn on_line(&mut self, font: &'static str, x: f32, base: f32, s: &str, size: f32, c: Color) -> f32 {
        let w = self.g.width_in(font, s, size, false);
        self.ops.push(Op::Type(font, x, base, s.into(), size, c));
        self.grow(rect(x, base - size * 0.7, w, size * 0.7));
        x + w
    }
    /// Text at x (its left, middle or right side); gives where it ends.
    unsafe fn text(&mut self, x: f32, y: f32, s: &str, size: f32, bold: bool, c: Color, al: Al) -> f32 {
        let (w, h) = (self.wide(s, size, bold), size * 1.2);
        let x = match al { Al::L => x, Al::C => x - w / 2.0, Al::R => x - w };
        self.grow(rect(x, y, w, h));
        self.ops.push(Op::Text(rect(x - 4.0, y, w + 8.0, h), s.into(), size, bold, c, Al::C));
        x + w
    }
}

const FS: f32 = 14.6;
const SM: f32 = 12.4;
const LH: f32 = 21.0;
const STRIP: f32 = 25.0;

/// The example of the preview; a test may ask for a longer or shorter one
fn test_fps() -> f32 { crate::tune::test().and_then(|_| std::env::var("DUSKAYDE_FPS").ok()?.parse().ok()).unwrap_or(144.0) }

/// The font Afterburner writes with comes with it (RivaTuner installs it). Where it is missing Windows gives another one, whose signs are not all as wide.
unsafe fn unispace(g: &Gfx) -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| (g.width_in("Unispace", "iiii", 20.0, true) - g.width_in("Unispace", "WWWW", 20.0, true)).abs() < 0.5)
}

impl Overlay {
    /// The screen; with a game in a window its inside, when this much fits in there
    unsafe fn area(&self, f: &Front, pw: i32, ph: i32) -> RECT {
        let mut r = f.screen;
        if !f.full && !self.test && f.pid != 0 && self.in_game { // a game in a window: in its own corner, not in that of the screen
            let (mut c, mut p): (RECT, POINT) = (zeroed(), zeroed());
            if GetClientRect(f.hwnd, &mut c) != 0 && windows_sys::Win32::Graphics::Gdi::ClientToScreen(f.hwnd, &mut p) != 0 && c.right > pw && c.bottom > ph { r = RECT { left: p.x.max(r.left), top: p.y.max(r.top), right: (p.x + c.right).min(r.right), bottom: (p.y + c.bottom).min(r.bottom) } }
        }
        r
    }
    unsafe fn draw(&self, g: &Gfx, s: &Store, t: Theme, f: &Front) {
        let n: Now = readings::now();
        let real = self.frames.stats();
        let sample = self.preview && real.is_none();
        let st = if sample { Some(Stats { fps: test_fps(), ms: 6.9, low: 118.0, low01: 96.0, avg: 141.0, min: 88.0, graph: (0..90).map(|i| 6.9 + if i % 31 == 30 { 5.0 } else { (i * 7 % 5) as f32 * 0.25 }).collect(), direct: true }) } else { real };
        let (st, on_fps) = (st.as_ref(), s.on("ov_fps"));
        // what it draws with: DX12, VULKAN...
        let api = if !s.on("ov_api") { None } else { crate::api::of(f.pid, st.map(|x| x.direct)).or(if self.preview || self.test { Some("DX12") } else { None }) };
        let style = s.text("ov_style");
        // colours: each part has its own, or follows the main one
        let part = |k: &str, d: Color| u32::from_str_radix(s.text(&format!("ovc_{k}")), 16).map_or(d, hex);
        let own = own_colour(s);
        let acc = part("label", own.unwrap_or(t.red));
        let lbl = |g: &str| part(&format!("lbl_{g}"), acc);
        let (fg, dim) = (part("value", WHITE), part("unit", hex(0xB8BCC6)));
        let (cfps, cline, cring, ctrack, crtext) = (part("fps", fg), part("graph", if own.is_some() { acc } else { t.steel }), part("ring", acc), part("track", hex(0x2A2D38)), part("ringtext", fg));
        let font = match s.text("ov_font") { "Consolas" => "Consolas", "Segoe UI" => "Segoe UI", "Arial" => "Arial", "Bahnschrift" => "Bahnschrift", _ if style == "msi" => if s.on("ov_mbold") && unispace(g) { "Unispace" } else { "Consolas" }, _ => "Bahnschrift" };
        let mut p = Sheet { g, font, ops: vec![], r: Rect { l: 9e9, t: 9e9, r: -9e9, b: -9e9 } };
        let mut rows = lines(s, &n);
        // beside the FPS where there is a line for it, else a line of its own
        let beside = on_fps && match style { "msi" | "neon" | "nline" => true, "lines" => matches!(s.text("ov_lnfps"), "top" | "bottom") || s.lines().iter().any(|l| l.on && l.id == "FPS"), _ => !s.rings().iter().any(|r| r.on && r.id == "FPS") };
        if let (Some(a), false) = (api, beside) { rows.insert(0, ("SYS", "API", vec![(a.into(), String::new())])) }
        let api = api.filter(|_| beside);
        let num = |v: f32| format!("{v:.0}");
        let graph_on = on_fps && s.on("ov_graph") && st.is_some_and(|x| x.graph.len() > 2);
        let graph = |p: &mut Sheet, x: f32, y: f32, w: f32| {
            let Some(s) = st.filter(|_| graph_on) else { return y };
            let top = s.graph.iter().fold(s.ms * 2.0, |a, b| a.max(*b)).max(1.0);
            let m = s.graph.len() - 1;
            p.ops.push(Op::Graph(rect(x, y, w, 26.0), s.graph.iter().enumerate().map(|(i, v)| [x + i as f32 * w / m as f32, y + 25.0 - v / top * 24.0]).collect()));
            p.grow(rect(x, y, w, 26.0));
            y + 32.0
        };
        // (value, unit) pairs one after another
        unsafe fn parts(p: &mut Sheet<'_>, mut x: f32, y: f32, l: &[(String, String)], fg: Color, dim: Color) -> f32 {
            for (v, unit) in l {
                x = p.text(x, y, v, FS, true, fg, Al::L) + 2.0;
                if !unit.is_empty() { x = p.text(x, y + 1.5, unit, SM, false, dim, Al::L) + 9.0 }
            }
            x
        }
        let pair = |a: f32, b: &str, c: f32, d: &str| vec![(num(a), b.to_string()), (num(c), d.to_string())];
        let at = s.num("ov_place", 0.0) as usize;
        let mut y = 0.0;
        let mut k = s.num("ov_size", 100.0) / 100.0 * crate::scale(f.hwnd);
        match style {
            "msi" => { // built like the "modern" layout of Afterburner: a name, then columns; the number ends at a line, its unit stands small and high behind it
                let (bold, lh, units) = (s.on("ov_mbold"), s.num("ov_mgap", LH), s.on("ov_munit"));
                let f = |v: Option<f32>, d: usize| v.map(|v| format!("{v:.d$}"));
                let mb = |v: Option<f32>| f(v.map(|v| v * 1024.0), 0);
                type Cell<'a> = (&'a str, Option<String>, &'static str); // its switch, the number, its unit
                let some = |l: Vec<Cell>| -> Vec<(String, &'static str)> { l.into_iter().filter(|c| s.on(c.0)).filter_map(|c| Some((c.1?, c.2))).collect() };
                let io = |v: Option<f64>| v.map(|v| format!("{:.1}", v / 1_048_576.0));
                let mut l: Vec<(&str, String, Vec<(String, &'static str)>)> = vec![
                    ("GPU", "GPU".into(), some(vec![("ov_gpu", f(n.gpu, 0), "%"), ("ov_gpuclock", f(n.gpu_mhz, 0), "MHz"), ("ov_gpu", f(n.gpu_temp, 0), "\u{b0}C"), ("ov_gpuclock", f(n.gpu_watt, 0), "W"), ("ov_gpulimit", f(n.gpu_limit, 0), "%pwr"), ("ov_fan", f(n.gpu_fan, 0), "%fan")])),
                    ("GPU", "MEM".into(), some(vec![("ov_vram", mb(n.vram.map(|v| v.0)), "MB"), ("ov_gpumem", f(n.gpu_memclk, 0), "MHz"), ("ov_gpumem", f(n.gpu_memload, 0), "%")])),
                    ("CPU", "CPU".into(), some(vec![("ov_cpu", f(n.cpu, 0), "%"), ("ov_cpuclock", f(n.cpu_ghz.map(|v| v * 1000.0), 0), "MHz"), ("ov_cpu", f(n.cpu_temp, 0), "\u{b0}C"), ("ov_cpupower", f(n.cpu_watt, 0), "W"), ("ov_cpucore", f(n.cpu_core, 0), "%max")])),
                    ("RAM", "RAM".into(), some(vec![("ov_ram", mb(n.ram_gb.map(|v| v.0)), "MB")])),
                    ("RAM", "CACHE".into(), some(vec![("ov_cache", mb(n.cache), "MB")])),
                    ("RAM", "COMMIT".into(), some(vec![("ov_commit", mb(n.commit.map(|v| v.0)), "MB")])),
                    ("RAM", "GAME".into(), some(vec![("ov_gameram", mb(n.game_ram), "MB")])),
                    ("SYS", "DISK".into(), some(vec![("ov_disk", f(n.disk.map(|v| v.0), 1), "read"), ("ov_disk", f(n.disk.map(|v| v.1), 1), "write")])),
                    ("SYS", "NET".into(), some(vec![("ov_net", io(n.net.map(|v| v.0 as f64)), "down"), ("ov_net", io(n.net.map(|v| v.1 as f64)), "up")])),
                ];
                for r in rows.iter().filter(|r| matches!(r.1, "PLAY" | "TIME" | "API")) { l.push((r.0, r.1.into(), r.2.iter().map(|v| (v.0.clone(), if r.1 == "PLAY" { "h" } else { "" })).collect())) }
                if on_fps { // the game stands last, under the name of what draws it
                    let mut v = vec![(st.map_or("--".into(), |x| num(x.fps)), "FPS")];
                    if let (true, Some(x)) = (s.on("ov_ft"), st) { v.push((format!("{:.1}", x.ms), "ms")) }
                    l.push(("FPS", api.map_or("FPS".into(), |a| a.replace("DX", "D3D")), v));
                    if let (true, Some(x)) = (s.on("ov_low"), st) { l.push(("FPS", "LOW".into(), vec![(num(x.low), "1%"), (num(x.low01), "0.1%")])) }
                    if let (true, Some(x)) = (s.on("ov_avg"), st) { l.push(("FPS", "AVG".into(), vec![(num(x.avg), "avg"), (num(x.min), "min")])) }
                }
                l.retain(|x| !x.2.is_empty());
                let (big, small) = (17.0f32, 9.4f32); // the unit: half as big
                let ch = p.wide("0", big, bold);
                let x0 = l.iter().fold(0.0f32, |a, x| a.max(p.wide(&x.1, big, bold))) + s.num("ov_mcol", 9.0);
                // every column as wide as its longest number, four signs at least
                let ends: Vec<f32> = (0..l.iter().map(|x| x.2.len()).max().unwrap_or(0)).scan(x0, |x, i| {
                    let digits = l.iter().filter_map(|r| r.2.get(i)).map(|v| v.0.chars().count()).max().unwrap_or(0).max(4);
                    let end = *x + digits as f32 * ch;
                    *x = end + if units { ch * 3.0 } else { ch * 1.2 };
                    Some(end)
                }).collect();
                let quiet = if s.text("ovc_unit").is_empty() { fg } else { dim };
                for (grp, label, v) in &l {
                    p.text(0.0, y, label, big, bold, lbl(grp), Al::L);
                    for ((a, unit), end) in v.iter().zip(&ends) {
                        p.text(*end, y, a, big, bold, if *unit == "FPS" { cfps } else { fg }, Al::R);
                        // without units a number still says what it is where only the word tells
                        if !unit.is_empty() && (units || !matches!(*unit, "FPS" | "ms" | "%" | "\u{b0}C" | "MHz" | "W" | "MB" | "h")) { p.text(*end + 3.0, y + 1.6, unit, small, bold, quiet, Al::L); }
                    }
                    y += lh;
                }
                if graph_on { // its name, the number at the end, and the line under them
                    let w = (p.r.r - p.r.l).max(ch * 22.0);
                    p.text(0.0, y + 3.0, "Frametime", small + 1.6, bold, lbl("FPS"), Al::L);
                    if let Some(x) = st { p.text(w, y + 3.0, &format!("{:.1} ms", x.ms), small + 1.6, bold, lbl("FPS"), Al::R); }
                    graph(&mut p, 0.0, y + 18.0, w);
                }
            }
            "lines" => { // like the drives on the widget: a name, its value on the right, and a bar under them that fills
                let mut sub = vec![];
                if on_fps {
                    if let Some(a) = api { sub.push(a.into()) }
                    if let (true, Some(x)) = (s.on("ov_ft"), st) { sub.push(format!("{:.1} ms", x.ms)) }
                    if let (true, Some(x)) = (s.on("ov_low"), st) { sub.push(format!("1% {:.0}   0.1% {:.0}", x.low, x.low01)) }
                    if let (true, Some(x)) = (s.on("ov_avg"), st) { sub.push(format!("avg {:.0}   min {:.0}", x.avg, x.min)) }
                }
                let sub = sub.join("   ·   ");
                let (th, gap) = (s.num("ov_lnw", 5.0), s.num("ov_lngap", 7.0));
                let pc = |v: Option<f32>| v.map(|v| v / 100.0);
                // what a reading looks like: number and unit
                let say = |k: &str| -> Vec<(String, String)> {
                    let (Some(v), Some(m)) = (value(k, &n, st), METRICS.iter().find(|m| m.0 == k)) else { return vec![] };
                    let unit = match k { "vram_used" => format!("/ {:.0} GB", n.vram.map_or(0.0, |v| v.1)), "ram_used" => format!("/ {:.0} GB", n.ram_gb.map_or(0.0, |v| v.1)), _ => match m.2 { "°" => "°C", "G" => "GB", u => u }.into() };
                    vec![(format!("{v:.*}", m.3), unit)]
                };
                // first all of them, so the width is known: name, colour, beside the name, on the right, how full
                type Row = (String, Color, Vec<(String, String)>, Vec<(String, String)>, Option<f32>);
                let mut all: Vec<Option<Row>> = vec![]; // None = the FPS
                for l in s.lines().iter().filter(|l| l.on) {
                    if l.id == "FPS" { all.push(None); continue; }
                    let (Some(full), c) = (part_of(&l.mid, &n, st), lbl(match l.id.as_str() { "VRAM" => "GPU", x => &x[..3] })) else { continue };
                    let more = say(&l.under);
                    if more.is_empty() {
                        let name = match l.mid.as_str() { "gpu_load" => "GPU USAGE", "gpu_temp" => "GPU TEMP", "gpu_limit" => "GPU POWER", "gpu_fan" => "GPU FAN", "gpu_memload" => "GPU MEMORY", "cpu_load" => "CPU USAGE", "cpu_temp" => "CPU TEMP", "cpu_core" => "BUSIEST CORE", _ => &l.id };
                        all.push(Some((name.into(), c, vec![], say(&l.mid), Some(full))));
                    } else { all.push(Some((l.id.trim_end_matches(" 2").into(), c, say(&l.mid), more, Some(full)))) }
                }
                for (grp, label, v) in rows.iter().filter(|r| !matches!(r.1, "GPU" | "VRAM" | "CPU" | "RAM")) { // the other readings, under them
                    let (name, full) = match (*grp, *label) {
                        (g, "") => (format!("{g} {}", if v.iter().any(|x| x.1 == "MHz" || x.1 == "GHz") { "CLOCK" } else { "POWER" }), None),
                        (_, "LIMIT") => ("POWER LIMIT".into(), pc(n.gpu_limit)),
                        ("GPU", "MEM") => ("GPU MEMORY".into(), pc(n.gpu_memload)),
                        (_, "FAN") => ("GPU FAN".into(), pc(n.gpu_fan)),
                        (_, "CORE") => ("BUSIEST CORE".into(), pc(n.cpu_core)),
                        (_, "COMMIT") => ("COMMIT".into(), n.commit.map(|v| v.0 / v.1.max(0.1))),
                        (_, l) => (l.to_string(), None),
                    };
                    all.push(Some((name, lbl(grp), vec![], v.clone(), full)));
                }
                // the FPS as a plain number, like with the rings: over all lines or under them
                let plain = matches!(s.text("ov_lnfps"), "top" | "bottom");
                if plain && on_fps { all.retain(|r| r.is_some()); if s.text("ov_lnfps") == "top" { all.insert(0, None) } else { all.push(None) } }
                // every digit counts as a 0, so it stays still while the numbers change
                let still = |s: &str| s.replace(|c: char| c.is_ascii_digit(), "0");
                let width = |p: &Sheet, v: &[(String, String)]| v.iter().map(|(a, b)| p.wide(&still(a), FS, true) + 2.0 + if b.is_empty() { 0.0 } else { p.wide(b, SM, false) + 9.0 }).sum::<f32>() - match v.last() { None => 0.0, Some(x) if x.1.is_empty() => 2.0, _ => 9.0 };
                let mut bw = s.num("ov_lnlen", 236.0).max(p.wide(&still(&sub), SM, false));
                for r in all.iter().flatten() { bw = bw.max(p.wide(&r.0, SM, true) + if r.2.is_empty() { 0.0 } else { 9.0 + width(&p, &r.2) } + 14.0 + width(&p, &r.3)) }
                let bw = bw.ceil();
                for r in &all {
                    let Some((name, c, near, right, full)) = r else {
                        if plain {
                            let fps = st.map_or("--".into(), |x| num(x.fps));
                            let (a, b) = (p.wide(&fps, 36.0, true), p.wide("FPS", FS, true));
                            let x = p.text((bw - a - b - 4.0) / 2.0, y - 2.0, &fps, 36.0, true, cfps, Al::L);
                            p.text(x + 4.0, y + 17.0, "FPS", FS, true, lbl("FPS"), Al::L);
                            y += 41.0;
                            if !sub.is_empty() { p.text(bw / 2.0, y - 2.0, &sub, SM, false, dim, Al::C); y += 18.0 }
                            if graph_on { y = graph(&mut p, 0.0, y + 2.0, bw) - 6.0 }
                            y += gap;
                            continue;
                        }
                        p.text(0.0, y + 9.0, "FPS", FS, true, lbl("FPS"), Al::L);
                        p.text(bw, y - 3.0, &st.map_or("--".into(), |x| num(x.fps)), 30.0, true, cfps, Al::R);
                        let b = rect(0.0, y + 35.0, bw, th + 1.0);
                        p.ops.push(Op::Bar(b, st.map_or(0.0, |x| x.fps / refresh())));
                        p.grow(b);
                        y += 36.0 + th;
                        if !sub.is_empty() { p.text(0.0, y + 2.0, &sub, SM, false, dim, Al::L); y += 18.0 }
                        if graph_on { y = graph(&mut p, 0.0, y + 4.0, bw) - 6.0 }
                        y += gap + 4.0;
                        continue;
                    };
                    let x = p.text(0.0, y + 1.5, name, SM, true, *c, Al::L);
                    if !near.is_empty() { parts(&mut p, x + 9.0, y, near, fg, dim); }
                    let w = right.iter().map(|(a, b)| p.wide(a, FS, true) + 2.0 + if b.is_empty() { 0.0 } else { p.wide(b, SM, false) + 9.0 }).sum::<f32>() - if right.last().is_some_and(|x| !x.1.is_empty()) { 9.0 } else { 2.0 };
                    parts(&mut p, bw - w, y, right, fg, dim);
                    y += 21.0;
                    if let Some(f) = full { p.ops.push(Op::Bar(rect(0.0, y, bw, th), *f)); p.grow(rect(0.0, y, bw, th)); y += th }
                    y += gap;
                }
            }
            "nline" => { // NEON LINE: one thin strip along the edge of the screen, a glowing line under it
                let ink = |g: &str| part(&format!("lbl_{g}"), part("label", dim)); // names stay quiet, the FPS is the bright one
                let still = |s: &str| s.replace(|c: char| c.is_ascii_digit(), "0"); // every digit as wide as a 0, so nothing moves
                // (text, small, colour, room after it); None = a slash between two groups
                let mut l: Vec<Option<(String, bool, Color, f32)>> = vec![];
                if on_fps {
                    l.push(Some((st.map_or("--".into(), |x| num(x.fps)), false, part("fps", acc), 4.0)));
                    l.push(Some(("FPS".into(), true, ink("FPS"), 9.0)));
                    if let Some(a) = api { l.push(Some((a.into(), true, fg, 9.0))) }
                    let mut more = |k: &str, v: Vec<(String, String)>| if s.on(k) { for (a, b) in v { l.push(Some((a, false, fg, 2.0))); l.push(Some((b, true, dim, 9.0))) } };
                    if let Some(x) = st {
                        more("ov_ft", vec![(format!("{:.1}", x.ms), "ms".into())]);
                        more("ov_low", pair(x.low, "1%", x.low01, "0.1%"));
                        more("ov_avg", pair(x.avg, "avg", x.min, "min"));
                    }
                }
                for (i, (grp, label, v)) in rows.iter().enumerate() {
                    let on = i > 0 && label.is_empty() && rows[i - 1].0 == *grp; // the clock of the GPU stays with the GPU
                    if !on { if !l.is_empty() { l.push(None) } l.push(Some((if label.is_empty() { grp } else { label }.to_string(), true, ink(grp), 6.0))) }
                    for (a, b) in v { l.push(Some((a.clone(), false, fg, if b.is_empty() { 9.0 } else { 1.0 }))); if !b.is_empty() { l.push(Some((b.clone(), true, dim, 9.0))) } }
                }
                let (high, room, slash) = (s.num("ov_nlhigh", STRIP), s.num("ov_nlroom", 0.0), if s.on("ov_nlslash") { 16.0 } else { 9.0 });
                let size = |small: bool| (if small { SM } else { FS }) * (high / STRIP).max(1.0).sqrt(); // a higher strip, bigger letters
                let gw = if graph_on { 110.0 } else { 0.0 };
                let cw = l.iter().map(|x| x.as_ref().map_or(slash + room, |x| p.wide(&still(&x.0), size(x.1), !x.1) + x.3)).sum::<f32>() + gw + 15.0;
                let area = self.area(f, 200, 40);
                k = k.min((area.right - area.left) as f32 / cw); // all of it has to fit
                let w = if s.text("ov_nlw") == "full" { (area.right - area.left) as f32 / k } else { cw };
                let mut x = if at % 2 == 1 { w - cw + 12.0 } else { 12.0 };
                p.ops.push(Op::Strip(rect(0.0, 0.0, w, high), at < 2, acc));
                p.r = if at < 2 { rect(0.0, 0.0, w, high + 10.0) } else { rect(0.0, -10.0, w, high + 10.0) };
                for q in &l {
                    let Some((t, small, c, room)) = q else { if s.on("ov_nlslash") { p.ops.push(Op::Slash(x + 1.0 + room / 2.0, (high - 11.0) / 2.0, 12.0)) } x += slash + room; continue };
                    let tw = p.wide(&still(t), size(*small), !small);
                    let sz = size(*small);
                    p.ops.push(Op::Text(rect(x - 4.0, (high - sz * 1.2) / 2.0 + if *small { 0.6 } else { 0.0 }, tw + 8.0, sz * 1.2), t.trim().into(), sz, !small, *c, Al::C));
                    x += tw + room;
                }
                if let (true, Some(z)) = (graph_on, st) {
                    let (top, m) = (z.graph.iter().fold(z.ms * 2.0, |a, b| a.max(*b)).max(1.0), z.graph.len() - 1);
                    p.ops.push(Op::Graph(rect(x, 4.0, 100.0, high - 8.0), z.graph.iter().enumerate().map(|(i, v)| [x + i as f32 * 100.0 / m as f32, high - 5.0 - v / top * (high - 10.0)]).collect()));
                }
            }
            "neon" => { // DUSKAYDE BASH, as he picked it from the picture: big plain digits
                let (digits, words) = match s.text("ov_font") { "" => ("Consolas", "Arial"), _ => (font, font) };
                let (big, small, cols) = (s.num("ov_dfps", 54.0), s.num("ov_dnum", 18.0), (s.num("ov_dcols", 3.0) as usize).max(1));
                let q = big / 54.0;
                let red = own.unwrap_or(hex(0xFF2E63));
                let blue = own.unwrap_or(hex(0x6C63FF));
                let quiet = part("unit", hex(0x8A84B8));
                let lamp = |g: &str| part("value", part(&format!("lbl_{g}"), part("label", if g == "GPU" { red } else { blue })));
                let bright = part("fps", red);
                // number, is it a part of 100, what stands under it, colour
                let cells: Vec<(String, bool, String, Color)> = rows.iter().map(|(g, label, v)| {
                    let name = if label.is_empty() { g } else { label };
                    let (a, u) = v.first().cloned().unwrap_or_default();
                    let rest: Vec<String> = v.iter().skip(1).map(|x| format!("{}{}{}", x.0, if x.1.starts_with(['%', '\u{b0}']) || x.1.is_empty() { "" } else { " " }, x.1.replace("\u{b0}C", "\u{b0}"))).collect();
                    let pct = u.starts_with('%'); // the sign goes next to the number
                    let unit = if pct { u[1..].trim().to_string() } else if u.starts_with('/') { "GB".into() } else { u };
                    (a, pct, [name.to_string(), unit, rest.join("  ")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "), lamp(g))
                }).collect();
                let still = |s: &str| s.replace(|c: char| c.is_ascii_digit(), "0");
                let mut side: Vec<(String, Color)> = vec![];
                if on_fps {
                    side.push(("FPS".into(), part("lbl_FPS", part("label", own.unwrap_or(hex(0xFF8FAB))))));
                    let mut a = vec![];
                    if let (true, Some(x)) = (s.on("ov_ft"), st) { a.push(format!("{:.1} ms", x.ms)) }
                    if let Some(x) = api { a.push(x.to_string()) }
                    if !a.is_empty() { side.push((a.join("   "), quiet)) }
                    if let (true, Some(x)) = (s.on("ov_low"), st) { side.push((format!("1% {:.0}   0.1% {:.0}", x.low, x.low01), quiet)) }
                    if let (true, Some(x)) = (s.on("ov_avg"), st) { side.push((format!("avg {:.0}   min {:.0}", x.avg, x.min), quiet)) }
                }
                let fps = st.map_or("--".into(), |x| num(x.fps));
                let sx = g.width_in(digits, &fps, big, false) + 10.0; // right after the number, however long it is
                let mut w = if on_fps { side.iter().map(|x| sx + g.width_in(words, &still(&x.0), 12.0, false)).fold(260.0 * q.min(1.0), f32::max) } else { 0.0 };
                let cw = cells.iter().map(|c| (g.width_in(digits, &c.0, small, false) + if c.1 { 14.0 } else { 0.0 }).max(g.width_in(words, &still(&c.2), 11.0, false)) + 16.0).fold(80.0f32, f32::max);
                w = w.max(cw * cells.len().min(cols) as f32 - 16.0).ceil();
                let cw = if cells.len() >= cols && cols > 1 { cw.max((w + 16.0) / cols as f32 - 12.0) } else { cw };
                if on_fps {
                    p.on_line(digits, 0.0, 35.0 * q, &fps, big, bright);
                    let step = [20.0, 20.0, 20.0, 16.0, 13.5][side.len().min(4)];
                    for (i, (a, c)) in side.iter().enumerate() { p.on_line(words, sx, 17.0 * q + 4.0 + (i as f32 - (side.len() - 1) as f32 / 2.0) * step, a, 12.0, *c); }
                    y = (53.0 * q).max(17.0 * q + 14.0 + (side.len() - 1) as f32 / 2.0 * step);
                    if graph_on { y = graph(&mut p, 0.0, y - 6.0, w) + 6.0 }
                    if !cells.is_empty() && s.on("ov_drule") { p.ops.push(Op::Rule(rect(0.0, y - 0.5, w, 1.0), hex(0x2A2440))); }
                    p.grow(rect(0.0, 0.0, w, y));
                    y += 12.0 + small;
                } else { y = small - 6.0 }
                for (i, (a, pct, text, c)) in cells.iter().enumerate() {
                    let x = (i % cols) as f32 * cw;
                    let end = p.on_line(digits, x, y, a, small, *c);
                    if *pct { p.on_line(words, end + 1.5, y, "%", 12.0, *c); }
                    p.on_line(words, x, y + 16.0, text, 11.0, quiet);
                    p.grow(rect(x, y, cw - 16.0, 18.0)); // it keeps its size while the numbers change
                    if i % cols == cols - 1 { y += 26.0 + small }
                }
            }
            _ => { // rings
                let rings: Vec<_> = s.rings().into_iter().filter(|r| r.on).collect();
                let under = |r: &Ring| { let u = shown(&r.under, &n, st); if u.is_empty() { r.id.clone() } else { format!("{}  {u}", r.id) } };
                let has = |k: &str| rings.iter().any(|r| r.id == k);
                let rest: Vec<Line> = rows.iter().filter(|r| !(matches!(r.1, "GPU" | "VRAM" | "CPU" | "RAM") && has(r.1))).map(|r| (r.0, if r.1.is_empty() { r.0 } else { r.1 }, r.2.clone())).collect();
                let (d, th, gap) = (s.num("ov_ringsize", 60.0), s.num("ov_ringwidth", 6.0), 16.0);
                let rw = (rings.len() as f32 * (d + gap) - gap).max(0.0);
                let mut lw = 30.0f32;
                for r in &rest { lw = lw.max(p.wide(r.1, FS, true)) }
                lw += 10.0;
                let mut sub = vec![];
                if on_fps {
                    if let Some(a) = api { sub.push(a.into()) }
                    if s.on("ov_ft") { sub.push(st.map_or("-- ms".into(), |x| format!("{:.1} ms", x.ms))) }
                    if let (true, Some(x)) = (s.on("ov_low"), st) { sub.push(format!("1% {:.0}   0.1% {:.0}", x.low, x.low01)) }
                    if let (true, Some(x)) = (s.on("ov_avg"), st) { sub.push(format!("avg {:.0}   min {:.0}", x.avg, x.min)) }
                }
                // one ring with its name under it
                let one = |p: &mut Sheet, r: &Ring, x: f32, y: f32| {
                    let m = METRICS.iter().find(|m| m.0 == r.mid);
                    let fill = if m.is_some_and(|m| m.4) { r.mid.as_str() } else { match r.id.as_str() { "FPS" => "fps", "GPU" => "gpu_load", "VRAM" => "vram_pct", "CPU" => "cpu_load", _ => "ram_pct" } };
                    let v = value(fill, &n, st).map(|v| if fill == "fps" { v / refresh() } else { v / 100.0 });
                    p.ops.push(Op::Ring(x + d / 2.0, y + d / 2.0, d / 2.0 - th * 0.8, th, v));
                    p.grow(rect(x, y, d, d));
                    let size = FS * 1.15 * (d / 58.0).min(1.5);
                    let mid = shown(&r.mid, &n, st);
                    p.text(x + d / 2.0, y + d / 2.0 - size * 0.6, if mid.is_empty() { "--" } else { &mid }, size, true, crtext, Al::C);
                    p.text(x + d / 2.0, y + d + 2.0, &under(r), SM, true, lbl(if r.id == "VRAM" { "GPU" } else { &r.id }), Al::C);
                };
                let mut low = 0.0f32; // the widest line under the rings
                for r in &rest { let mut x = lw; for v in &r.2 { x += p.wide(&v.0, FS, true) + 2.0 + p.wide(&v.1, SM, false) + 9.0 } low = low.max(x - 9.0) }
                if s.text("ov_dir") == "col" && !rings.is_empty() { // one above the other, along the side of the screen
                    let right = at % 2 == 1;
                    // as wide as the widest name; every digit counts as a 0, so it stays still while the numbers change
                    let cw = rings.iter().fold(d, |a, r| a.max(p.wide(&under(r).replace(|c: char| c.is_ascii_digit(), "0"), SM, true))).ceil();
                    let (step, big) = (d + 25.0, on_fps && !has("FPS"));
                    let ch = rings.len() as f32 * step - 6.0;
                    let fps = st.map_or("--".into(), |x| num(x.fps));
                    let (fw, uw) = (p.wide(&fps, 36.0, true), p.wide("FPS", FS, true));
                    let mut bw = low.max(if graph_on { 150.0 } else { 0.0 });
                    if big { bw = bw.max(fw + 4.0 + uw); for x in &sub { bw = bw.max(p.wide(x, SM, false)) } }
                    let fh = if big { 41.0 + sub.len() as f32 * 16.0 + if sub.is_empty() { 0.0 } else { 4.0 } } else { 0.0 } + if graph_on { 32.0 } else { 0.0 };
                    let rh = rest.len() as f32 * LH;
                    // where the rings start, where the FPS, where the other lines, and the left side of those two
                    let (ry, fy, ly, bx) = match s.text("ov_fpscol") {
                        "under" => (0.0, ch + 6.0, ch + 6.0 + fh, None),
                        "top" => (fh, 0.0, fh + ch + 6.0, None),
                        _ => { let t = if at >= 2 { (ch - fh - rh).max(0.0) } else { 0.0 }; (if at >= 2 { (fh + rh - ch).max(0.0) } else { 0.0 }, t, t + fh, Some(if right { -14.0 - bw } else { cw + 14.0 })) }
                    };
                    let bx = bx.unwrap_or(if bw < cw { (cw - bw) / 2.0 } else if right { cw - bw } else { 0.0 });
                    // a piece of this width, on the side of the rings
                    let put = |w: f32| if right { bx + bw - w } else { bx };
                    for (i, r) in rings.iter().enumerate() { one(&mut p, r, (cw - d) / 2.0, ry + i as f32 * step) }
                    let mut y = fy;
                    if big {
                        let x = p.text(put(fw + 4.0 + uw), y - 2.0, &fps, 36.0, true, cfps, Al::L);
                        p.text(x + 4.0, y + 17.0, "FPS", FS, true, lbl("FPS"), Al::L);
                        y += 41.0;
                        for t in &sub { let w = p.wide(t, SM, false); p.text(put(w), y - 2.0, t, SM, false, dim, Al::L); y += 16.0 }
                        if !sub.is_empty() { y += 4.0 }
                    }
                    graph(&mut p, put(150.0), y, 150.0);
                    for (i, (grp, label, v)) in rest.iter().enumerate() {
                        let y = ly + i as f32 * LH;
                        p.text(put(low), y, label, FS, true, lbl(grp), Al::L);
                        parts(&mut p, put(low) + lw, y, v, fg, dim);
                    }
                } else {
                let sub = sub.join("   ·   ");
                let mut w = rw.max(if graph_on { 150.0 } else { 0.0 });
                if on_fps && !has("FPS") { w = w.max(p.wide(&sub, SM, false)) }
                let w = w.max(low);
                let order: [u8; 3] = match s.text("ov_fpspos") { "top" => [0, 1, 2], "bottom" => [1, 2, 0], _ => [1, 0, 2] };
                for block in order { match block {
                    0 if on_fps => {
                        if !has("FPS") {
                            let x = p.text(w / 2.0, y - 2.0, &st.map_or("--".into(), |x| num(x.fps)), 36.0, true, cfps, Al::C);
                            p.text(x + 4.0, y + 17.0, "FPS", FS, true, lbl("FPS"), Al::L);
                            y += 41.0;
                            if !sub.is_empty() { p.text(w / 2.0, y - 2.0, &sub, SM, false, dim, Al::C); y += 18.0 }
                        }
                        y = graph(&mut p, 0.0, y, w);
                    }
                    1 if !rings.is_empty() => {
                        let x0 = (w - rw) / 2.0;
                        for (i, r) in rings.iter().enumerate() {
                            one(&mut p, r, x0 + i as f32 * (d + gap), y);
                        }
                        y += d + 22.0;
                    }
                    2 => for (grp, label, v) in &rest {
                        let x = (w - low) / 2.0;
                        p.text(x, y, label, FS, true, lbl(grp), Al::L);
                        parts(&mut p, x + lw, y, v, fg, dim);
                        y += LH;
                    },
                    _ => {}
                } }
                }
            }
        }
        // why something looks different from usual: on the far side of the corner, so the overlay never moves
        let mut notes: Vec<&str> = self.tell.iter().map(|x| x.0.as_str()).collect();
        if self.test { notes.push("TEST") }
        if sample && on_fps { notes.push("PREVIEW, FPS IS AN EXAMPLE") } else if self.preview { notes.push("PREVIEW") }
        if on_fps && self.frames.denied { notes.push("no permission to read FPS") }
        if p.r.r < p.r.l { p.r = rect(0.0, 0.0, 1.0, 1.0) }
        for note in notes {
            let (x, al) = if at % 2 == 0 { (p.r.l, Al::L) } else { (p.r.r, Al::R) };
            if at < 2 { let y = p.r.b + 3.0; p.text(x, y, note, SM, true, acc, al); } else { let y = p.r.t - 17.0; p.text(x, y, note, SM, true, acc, al); }
        }

        let k = k.min((f.screen.bottom - f.screen.top) as f32 / (p.r.b - p.r.t + 20.0)); // never taller than the screen
        let strip = style == "nline";
        let own_bg = s.num("ov_nbg", 80.0) / 100.0; // it needs something dark behind it
        let bg = if strip { 0.0 } else if style == "neon" { s.num("ov_dbg", 100.0) / 100.0 } else { s.num(match style { "lines" => "ov_lbg", "msi" => "ov_mbg", _ => "ov_bg" }, 0.0) / 100.0 };
        let o = if s.on("ov_line") { s.num("ov_outw", 2.0) / k } else { 0.0 };
        let edge = part("outline", Color(0.0, 0.0, 0.0, 1.0));
        let m = if strip { 0.0 } else if style == "neon" { 20.0 } else if bg > 0.0 { 9.0 } else { o + 1.0 }; // room for the edge
        let (w, h) = (p.r.r - p.r.l + m * 2.0, p.r.b - p.r.t + m * 2.0);
        let (dx, dy) = (m - p.r.l, m - p.r.t);
        let mv = |r: &Rect| Rect { l: r.l + dx, t: r.t + dy, r: r.r + dx, b: r.b + dy };
        g.paint(&self.body, w, h, k, |pen| {
            if bg > 0.0 { pen.fill(rect(0.0, 0.0, w, h), if style == "neon" { s.num("ov_dround", 9.0) } else { 9.0 }, part("bg", hex(if style == "neon" { 0x0E0B16 } else { 0x06070B })).a(bg)) }
            for op in &p.ops { match op {
                Op::Text(r, t, size, bold, c, al) => pen.edged(font, t, mv(r), *size, *bold, *c, *al, if style == "neon" && bg >= 0.5 { 0.0 } else { o }, edge),
                Op::Ring(x, y, r, th, v) => {
                    let (x, y) = (x + dx, y + dy);
                    if o > 0.0 { pen.ring(x, y, *r, th + o * 2.0, 1.0, edge) }
                    pen.ring(x, y, *r, *th, 1.0, ctrack);
                    if let Some(v) = v { pen.ring(x, y, *r, *th, v.clamp(0.0, 1.0), cring) }
                }
                Op::Bar(r, v) => { // the empty part, then what is used: from the line colour to the ring colour
                    let r = mv(r);
                    let h = r.b - r.t;
                    if o > 0.0 { pen.fill(Rect { l: r.l - o, t: r.t - o, r: r.r + o, b: r.b + o }, h / 2.0 + o, edge) }
                    pen.fill(r, h / 2.0, ctrack);
                    let v = v.clamp(0.0, 1.0);
                    if v > 0.0 { pen.gradient(Rect { r: r.l + (r.r - r.l) * v.max(h / (r.r - r.l)), ..r }, h / 2.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, if s.on("ov_lnfade") { cline } else { cring }), (1.0, cring)]) }
                }
                Op::Type(font, x, base, t, size, c) => pen.edged(font, t, rect(x + dx, base + dy - size * 0.94, 2000.0, size * 1.2), *size, false, *c, Al::L, if bg < 0.5 { o } else { 0.0 }, edge),
                Op::Strip(r, top, c) => {
                    let r = mv(r);
                    let (th, glow) = (s.num("ov_nlth", 2.0), s.num("ov_nlglow", 100.0) / 100.0);
                    let line = if *top { r.b - th } else { r.t };
                    pen.fill(r, 0.0, part("bg", hex(0x140F1E)).a(own_bg));
                    let (a, b) = if *top { (r.b, r.b + 10.0) } else { (line, line - 10.0) }; // the light it throws
                    pen.gradient(Rect { t: a.min(b), b: a.max(b), ..r }, 0.0, (0.0, a), (0.0, b), &[(0.0, c.a(0.38 * glow)), (0.35, c.a(0.12 * glow)), (1.0, c.a(0.0))]);
                    pen.gradient(Rect { t: line, b: line + th, ..r }, 0.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, *c), (0.5, if s.on("ov_nlfade") { cline } else { *c }), (1.0, *c)]);
                }
                Op::Slash(x, y, h) => pen.line(&[[x + dx + 5.0, y + dy], [x + dx, y + dy + h]], 1.4, acc.a(0.45)),
                Op::Rule(r, c) => { let r = mv(r); pen.fill(r, 0.0, *c) }
                Op::Graph(r, l) => {
                    if style != "msi" { pen.fill(mv(r), 3.0, Color(0.0, 0.0, 0.0, 0.5)) }
                    pen.line(&l.iter().map(|p| [p[0] + dx, p[1] + dy]).collect::<Vec<_>>(), 1.5, cline);
                }
            } }
        });
        self.body.opacity(s.num("ov_alpha", 100.0) / 100.0);
        g.commit();
        let (pw, ph, scr) = ((w * k).ceil() as i32, (h * k).ceil() as i32, crate::scale(f.hwnd));
        let r = if strip { self.area(f, 200, 40) } else { self.area(f, pw, ph) };
        let pw = pw.min(r.right - r.left); // never a pixel onto the next screen
        let off = |k: &str| (s.num(k, 0.0) * scr).round() as i32; // how far from its corner
        let x = if strip && s.text("ov_nlw") == "full" { r.left } else if at % 2 == 0 { r.left + off("ov_offx") } else { r.right - pw - off("ov_offx") };
        let y = if at < 2 { r.top + off("ov_offy") } else { r.bottom - ph - off("ov_offy") };
        SetWindowPos(self.h, HWND_TOPMOST, x.min(r.right - pw).max(r.left), y.min(r.bottom - ph).max(r.top), pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

/// Pictures a second of the main screen: a full FPS ring
unsafe fn refresh() -> f32 {
    use windows_sys::Win32::Graphics::Gdi::*;
    let d = GetDC(null_mut());
    let v = GetDeviceCaps(d, VREFRESH as i32);
    ReleaseDC(null_mut(), d);
    if v > 1 { v as f32 } else { 60.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_game_that_wants_its_window_back_keeps_it() {
        let (mut l, t) = (Loose::default(), Instant::now());
        let at = |s: u64| t + std::time::Duration::from_secs(s);
        assert_eq!([0, 1, 2, 3, 400].map(|s| l.may(7, at(s))), [true, true, false, false, false]);
        assert!(l.may(8, at(401))); // another game
        assert_eq!([0, 60, 120, 180, 240, 300, 360].map(|s| l.may(9, at(500 + s))), [true, true, true, true, true, true, false]); // now and then another resolution
    }
    #[test]
    fn only_a_window_that_is_the_screen() {
        let c = RECT { left: 2560, top: -366, right: 6400, bottom: 1794 };
        let popup = WS_POPUP | WS_VISIBLE;
        assert!(exact(&c, &c, popup));
        assert!(!exact(&RECT { bottom: 1795, ..c }, &c, popup), "already done");
        assert!(!exact(&RECT { right: 6000, ..c }, &c, popup), "in a window");
        assert!(!exact(&c, &c, popup | WS_CAPTION), "with a frame");
    }
    #[test]
    fn rings_have_readings() {
        for (id, n) in [("FPS", 3), ("GPU", 8), ("VRAM", 2), ("CPU", 5), ("RAM", 4)] { assert_eq!(ring_can(id).len(), n, "{id} {:?}", ring_can(id)) }
    }
}
