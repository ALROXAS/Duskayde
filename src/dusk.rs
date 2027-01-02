//! AFTERGLOW, its colours and its glass: what lies behind a box gives it its colour. The background is read once when it changes, as a picture of 96 x 54 dots; out of it come two
//! living colours for everything and a dark pair for every place. Another background: all of it goes over softly.
use crate::{gfx::*, store::{Store, Theme}, tint::{lch, rgb}};
use std::{cell::RefCell, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Arc, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST}, UI::WindowsAndMessaging::*};

const W: usize = 96;
const H: usize = 54;
pub const NEWS: usize = 21; // the message for the panel
/// Its timer, while the colours go over
pub const FADE: usize = 42;
pub const LONG: f32 = 1.3;
/// The number of the theme
pub const SUIT: usize = 7;

/// One screen as it was read: for every dot how light, and its colour; the same picture, soft
pub struct Screen { at: RECT, lab: Vec<[f32; 3]>, soft: Pix, a: Color, b: Color, hue: f32, grey: bool }
struct Known { now: Vec<Arc<Screen>> }
static KNOWN: Mutex<Known> = Mutex::new(Known { now: vec![] });
/// When the colours began to go over: until that is done no other ones come
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);
static TURN: AtomicU32 = AtomicU32::new(1);
static RUNS: AtomicBool = AtomicBool::new(false);
static WANT: AtomicBool = AtomicBool::new(false);
/// Which places take their colours out of the background: as in tint.rs, the last one is the notch
static LIVE: [AtomicBool; 5] = [const { AtomicBool::new(false) }; 5];
pub const NOTCH: usize = 4;

/// The colours of one place: the two living ones, its glass above and below
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pal { pub a: Color, pub b: Color, pub u: Color, pub t: Color }

fn color(l: f32, c: f32, h: f32) -> Color { let v = rgb(l, c, h); Color(v[0], v[1], v[2], 1.0) }
fn hue(a: f32, b: f32) -> f32 { b.atan2(a).rem_euclid(std::f32::consts::TAU) }

/// Blue, green, red, nothing: 96 x 54
pub fn read(d: &[u8], at: RECT) -> Screen {
    const N: usize = 24;
    let turn = std::f32::consts::TAU;
    let lab: Vec<[f32; 3]> = d.chunks_exact(4).map(|c| { let (l, k, h) = lch(c[2] as f32 / 255.0, c[1] as f32 / 255.0, c[0] as f32 / 255.0); [l, k * h.cos(), k * h.sin()] }).collect();
    let (mut bin, mut all) = ([[0.0f32; 3]; N], 0.0);
    for [l, a, b] in &lab {
        if *l < 0.16 || *l > 0.97 { continue; } // nearly black or white says nothing
        let q = a.hypot(*b);
        let w = q * q * if *l > 0.35 { 1.6 } else { 1.0 };
        let n = &mut bin[(hue(*a, *b) / turn * N as f32) as usize % N];
        n[0] += w; n[1] += a * w; n[2] += b * w;
        all += q;
    }
    all /= lab.len().max(1) as f32;
    let soft: [f32; N] = std::array::from_fn(|i| bin[i][0] + 0.6 * (bin[(i + 1) % N][0] + bin[(i + N - 1) % N][0]));
    let of = |i: usize| { let (mut a, mut b) = (0.0, 0.0); for k in [N - 1, 0, 1] { let n = bin[(i + k) % N]; a += n[1]; b += n[2] } hue(a, b) };
    let first = (0..N).fold(0, |m, i| if soft[i] > soft[m] { i } else { m });
    let (mut second, mut much) = (None, 0.0);
    for i in 0..N {
        let e = i.abs_diff(first).min(N - i.abs_diff(first));
        let v = soft[i] * (e as f32 / 3.0).min(1.0);
        if e > 1 && v > much { (second, much) = (Some(i), v) }
    }
    let grey = all < 0.018;
    let h1 = if grey { 250f32.to_radians() } else { of(first) };
    let h2 = match second { Some(i) if much > soft[first] * 0.06 && !grey => of(i), _ => (h1 + 32f32.to_radians()) % turn };
    let c = if grey { 0.015 } else { (0.09 + all).min(0.17) };
    Screen { at, soft: blurred(d), lab, a: color(0.76, c, h1), b: color(0.62, c * 1.05, h2), hue: h1, grey }
}
/// The same picture, soft and a little stronger in its colours
fn blurred(d: &[u8]) -> Pix {
    let mut v: Vec<[f32; 3]> = d.chunks_exact(4).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect();
    v.resize(W * H, [0.0; 3]);
    for _ in 0..2 { for (step, n, lines, next) in [(1, W, H, W), (W, H, W, 1)] {
        let mut o = v.clone();
        for j in 0..lines { for i in 0..n {
            let (from, to) = (i.saturating_sub(2), (i + 2).min(n - 1));
            let mut s = [0.0; 3];
            for k in from..=to { for q in 0..3 { s[q] += v[j * next + k * step][q] } }
            o[j * next + i * step] = s.map(|x| x / (to - from + 1) as f32);
        } }
        v = o;
    } }
    let d = v.iter().flat_map(|c| { let g = c[0] * 0.072 + c[1] * 0.715 + c[2] * 0.213; let p = c.map(|x| (g + (x - g) * 1.5).clamp(0.0, 255.0) as u8); [p[0], p[1], p[2], 255] }).collect();
    Pix { w: W as u32, h: H as u32, d }
}
impl Screen {
    fn part(&self, l: f32, t: f32, r: f32, b: f32) -> (f32, f32, f32) {
        let span = |a: f32, b: f32, n: usize| { let i = (a.floor().max(0.0) as usize).min(n - 1); i..(b.ceil().max(0.0) as usize).clamp(i + 1, n) };
        let mut s = [0.0f32; 4];
        for y in span(t * H as f32, b * H as f32, H) { for x in span(l * W as f32, r * W as f32, W) {
            let q = self.lab[y * W + x];
            let z = 0.02 + q[1].hypot(q[2]);
            s[0] += q[0] * z; s[1] += q[1] * z; s[2] += q[2] * z; s[3] += z;
        } }
        let (l, a, b) = (s[0] / s[3], s[1] / s[3], s[2] / s[3]);
        let c = a.hypot(b);
        if c < 0.02 && !self.grey { (l, 0.05, self.hue) } else { (l, (c * 1.1 + 0.012).min(0.105), hue(a, b)) }
    }
    /// The colours for a place, its sides as parts of the screen (0 - 1)
    fn pal(&self, [l, t, r, b]: [f32; 4]) -> Pal {
        let m = (t + b) / 2.0;
        let (p, q) = (self.part(l, t, r, m), self.part(l, m, r, b));
        let light = |v: f32| 0.2 + 0.17 * v.min(1.0);
        Pal { a: self.a, b: self.b, u: color(light(p.0) + 0.05, p.1, p.2), t: color(light(q.0) - 0.03, q.1, q.2) }
    }
    fn place(&self, r: &RECT) -> [f32; 4] { let (w, h) = ((self.at.right - self.at.left).max(1) as f32, (self.at.bottom - self.at.top).max(1) as f32); [(r.left - self.at.left) as f32 / w, (r.top - self.at.top) as f32 / h, (r.right - self.at.left) as f32 / w, (r.bottom - self.at.top) as f32 / h] }
}
/// As it is painted, without any background: its own evening
fn painted() -> &'static Arc<Screen> {
    static P: std::sync::OnceLock<Arc<Screen>> = std::sync::OnceLock::new();
    P.get_or_init(|| Arc::new(read(&crate::afterglow::tiny(0), RECT { left: 0, top: 0, right: 2560, bottom: 1440 })))
}
fn of<'a>(l: &'a [Arc<Screen>], r: &RECT) -> Option<&'a Arc<Screen>> {
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    l.iter().find(|s| x >= s.at.left && x < s.at.right && y >= s.at.top && y < s.at.bottom).or(l.first())
}

/// What is drawn now: where, how big it is in the measure of the drawing, its colours and what lies behind it
struct Aim { key: (u32, usize, [i32; 4]), pal: Pal, size: (f32, f32), at: [f32; 4], now: Option<Arc<Screen>>, live: bool }
thread_local! { static AIM: RefCell<Option<Aim>> = const { RefCell::new(None) }; }
/// From now on everything is drawn for this place of the desktop; None = for a small picture
pub fn aim(r: Option<RECT>, place: usize, size: (f32, f32)) {
    let live = is_live(place);
    let r = r.unwrap_or(RECT { left: 1750, top: 300, right: 2300, bottom: 700 });
    AIM.with(|a| {
        let mut a = a.borrow_mut();
        let k = KNOWN.lock().unwrap();
        let key = (TURN.load(Relaxed), place, [r.left, r.top, r.right, r.bottom]);
        if let Some(x) = a.as_mut().filter(|x| x.key == key && x.live == live) { x.size = size; return; }
        let now = if live { of(&k.now, &r) } else { None };
        let s = now.unwrap_or(painted());
        let at = s.place(&r);
        *a = Some(Aim { key, pal: s.pal(at), size, at, now: now.cloned(), live });
    })
}
pub fn pal() -> Pal { AIM.with(|a| a.borrow().as_ref().map(|a| a.pal)).unwrap_or_else(|| painted().pal([0.68, 0.2, 0.9, 0.5])) }
/// Something short that is another one when the colours are
pub fn mark() -> String { let p = pal(); let h = |c: Color| ((c.0 * 255.0) as u32) << 16 | ((c.1 * 255.0) as u32) << 8 | (c.2 * 255.0) as u32; format!("{:x}{:x}{:x}{:x}{}", h(p.a), h(p.b), h(p.u), h(p.t), TURN.load(Relaxed)) }
pub fn is_live(place: usize) -> bool { LIVE[place].load(Relaxed) && !KNOWN.lock().unwrap().now.is_empty() }
/// For a key: changes with the background
pub fn turn(place: usize) -> u32 { if is_live(place) { TURN.load(Relaxed) | 1 << 30 } else { 0 } }

/// Round corners, those above and those below by themselves
pub fn card(r: Rect, top: f32, low: f32) -> Vec<[f32; 2]> {
    let m = ((r.r - r.l) / 2.0).min((r.b - r.t) / 2.0);
    let (top, low) = (top.min(m), low.min(m));
    let mut l = vec![];
    for (x, y, k, from) in [(r.l + top, r.t + top, top, 2), (r.r - top, r.t + top, top, 3), (r.r - low, r.b - low, low, 0), (r.l + low, r.b - low, low, 1)] {
        for i in 0..=10 { let (s, c) = ((from as f32 + i as f32 / 10.0) * std::f32::consts::FRAC_PI_2).sin_cos(); l.push([x + k * c, y + k * s]) }
    }
    l
}
/// The glass of the theme. z: as big as in the draft (the clock there is 238 wide)
pub unsafe fn glass(p: &Pen, r: Rect, top: f32, low: f32, z: f32, solid: f32) {
    let f = [card(r, top, low)];
    let c = pal();
    let (w, h) = (r.r - r.l, r.b - r.t);
    // what lies behind it, soft: the background itself
    let back = AIM.with(|a| a.borrow().as_ref().filter(|a| a.live).and_then(|a| Some((p.g().plain(&a.now.as_ref()?.soft)?, a.at, a.size))));
    let behind = back.is_some();
    if solid > 0.9 { p.g().deep.set(true) }
    p.inside(&f, || {
        if let Some((now, at, size)) = &back {
            let x = |v: f32| (at[0] + (at[2] - at[0]) * v / size.0.max(1.0)).clamp(0.0, 1.0) * W as f32;
            let y = |v: f32| (at[1] + (at[3] - at[1]) * v / size.1.max(1.0)).clamp(0.0, 1.0) * H as f32;
            let mut from = Rect { l: x(r.l), t: y(r.t), r: x(r.r), b: y(r.b) };
            if from.r - from.l < 0.5 { from.l = (from.l - 0.5).max(0.0); from.r = from.l + 0.5 }
            if from.b - from.t < 0.5 { from.t = (from.t - 0.5).max(0.0); from.b = from.t + 0.5 }
            p.image_part(now, r, from, solid)
        }
        let (k1, k2) = if behind { (0.66, 0.74) } else { (0.92, 0.94) };
        // from above, a little from the left
        let (dx, dy) = (0.2588, 0.9659);
        let l = (w * dx + h * dy) / 2.0;
        let (mx, my) = ((r.l + r.r) / 2.0, (r.t + r.b) / 2.0);
        p.polys(&f, (mx - dx * l, my - dy * l), (mx + dx * l, my + dy * l), &[(0.0, c.u.a(k1 * solid)), (1.0, c.t.a(k2 * solid))]);
        horizon(p, r, z, 0.30 * solid.max(0.4), c);
        p.gradient(Rect { l: r.l, t: r.t, r: r.r, b: r.t + 1.2 }, 0.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, Color(1.0, 1.0, 1.0, 0.0)), (0.5, Color(1.0, 1.0, 1.0, 0.13)), (1.0, Color(1.0, 1.0, 1.0, 0.0))]);
    });
}
/// The last light: a soft glow out of the lower edge and a thin line on it
pub unsafe fn horizon(p: &Pen, r: Rect, z: f32, much: f32, c: Pal) {
    let (w, y) = (r.r - r.l, r.b + 7.0 * z);
    p.glow(Rect { l: r.l - w * 0.1, t: y - 39.0 * z, r: r.r + w * 0.1, b: y + 39.0 * z }, &[(0.0, c.a.a(much)), (1.0, c.a.a(0.0))]);
    line(p, r.l, r.r, r.b - 1.5 * z, 1.5 * z, 1.0, c)
}
pub unsafe fn line(p: &Pen, l: f32, r: f32, y: f32, high: f32, a: f32, c: Pal) { p.gradient(Rect { l, t: y, r, b: y + high }, 0.0, (l, 0.0), (r, 0.0), &[(0.0, c.a.a(0.0)), (0.28, c.a.a(a)), (0.72, c.b.a(a)), (1.0, c.b.a(0.0))]) }
/// Big numbers: white above, into the two colours below, the last light cuts them into stripes. y = the line they stand on
pub unsafe fn digits(p: &Pen, s: &str, x: f32, y: f32, size: f32, al: Al) {
    let (k, c) = (size / 72.0, pal());
    let white = Color(1.0, 1.0, 1.0, 1.0);
    let (top, base) = (y - 59.0 * k, y);
    let wide = 900.0;
    let r = Rect { l: match al { Al::L => x, Al::C => x - wide / 2.0, Al::R => x - wide }, t: base - 2.0 * size, r: match al { Al::L => x + wide, Al::C => x + wide / 2.0, Al::R => x }, b: base + 0.207 * size }; // the letters stand on the line, what hangs below it comes under
    // what stays between the stripes
    let mut from = top - size;
    for (at, high) in [(40.5, 1.6), (46.5, 2.2), (52.5, 2.8), (99.0, 0.0)] {
        let to = top + at * k;
        p.clip(Rect { l: r.l, t: from, r: r.r, b: to }, || p.shaded("Bahnschrift", s, r, size, true, al, (0.0, top + 26.0 * k), (0.0, top + 64.0 * k), &[(0.0, white), (0.72, c.a), (1.0, c.b)]));
        from = to + high * k;
    }
}

/// Is anything of it on the desktop
pub fn there(s: &Store) -> bool { crate::themes::suit(s) == SUIT || (0..crate::mix::PIECES.len()).any(|i| crate::mix::PIECES[i].id != "wall" && crate::mix::now(s, i) == Some(SUIT)) || s.on("notch") && s.text("notch_design") == "afterglow" }
/// The settings: who takes the colours of the background now, and is anything of the theme there at all
pub fn set(s: &Store, panel: isize) {
    let on = s.on("ag_seen");
    let mine = crate::themes::suit(s) == SUIT;
    // one you picked for everything stands over it
    let free = !mine || s.theme_name() == "Afterglow" || s.on("au_all");
    for (i, k) in [(crate::tint::PANEL, "pc_panel"), (crate::tint::BOXES, "pc_clock"), (crate::tint::BAR, "pc_bar"), (NOTCH, "pc_notch")] { LIVE[i].store(on && free && s.text(k).is_empty(), Relaxed) }
    let want = on && there(s);
    WANT.store(want, Relaxed);
    PANEL.store(panel, Relaxed);
    if want && !RUNS.swap(true, Relaxed) { std::thread::spawn(|| unsafe { look() }); }
}
static PANEL: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// All of Duskayde in the colours of the background, while this is the theme and the colours are its own
pub fn theme(s: &Store) -> Option<Theme> {
    if !s.on("ag_seen") || crate::themes::suit(s) != SUIT || s.theme_name() != "Afterglow" { return None; }
    KNOWN.lock().unwrap().now.first().map(|k| of_screen(k))
}
fn of_screen(k: &Screen) -> Theme {
    let c = if k.grey { 0.008 } else { 0.03 };
    Theme { red: k.a, steel: k.b, text: color(0.96, c * 0.3, k.hue), dim: color(0.74, c * 1.1, k.hue), bg: color(0.17, c * 1.2, k.hue) }
}

/// Is it another picture, or only one that moves
fn other(a: &Screen, b: &Screen) -> bool {
    let far = |x: Color, y: Color| (x.0 - y.0).abs().max((x.1 - y.1).abs()).max((x.2 - y.2).abs());
    let mut d = 0.0;
    for (p, q) in a.lab.iter().zip(&b.lab) { d += (p[0] - q[0]).abs() + 2.0 * (p[1] - q[1]).hypot(p[2] - q[2]) }
    let d = d / a.lab.len().max(1) as f32;
    d > 0.10 || d > 0.02 && far(a.a, b.a).max(far(a.b, b.b)) > 0.12
}
unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> i32 { (*(l as *mut Vec<RECT>)).push(*r); 1 }
/// What can be asked for nothing: has somebody put up another background
unsafe fn sign() -> String {
    let mut b = [0u16; 520];
    SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, b.as_mut_ptr() as _, 0);
    let f = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
    let at = |f: &std::path::Path| std::fs::metadata(f).and_then(|m| m.modified()).ok();
    let kept = std::env::var_os("APPDATA").map(|d| std::path::Path::new(&d).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"));
    format!("{f}{:?}{:?}{}", at(std::path::Path::new(&f)), kept.and_then(|k| at(&k)), crate::stage::seen())
}
unsafe fn look() {
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    let (mut had, mut n, mut soon) = (String::new(), 0u32, 0);
    loop {
        std::thread::sleep(Duration::from_millis(500));
        if !WANT.load(Relaxed) { had.clear(); continue; }
        if crate::wall::BUSY.load(Relaxed) { continue; } // a game
        n = n.wrapping_add(1);
        let s = sign();
        if SINCE.lock().unwrap().is_some_and(|t| t.elapsed().as_secs_f32() < LONG + 0.3) { continue; } // one after the other
        // Windows fades a new one in: once more a moment later. A moving one of another program says nothing: a look now and then
        if s != had { had = s; soon = 6 } else if soon > 0 { soon -= 1; if soon != 3 && soon != 0 { continue; } } else if n % 60 != 0 { continue; }
        let mut l: Vec<RECT> = vec![];
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut l as *mut _ as LPARAM);
        l.sort_by_key(|r| (r.left != 0 || r.top != 0, r.left));
        let all = || -> Vec<Arc<Screen>> { l.iter().filter_map(|r| crate::wall::small(r).map(|d| Arc::new(read(&d, *r)))).collect() };
        let alike = |a: &[Arc<Screen>], b: &[Arc<Screen>]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.at.left, a.at.top, a.at.right, a.at.bottom) == (b.at.left, b.at.top, b.at.right, b.at.bottom) && !other(a, b));
        let mut new = all();
        if new.is_empty() || alike(&KNOWN.lock().unwrap().now, &new) { continue; }
        // still coming in itself? Its colours in the middle of that are nobody's: wait until it stands
        for _ in 0..8 { std::thread::sleep(Duration::from_millis(160)); let l = all(); let same = alike(&l, &new); new = l; if same { break; } }
        let mut k = KNOWN.lock().unwrap();
        if new.is_empty() || alike(&k.now, &new) { continue; }
        k.now = new;
        *SINCE.lock().unwrap() = Some(Instant::now());
        TURN.fetch_add(1, Relaxed);
        drop(k);
        PostMessageW(PANEL.load(Relaxed) as HWND, crate::updates::CHANGED, NEWS, 0);
    }
}
impl crate::panel::Panel {
    /// Everything is painted once in its new colours, behind what you see; then the old pictures go away softly. That is the work of the graphics card: nothing here can make it jerk
    unsafe fn softly(&mut self, f: impl FnOnce(&mut Self)) {
        if !self.s.on("motion") { return f(self); }
        let at = Instant::now();
        self.g.melt(LONG);
        f(self);
        self.g.melted();
        SetTimer(self.h, FADE, (LONG * 1000.0) as u32 + 50, None);
        if self.testing { crate::start::wrote(&self.s.dir, &format!("new colours: painted in {:.1} ms", at.elapsed().as_secs_f32() * 1000.0)) }
    }
    pub unsafe fn dusk_done(&mut self) { KillTimer(self.h, FADE); self.g.cool() }
    /// The colours out of the background are others now
    pub unsafe fn lights_news(&mut self) { self.softly(|p| p.recolour()) }
    /// Another background: everything goes over to its colours
    pub unsafe fn dusk_news(&mut self) {
        self.softly(|p| {
            p.recolour();
            let t = p.tt[crate::panel::CLOCK];
            if let Some(x) = &mut p.pixel { for b in x.l.iter_mut().filter(|b| b.look == crate::pixel::DUSK) { b.step(&p.g, &p.s, t) } }
            if crate::mix::has(&p.s, "ag_bar") { let t = p.tt[crate::panel::TASKBAR]; if let Some(b) = &mut p.bar { b.dusk(&p.g, &p.s, t) } }
            if p.s.text("notch_design") == "afterglow" { p.notch_step(None) }
            if crate::skin::look(&p.s) == Some(crate::pixel::DUSK) { p.layout() }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pic(f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> { (0..W * H).flat_map(|i| { let c = f(i % W, i / W); [c[2], c[1], c[0], 0] }).collect() }
    const AT: RECT = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
    fn light(c: Color) -> f32 { lch(c.0, c.1, c.2).0 }
    #[test]
    fn colours_of_what_is_behind() {
        let s = read(&pic(|x, _| if x < 48 { [200, 40, 50] } else { [30, 110, 210] }), AT);
        let (l, r) = (s.pal([0.05, 0.1, 0.25, 0.3]), s.pal([0.75, 0.1, 0.95, 0.3]));
        assert!(l.u.0 > l.u.2 * 1.3 && r.u.2 > r.u.0 * 1.3, "{l:?} {r:?}");
        assert!(l.a == r.a && (s.a.0 > s.a.2) != (s.b.0 > s.b.2), "both colours of it: {:?} {:?}", s.a, s.b);
    }
    #[test]
    fn white_writing_stays_readable_on_everything() {
        for c in [[255, 255, 255], [250, 240, 200], [0, 0, 0], [255, 255, 0], [0, 255, 90], [128, 128, 128], [255, 0, 0]] {
            let s = read(&pic(|_, _| c), AT);
            for q in [[0.0, 0.0, 1.0, 1.0], [0.9, 0.9, 1.4, 1.3], [-0.3, -0.2, 0.1, 0.0]] { // also half outside
                let p = s.pal(q);
                assert!(light(p.u) < 0.45 && light(p.t) < 0.38 && light(p.a) > 0.6, "{c:?} {p:?}");
                assert!([p.a, p.b, p.u, p.t].iter().all(|c| c.0.is_finite() && c.1.is_finite() && c.2.is_finite()), "{c:?} {p:?}");
            }
        }
    }
    #[test]
    fn a_grey_picture_gives_grey() { let s = read(&pic(|x, _| [(x * 2) as u8; 3]), AT); assert!(s.grey && lch(s.a.0, s.a.1, s.a.2).1 < 0.03) }
    #[test]
    fn moving_a_little_is_no_news() {
        let a = read(&pic(|x, y| [(x * 2) as u8, 60, (y * 3) as u8]), AT);
        let b = read(&pic(|x, y| [(x * 2 + 4) as u8, 62, (y * 3) as u8]), AT);
        let c = read(&pic(|x, y| [20, (x * 2) as u8, 90 + y as u8]), AT);
        assert!(!other(&a, &b) && other(&a, &c));
    }
    #[test]
    fn the_shape_of_a_card() {
        for (w, h) in [(300.0, 90.0), (20.0, 20.0), (40.0, 400.0)] { let r = rect(5.0, 7.0, w, h); let l = card(r, 30.0, 11.0); assert!(l.len() == 44 && l.iter().all(|p| p[0] > 4.99 && p[0] < 5.01 + w && p[1] > 6.99 && p[1] < 7.01 + h), "{l:?}") }
    }
}
