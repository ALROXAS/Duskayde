//! THE RECORD: what plays right now lies on a turntable, its cover in the middle. A click on it stops and goes on, the arm shows how far
//! the song is and can be put anywhere else. The graphics card turns it by itself, so it costs next to nothing.
use super::*;
use crate::media::{self, Do, Song};
use std::f32::consts::TAU;

// all for a box 300 wide
pub const HIGH: i32 = 276;
/// How far all of it lies from the corner of its box, and how high the box is: every look has an edge of its own
pub fn room(look: u8) -> (f32, f32, i32) { match look { EMBER => (15.0, 8.0, HIGH + 18), INK => (25.0, 14.0, HIGH + 32), PANE => (20.0, 24.0, HIGH + 34), SHARD => (20.0, 20.0, HIGH + 38), ORBIT | DUSK => (20.0, 5.0, HIGH + 12), _ => (0.0, 0.0, HIGH) } }
const CX: f32 = 118.0;
const CY: f32 = 112.0;
const R: f32 = 86.0;
const LABEL: f32 = 41.0; // the cover in the middle
const PX: f32 = 254.0; // where the arm is fixed
const PY: f32 = 44.0;
const ARM: f32 = 146.0;
const LINE: (f32, f32, f32) = (24.0, 276.0, 256.0); // how far it is: from, to, y
const DOT: f32 = 300.0 / 138.0; // one dot of PIXEL
const SPEED: f32 = 100.0; // degrees in a second

/// The colours of what lies in a box: those of the look on the desktop
#[derive(Clone, Copy)]
pub struct Skin { pub low: Color, pub line: Color, pub main: Color, pub text: Color, pub dim: Color }
pub fn skin(s: &Store, t: &Theme, look: u8) -> Skin {
    let of = |low, line, main, text, dim| Skin { low: hex(low), line: hex(line), main: hex(main), text: hex(text), dim: hex(dim) };
    match look {
        EMBER => of(0x0B0806, 0x9C7638, 0xE8B45C, 0xF1E4C8, 0xA08D6C),
        INK if s.text("in_mode") == "night" => of(0x12141C, 0x8E8873, 0xE0483A, 0xEDE6D6, 0xA39D8E),
        INK => of(0x221C1C, 0x3A3232, 0xB92B22, 0x221C1C, 0x6E6358),
        PANE => of(0x0B103A, 0xDFE6FF, 0xFFC857, 0xF3F5FF, 0xAFBAE8),
        SHARD => of(0x0A0A0B, 0xF4F1EA, 0xF0202E, 0xF4F1EA, 0xA5A5AA),
        DUSK => { let c = crate::dusk::pal(); Skin { low: c.t, line: c.b, main: c.a, text: hex(0xFFFFFF), dim: hex(0xFFFFFF).a(0.64) } }
        ORBIT => of(0x070914, 0xC9B7C4, 0xFFC9A0, 0xF2F3FF, 0x9FA8D8),
        _ => Skin { low: t.bg, line: t.steel, main: t.red, text: t.text, dim: t.dim },
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone { Record, Arm, Line, Back, Next }

/// The arm lies this far from the line to the middle, when so much of the song is over (0 - 1). None = beside the record
fn lies(part: Option<f32>) -> f32 {
    let (dx, dy) = (CX - PX, CY - PY);
    let d = dx.hypot(dy);
    let by = match part { Some(p) => { let r = R * (0.93 - 0.36 * p.clamp(0.0, 1.0)); ((d * d + ARM * ARM - r * r) / (2.0 * d * ARM)).clamp(-1.0, 1.0).acos() } None => 0.86 };
    dy.atan2(dx) - by
}
/// And back: how much of the song that is
fn part_at(x: f32, y: f32) -> f32 {
    let a = (y - PY).atan2(x - PX);
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..20 { let m = (lo + hi) / 2.0; if lies(Some(m)) < a { lo = m } else { hi = m } }
    (lo + hi) / 2.0
}
fn part(m: &Song) -> Option<f32> { (m.long > 0.0).then(|| (m.at / m.long) as f32) }
/// What lies there, in the measure of the box
pub fn zone(x: f32, y: f32) -> Option<Zone> {
    if !(0.0..300.0).contains(&x) { return None; }
    let m = media::now()?;
    if y >= LINE.2 - 9.0 && y < LINE.2 + 10.0 && x >= LINE.0 - 4.0 && x < LINE.1 + 4.0 && m.long > 0.0 { return Some(Zone::Line); }
    if (222.0..252.0).contains(&y) { if (184.0..214.0).contains(&x) { return Some(Zone::Back) } if (214.0..246.0).contains(&x) { return Some(Zone::Record) } if (246.0..280.0).contains(&x) { return Some(Zone::Next) } }
    if let Some(p) = part(&m) { // the outer half of the arm
        let a = lies(Some(p));
        let (dx, dy) = (x - PX, y - PY);
        let (along, off) = (dx * a.cos() + dy * a.sin(), (dy * a.cos() - dx * a.sin()).abs());
        if (ARM * 0.45..ARM + 16.0).contains(&along) && off < 11.0 { return Some(Zone::Arm) }
    }
    ((x - CX).hypot(y - CY) < R).then_some(Zone::Record)
}
fn time(s: f64) -> String { format!("{}:{:02}", s as i64 / 60, s as i64 % 60) }
/// Changes when the words, the line or the button do
pub fn key(m: &Option<Song>, held: Option<f32>) -> String { m.as_ref().map_or("-".into(), |m| format!("{}|{}|{}|{}|{:.1}|{held:?}", m.title, m.by, m.plays, m.at as i64, m.long)) }
/// Everything that stands still: the plate, the words, the buttons, how far it is
pub unsafe fn face(p: &Pen, k: &Skin, m: &Option<Song>, held: Option<f32>, look: u8) {
    let (ox, oy, _) = room(look);
    let rect = |x: f32, y: f32, w: f32, h: f32| crate::gfx::rect(x + ox, y + oy, w, h);
    p.fill(rect(CX - R - 5.0, CY - R - 5.0, (R + 5.0) * 2.0, (R + 5.0) * 2.0), R + 5.0, Color(0.0, 0.0, 0.0, 0.22));
    p.stroke(rect(CX - R - 5.0, CY - R - 5.0, (R + 5.0) * 2.0, (R + 5.0) * 2.0), R + 5.0, k.line.a(0.45), 1.2);
    let up = |s: &str| if look == SHARD { s.to_uppercase() } else { s.to_string() };
    let al = |s: &str| if soft::arabic(s) { Al::R } else { Al::L };
    let Some(m) = m else {
        p.text(&up("Nothing plays"), rect(24.0, 206.0, 252.0, 22.0), 15.0, look != SHARD, k.text, Al::L);
        return p.text(&up("Start audio or a video"), rect(24.0, 228.0, 252.0, 20.0), 13.0, false, k.dim, Al::L);
    };
    let (title, by) = (up(&m.title), up(&m.by));
    p.text(&crate::ar::raw(&title), rect(24.0, 203.0, 252.0, 22.0), 15.0, look != SHARD, k.text, al(&title));
    p.text(&crate::ar::raw(&by), rect(24.0, 226.0, 156.0, 20.0), 13.0, false, k.dim, al(&by));
    for (x, g, z) in [(186.0, '\u{E892}', 13.0), (217.0, if m.plays { '\u{E769}' } else { '\u{E768}' }, 17.0), (249.0, '\u{E893}', 13.0)] { p.icon(g, rect(x, 224.0, 26.0, 26.0), z, if z > 14.0 { k.main } else { k.text }) }
    let Some(f) = held.or(part(m)) else { return };
    p.text(&time(f as f64 * m.long), rect(222.0, 180.0, 56.0, 18.0), 12.5, false, k.dim, Al::R);
    let w = LINE.1 - LINE.0;
    p.fill(rect(LINE.0, LINE.2 - 1.5, w, 3.0), 1.5, k.dim.a(0.3));
    p.gradient(rect(LINE.0, LINE.2 - 1.5, (w * f).max(3.0), 3.0), 1.5, (LINE.0 + ox, 0.0), (LINE.1 + ox, 0.0), &[(0.0, k.line), (1.0, k.main)]);
}
/// The same out of dots
pub unsafe fn face_dots(q: &Dots<'_, '_>, k: &Skin, m: &Option<Song>, held: Option<f32>) {
    let at = |v: f32| (v / DOT).round() as i32;
    let Some(m) = m else { q.text("Nothing plays", at(24.0), 96, 1, k.text); return q.text("Start audio", at(24.0), 108, 1, k.dim) };
    q.any(&m.title, at(24.0), 95, at(252.0), k.text);
    q.any(&m.by, at(24.0), 106, at(150.0), k.dim);
    let y = 105;
    q.shape("#...#/#..##/#.###/#####/#.###/#..##/#...#", at(190.0), y + 1, 1, |b| (b == b'#').then_some(k.text));
    q.shape(if m.plays { "##.##/##.##/##.##/##.##/##.##/##.##/##.##" } else { "#..../##.../###../####./###../##.../#...." }, at(222.0), y + 1, 1, |b| (b == b'#').then_some(k.main));
    q.shape("#...#/##..#/###.#/#####/###.#/##..#/#...#", at(254.0), y + 1, 1, |b| (b == b'#').then_some(k.text));
    let Some(f) = held.or(part(m)) else { return };
    q.right(&time(f as f64 * m.long), at(278.0), 83, k.dim);
    q.fill(at(LINE.0), at(LINE.2) - 1, at(252.0), 2, k.dim.a(0.35));
    q.fill(at(LINE.0), at(LINE.2) - 1, (at(252.0) as f32 * f) as i32, 2, k.main);
}

/// The record itself, 2 R wide
unsafe fn record(p: &Pen, k: &Skin, art: Option<&(Com, f32)>, look: u8) {
    let round = |r: f32, c: Color| p.fill(rect(R - r, R - r, r * 2.0, r * 2.0), r, c);
    let ring = |r: f32, c: Color, w: f32| p.stroke(rect(R - r, R - r, r * 2.0, r * 2.0), r, c, w);
    let base = Color(k.low.0 * 0.45 + 0.012, k.low.1 * 0.45 + 0.012, k.low.2 * 0.45 + 0.016, 1.0);
    round(R - 0.5, base);
    ring(R - 1.2, k.main.a(if look == EMBER || look == PANE { 0.85 } else { 0.5 }), 1.4);
    let mut r = LABEL + 5.0;
    let mut i = 0;
    while r < R - 5.0 { ring(r, Color(1.0, 1.0, 1.0, if i % 6 == 0 { 0.0 } else { 0.035 + (i * 7 % 5) as f32 * 0.010 }), 0.8); r += 1.9; i += 1 }
    for a in [0.6f32, 3.5] { // two small marks, so you see it turn also under a dark cover
        let l: Vec<[f32; 2]> = (0..=10).map(|i| { let a = a + i as f32 * 0.035; [R + (R - 9.0) * a.cos(), R + (R - 9.0) * a.sin()] }).collect();
        p.line(&l, 2.0, k.main.a(0.7));
    }
    let l: Vec<[f32; 2]> = (0..72).map(|i| { let a = i as f32 / 72.0 * TAU; [R + LABEL * a.cos(), R + LABEL * a.sin()] }).collect();
    match art {
        Some((b, a)) => { // filled, nothing squeezed
            let (w, h) = if *a > 1.0 { (LABEL * 2.0 * a, LABEL * 2.0) } else { (LABEL * 2.0, LABEL * 2.0 / a) };
            p.inside(&[l], || p.image(b, rect(R - w / 2.0, R - h / 2.0, w, h), 1.0))
        }
        None => p.polys(&[l], (R - LABEL, R - LABEL), (R + LABEL, R + LABEL), &[(0.0, k.main), (1.0, k.line)]),
    }
    ring(LABEL, k.line.a(0.9), 1.4);
    round(6.0, base);
    round(2.4, k.line);
}
/// The arm: fixed at (20, 20), it points to the right
unsafe fn arm(p: &Pen, k: &Skin) {
    let (o, metal) = (20.0, Color(k.line.0 * 0.55 + 0.4, k.line.1 * 0.55 + 0.4, k.line.2 * 0.55 + 0.4, 1.0));
    p.line(&[[o, o + 2.0], [o + ARM - 22.0, o + 2.0], [o + ARM + 2.0, o + 5.0]], 5.0, Color(0.0, 0.0, 0.0, 0.25)); // its shadow
    p.line(&[[o - 16.0, o], [o, o]], 8.0, metal);
    p.line(&[[o, o], [o + ARM - 22.0, o], [o + ARM - 6.0, o + 2.0]], 3.4, metal);
    p.line(&[[o + ARM - 14.0, o + 1.0], [o + ARM + 5.0, o + 3.4]], 10.0, k.main);
    p.fill(rect(o - 13.0, o - 13.0, 26.0, 26.0), 13.0, Color(k.low.0 * 0.6, k.low.1 * 0.6, k.low.2 * 0.6, 1.0));
    p.stroke(rect(o - 13.0, o - 13.0, 26.0, 26.0), 13.0, metal, 2.0);
    p.fill(rect(o - 4.0, o - 4.0, 8.0, 8.0), 4.0, k.main);
}
/// PIXEL: the record and the arm in whole dots, turned by looking up what lies there
unsafe fn dots(p: &Pen, d: f32, k: &Skin, art: Option<&Pix>, turn: f32, lies: f32) {
    let q = Dots { p, d };
    let (cx, cy, r, lb) = (CX / DOT, CY / DOT, R / DOT, LABEL / DOT);
    let (sn, cs) = (-turn).sin_cos();
    let col = |x: i32, y: i32| -> Option<Color> {
        let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
        let far = dx.hypot(dy);
        if far > r { return None; }
        let (u, v) = (dx * cs - dy * sn, dx * sn + dy * cs);
        if far < 1.6 { return Some(k.line); }
        if far < 3.2 { return Some(Color(0.02, 0.02, 0.03, 1.0)); }
        if far < lb {
            let Some(a) = art else { return Some(if u > 0.0 { k.main } else { k.line }) };
            let (w, h) = (a.w as f32, a.h as f32);
            let z = w.min(h) / (lb * 2.0);
            let (i, j) = (((w / 2.0 + u * z) as usize).min(a.w as usize - 1), ((h / 2.0 + v * z) as usize).min(a.h as usize - 1));
            let o = (j * a.w as usize + i) * 4;
            let f = |n: usize| (a.d[o + n] as f32 / 255.0 * 9.0).round() / 9.0;
            return Some(Color(f(2), f(1), f(0), 1.0));
        }
        if far < lb + 1.0 || far > r - 1.0 { return Some(k.line) }
        if far > r - 5.0 && far < r - 3.0 && v.atan2(u).abs() < 0.35 { return Some(k.main) }
        Some(if (far as i32) % 4 == 0 { Color(0.13, 0.13, 0.17, 1.0) } else { Color(0.05, 0.05, 0.08, 1.0) })
    };
    for y in (cy - r) as i32..=(cy + r) as i32 {
        let (mut x, end) = ((cx - r) as i32, (cx + r) as i32);
        while x <= end { // a whole run at once
            let c = col(x, y);
            let from = x;
            while x <= end && col(x, y) == c { x += 1 }
            if let Some(c) = c { q.fill(from, y, x - from, 1, c) }
        }
    }
    let (x, y, n) = (PX / DOT, PY / DOT, (ARM / DOT) as i32);
    for i in 0..=n { q.fill((x + lies.cos() * i as f32) as i32, (y + lies.sin() * i as f32) as i32, 2, 2, if i > n - 6 { k.main } else { k.line }) }
    q.fill(x as i32 - 3, y as i32 - 3, 8, 8, k.line);
    q.fill(x as i32 - 1, y as i32 - 1, 4, 4, k.main);
}

/// The record and its arm where they lie, for a small picture (sample.rs)
pub unsafe fn whole(p: &Pen, k: &Skin, look: u8) {
    if look == DOTS { return dots(p, 1.0, k, None, 0.0, lies(Some(0.3))); }
    let (ox, oy, _) = room(look);
    p.shift(ox, || {
        p.within(((CX - R) as f64 as f32, CY - R + oy), 1.0, || record(p, k, None, look));
        p.turned(PX, PY + oy, lies(Some(0.3)), || p.within((-20.0, -20.0), 1.0, || arm(p, k)));
    })
}
/// What moves
pub struct Disc { on: [Visual; 2], u: f32, look: u8, made: String, glow: Visual, plate: Visual, shine: Visual, arm: Visual, art: Option<(Com, f32)>, raw: Option<Pix>, wheel: Com, from: f32, since: Option<Instant>, lies: f32, loud: f32, pub held: Option<f32>, drawn: Instant }
impl Disc {
    pub unsafe fn new(g: &Gfx, under: &Visual, over: &Visual, look: u8) -> Disc {
        let mut glow = g.visual();
        g.fade(&mut glow);
        glow.opacity(0.0);
        let (plate, shine, arm, wheel) = (g.visual(), g.visual(), g.visual(), g.wheel());
        let on = [g.visual(), g.visual()];
        under.add(&on[0]);
        over.add(&on[1]);
        on[0].add(&glow);
        for v in [&plate, &shine, &arm] { on[1].add(v) }
        if look != DOTS { plate.wheel(&wheel) }
        Disc { on, u: 0.0, look, made: String::new(), glow, plate, shine, arm, art: None, raw: None, wheel, from: 0.0, since: None, lies: lies(None), loud: 0.0, held: None, drawn: Instant::now() }
    }
    fn angle(&self) -> f32 { (self.from + self.since.map_or(0.0, |t| t.elapsed().as_secs_f32() * SPEED)) % 360.0 }
    /// Draws what is new: another cover, other colours, another size
    pub unsafe fn dress(&mut self, g: &Gfx, k: &Skin, u: f32, m: &Option<Song>) {
        let key = format!("{u} {:?} {:?}", [k.low, k.line, k.main], m.as_ref().map(|m| (m.art.clone(), m.turn)));
        if key == self.made { return; }
        let size = self.u != u;
        (self.made, self.u) = (key, u);
        let pic = m.as_ref().and_then(|m| m.art.as_ref()).and_then(|f| pixels(f, 240, 240)).filter(|p| p.w > 0 && p.h > 0);
        self.art = pic.as_ref().and_then(|q| Some((g.plain(q)?, q.w as f32 / q.h as f32)));
        self.raw = pic;
        if self.look == DOTS { return self.paint(g, k); }
        let (ox, oy, _) = room(self.look);
        for v in &self.on { v.at(ox * u, oy * u) }
        g.wheel_mid(&self.wheel, R * u);
        self.plate.at((CX - R) * u, (CY - R) * u);
        g.paint(&self.plate, R * 2.0, R * 2.0, u, |p| record(p, k, self.art.as_ref(), self.look));
        let z = R * 1.5;
        g.paint(&self.glow, z * 2.0, z * 2.0, u, |p| p.glow(rect(0.0, 0.0, z * 2.0, z * 2.0), &[(0.0, k.main.a(0.75)), (0.62, k.main.a(0.5)), (0.8, k.main.a(0.14)), (1.0, k.main.a(0.0))]));
        g.paint(&self.arm, ARM + 50.0, 40.0, u, |p| arm(p, k));
        if size { // the light on it stays where it is while it turns
            self.shine.at((CX - R) * u, (CY - R) * u);
            g.paint(&self.shine, R * 2.0, R * 2.0, u, |p| for (from, a) in [(-2.55f32, 0.10f32), (0.59, 0.07)] { for i in 0..5 {
                let (w, n) = (0.42 - i as f32 * 0.075, 14);
                let mut l: Vec<[f32; 2]> = (0..=n).map(|j| { let a = from - w + 2.0 * w * j as f32 / n as f32; [R + (R - 3.0) * a.cos(), R + (R - 3.0) * a.sin()] }).collect();
                l.extend((0..=n).rev().map(|j| { let a = from - w + 2.0 * w * j as f32 / n as f32; [R + (LABEL + 2.0) * a.cos(), R + (LABEL + 2.0) * a.sin()] }));
                let c = Color(1.0, 1.0, 1.0, a / 4.0);
                p.polys(&[l], (0.0, 0.0), (1.0, 0.0), &[(0.0, c), (1.0, c)]);
            } });
        }
        self.put();
    }
    unsafe fn paint(&mut self, g: &Gfx, k: &Skin) {
        self.drawn = Instant::now();
        g.paint(&self.plate, 138.0 * self.u, HIGH as f32 / DOT * self.u, 1.0, |p| dots(p, self.u, k, self.raw.as_ref(), self.angle().to_radians(), self.lies));
    }
    unsafe fn put(&self) {
        let (s, c) = self.lies.sin_cos();
        let (o, u) = (20.0 * self.u, self.u);
        self.arm.matrix([c, s, -s, c, PX * u - (o * c - o * s), PY * u - (o * s + o * c)]);
    }
    /// One step. True: more to come soon
    pub unsafe fn step(&mut self, g: &Gfx, k: &Skin, m: &Option<Song>, seen: bool, light: bool) -> bool {
        let turns = seen && m.as_ref().is_some_and(|m| m.plays);
        if turns != self.since.is_some() {
            self.from = self.angle();
            self.since = turns.then(Instant::now);
            if self.look != DOTS { g.wheel_turn(&self.wheel, self.from, if turns { SPEED } else { 0.0 }) }
        }
        let goal = lies(self.held.or(m.as_ref().and_then(part)));
        let (was, far) = (self.lies, goal - self.lies);
        self.lies = if self.held.is_some() || far.abs() < 0.002 { goal } else { self.lies + far * 0.16 };
        let moves = self.lies != goal;
        let loud = if turns && light && self.look != DOTS { let b = crate::listen::bands(); b[..5].iter().sum::<f32>() / 5.0 } else { 0.0 };
        self.loud += (loud - self.loud) * if loud > self.loud { 0.45 } else { 0.14 };
        if self.loud < 0.004 { self.loud = 0.0 }
        if self.look == DOTS {
            if was != self.lies || turns && self.drawn.elapsed() > Duration::from_millis(110) { self.paint(g, k); g.commit() }
            return turns || moves;
        }
        if was != self.lies { self.put() }
        let z = (0.92 + self.loud * 0.16) * 1.0;
        let half = R * 1.5 * self.u;
        self.glow.matrix([z, 0.0, 0.0, z, CX * self.u - half * z, CY * self.u - half * z]);
        self.glow.opacity((self.loud * 0.9).min(0.9));
        g.commit();
        moves || self.loud > 0.0 || turns && light
    }
    pub fn press(&mut self, z: Zone, x: f32, y: f32) -> bool {
        match z {
            Zone::Record => media::ask(Do::Toggle),
            Zone::Back => media::ask(Do::Back),
            Zone::Next => media::ask(Do::Next),
            Zone::Arm | Zone::Line => { self.held = Some(if z == Zone::Arm { part_at(x, y) } else { along(x) }); return true }
        }
        false
    }
    pub fn drag(&mut self, arm: bool, x: f32, y: f32) { if self.held.is_some() { self.held = Some(if arm { part_at(x, y) } else { along(x) }) } }
    /// Let go: there the song goes on
    pub fn drop(&mut self) { if let (Some(f), Some(m)) = (self.held.take(), media::now()) { if m.long > 0.0 { media::ask(Do::Seek((f as f64 * m.long).min(m.long - 1.0).max(0.0))) } } }
}
fn along(x: f32) -> f32 { ((x - LINE.0) / (LINE.1 - LINE.0)).clamp(0.0, 1.0) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_arm_knows_the_song() {
        for f in [0.0f32, 0.25, 0.5, 0.9, 1.0] {
            let a = lies(Some(f));
            let (x, y) = (PX + ARM * a.cos(), PY + ARM * a.sin());
            let far = (x - CX).hypot(y - CY);
            assert!(far < R && far > LABEL, "{f}: {far}"); // on the grooves, never on the cover
            assert!((part_at(x, y) - f).abs() < 0.01, "{f} {}", part_at(x, y));
        }
        let a = lies(None);
        assert!((PX + ARM * a.cos() - CX).hypot(PY + ARM * a.sin() - CY) > R); // beside it
        assert_eq!((part_at(290.0, 200.0), along(0.0), along(500.0)), (part_at(290.0, 200.0).clamp(0.0, 0.01), 0.0, 1.0));
    }
}
