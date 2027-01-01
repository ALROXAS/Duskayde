//! Two more looks of the notch. MIDNIGHT: all black with ears at the edge of the screen. COVER: the colours of the song behind everything.
//! Their first page is their own and follows Notchi (NiAlCa) and rustyisland (CHEYCKIT), both MIT licence, see licences.txt; all other pages
//! and the way between them are the same in every look. Everything is drawn by our own parts. Here too: the colours of each look.
use super::*;
use crate::power::{Dev, Kind};

pub const DESIGNS: [(&str, &str); 4] = [("", "NEON"), ("midnight", "MIDNIGHT"), ("cover", "COVER"), ("afterglow", "AFTERGLOW")];
/// How it is built, and is it the glass of AFTERGLOW: that one stands like MIDNIGHT, in the colours of your background and with a light that goes with the sound
pub(super) fn built(s: &Store) -> (u8, bool) { match design(s) { 3 => (1, true), i => (i, false) } }
const GREEN: Color = Color(0.19, 0.82, 0.35, 1.0);
const EMPTY: Color = Color(1.0, 0.27, 0.23, 1.0);
const GREY: Color = Color(0.62, 0.62, 0.65, 1.0);
const PEACH: Color = Color(1.0, 0.55, 0.36, 1.0);
pub(super) const EAR: f32 = 29.0;
pub(super) const OVER: f32 = 6.0; // so far they lie over the shape, so the line has no gap
/// The colours of a look, each by itself: key, name
const COLOURS: [&str; 4] = ["edge", "mid", "in", "press"];
/// How you go from page to page: names, or one small sign for every page with a point that glides under them
pub const NAVS: [(&str, &str); 2] = [("", "NAMES"), ("signs", "SMALL SIGNS")];
/// Every page and its sign, in their order
const SIGNS: [(usize, char); 11] = [(0, '\u{E80F}'), (11, '\u{E716}'), (10, '\u{E787}'), (9, '\u{E83F}'), (3, '\u{E8B7}'), (5, '\u{F0E3}'), (6, '\u{E916}'), (4, '\u{E9E9}'), (7, '\u{E7F5}'), (1, '\u{E7FC}'), (2, '\u{E74C}')];
pub(super) fn sign_of(page: usize) -> char { SIGNS.iter().find(|x| x.0 == page).map_or(' ', |x| x.1) }
pub(super) fn signs(s: &Store) -> bool { s.text("notch_nav") == "signs" }
/// What stands in the head, and where: the pages, whether as signs, the left edge of the first one, from one to the next
pub(super) fn nav(s: &Store) -> (Vec<usize>, bool, f32, f32) {
    let l = Notch::pages(s);
    if !signs(s) { let l: Vec<usize> = l.into_iter().filter(|i| *i < 4 || *i == 10).collect(); let q = if l.len() > 4 { 65.0 } else { 80.0 }; return (l, false, 16.0, q); }
    let l: Vec<usize> = SIGNS.iter().map(|x| x.0).filter(|i| l.contains(i)).collect();
    let n = (l.len() + 1) as f32; // the last one: settings
    let q = 41.0f32.min(380.0 / n);
    (l, true, OW / 2.0 - (n * q + 14.0) / 2.0, q)
}
/// AFTERGLOW: the page you are on shows its name too, the others make room for it. For each: left edge, how wide, how far it is the one
impl Notch {
    pub(super) fn grown(&self, n: usize) -> Vec<(f32, f32, f32)> {
        let most = self.names.iter().cloned().fold(0.0, f32::max);
        let q = 38.0f32.min((464.0 - most) / (n + 1) as f32);
        let part = |i: usize| (1.0 - (i as f32 - self.tab.v).abs()).clamp(0.0, 1.0);
        let wide = |i: usize| if i < n { q + self.names.get(i).copied().unwrap_or(0.0) * part(i) } else { q };
        let mut x = OW / 2.0 - ((0..=n).map(wide).sum::<f32>() + 14.0) / 2.0;
        (0..=n).map(|i| { if i == n { x += 14.0 } let at = x; x += wide(i); (at, wide(i), if i < n { part(i) } else { 0.0 }) }).collect()
    }
    pub(super) fn grows(&self) -> bool { self.dusk && self.signs }
}
pub const RIMS: [(&str, &str); 4] = [("", "AS THE LOOK"), ("light", "LIGHT"), ("thin", "THIN LINE"), ("none", "NONE")];
pub fn colour_key(s: &Store, i: usize) -> String { format!("nt{}_{}", design(s), COLOURS[i]) }
/// What you chose; nothing = as the look has it
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Own { edge: [Option<Color>; 2], fill: Option<Color>, press: Option<Color>, rim: Option<u8>, wall: bool, song: bool }
impl Own {
    pub(super) fn of(s: &Store) -> Own {
        let c = |i: usize| u32::from_str_radix(s.text(&colour_key(s, i)), 16).ok().map(crate::store::hex);
        Own { edge: [c(0), c(1)], fill: c(2).map(deep), press: c(3), rim: match s.text("notch_rim") { "light" => Some(2), "thin" => Some(1), "none" => Some(0), _ => None }, wall: s.on("au_notch"), song: s.on("notch_songcol") }
    }
}
impl Own { pub(super) fn quiet(&self) -> bool { self.press.is_none() && !self.wall } }
/// What AUTO means for this one, for the settings
pub fn at_first(s: &Store, t: Theme, i: usize) -> Color {
    if design(s) == 3 && !s.on("au_notch") { let c = glass(); return [c.a, c.b, c.t, c.a][i.min(3)]; }
    match (design(s), i, s.on("au_notch")) { (0, 2, false) => Color(0.03, 0.03, 0.038, 1.0), (1, 2, false) => Color(0.0, 0.0, 0.0, 1.0), (_, 2, false) => Color(0.20, 0.20, 0.23, 1.0), (_, 2, _) => times(t.bg, 1.9), (0, 1, _) | (_, 1, true) => t.steel, (0, ..) | (_, _, true) => t.red, (1, 3, _) => PEACH, (1, ..) => Color(0.0, 0.0, 0.0, 1.0), _ => WHITE }
}
/// The colours of AFTERGLOW for the place where the notch is
fn glass() -> crate::dusk::Pal { crate::dusk::aim(Some(RECT { left: 845, top: 0, right: 1715, bottom: 288 }), crate::dusk::NOTCH, (OW, OH)); crate::dusk::pal() }
fn lum(c: Color) -> f32 { c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11 }
/// White words stand on it: a light colour gets darker
fn deep(c: Color) -> Color { let q = (0.26 / lum(c).max(0.001)).min(1.0); times(c, q) }
fn times(c: Color, q: f32) -> Color { Color((c.0 * q).min(1.0), (c.1 * q).min(1.0), (c.2 * q).min(1.0), c.3) }

pub(super) fn design(s: &Store) -> u8 { DESIGNS.iter().position(|x| x.0 == s.text("notch_design")).unwrap_or(0) as u8 }
/// The font of these looks: the newer one where Windows has it
pub(super) fn font() -> &'static str {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *F.get_or_init(|| std::path::Path::new(r"C:\Windows\Fonts\SegUIVar.ttf").is_file()) { "Segoe UI Variable Display" } else { "Segoe UI" }
}
/// The window of this program comes up. False = it has none
pub(super) unsafe fn bring(exe: &std::path::Path) -> bool {
    if let Some(d) = crate::tune::test() { return std::fs::write(d.join("player.txt"), exe.to_string_lossy().as_ref()).is_ok(); }
    let mut h = GetTopWindow(null_mut());
    while !h.is_null() {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if IsWindowVisible(h) != 0 && GetWindow(h, GW_OWNER).is_null() && GetWindowTextLengthW(h) > 0 && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 && std::path::Path::new(&game::path_of(pid)) == exe {
            if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); }
            return SetForegroundWindow(h) != 0;
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
    false
}
/// How long nobody touched mouse or keyboard, in seconds
unsafe fn away() -> u32 {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    if let Some(d) = crate::tune::test() { return std::fs::read_to_string(d.join("away.txt")).ok().and_then(|x| x.trim().parse().ok()).unwrap_or(0); }
    let mut l = LASTINPUTINFO { cbSize: 8, dwTime: 0 };
    GetLastInputInfo(&mut l);
    windows_sys::Win32::System::SystemInformation::GetTickCount().wrapping_sub(l.dwTime) / 1000
}
/// "FRI 25 DEC" -> "Fri 25 Dec"
fn calm(d: &str) -> String { d.split(' ').map(|w| w.chars().enumerate().map(|(i, c)| if i == 0 { c } else { c.to_ascii_lowercase() }).collect::<String>()).collect::<Vec<_>>().join(" ") }
unsafe fn disc(p: &Pen, x: f32, y: f32, r: f32, c: Color) { p.fill(rect(x - r, y - r, r * 2.0, r * 2.0), r, c) }
/// A ring that is as full as the battery; inside a bolt while it is charged, or a sign
pub(super) unsafe fn ring(p: &Pen, x: f32, y: f32, r: f32, d: &Dev, sign: Option<char>) {
    let (part, a) = (d.part.unwrap_or(0) as f32 / 100.0, if d.rests { 0.45 } else { 1.0 });
    let c = if part <= 0.20 && !d.plug && d.part.is_some() { EMPTY } else { GREEN };
    let w = (r * 0.27).max(2.2);
    p.ring(x, y, r - w / 2.0, w, 1.0, c.a(0.26 * a));
    p.ring(x, y, r - w / 2.0, w, part, c.a(a));
    if let Some(g) = if d.plug { Some('\u{E945}') } else { sign } { p.icon(g, rect(x - r, y - r, r * 2.0, r * 2.0), r * if d.plug { 1.0 } else { 0.95 }, WHITE.a(a)) }
}
pub(super) fn pct(d: &Dev) -> String { d.part.map_or("--".into(), |p| format!("{p}%")) }
/// A small picture of the cover, so soft that only its colours stay, darker towards the bottom; and its liveliest colour
pub(super) fn wash(x: &Pix) -> (Pix, Color) {
    const N: usize = 14; const M: usize = 6; // that few boxes, then smooth between them
    let (w, h) = (x.w as usize, x.h as usize);
    let high = ((w as f32 / 2.42) as usize).clamp(1, h);
    let top = (h - high) / 2;
    let mut grid = [[[0f32; 3]; N]; M];
    for (j, row) in grid.iter_mut().enumerate() { for (i, c) in row.iter_mut().enumerate() {
        let (x0, x1, y0, y1) = (i * w / N, ((i + 1) * w / N).max(i * w / N + 1).min(w), top + j * high / M, (top + (j + 1) * high / M).max(top + j * high / M + 1).min(h));
        let mut n = 0f32;
        for y in y0..y1 { for a in x0.min(w - 1)..x1 { let o = (y * w + a) * 4; for q in 0..3 { c[q] += x.d[o + q] as f32 } n += 1.0 } }
        for q in c.iter_mut() { *q /= n.max(1.0) }
    } }
    let soft = |g: &[[[f32; 3]; N]; M]| { let mut o = *g; for j in 0..M { for i in 0..N { for q in 0..3 { let (mut s, mut n) = (0.0, 0.0); for b in j.saturating_sub(1)..(j + 2).min(M) { for a in i.saturating_sub(1)..(i + 2).min(N) { s += g[b][a][q]; n += 1.0 } } o[j][i][q] = s / n } } } o };
    let grid = soft(&soft(&grid));
    let (pw, ph) = (168usize, 69usize);
    let mut d = Vec::with_capacity(pw * ph * 4);
    let ease = |x: f32| x * 0.8 + x * x * (3.0 - 2.0 * x) * 0.2; // almost straight, or it shows stripes
    for y in 0..ph {
        let fy = (y as f32 + 0.5) / ph as f32 * (M - 1) as f32;
        let (j, v) = ((fy as usize).min(M - 2), ease(fy.fract()));
        let k = 1.0 - (56.0 + 148.0 * (y as f32 + 0.5) / ph as f32) / 255.0;
        for a in 0..pw {
            let fx = (a as f32 + 0.5) / pw as f32 * (N - 1) as f32;
            let (i, u) = ((fx as usize).min(N - 2), ease(fx.fract()));
            for q in 0..3 { let l = |r: usize| grid[r][i][q] * (1.0 - u) + grid[r][i + 1][q] * u; d.push(((l(j) * (1.0 - v) + l(j + 1) * v) * k).round().clamp(0.0, 255.0) as u8) }
            d.push(255);
        }
    }
    // the colour that stands out
    let (mut s, mut n) = ([0f32; 3], 0.001f32);
    for c in x.d.chunks_exact(4).step_by(7) { let (lo, hi) = (c[0].min(c[1]).min(c[2]) as f32, c[0].max(c[1]).max(c[2]) as f32); let q = ((hi - lo) / 255.0).powi(2) * (hi / 255.0); for i in 0..3 { s[i] += c[i] as f32 * q } n += q }
    let c = if n < x.d.len() as f32 / 28.0 * 0.004 { WHITE } else { let m = s[0].max(s[1]).max(s[2]); let f = |v: f32| (v / m * 0.92 + 0.08).max(0.30); Color(f(s[2]), f(s[1]), f(s[0]), 1.0) };
    (Pix { w: pw as u32, h: ph as u32, d }, c)
}

impl Notch {
    pub(super) fn base(&self) -> f32 { if self.kind == 2 { 41.0 } else { HIGH } }
    /// How high it opens. HOME of the new looks is higher with boxes under the song
    pub(super) fn tall(&self) -> f32 { if self.page == VOL { return self.vol_tall(); } match self.kind { 0 => OH, 1 => if self.page == 0 && self.extra { 270.0 } else { OH }, _ => if self.page == 0 && self.extra { 286.0 } else { 231.0 } } }
    pub(super) fn least(&self) -> f32 { if self.kind == 2 { 231.0 } else { OH } }
    /// How far it is open: 0 - 1
    pub(super) fn part(&self) -> f32 { if self.page == VOL { return ((self.size.1 - self.base()) / (self.vol_tall() - self.base())).clamp(0.0, 1.0); } ((self.size.1.max(self.base()) - NOTE) / (self.least() - NOTE)).clamp(0.0, 1.0) }
    /// The colours of its buttons: yours, those of the background, those of the song, or the theme's
    pub(super) fn dye(&self, t: Theme) -> Theme {
        let grey = |t: Theme| if self.kind == 0 { t } else { Theme { text: Color(0.90, 0.90, 0.92, 1.0), dim: self.grey(), ..t } };
        let one = |c: Color| grey(Theme { red: c, steel: if self.kind == 0 { Color(c.0 + (1.0 - c.0) * 0.35, c.1 + (1.0 - c.1) * 0.35, c.2 + (1.0 - c.2) * 0.35, 1.0) } else { c }, ..t });
        if let Some(c) = self.own.press { return one(c); }
        if self.own.wall { return grey(t); }
        if self.dusk { let c = glass(); return grey(Theme { red: c.a, steel: c.b, ..t }); }
        match self.kind { 0 => self.tint.filter(|_| self.own.song).map_or(t, one), 1 => one(self.tint.unwrap_or(PEACH)), _ => one(WHITE) }
    }
    fn faint(&self) -> Color { if self.dusk { WHITE.a(0.64) } else { GREY } }
    /// Quiet words: on a picture they need more light
    fn grey(&self) -> Color { if self.dusk { WHITE.a(0.64) } else if self.kind == 2 { WHITE.a(0.72) } else { GREY } }
    pub(super) fn round(&self, s: &Store, part: f32) -> f32 {
        if self.dusk && shape_of(s) != 1 { let h = self.size.1.max(self.base()); return 21.0f32.min(h * 0.455); }
        let r = match (self.kind, shape_of(s)) { (0, 1) => 17.0 + 5.0 * part, (0, k) => (if k == 2 { 10.0 } else { 16.0 }) + 6.0 * part, (1, 1) => 17.0 + 21.0 * part, (1, _) => 13.0 + 29.0 * part, _ => 20.0 + 20.0 * part };
        if self.page == VOL { r.min(if self.vol_page.big { 28.0 } else { 22.0 }) } else { r }
    }
    /// What it is filled with; None = as the look has it
    fn inside(&self, t: Theme) -> Option<Color> { self.own.fill.or_else(|| self.own.wall.then(|| times(t.bg, 1.9))) }
    fn floor(&self, t: Theme) -> Color { self.inside(t).unwrap_or(match self.kind { 0 => Color(0.03, 0.03, 0.038, 1.0), 1 => Color(0.0, 0.0, 0.0, 1.0), _ => Color(0.043, 0.043, 0.05, 1.0) }) }
    /// The edge: 0 none, 1 a thin line, 2 a tube of light
    fn rim(&self) -> u8 { self.own.rim.unwrap_or(match self.kind { _ if self.dusk => 0, 0 => 2, _ if self.own.wall || self.own.edge.iter().any(|c| c.is_some()) => 2, 1 => 0, _ => 1 }) }
    /// Its colours from side to side, for so much light
    fn light(&self, t: Theme, a: f32) -> [(f32, Color); 3] { let (e, m) = (self.own.edge[0].unwrap_or(t.red), self.own.edge[1].unwrap_or(self.own.edge[0].filter(|_| self.kind > 0).unwrap_or(t.steel))); [(0.0, e.a(a)), (0.5, m.a(a)), (1.0, e.a(a))] }
    fn tubes(&self) -> &'static [(f32, f32, f32)] { match self.rim() { 0 => &[], 1 => &[(0.6, 0.30, 1.0)], _ => &[(1.7, 0.16, 5.0), (1.2, 0.28, 2.6), (0.7, 0.95, 1.3)] } }
    /// The shape itself: what is behind everything, and its edge. ears: up to where they begin the edge is theirs
    pub(super) unsafe fn paint_shell(&self, p: &Pen, w: f32, h: f32, up: f32, part: f32, dark: f32, rad: f32, t: Theme, ears: bool) {
        let all = rect(0.0, 0.0, w, h);
        if self.dusk {
            let (u, l) = self.ends(t);
            let c = glass();
            let (a, b) = (self.own.edge[0].unwrap_or(c.a), self.own.edge[1].or(self.own.edge[0]).unwrap_or(c.b));
            let high = h - up;
            p.gradient(all, 0.0, (0.0, up), (w, h), &[(0.0, u.a(dark)), (1.0, l.a(dark))]);
            p.gradient(all, 0.0, (0.0, up), (0.0, up + (high * 0.8).max(40.0)), &[(0.0, Color(0.0, 0.0, 0.0, 0.62 * dark)), (1.0, Color(0.0, 0.0, 0.0, 0.0))]);
            // the light in the lower edge: wider and brighter when it is open, and with the sound
            let light = (0.25 + 0.75 * part) * (0.55 + 0.45 * self.lev);
            let far = (high * 0.75).min(120.0) * (0.8 + 0.3 * self.lev);
            let q = |c: Color, x: f32| c.a(x * light * 0.55);
            p.glow(Rect { l: -w * 0.025, t: h + 4.0 - far, r: w * 1.025, b: h + 4.0 + far }, &[(0.0, q(a, 1.0)), (0.38, q(b, 0.62)), (0.7, q(b, 0.17)), (1.0, q(b, 0.0))]);
            let e = (0.4 + 0.6 * light).min(1.0);
            p.gradient(rect(0.0, h - 1.6, w, 1.6), 0.0, (0.0, 0.0), (w, 0.0), &[(0.06, a.a(0.0)), (0.35, a.a(e)), (0.65, b.a(e)), (0.94, b.a(0.0))]);
            for (d, a, q) in self.tubes() { p.edge(rect(*d, *d, w - d * 2.0, h - d * 2.0), rad - d, (0.0, 0.0), (w, 0.0), &self.light(t, *a), *q) }
            return;
        }
        p.fill(all, 0.0, self.floor(t).a(dark));
        if self.kind == 2 && part > 0.0 {
            match (self.inside(t), &self.wash) {
                (Some(c), _) => p.gradient(all, 0.0, (0.0, up), (0.0, h), &[(0.0, times(c, 1.35).a(part * dark)), (1.0, times(c, 0.55).a(part * dark))]),
                (_, Some(b)) => p.image(b, rect(0.0, up, w, h - up), part * dark),
                _ => p.gradient(all, 0.0, (0.0, up), (0.0, h), &[(0.0, Color(0.20, 0.20, 0.23, part * dark)), (1.0, Color(0.07, 0.07, 0.08, part * dark))]),
            }
        }
        if self.kind == 0 && self.rim() == 2 { let c = self.light(t, 1.0)[0].1; p.gradient(rect(0.0, h - 30.0, w, 30.0), 0.0, (0.0, h - 30.0), (0.0, h), &[(0.0, c.a(0.0)), (1.0, c.a(0.16 + 0.08 * part))]) }
        let edge = || for (d, a, q) in self.tubes() { p.edge(rect(*d, *d, w - d * 2.0, h - d * 2.0), rad - d, (0.0, 0.0), (w, 0.0), &self.light(t, *a), *q) };
        if ears { p.clip(rect(0.0, up + 10.0 + 19.0 * part, w, h), edge) } else { edge() }
    }
    /// AFTERGLOW: what it is filled with, from the upper left to the lower right
    fn ends(&self, t: Theme) -> (Color, Color) { match self.inside(t) { Some(c) => (times(c, 1.25), times(c, 0.6)), None => { let c = glass(); (c.u, c.t) } } }
    /// So much of its full size have the corners that lead into it
    pub(super) fn ear_part(&self) -> f32 { if self.dusk { 12.0f32.min(self.size.1.max(self.base()) * 0.35) / EAR } else { (10.0 + 19.0 * self.part()) / EAR } }
    /// The two corners that lead from the screen's edge into the shape
    pub(super) unsafe fn isle_ears(&mut self, g: &Gfx, dark: f32, t: Theme) {
        let t = self.dye(t);
        let z = self.ear_part(); // they grow with it, the line on them does not
        // on glass they go on where its two upper corners are
        let glass = self.dusk.then(|| {
            let (u, l) = self.ends(t);
            let (w, h) = (self.size.0, self.size.1.max(self.base()));
            let shade = |y: f32| { let a = 0.62 * (1.0 - y / (h * 0.8).max(40.0)).max(0.0); move |c: Color| Color(c.0 * (1.0 - a), c.1 * (1.0 - a), c.2 * (1.0 - a), dark) };
            [u, mix(u, l, w * w / (w * w + h * h))].map(|c| [shade(0.0)(c), shade(EAR * z)(c)])
        });
        let want = format!("{glass:?}{}{dark}{:?}{:?}{}", self.k, self.floor(t), self.light(t, 1.0), if self.rim() > 0 { (z * 40.0).round() as i32 + self.rim() as i32 * 1000 } else { 0 });
        if self.eared == want { return; }
        self.eared = want;
        let c = self.floor(t).a(dark);
        for (v, left) in [(&self.ear.0, true), (&self.ear.1, false)] {
            let c = glass.map_or([c, c], |g| g[!left as usize]);
            let x = |a: f32| if left { a } else { EAR + OVER - a };
            let arc = |d: f32| (0..=32).map(move |i| { let a = std::f32::consts::FRAC_PI_2 * i as f32 / 32.0; [x((EAR + d) * a.cos()), EAR - (EAR + d) * a.sin()] });
            let mut f = vec![[x(0.0), 0.0], [x(EAR), 0.0]];
            f.extend(arc(0.0));
            g.paint(v, EAR + OVER, EAR, self.k, |p| {
                p.polys(&[f], (0.0, 0.0), (0.0, EAR), &[(0.0, c[0]), (1.0, c[1])]);
                for (d, a, q) in self.tubes() { p.line(&arc(d / z).collect::<Vec<_>>(), q / z, self.light(t, *a)[0].1) }
            });
        }
    }

    // ---------------------------------------------------------------- closed
    pub(super) unsafe fn isle_note(&self, p: &Pen, n: &Note, l: f32, r: f32) {
        let bad = if n.bad { EMPTY } else { WHITE };
        let q = rect(l + 16.0, 9.0, 30.0, 30.0);
        if n.icon == '\u{E768}' && n.part.is_none() && self.art.is_some() { self.draw_art(p, q, 8.0, Theme { red: PEACH, steel: PEACH, text: WHITE, dim: self.faint(), bg: WHITE }) }
        else if n.icon == '\u{E720}' { draw_mic(p, q, 17.0, n.bad, WHITE, EMPTY) } else { p.icon(n.icon, q, 18.0, bad) }
        if n.part.is_some() {
            let (a, w) = (self.level.v, r - l - 58.0 - 66.0);
            p.fill(rect(l + 58.0, 21.0, w, 6.0), 3.0, WHITE.a(0.20));
            if a > 0.0 { p.fill(rect(l + 58.0, 21.0, (w * a).max(6.0), 6.0), 3.0, WHITE.a(if n.bad { 0.35 } else { 1.0 })) }
            return p.text(&n.text, rect(r - 62.0, 14.0, 44.0, 20.0), 14.5, true, WHITE, Al::R);
        }
        let end = match &n.dev { Some(d) => { p.text(&pct(d), rect(r - 64.0, 14.0, 46.0, 20.0), 14.5, true, WHITE, Al::R); ring(p, r - 80.0, 24.0, 10.0, d, None); 96.0 } None => 16.0 };
        p.text(&n.text, rect(l + 58.0, 6.0, r - l - 58.0 - end, 20.0), 14.5, true, WHITE, Al::L);
        p.text(&calm(&n.small), rect(l + 58.0, 25.0, r - l - 58.0 - end, 16.0), 12.0, false, self.faint(), Al::L);
    }
    pub(super) unsafe fn isle_shut(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        let song = media::now().filter(|m| media::on(s) && m.plays);
        let (time, date) = clock(s);
        let tm = pocket::timer();
        let rings = tm.rings() && s.on("notch_timer");
        let song = song.filter(|_| !rings);
        let n = readings::now();
        let mut cells: Vec<(char, String)> = vec![];
        if s.on("notch_mic") && self.ears.as_ref().is_some_and(|e| e.mic == Some(true)) { cells.push(('\u{E720}', String::new())) }
        if s.on("notch_timer") && tm.begun() && !rings { cells.push((if pocket::round().0 == 2 { '\u{EC32}' } else { '\u{E916}' }, face(tm.left()))) }
        if let Some(l) = loads::now().into_iter().find(|l| !l.done).filter(|_| s.on("notch_down")) { cells.push(('\u{E896}', l.part.map_or_else(|| bytes(l.got), |p| format!("{:.0}%", p * 100.0)))) }
        if s.on("notch_use") { for (c, v, e) in [('\u{E950}', n.cpu, "%"), ('\u{E7F4}', n.gpu_temp, "\u{b0}")] { cells.push((c, v.map_or("--".into(), |v| format!("{v:.0}{e}")))) } }
        let bat = crate::power::lowest(&self.bats).filter(|_| s.on("notch_batring")).cloned();
        let eyes = if song.is_none() && !rings && cells.is_empty() { tired(s) } else { 0 };
        let waves = song.is_some() && s.on("notch_waves") && self.kind == 1;
        let who = song.as_ref().map(|m| (m.title.clone(), m.turn));
        let sides = self.both(g, s, rings);
        let (sl, sr) = (sides[0].1, sides[1].1);
        let call = if talk::live(s) && !rings { self.call_key() } else { String::new() };
        let key = format!("{call}isle{:?}{sides:?}{}{who:?}{cells:?}{rings}{waves}{eyes}{time}{date}{bat:?}{}{:?}{}", t.red, self.kind, self.k, self.tint, shape_of(s));
        if self.key == key { return false; }
        self.change(s, format!("isle{:?}{rings}{eyes}", who.as_ref().map(|x| &x.0).filter(|_| self.kind == 2)));
        self.key = key;
        self.cover(g, &song);
        let high = self.base();
        let wide: Vec<f32> = cells.iter().map(|c| 19.0 + if c.1.is_empty() { 0.0 } else { g.width(&c.1, 13.5, true) + 12.0 }).collect();
        let more: f32 = wide.iter().sum();
        let bar = shape_of(s) == 2;
        let edge = (self.screen.right - self.screen.left) as f32 / self.k * 0.96 - sl - sr;
        let mut at = (0.0, -200.0);
        let w;
        if self.kind == 1 {
            let big = if rings { pocket::rang().to_string() } else { time };
            let (tw, side) = (g.width(&big, 15.0, true) + 6.0, (if bat.is_some() || song.is_some() { 22.0 } else { 0.0f32 }).max(more + if waves { 28.0 } else { 0.0 }));
            w = if bar { edge } else { ((tw + (side + 28.0) * 2.0).max(200.0) / 8.0).ceil() * 8.0 };
            if waves { at = (sl + w - 16.0 - 26.0, 8.0) }
            g.paint(&self.shut, w + sl + sr, high, self.k, |p| { self.draw_sides(p, s, &sides, w + sl + sr, high, t); p.shift(sl, || {
                if eyes > 0 { return draw_eyes(p, w / 2.0, 16.5, eyes == 2); }
                match (&bat, &song) { (Some(d), _) => ring(p, 27.0, 17.0, 10.5, d, None), (None, Some(_)) => self.draw_art(p, rect(16.0, 6.5, 21.0, 21.0), 6.0, t), _ => {} }
                p.text(&big, rect(w / 2.0 - tw / 2.0, 6.5, tw, 21.0), 15.0, true, WHITE, Al::C);
                let mut x = w - 16.0 - more - if waves { 28.0 } else { 0.0 };
                for (c, q) in cells.iter().zip(&wide) { cell(p, c, x, 17.0); x += q }
            }) });
        } else {
            let room = if song.is_some() { 268.0 } else { g.width(&time, 15.5, true) + g.width(&calm(&date), 14.0, false) + 14.0 };
            let left = if song.is_some() { 46.0 } else { 20.0 };
            let shown = bat.is_some() as u8 as f32 * 28.0;
            w = if bar { edge } else { ((left + room + more + shown + 44.0) / 2.0).ceil() * 2.0 };
            g.paint(&self.shut, w + sl + sr, high, self.k, |p| { self.draw_sides(p, s, &sides, w + sl + sr, high, t); p.shift(sl, || {
                if eyes > 0 { return draw_eyes(p, w / 2.0, 20.0, eyes == 2); }
                match &song {
                    Some(m) => { self.draw_art(p, rect(9.0, 6.5, 28.0, 28.0), 8.0, t); p.text(&if m.by.is_empty() { m.title.clone() } else { format!("{} - {}", m.title, m.by) }, rect(left, 9.5, room - 6.0, 22.0), 15.5, false, WHITE, Al::L) }
                    None if rings => p.text(pocket::rang(), rect(left, 9.5, room, 22.0), 15.5, true, WHITE, Al::L),
                    None => { p.text(&time, rect(left, 9.5, 80.0, 22.0), 15.5, true, WHITE, Al::L); p.text(&calm(&date), rect(left, 9.5, room, 22.0), 14.0, false, self.faint(), Al::R) }
                }
                let mut x = w - 38.0 - more - shown;
                for (c, q) in cells.iter().zip(&wide) { cell(p, c, x, 20.5); x += q }
                if let Some(d) = &bat { ring(p, x + 10.0, 20.5, 9.5, d, None) }
                for i in 0..3 { disc(p, w - 26.0 + i as f32 * 6.4, 20.5, 1.9, WHITE.a(0.55)) }
            }) });
        }
        let w = w + sl + sr;
        self.waves = waves;
        self.wave.at((at.0 * self.k).round(), if waves { (at.1 * self.k).round() } else { -200.0 * self.k });
        let moved = w != self.closed || self.high != high;
        (self.closed, self.high) = (w, high);
        if moved && !self.open { self.begin(g, s, t) }
        true
    }

    // ---------------------------------------------------------------- open: where things are
    /// The row of boxes: your four places
    pub(super) fn boxes(&self, s: &Store, song: bool) -> Vec<(Hot, Rect)> {
        let load = s.on("notch_down") && loads::now().iter().any(|l| !l.done);
        let mut v = vec![];
        for (h, r) in self.quick(s, load).into_iter().zip(self.row(s, load, song)) { v.push((h, r)); if h == Hot::Out { v.push((Hot::OutList, rect(r.r - 24.0, r.t, 24.0, 54.0))) } }
        v
    }
    pub(super) fn isle_spots(&self, s: &Store, m: &Option<Song>) -> Vec<(Hot, Rect)> {
        let mut v = vec![];
        let c = |x: f32, y: f32, r: f32| rect(x - r, y - r, r * 2.0, r * 2.0);
        let song = m.as_ref().filter(|_| media::on(s));
        match song {
            Some(m) => {
                let (skip, modes) = (long(s, m), s.on("notch_modes"));
                let one = self.kind == 1;
                if s.on("notch_player") { v.push((Hot::Cover, if one { rect(29.7, 46.0, 82.6, 82.6) } else { rect(19.0, 54.5, 87.0, 87.0) })) }
                if m.long > 0.0 { v.push((Hot::Seek, if one { rect(103.0, 141.0, 346.0, 14.0) } else { rect(19.0, 168.5, 522.0, 14.0) })) }
                let small = |i: usize| if one { c([71.0, 107.0, 143.0][i], 178.0, 14.5) } else { c([92.0, 120.0, 148.0][i], 201.0, 12.0) };
                let l: Vec<Hot> = [s.on(crate::extra::PAGE.0).then_some(Hot::Side), (modes && m.again.is_some()).then_some(Hot::Again), (modes && m.mixed.is_some()).then_some(Hot::Mixed)].into_iter().flatten().collect();
                for (i, h) in l.into_iter().enumerate() { v.push((h, small(i))) }
                if one {
                    v.extend([(Hot::Back, rect(203.0, 163.5, 37.0, 29.0)), (Hot::Toggle, rect(250.7, 163.5, 58.7, 29.0)), (Hot::Next, rect(320.0, 163.5, 37.0, 29.0))]);
                    if skip { v.extend([(Hot::Ago, rect(166.0, 163.5, 29.0, 29.0)), (Hot::Ahead, rect(365.0, 163.5, 29.0, 29.0))]) }
                    let x = if skip { 404.0 } else { 374.0 };
                    v.extend([(Hot::SongLoud, rect(x, 168.0, 466.0 - x, 20.0)), (Hot::SongMute, c(489.0, 178.0, 14.5))]);
                } else {
                    let l: &[(Hot, f32)] = if skip { &[(Hot::Ago, 374.0), (Hot::Back, 415.0), (Hot::Toggle, 456.0), (Hot::Next, 497.0), (Hot::Ahead, 535.0)] } else { &[(Hot::Back, 425.0), (Hot::Toggle, 472.5), (Hot::Next, 520.0)] };
                    v.extend(l.iter().map(|x| (x.0, c(x.1, 97.0, 18.0))));
                    v.extend([(Hot::SongMute, c(213.0, 201.0, 12.0)), (Hot::SongLoud, rect(230.0, 191.0, 127.0, 20.0))]);
                }
                if s.on("notch_under") { v.extend(self.boxes(s, true)) }
            }
            None => {
                v.extend(self.boxes(s, false));
                if self.vol.is_some() { let y = if self.kind == 1 { 64.0 } else { 78.0 }; v.extend([(Hot::Mute, rect(294.0, y, 26.0, 24.0)), (Hot::Loud, rect(328.0, y + 3.0, 158.0, 18.0))]) }
            }
        }
        v
    }

    // ---------------------------------------------------------------- open: what it looks like
    /// One thing you can press. False = it looks as always
    pub(super) unsafe fn isle_hot(&self, p: &Pen, s: &Store, t: Theme, h: Hot, r: &Rect, q: f32, m: &Option<Song>) -> bool {
        let (y, one) = ((r.t + r.b) / 2.0, self.kind == 1);
        let song = m.as_ref();
        let round = |c: Color| p.fill(*r, (r.b - r.t) / 2.0, c);
        let plain = |on: bool| { if one { round(if on { t.red.a(0.22 + 0.1 * q) } else { WHITE.a(0.08 + 0.10 * q) }) } else if q > 0.0 { round(WHITE.a(0.14 * q)) } if on { if one { t.red } else { WHITE } } else { WHITE.a(if one { 0.72 } else { 0.55 } + 0.28 * q) } };
        match h {
            Hot::Cover => if q > 0.0 { p.fill(*r, if self.kind == 0 { 0.0 } else { 14.0 }, Color(0.0, 0.0, 0.0, 0.35 * q)); p.icon('\u{E8A7}', *r, 20.0, WHITE.a(q)) },
            Hot::Back | Hot::Next | Hot::Toggle => {
                let plays = song.is_some_and(|m| m.plays);
                let big = h == Hot::Toggle;
                let g = if big { if plays { '\u{E769}' } else { '\u{E768}' } } else if one { if h == Hot::Back { '\u{E892}' } else { '\u{E893}' } } else if h == Hot::Back { '\u{EB9E}' } else { '\u{EB9D}' };
                if one { round(if big { t.red.a(0.20 + 0.12 * q) } else { WHITE.a(0.085 + 0.10 * q) }) } else if q > 0.0 { round(WHITE.a(0.14 * q)) }
                p.icon(g, *r, if one { 14.0 } else if big { 25.0 } else { 20.0 }, if big { t.red } else { WHITE })
            }
            Hot::Ago | Hot::Ahead => { let c = plain(false); p.text(if h == Hot::Ago { "\u{2212}10" } else { "+10" }, rect(r.l, y - 9.0, r.r - r.l, 18.0), 11.5, true, c, Al::C) }
            Hot::Again => { let a = song.and_then(|m| m.again); let c = plain(a.is_some_and(|a| a > 0)); p.icon(if a == Some(1) { '\u{E8ED}' } else { '\u{E8EE}' }, *r, 13.0, c) }
            Hot::Mixed => { let c = plain(song.is_some_and(|m| m.mixed == Some(true))); p.icon('\u{E8B1}', *r, 13.0, c) }
            Hot::Side => { let c = plain(false); p.icon('\u{E90A}', *r, 13.0, c) }
            Hot::SongMute => { let c = plain(false); let v = self.knob(); if self.heat.iter().any(|x| x.0 == Hot::SongLoud && x.1 > 0.5) || self.down == Some(Hot::SongLoud) { if one { return { p.text(&format!("{:.0}", v.0 * 100.0), rect(r.l, y - 9.0, r.r - r.l, 18.0), 12.0, true, WHITE, Al::C); true }; } } p.icon(if v.1 { '\u{E74F}' } else { '\u{E767}' }, *r, if one { 14.0 } else { 17.0 }, if v.1 { EMPTY } else { c }) }
            Hot::SongLoud => {
                let (v, w) = (self.knob(), r.r - r.l);
                let z = 5.0 + 1.5 * q;
                p.fill(rect(r.l, y - z / 2.0, w, z), z / 2.0, WHITE.a(0.18));
                p.fill(rect(r.l, y - z / 2.0, (w * v.0).max(z), z), z / 2.0, if self.own.quiet() { WHITE } else { t.red }.a(if v.1 { 0.35 } else { 0.95 }));
                if q > 0.0 { disc(p, r.l + w * v.0, y, 5.5 * q, WHITE) }
                if !one && q > 0.0 { p.text(&format!("{:.0}%", v.0 * 100.0), rect(r.r + 9.0, y - 9.0, 44.0, 18.0), 12.5, false, WHITE.a(0.8 * q), Al::L) }
            }
            Hot::Seek => if let Some(m) = song {
                let (w, part, z) = (r.r - r.l, (m.at / m.long).clamp(0.0, 1.0) as f32, 5.2 + 1.6 * q);
                p.fill(rect(r.l, y - z / 2.0, w, z), z / 2.0, WHITE.a(if one { 0.16 } else { 0.24 }));
                p.fill(rect(r.l, y - z / 2.0, (w * part).max(z), z), z / 2.0, t.red);
                if q > 0.0 { disc(p, r.l + w * part, y, 6.0 * q, WHITE) }
            },
            _ => return false,
        }
        let _ = s;
        true
    }
    /// What stands on their HOME besides the things you press
    pub(super) unsafe fn isle_home(&self, p: &Pen, s: &Store, t: Theme, m: &Option<Song>, time: &str, date: &str) {
        let one = self.kind == 1;
        match m {
            Some(m) => {
                if one {
                    self.draw_art(p, rect(29.7, 46.0, 82.6, 82.6), 14.0, t);
                    p.text(&m.title, rect(134.0, 63.0, 400.0, 27.0), 19.5, true, WHITE, Al::L);
                    p.text(&m.by, rect(134.0, 88.0, 400.0, 21.0), 15.0, false, self.faint(), Al::L);
                    if m.long > 0.0 { p.text(&mins(m.at), rect(34.0, 138.0, 66.0, 20.0), 14.0, false, self.faint(), Al::L); p.text(&format!("-{}", mins(m.long - m.at)), rect(452.0, 138.0, 74.0, 20.0), 14.0, false, self.faint(), Al::R) }
                } else {
                    self.draw_art(p, rect(19.0, 54.5, 87.0, 87.0), 18.0, t);
                    if let Some(b) = self.song.as_ref().and_then(|x| self.pics.get(&x.exe)) { p.fill(rect(82.0, 117.5, 31.0, 31.0), 9.0, Color(0.05, 0.05, 0.06, 1.0)); p.image(b, rect(86.0, 121.5, 23.0, 23.0), 1.0) }
                    let w = if long(s, m) { 226.0 } else { 272.0 };
                    p.text(&m.title, rect(125.5, 70.0, w, 29.0), 21.0, true, WHITE, Al::L);
                    p.text(&m.by, rect(125.5, 102.0, w, 24.0), 17.0, false, WHITE.a(0.75), Al::L);
                    if m.long > 0.0 { p.text(&mins(m.at), rect(19.0, 191.0, 66.0, 20.0), 15.0, false, WHITE.a(0.85), Al::L); p.text(&format!("-{}", mins(m.long - m.at)), rect(440.0, 191.0, 101.0, 20.0), 15.0, false, WHITE.a(0.85), Al::R) }
                }
            }
            None => {
                let y = if one { 46.0 } else { 56.0 };
                p.text(time, rect(24.0, y, 220.0, 58.0), 46.0, true, WHITE, Al::L);
                if !one { p.text(&calm(date), rect(150.0, y + 20.0, 130.0, 24.0), 16.0, false, self.faint(), Al::L) }
            }
        }
    }
    /// Every battery: sign, name, ring, number
    pub(super) unsafe fn devices(&self, p: &Pen, main: Color, dim: Color) {
        if self.bats.is_empty() {
            p.icon('\u{E83F}', rect(OW / 2.0 - 30.0, 62.0, 60.0, 44.0), 28.0, dim);
            p.text("Nothing with a battery answers yet", rect(20.0, 108.0, OW - 40.0, 22.0), 14.5, true, main, Al::C);
            return p.text("Move the mouse, or switch the controller or headset on. It looks once a minute", rect(20.0, 131.0, OW - 40.0, 20.0), 12.5, false, dim, Al::C);
        }
        for (i, d) in self.bats.iter().take(8).enumerate() {
            let (x, y) = (if i < 4 && self.bats.len() > 6 || i < 3 && self.bats.len() <= 6 { 0.0 } else { 254.0 }, 71.0 + (i % if self.bats.len() > 6 { 4 } else { 3 }) as f32 * 32.4);
            p.icon(d.kind.glyph(), rect(37.0 + x, y - 13.0, 26.0, 26.0), 17.0, main.a(if d.rests { 0.6 } else { 1.0 }));
            p.text(&d.name, rect(72.0 + x, y - 12.0, 124.0, 24.0), 15.5, true, main.a(if d.rests { 0.6 } else { 1.0 }), Al::L);
            if d.part.is_some() { ring(p, 212.0 + x, y, 12.0, d, None); p.text(&pct(d), rect(230.0 + x, y - 12.0, 46.0, 24.0), 15.5, true, main.a(if d.rests { 0.6 } else { 1.0 }), Al::L) }
            else { p.text(if d.kind == Kind::Pad && !crate::power::LONG.load(Relaxed) { "see settings" } else { "asleep" }, rect(194.0 + x, y - 12.0, 84.0, 24.0), 12.5, false, dim, Al::R) }
        }
    }
    /// The loudness that belongs to the song: its own program, or everything when nobody knows which one plays
    pub(super) fn knob(&self) -> (f32, bool) { self.song.as_ref().map(|p| (p.vol, p.mute)).or(self.vol).unwrap_or((0.0, false)) }
    pub(super) unsafe fn turn_song(&mut self, v: f32, mute: bool) {
        let v = v.clamp(0.0, 1.0);
        match &mut self.song { Some(p) => { if (p.vol - v).abs() < 0.004 && p.mute == mute { return; } (p.vol, p.mute) = (v, mute); let p = p.clone(); media::mix_ask(Some(p)) } None => { media::set_volume(v, mute); self.vol = Some((v, mute)) } }
        self.asked = Instant::now();
    }
}
/// Long enough for the buttons that jump ten seconds: a video, not a song
pub(super) fn long(s: &Store, m: &Song) -> bool { s.on("notch_skip") && m.long >= 600.0 }
unsafe fn cell(p: &Pen, c: &(char, String), x: f32, y: f32) {
    let r = rect(x, y - 9.0, 16.0, 18.0);
    if c.0 == '\u{E720}' { draw_mic(p, r, 13.0, true, WHITE, EMPTY) } else { p.icon(c.0, r, 12.5, WHITE.a(0.8)) }
    p.text(&c.1, rect(x + 19.0, y - 10.0, 80.0, 20.0), 13.5, true, WHITE, Al::L);
}
/// The eyes: 0 not there, 1 they look, 2 they sleep
pub(super) fn tired(s: &Store) -> u8 { if !s.on("notch_eyes") { return 0; } match unsafe { away() } { 0..=59 => 0, 60..=299 => 1, _ => 2 } }
/// Somebody waits for you; after five minutes it sleeps
pub(super) unsafe fn draw_eyes(p: &Pen, x: f32, y: f32, sleeps: bool) {
    for d in [-1.0f32, 1.0] {
        let e = x + d * 13.0;
        if sleeps { let l: Vec<[f32; 2]> = (0..=16).map(|i| { let a = std::f32::consts::TAU * (0.34 + 0.02 * i as f32); [e + 6.6 * a.sin(), y - 4.8 - 6.6 * a.cos()] }).collect(); p.line(&l, 1.9, WHITE) }
        else { disc(p, e, y, 5.8, WHITE); disc(p, e + 0.8, y + 0.5, 2.6, Color(0.0, 0.0, 0.0, 1.0)) }
        p.fill(rect(x + d * 25.0 - 3.0, y + 4.8, 6.0, 3.3), 1.6, Color(1.0, 0.42, 0.36, 0.85));
    }
    if sleeps { p.text("z", rect(x + 30.0, y - 15.0, 10.0, 12.0), 9.0, false, WHITE.a(0.6), Al::L) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours() {
        let (w, h) = (40usize, 40usize);
        let x = Pix { w: 40, h: 40, d: (0..w * h).flat_map(|i| if i % w < 20 { [20u8, 60, 230, 255] } else { [30, 30, 30, 255] }).collect() }; // left half red
        let (b, c) = wash(&x);
        assert_eq!(b.d.len(), (b.w * b.h * 4) as usize);
        assert!(b.d[2] > 150 && b.d[2] > b.d[(b.w as usize - 1) * 4 + 2] * 3 && b.d[2] as u32 > 2 * b.d[((b.h as usize - 1) * b.w as usize) * 4 + 2] as u32); // red on the left, dark below
        assert!(c.0 > 0.95 && c.1 < 0.5 && c.2 < 0.4, "{c:?}");
        assert_eq!(wash(&Pix { w: 9, h: 9, d: [90, 90, 90, 255].repeat(81) }).1, WHITE); // no colour in it
        assert_eq!(wash(&Pix { w: 1, h: 1, d: vec![0, 0, 0, 255] }).0.w, 168);
        assert_eq!(calm("FRI 25 DEC"), "Fri 25 Dec");
        assert!(lum(deep(WHITE)) < 0.27 && deep(Color(0.1, 0.0, 0.2, 1.0)) == Color(0.1, 0.0, 0.2, 1.0) && deep(Color(0.0, 0.0, 0.0, 1.0)).0 == 0.0);
    }
}
