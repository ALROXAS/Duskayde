//! THEMES IN MY COLOURS: a theme painted in red comes out blue when blue is your colour. Only what has the main colour of the theme changes, in all its shades; black, white, paper and
//! the other colours stay as they are. It sits in the pen (gfx.rs), so no drawing has to know of it.
use crate::{gfx::{Color, Gfx}, store::{hex, Store, Theme}};
use std::sync::Mutex;

/// The colour each theme is painted in, and the colours of the settings that come with it: with those it is as painted
const OWN: [(u32, &str); 8] = [(0, ""), (0xE0586A, "-"), (0xF0832E, "Ember"), (0xD2392E, "Ink"), (0x4A6CE0, "Stained"), (0xE01222, "Uproar"), (0x8C6BE0, "Galaxy"), (0xC2475F, "Afterglow")];
/// Your colours now; None = everything as painted
static MINE: Mutex<[Mine; 4]> = Mutex::new([const { None }; 4]);
/// Name, the two colours, all of it: a taskbar with a colour of its own is that colour, also where the theme has a second one
type Mine = Option<(String, [Color; 2], bool)>;
/// Whose colours: the background, the panel, the clock and the boxes, the taskbar
pub const WALL: usize = 0;
pub const PANEL: usize = 1;
pub const BOXES: usize = 2;
pub const BAR: usize = 3;

/// How to come from the colour of the theme to yours
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tint { hue: f32, by: f32, own: f32, much: f32, light: f32, keep: [Color; 2], all: bool }

fn lin(v: f32) -> f32 { if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
fn gam(v: f32) -> f32 { if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } }
/// How light, how strong, which colour (radians): as the eye sees them (OKLCh)
pub fn lch(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let l = (0.4122215 * r + 0.5363325 * g + 0.0514460 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.1073970 * b).cbrt();
    let s = (0.0883025 * r + 0.2817188 * g + 0.6299787 * b).cbrt();
    let (a, q) = (1.9779985 * l - 2.4285922 * m + 0.4505937 * s, 0.0259040 * l + 0.7827718 * m - 0.8086758 * s);
    (0.2104543 * l + 0.7936178 * m - 0.0040720 * s, a.hypot(q), q.atan2(a))
}
pub fn rgb(l: f32, c: f32, h: f32) -> [f32; 3] {
    let l = l.clamp(0.0, 1.0);
    let at = |c: f32| {
        let (a, b) = (c * h.cos(), c * h.sin());
        let (x, y, z) = ((l + 0.3963378 * a + 0.2158038 * b).powi(3), (l - 0.1055613 * a - 0.0638542 * b).powi(3), (l - 0.0894842 * a - 1.2914855 * b).powi(3));
        [4.0767416 * x - 3.3077116 * y + 0.2309699 * z, -1.2684380 * x + 2.6097574 * y - 0.3413194 * z, -0.0041961 * x - 0.7034186 * y + 1.7076147 * z]
    };
    let fits = |v: &[f32; 3]| v.iter().all(|x| (-0.002..=1.002).contains(x));
    let mut v = at(c);
    if !fits(&v) { // as strong as a screen can show it at this light
        let (mut a, mut b) = (0.0, c);
        for _ in 0..9 { let m = (a + b) / 2.0; if fits(&at(m)) { a = m } else { b = m } }
        v = at(a);
    }
    v.map(|x| gam(x.clamp(0.0, 1.0)))
}
fn turn(a: f32) -> f32 { use std::f32::consts::{PI, TAU}; (a + PI).rem_euclid(TAU) - PI }
impl Tint {
    fn new(own: Color, to: [Color; 2]) -> Tint {
        let (a, b) = (lch(own.0, own.1, own.2), lch(to[0].0, to[0].1, to[0].2));
        Tint { hue: a.2, by: turn(b.2 - a.2), own: a.1, much: (b.1 / a.1).min(1.5), light: (b.0 / a.0).clamp(0.72, 1.32), keep: to, all: false }
    }
    pub fn of(&self, r: f32, g: f32, b: f32) -> [f32; 3] {
        if self.keep.iter().any(|k| (k.0 - r).abs() + (k.1 - g).abs() + (k.2 - b).abs() < 0.004) { return [r, g, b]; } // it is yours already
        let (l, c, h) = lch(r, g, b);
        if c < 0.004 { return [r, g, b]; }
        // near to the colour of the theme: all the way; on the other side of the wheel: not at all
        let far = turn(h - self.hue).abs().to_degrees();
        let w = if self.all { 1.0 } else { 1.0 - ((far - 62.0) / 46.0).clamp(0.0, 1.0) };
        if w <= 0.0 { return [r, g, b]; }
        let full = (c / self.own).min(1.0);
        rgb(l * (1.0 + (self.light - 1.0) * full * w), c * (1.0 + (self.much - 1.0) * w), if self.all { self.hue + self.by + turn(h - self.hue).clamp(-1.0, 1.0) * 0.15 } else { h + self.by * w })
    }
    pub fn color(&self, c: Color) -> Color { let v = self.of(c.0, c.1, c.2); Color(v[0], v[1], v[2], c.3) }
    /// A whole picture: a table of 33 steps each way and what lies between them. Blue, green, red, how solid (already in them)
    pub fn dots(&self, d: &[u8]) -> Vec<u8> {
        const N: usize = 33;
        let t: Vec<[f32; 3]> = (0..N * N * N).map(|i| self.of((i / N / N) as f32 / 32.0, (i / N % N) as f32 / 32.0, (i % N) as f32 / 32.0)).collect();
        let one = |q: &[u8], o: &mut [u8]| {
            let a = q[3] as f32;
            let k = if q[3] == 0 { 1.0 / 255.0 } else { 1.0 / a }; // 0 = pure light: its colours stand by themselves
            let v = [q[2], q[1], q[0]].map(|x| (x as f32 * k).min(1.0) * 32.0);
            let i = v.map(|x| (x as usize).min(31));
            let f = [v[0] - i[0] as f32, v[1] - i[1] as f32, v[2] - i[2] as f32];
            let mut s = [0f32; 3];
            for n in 0..8 {
                let w = (0..3).map(|j| if n >> j & 1 > 0 { f[j] } else { 1.0 - f[j] }).product::<f32>();
                if w == 0.0 { continue; }
                let c = &t[((i[0] + (n & 1)) * N + i[1] + (n >> 1 & 1)) * N + i[2] + (n >> 2)];
                for j in 0..3 { s[j] += c[j] * w }
            }
            let z = if q[3] == 0 { 255.0 } else { a };
            o.copy_from_slice(&[(s[2] * z + 0.5) as u8, (s[1] * z + 0.5) as u8, (s[0] * z + 0.5) as u8, q[3]]);
        };
        let mut o = vec![0u8; d.len()];
        let n = if d.len() < 200_000 { 1 } else { 4 };
        let part = (d.len() / 4).div_ceil(n) * 4;
        let work = |a: &[u8], b: &mut [u8]| for (q, o) in a.chunks_exact(4).zip(b.chunks_exact_mut(4)) { if q == [0, 0, 0, 0] { continue; } one(q, o) };
        if n == 1 || part == 0 { work(d, &mut o) } else { std::thread::scope(|s| for (a, b) in d.chunks(part).zip(o.chunks_mut(part)) { s.spawn(|| work(a, b)); }) }
        o
    }
}
/// What the settings say. Back: is it another colour than before
pub fn set(s: &Store, panel: Theme, clock: Theme, bar: Theme) -> bool {
    let of = |key: &str, wall: &str, t: Theme| {
        let from = !wall.is_empty() && s.on(wall);
        let name = if from { "-" } else if !s.text(key).is_empty() { s.text(key) } else { s.theme_name() };
        (s.on("tint") && (from || !s.text(key).is_empty() || !s.text("theme").is_empty())).then(|| (name.to_string(), [t.red, t.steel], key == "pc_bar" && (from || !s.text(key).is_empty())))
    };
    let new = [of("pc_wall", "", crate::paint::own(s, "pc_wall").unwrap_or_else(|| s.theme())), of("pc_panel", "au_panel", panel), of("pc_clock", "au_clock", clock), of("pc_bar", "bar_auto", bar)];
    let mut m = MINE.lock().unwrap();
    if *m == new { return false; }
    *m = new;
    drop(m);
    LAKE.store(mark(1, WALL), std::sync::atomic::Ordering::Relaxed);
    true
}
/// What a theme needs to come out in your colours; None = nothing, it is as painted
pub fn of(suit: usize, place: usize) -> Option<Tint> {
    let (mut own, name) = OWN[suit];
    if suit == crate::dusk::SUIT { if place != WALL && crate::dusk::is_live(place) { return None; } own = crate::afterglow::MOODS[if place == WALL { MOOD.load(std::sync::atomic::Ordering::Relaxed) } else { 0 }][1] } // it has those of the background already
    let m = MINE.lock().unwrap();
    let (n, c, all) = m[place].as_ref()?;
    (own != 0 && (n != name || name == "-")).then(|| Tint { all: *all, ..Tint::new(hex(own), *c) })
}
/// Until this is dropped, all that is drawn is of this theme, in your colours. DUSKAYDE and the boxes of PIXEL take your colours by themselves
pub struct On(*const Gfx, Option<Tint>);
impl Drop for On { fn drop(&mut self) { unsafe { (*self.0).tint.set(self.1) } } }
pub fn on(g: &Gfx, suit: usize, place: usize) -> On { On(g, g.tint.replace(if suit > 1 { of(suit, place) } else { None })) }
/// One dot of the lake of PIXEL (few colours, asked for very often)
pub fn dot(c: (u8, u8, u8)) -> (u8, u8, u8) {
    use std::{cell::RefCell, collections::HashMap};
    thread_local! { static KNOWN: RefCell<(u32, Option<Tint>, HashMap<(u8, u8, u8), (u8, u8, u8)>)> = RefCell::new((0, None, HashMap::new())); }
    let now = LAKE.load(std::sync::atomic::Ordering::Relaxed);
    if now == 0 { return c; }
    KNOWN.with(|k| {
        let mut k = k.borrow_mut();
        if k.0 != now { *k = (now, of(1, WALL), HashMap::new()) }
        let Some(t) = k.1 else { return c };
        if k.2.len() > 60_000 { k.2.clear() }
        *k.2.entry(c).or_insert_with(|| { let v = t.of(c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0).map(|x| (x * 255.0 + 0.5) as u8); (v[0], v[1], v[2]) })
    })
}
/// Which of its moods AFTERGLOW has
pub static MOOD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static LAKE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Something short that changes when the colours of this theme do
pub fn mark(suit: usize, place: usize) -> u32 { if suit == crate::dusk::SUIT && place != WALL { let n = crate::dusk::turn(place); if n > 0 { return n; } } of(suit, place).map_or(0, |t| { let c = t.keep[0]; 1 << 24 | ((c.0 * 255.0) as u32) << 16 | ((c.1 * 255.0) as u32) << 8 | (c.2 * 255.0) as u32 }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        for c in [0xE01222u32, 0x4A6CE0, 0xFFFFFF, 0x000000, 0x1C1013, 0xFFC857, 0x63E6BE] { let q = hex(c); let (l, k, h) = lch(q.0, q.1, q.2); let v = rgb(l, k, h); assert!((v[0] - q.0).abs() + (v[1] - q.1).abs() + (v[2] - q.2).abs() < 0.02, "{c:x} {v:?}") }
    }
    #[test]
    fn red_becomes_yours_and_the_rest_stays() {
        let blue = [hex(0x2E7BEF), hex(0x22D3EE)];
        let t = Tint::new(hex(0xE01222), blue);
        let v = t.of(0.878, 0.071, 0.133);
        assert!((v[0] - blue[0].0).abs() + (v[1] - blue[0].1).abs() + (v[2] - blue[0].2).abs() < 0.12, "{v:?}");
        for c in [0xF6F2EAu32, 0x0B0B0C, 0x29292C, 0x5FE08A] { let q = hex(c); let v = t.of(q.0, q.1, q.2); assert!((v[0] - q.0).abs() + (v[1] - q.1).abs() + (v[2] - q.2).abs() < 0.10, "{c:x} {v:?}") }
        let d = t.of(0.49, 0.04, 0.08); // a dark red: a dark blue
        assert!(d[2] > d[0] * 1.6 && d[2] < 0.75, "{d:?}");
        assert_eq!(t.of(blue[1].0, blue[1].1, blue[1].2), [blue[1].0, blue[1].1, blue[1].2]);
    }
    #[test]
    fn a_taskbar_in_one_colour() {
        let green = hex(0x39FF88);
        let want = lch(green.0, green.1, green.2).2;
        for (own, l) in [(0xF0832E, [0xD9822B, 0xF3C46A]), (0x8C6BE0, [0x78B4FF, 0xFFD6B4])] {
            let t = Tint { all: true, ..Tint::new(hex(own), [green, hex(0xB4FF39)]) };
            for c in l { let q = hex(c); let v = t.of(q.0, q.1, q.2); assert!(turn(lch(v[0], v[1], v[2]).2 - want).abs() < 0.35, "{c:x} {v:?}") }
        }
    }
    #[test]
    fn a_picture_as_the_pen_does_it() {
        let t = Tint::new(hex(0xF0832E), [hex(0x10B981), hex(0xFBBF24)]);
        let d: Vec<u8> = (0..4000u32).flat_map(|i| { let a = (i * 37 % 256) as u8; let p = |x: u32| ((x % 256) * a as u32 / 255) as u8; [p(i * 13), p(i * 7), p(i * 29), a] }).collect();
        let o = t.dots(&d);
        for (q, r) in d.chunks_exact(4).zip(o.chunks_exact(4)).filter(|x| x.0[3] > 200) {
            let a = q[3] as f32;
            let v = t.of(q[2] as f32 / a, q[1] as f32 / a, q[0] as f32 / a);
            assert_eq!(q[3], r[3]);
            for j in 0..3 { assert!((v[j] * a - r[2 - j] as f32).abs() < 26.0, "{q:?} {r:?} {v:?}") }
        }
    }
}
