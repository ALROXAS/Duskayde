//! UPROAR: a red poster. A moon in a black burst over two cities, whose windows dance to whatever the PC plays. The scene for stage.rs, measured on a sheet of 1600 x 900.
use crate::{ember::air, gfx::*, ink::{one, round}, listen, skyline::{self, House}, stage::*, store::hex};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const H: f64 = 900.0;
const CX: f64 = 890.0;
const CY: f64 = 330.0;
pub const RED: Color = Color(0.878, 0.071, 0.133, 1.0);
pub const BLACK: Color = Color(0.043, 0.043, 0.047, 1.0);
pub const PAPER: Color = Color(0.965, 0.949, 0.918, 1.0);
fn clamp(v: f64) -> f64 { v.clamp(0.0, 1.0) }
/// A closed outline out of x, y, x, y ...
pub fn shape(l: &[f64]) -> Path { let mut v: Vec<[f32; 2]> = l.chunks_exact(2).map(|p| [p[0] as f32, p[1] as f32]).collect(); v.push(v[0]); Path { l: vec![v] } }
pub unsafe fn poly(p: &Pen, l: &[f64], c: Color, edge: Option<(Color, f32)>) { let f = shape(l); one(p, &f, c); if let Some((c, w)) = edge { p.line(&f.l[0], w, c) } }
pub unsafe fn star(p: &Pen, x: f64, y: f64, r: f64, n: usize, q: f64, a: f64, c: Color) {
    one(p, &shape(&(0..n * 2).flat_map(|i| { let (s, k) = (i as f64 * PI / n as f64 - FRAC_PI_2 + a).sin_cos(); let r = if i % 2 > 0 { r * q } else { r }; [x + r * k, y + r * s] }).collect::<Vec<_>>()), c)
}
/// Letters cut out of newspapers. Back comes how wide it is
#[allow(clippy::too_many_arguments)]
pub unsafe fn cut(p: &Pen, s: &str, x: f64, y: f64, z: f64, seed: u64, al: Al) -> f64 {
    const F: [&str; 5] = ["Impact|700", "Arial Black|700", "Georgia|700", "Impact|700", "Trebuchet MS|700"];
    const K: [(Color, Color); 4] = [(PAPER, BLACK), (BLACK, PAPER), (RED, PAPER), (PAPER, RED)];
    let mut d = Dice(seed);
    let (mut l, mut w) = (vec![], 0.0);
    let ar = crate::ar::of(s);
    let whole = ar.contains(crate::ar::is_arabic); // Arabic letters hold hands: a whole word is one piece, the first one on the right
    let bits: Vec<String> = if whole { ar.split(' ').rev().flat_map(|x| [x.to_string(), " ".into()]).take(ar.split(' ').count() * 2 - 1).collect() } else { ar.chars().map(String::from).collect() };
    for q in bits {
        if q == " " { l.push(None); w += z * if whole { 0.16 } else { 0.34 }; continue; }
        let f = if whole { "Segoe UI|700" } else { F[d.to(5.0, 0.0) as usize % 5] };
        let h = z * if whole { d.to(0.92, 0.82) } else { d.to(1.12, 0.86) };
        let g = p.g().width_in(f, &q, h as f32, false) as f64 + z * if whole { 0.5 } else { 0.2 };
        l.push(Some((q, f, h, g, if whole { d.to(0.05, -0.05) } else { d.to(0.13, -0.13) }, d.to(z * 0.07, -z * 0.07), K[d.to(4.0, 0.0) as usize % 4])));
        w += g + z * 0.03;
    }
    let mut x = match al { Al::L => x, Al::R => x - w, Al::C => x - w / 2.0 };
    for q in l {
        let Some((q, f, h, g, a, dy, k)) = q else { x += z * if whole { 0.16 } else { 0.34 }; continue };
        p.turned((x + g / 2.0) as f32, (y - z * 0.36 + dy) as f32, a as f32, || {
            let (a, b) = (g / 2.0, z * 0.62);
            p.fill(rect((4.0 - a) as f32, (5.0 - b) as f32, g as f32, b as f32 * 2.0), 0.0, rgb(0, 0, 0, 0.45));
            poly(p, &[-a - 2.0, -b + 3.0, a, -b - 2.0, a + 3.0, b, -a, b + 3.0], k.0, Some((BLACK, 1.5)));
            p.edged(f, &q, rect(-(g as f32), -(h as f32), g as f32 * 2.0, h as f32 * 2.0), h as f32, false, k.1, Al::C, 0.0, k.1);
        });
        x += g + z * 0.03;
    }
    w
}
/// 96 x 54 dots of the whole, for the colours that come out of it
pub fn tiny() -> Vec<u8> {
    dots(96, 54, |u, v| {
        let r = ((u - 0.556) * 1600.0).hypot(v * 900.0 - CY);
        (if r < 226.0 { [246.0, 242.0, 234.0] } else if r < 330.0 || v > 0.68 && v < 0.88 { [11.0, 11.0, 12.0] } else if v > 0.6 && v < 0.68 { [125.0, 10.0, 20.0] } else { [224.0, 18.0, 34.0] }, 1.0)
    }).d
}

const BACK: (f64, f64) = (560.0, -0.05);
const FRONT: (f64, f64) = (640.0, 0.045);
unsafe fn tilted(p: &Pen, (y, a): (f64, f64), f: impl FnOnce()) { p.turned(0.0, y as f32, a as f32, f) }
/// The city. Back come the houses with windows
unsafe fn town(p: &Pen, from: f64, to: f64) -> Vec<House> { skyline::paint(p, from, to, CX, BACK, FRONT) }
unsafe fn ground(p: &Pen, from: f64, to: f64) {
    let edge = |up: f64, rough: f64, seed: f64| { let mut l = skyline::torn(&[(from, 750.0 - up), (420.0, 714.0 - up), (700.0, 746.0 - up), (1120.0, 702.0 - up), (to, 754.0 - up)], rough, seed); l.extend([to, H, from, H]); l };
    poly(p, &edge(8.0, 9.0, 3.0), RED, None);
    poly(p, &edge(0.0, 13.0, 11.0), PAPER, None);
    poly(p, &edge(-22.0, 9.0, 27.0), BLACK, None);
    let n = ((to - from) / 13.0) as i32 + 2;
    for j in 0..11 { for i in 0..n { round(p, from + i as f64 * 13.0 + (j & 1) as f64 * 6.5, 792.0 + j as f64 * 10.5, j as f64 / 11.0 * 6.4, RED) } }
}
/// The moon in its burst; the pen stands in its middle. pic: yours in it
pub unsafe fn moon(p: &Pen, plain: bool, pic: Option<&Com>) {
    let mut d = Dice(61);
    one(p, &shape(&(0..44).flat_map(|i| { let r = if i % 2 > 0 { d.to(268.0, 250.0) } else { d.to(400.0, 300.0) }; let (s, c) = (i as f64 * TAU / 44.0).sin_cos(); [r * c, r * s] }).collect::<Vec<_>>()), BLACK);
    round(p, 0.0, 0.0, 226.0, PAPER);
    if let Some(b) = pic { return p.inside(&shape(&(0..90).flat_map(|i| { let (s, c) = (i as f64 / 90.0 * TAU).sin_cos(); [224.0 * c, 224.0 * s] }).collect::<Vec<_>>()).l, || p.image(b, rect(-200.0, -218.0, 400.0, 400.0), 1.0)); }
    if !plain { return; }
    let g = air();
    for i in -30..30 { for j in -30..30i32 {
        let (a, b) = (i as f64 * 13.0 + (j & 1) as f64 * 6.5, j as f64 * 11.5);
        if a.hypot(b) > 220.0 { continue; }
        let r = clamp((a * 0.7 + b * 0.8 + 90.0) / 230.0) * 7.6 + clamp(g.fbm(a * 0.012 + 5.0, b * 0.012 + 5.0, 5) - 0.52) * 20.0;
        if r > 0.7 { round(p, a, b, r.min(8.0), BLACK) }
    } }
}
pub unsafe fn face(p: &Pen, h: f64, m: f64, pic: bool) {
    for i in 0..60 { p.turned(0.0, 0.0, (i as f64 * TAU / 60.0) as f32, || { let c = if i as f64 <= m { RED } else { BLACK }; if i % 5 > 0 { p.fill(rect(-1.6, -214.0, 3.2, 11.0), 0.0, c) } else { p.fill(rect(-4.0, -216.0, 8.0, 17.0), 0.0, c) } }) }
    if pic { // your picture stays free: only the hour stands there
        let now = if h < 1.0 { 12 } else { h as usize };
        let (s, c) = (now as f64 / 12.0 * TAU - FRAC_PI_2).sin_cos();
        return p.turned((182.0 * c) as f32, (182.0 * s) as f32, 0.1, || { poly(p, &[-31.0, -29.0, 33.0, -33.0, 29.0, 30.0, -33.0, 27.0], RED, Some((BLACK, 3.0))); p.edged("Impact", &now.to_string(), rect(-60.0, -40.0, 120.0, 80.0), 50.0, false, PAPER, Al::C, 0.0, PAPER) });
    }
    let now = if h < 1.0 { 12 } else { h as usize };
    for i in 1..=12usize {
        let (s, c) = (i as f64 / 12.0 * TAU - FRAC_PI_2).sin_cos();
        p.turned((172.0 * c) as f32, (172.0 * s) as f32, [0.1, -0.12, 0.07, -0.06][i % 4], || {
            if i == now { poly(p, &[-31.0, -29.0, 33.0, -33.0, 29.0, 30.0, -33.0, 27.0], RED, Some((BLACK, 3.0))) }
            let c = if i == now { PAPER } else { BLACK };
            p.edged("Impact", &i.to_string(), rect(-60.0, -40.0, 120.0, 80.0), if i == now { 52.0 } else { 42.0 }, false, c, Al::C, 0.0, c);
        });
    }
    for (a, l, w, c, j) in [(h / 12.0, 112.0, 11.0, BLACK, 2.0), (m / 60.0, 166.0, 7.0, RED, -2.0)] {
        p.turned(0.0, 0.0, (a * TAU) as f32, || poly(p, &[-w, 26.0, w * 0.7, 30.0, w * 1.1, -l * 0.55, w * 2.1, -l * 0.6, j, -l, -w * 2.0, -l * 0.62, -w * 0.9, -l * 0.56], c, Some((PAPER, 3.0))));
    }
    round(p, 0.0, 0.0, 15.0, BLACK);
}
/// Any picture in three colours, printed in dots
unsafe fn picture(g: &Gfx, f: &std::path::Path) -> Option<Com> { printed(g, crate::tone::figure(&pixels(f, 700, 700)?, 1.0)) }
pub unsafe fn printed(g: &Gfx, (l, a, z): (Vec<f32>, Vec<bool>, usize)) -> Option<Com> {
    let k = 900.0 / z as f64;
    let at = |x: f64, y: f64| { let q = ((y / k).clamp(0.0, z as f64 - 1.0) as usize) * z + (x / k).clamp(0.0, z as f64 - 1.0) as usize; if a[q] { l[q] as f64 } else { -1.0 } };
    let base = g.bitmap(&dots(900, 900, |u, v| {
        let l = at(u * 900.0, v * 900.0);
        (if (0.0..0.17).contains(&l) { [11.0, 11.0, 12.0] } else if (0.17..0.43).contains(&l) { [224.0, 18.0, 34.0] } else { [246.0, 242.0, 234.0] }, if (u - 0.5).hypot(v - 0.5) > 0.5 { 0.0 } else { 1.0 })
    }))?;
    g.still(900, 900, 1.0, |p| {
        p.image(&base, rect(0.0, 0.0, 900.0, 900.0), 1.0);
        let g = 9.5;
        for j in 0..112i32 { for i in 0..96 {
            let (a, b) = (i as f64 * g + (j & 1) as f64 * g / 2.0, j as f64 * g * 0.87);
            if (a - 450.0).hypot(b - 450.0) > 446.0 { continue; }
            let l = at(a, b);
            if l < 0.0 { continue; }
            let r = if l < 0.43 { clamp((0.45 - l) / 0.3) * g * 0.62 } else { clamp((0.8 - l) / 0.4) * g * 0.34 };
            if r > 0.6 { round(p, a, b, r, BLACK) }
        } }
        for j in 2..z - 2 { for i in 2..z - 2 { let q = j * z + i; if a[q] && (!a[q - 2] || !a[q + 2] || !a[q - z * 2]) { p.fill(rect((i as f64 * k - 1.0) as f32, (j as f64 * k - 1.0) as f32, 4.0, 4.0), 0.0, BLACK) } } }
    })
}

// ---------------------------------------------------------------- the scene
struct Lit { y: f64, high: f64, w: f64, white: Visual, red: Visual, band: usize, up: f64, now: [i32; 2] }
struct Job { v: Visual, words: Vec<Visual>, stars: Vec<Visual>, p: f64 }
pub struct Uproar { k: f64, from: f64, wide: f64, rays: Vec<Visual>, ro: f64, dots: Visual, moon: Visual, hands: Visual, pin: Visual, made: String, key: String, lights: Vec<Lit>, over: Visual, job: Option<Job>, done: usize, first: bool, fresh: bool, marks: crate::marks::Marks }
const RAY: f64 = 125.0 / 1500.0;
impl Uproar {
    pub unsafe fn new(g: &Gfx, root: &Visual, w: f32, h: f32, look: &Look, tasks: &[bool]) -> Uproar {
        let k = h as f64 / H;
        let wide = w as f64 / k;
        let from = 800.0 - wide / 2.0;
        let to = from + wide;
        let u = k as f32;
        let v = || { let v = g.visual(); root.add(&v); v };
        let red = v();
        red.show(&g.sheet(w, h, 1.0, |p| p.fill(rect(0.0, 0.0, w, h), 0.0, RED)));
        // one ray, eighteen times
        let far = (CX - from).max(to - CX).hypot(H - CY) + 20.0;
        let ray = g.sheet(far as f32, (far * RAY * 2.0 + 4.0) as f32, u, |p| { let m = far * RAY + 2.0; poly(p, &[0.0, m, far, 2.0, far, m * 2.0 - 2.0], hex(0xB00A18), None) });
        let rays = (0..18).map(|_| { let r = v(); r.show(&ray); r }).collect();
        let dots = v();
        g.paint(&dots, wide as f32 + 30.0, 270.0, u, |p| for j in 0..20i32 { for i in 0..(wide / 22.0) as i32 + 3 { round(p, i as f64 * 22.0 + (j & 1) as f64 * 11.0 - 6.0, j as f64 * 13.0, (1.0 - j as f64 / 20.0) * 8.0, rgb(11, 11, 12, 0.28)) } });
        let (moon, hands, pin) = (v(), v(), v());
        g.paint(&pin, 24.0, 24.0, u, |p| star(p, 12.0, 12.0, 11.0, 5, 0.45, 0.0, PAPER));
        let houses = v();
        let mut l = vec![];
        g.paint(&houses, wide as f32, H as f32, u, |p| p.shift(-from as f32, || l = town(p, from, to)));
        let lights = l.into_iter().enumerate().map(|(i, h)| {
            let high = 200.0 - h.top + 14.0;
            let one = |c: Color| { let s = v(); s.show(&g.sheet(h.w as f32 + 8.0, high as f32, u, |p| for (a, b, z, w, t) in &h.l { if *z > 0.16 { p.fill(rect((a - h.x) as f32, (b - h.top + 1.0) as f32, *w as f32, *t as f32), 0.0, c) } })); s };
            let (white, red) = (one(PAPER), one(RED));
            let (s, c) = FRONT.1.sin_cos();
            let (x, y) = (h.x, h.top - 1.0);
            for q in [&white, &red] { q.clip(rect(0.0, 0.0, 0.0, 0.0)); q.matrix([c as f32, s as f32, -s as f32, c as f32, ((c * x - s * y - from) * k) as f32, ((FRONT.0 + s * x + c * y) * k) as f32]) }
            Lit { y: h.top, high, w: h.w + 8.0, white, red, band: i * 7 % listen::BANDS, up: 0.0, now: [-1; 2] }
        }).collect();
        let low = v();
        g.paint(&low, wide as f32, 210.0, u, |p| p.by([1.0, 0.0, 0.0, 1.0, -from as f32, -690.0], || ground(p, from, to)));
        low.at(0.0, 690.0 * u);
        let marks = crate::marks::Marks::new(g, root, k, from, 4);
        let over = v();
        let mut e = Uproar { k, from, wide, rays, ro: 0.0, dots, moon, hands, pin, made: "-".into(), key: String::new(), lights, over, job: None, done: 0, first: true, fresh: true, marks };
        e.turn(g, look, tasks);
        e.step(g, 40.0, 0.0, look);
        e
    }
    unsafe fn cheer(&mut self, g: &Gfx, all: bool) {
        self.end();
        let u = self.k as f32;
        let (a, b) = (self.from, self.from + self.wide);
        let v = g.visual();
        self.over.add(&v);
        let kid = || { let q = g.visual(); v.add(&q); q };
        g.paint(&v, self.wide as f32, 470.0, u, |p| p.by([1.0, 0.0, 0.0, 1.0, -a as f32, -190.0], || {
            poly(p, &[a, 300.0, b, 200.0, b, 560.0, a, 650.0], PAPER, None);
            poly(p, &[a, 322.0, b, 224.0, b, 538.0, a, 626.0], BLACK, None);
        }));
        v.at(0.0, 190.0 * u);
        let one = g.sheet(72.0, 72.0, u, |p| star(p, 36.0, 36.0, 34.0, 5, 0.45, 0.0, RED));
        let stars = (0..9).map(|_| { let q = kid(); q.show(&one); q }).collect();
        let words = (0..3).map(|i| { let q = kid(); g.paint(&q, 1500.0, 420.0, u, |p| p.turned(750.0, 210.0, -0.06, || { cut(p, if all { "ALL CLEAR!" } else { "JOB DONE!" }, 0.0, 20.0, if all { 200.0 } else { 170.0 }, 72 + i, Al::C); })); q }).collect();
        self.job = Some(Job { v, words, stars, p: 0.0 });
    }
    unsafe fn end(&mut self) { if let Some(j) = self.job.take() { self.over.remove(&j.v) } }
}
impl Scene for Uproar {
    /// on: the lights dance, the rays turn, JOB DONE. ring: 1 the time in the moon, 2 your picture
    unsafe fn turn(&mut self, g: &Gfx, look: &Look, tasks: &[bool]) {
        self.marks.turn(g, look.on[5], look.moves, tasks);
        let made = format!("{} {}", look.ring, look.pic);
        if self.made != made {
            self.made = made;
            let pic = if look.ring == 2 && !look.pic.is_empty() { picture(g, std::path::Path::new(&look.pic)) } else { None };
            g.paint(&self.moon, 820.0, 820.0, self.k as f32, |p| p.turned(410.0, 410.0, 0.0, || moon(p, look.ring != 1, pic.as_ref())));
            self.moon.at(((CX - 410.0 - self.from) * self.k) as f32, ((CY - 410.0) * self.k) as f32);
        }
        self.key.clear();
        if look.ring != 1 { for v in [&self.hands, &self.pin] { v.at(-9000.0, 0.0) } self.pin.matrix([1.0, 0.0, 0.0, 1.0, -9000.0, 0.0]) }
        let done = tasks.iter().filter(|x| **x).count();
        if done > self.done && !self.first && look.on[2] && look.moves { self.cheer(g, done == tasks.len()) }
        self.done = done;
        self.first = false;
        self.fresh = true;
    }
    unsafe fn step(&mut self, g: &Gfx, t: f64, dt: f32, look: &Look) {
        let (still, dt, k) = (!look.moves, dt as f64, self.k);
        self.marks.step(if still { 40.0 } else { t }, dt, still);
        let x = |x: f64| ((x - self.from) * k) as f32;
        if look.ring == 1 {
            let (h, m, s) = clock();
            let key = format!("{h:.0} {} {}", m as u32, s as u32 / 15);
            if self.key != key {
                self.key = key;
                g.paint(&self.hands, 460.0, 460.0, k as f32, |p| p.turned(230.0, 230.0, 0.0, || face(p, h, m, false)));
                self.hands.at(x(CX - 230.0), ((CY - 230.0) * k) as f32);
            }
            lay(&self.pin, (12.0 * k, 12.0 * k), if still { 0.0 } else { t * 0.8 }, 1.0, 1.0, x(CX) as f64, CY * k);
        }
        if still && !self.fresh { return; }
        if look.on[1] && !still { self.ro = (self.ro + dt * (0.04 + crate::ember::load() * 0.28)) % TAU }
        if self.fresh || look.on[1] {
            let m = (0.0, (self.ray_mid() + 2.0) * k);
            for (i, v) in self.rays.iter().enumerate() { lay(v, m, self.ro + i as f64 * TAU / 18.0, 1.0, 1.0, x(CX) as f64, CY * k) }
        }
        self.dots.at(((if still { 0.0 } else { t * 16.0 % 22.0 } - 22.0) * k) as f32, 0.0);
        self.fresh = false;
        // the windows: as many floors as it is loud
        let loud = if look.on[0] && !still { listen::bands() } else { [0.0; listen::BANDS] };
        let any = loud.iter().any(|v| *v > 0.0);
        for (i, h) in self.lights.iter_mut().enumerate() {
            // quiet: only a few are awake
            let calm = 0.10 + 0.12 * air().at(t * 0.25 + i as f64 * 5.3, i as f64);
            let want = if !look.on[0] { -1.0 } else if still || !any { calm } else { (loud[h.band] as f64 * 0.8 + loud[(h.band + 1) % listen::BANDS] as f64 * 0.2).max(calm * 0.6) };
            h.up += (want - h.up) * (1.0 - (-dt * if want > h.up { 22.0 } else { 6.0 }).exp()).max(if still { 1.0 } else { 0.0 });
            // row 0 is the highest; one floor every 23
            let floor = |l: f64| (((1.0 - l) * 330.0 - 190.0 - h.y) / 23.0).ceil().max(0.0) as i32;
            let now = [floor(h.up), floor(h.up - 0.13).min((h.high / 23.0) as i32 + 1)];
            if now == h.now { continue; }
            h.now = now;
            let y = |n: i32| (n as f64 * 23.0 * k) as f32;
            let w = (h.w * k) as f32;
            h.red.clip(Rect { l: 0.0, t: y(now[0]), r: w, b: y(now[1].max(now[0])) });
            h.white.clip(Rect { l: 0.0, t: y(now[1]), r: w, b: (h.high * k) as f32 });
        }
        if let Some(j) = &mut self.job {
            j.p += dt / 1.8;
            let (p, w) = (j.p, self.wide * k);
            let (a, b) = (if p > 0.75 { w * (p - 0.75) / 0.25 } else { 0.0 }, if p < 0.2 { w * p / 0.2 } else { w });
            j.v.clip(Rect { l: a as f32, t: 0.0, r: b.max(a) as f32, b: (470.0 * k) as f32 });
            for (i, s) in j.stars.iter().enumerate() {
                let n = i as f64;
                lay(s, (36.0 * k, 36.0 * k), p * 3.0 + n, 1.0, 1.0, (n * self.wide / 8.0 + p * 500.0) % self.wide * k, (430.0 + if i % 2 > 0 { 96.0 } else { -96.0 } - n * 8.0 - 190.0) * k);
            }
            let n = (p * 8.0) as usize % 3;
            for (i, q) in j.words.iter().enumerate() { q.at(if i == n { x(50.0) } else { -9000.0 }, ((470.0 - 210.0 - 190.0) * k) as f32) }
            if p >= 1.0 { self.end() }
        }
    }
}
impl Uproar { fn ray_mid(&self) -> f64 { let to = self.from + self.wide; ((CX - self.from).max(to - CX).hypot(H - CY) + 20.0) * RAY } }
/// The small picture of it
pub unsafe fn card(g: &Gfx) -> Option<Com> {
    g.still(720, 405, 0.45, |p| {
        p.fill(rect(0.0, 0.0, 1600.0, 900.0), 0.0, RED);
        for i in 0..18 { p.turned(CX as f32, CY as f32, (i as f64 * TAU / 18.0) as f32, || poly(p, &[0.0, 0.0, 1500.0, -125.0, 1500.0, 125.0], hex(0xB00A18), None)) }
        p.turned(CX as f32, CY as f32, 0.0, || moon(p, true, None));
        let l = town(p, 0.0, 1600.0);
        tilted(p, FRONT, || for (i, h) in l.iter().enumerate() { let up = 0.2 + 0.6 * air().at(i as f64 * 5.3, i as f64); for (a, b, z, w, t) in &h.l { let r = 1.0 - (b + 190.0) / 330.0; if r < up && *z > 0.16 { p.fill(rect(*a as f32, *b as f32, *w as f32, *t as f32), 0.0, if r > up - 0.13 { RED } else { PAPER }) } } });
        ground(p, 0.0, 1600.0);
    })
}
