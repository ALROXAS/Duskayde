//! PIXEL BACKGROUND: an evening at a lake, drawn dot by dot here, behind the icons of the desktop. Water, fire, stars and clouds move, about eight
//! pictures a second, and only while you see the desktop. Your own wallpaper (Wallpaper Engine too) stays as it is under it: switched off, it is back.
//! It lives on a thread of its own: a window inside the desktop's window shares the pace of Explorer, and the rest of Duskayde must never wait for that.
use crate::gfx::wide;
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Mutex}, time::Duration};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{HiDpi::*, WindowsAndMessaging::*}};

type C = (u8, u8, u8);
const SKY: [C; 7] = [(24, 18, 52), (44, 26, 78), (84, 34, 98), (140, 44, 102), (204, 64, 90), (244, 112, 84), (255, 178, 104)];
const SUN: [C; 3] = [(255, 236, 170), (255, 196, 110), (255, 120, 96)];
const FAR: [C; 3] = [(122, 44, 104), (78, 30, 86), (46, 22, 62)];
const LAND: C = (22, 14, 34);
fn px(c: C) -> u32 { let c = crate::tint::dot(c); (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32 | 0xff00_0000 }
/// Between the colours of a row, mixed out of dots
fn ramp(v: f32, l: &[C], x: i32, y: i32) -> u32 {
    const DOTS: [[f32; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];
    let v = v.clamp(0.0, 0.9999) * (l.len() - 1) as f32;
    let i = v as usize;
    px(l[i + ((v - i as f32) * 16.0 > DOTS[(y & 3) as usize][(x & 3) as usize] + 0.5) as usize])
}
struct Dice(u32);
impl Dice {
    fn f(&mut self) -> f32 { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); (self.0 >> 8) as f32 / 16_777_216.0 }
    fn n(&mut self, a: i32, b: i32) -> i32 { a + (self.f() * (b - a) as f32) as i32 }
}
/// The lanterns of your tasks are wanted
pub static LAMPS: AtomicBool = AtomicBool::new(true);
/// One over the lake: done, its name in dots (how wide, how high), where it hangs
struct Lamp { done: bool, w: i32, h: i32, word: Vec<bool>, x: i32, y: i32 }
/// Any writing in whole dots, drawn by Windows
unsafe fn word(s: &str) -> (i32, i32, Vec<bool>) {
    let mut t: String = s.chars().take(22).collect();
    if s.chars().count() > 22 { t.push_str("..") }
    let t: Vec<u16> = t.encode_utf16().collect();
    const W: i32 = 240;
    const HI: i32 = 16;
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: W, biHeight: -HI, biPlanes: 1, biBitCount: 32, ..zeroed() };
    let dc = CreateCompatibleDC(null_mut());
    let mut bits = null_mut();
    let b = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if b.is_null() || bits.is_null() { DeleteDC(dc); return (0, 0, vec![]); }
    let f = CreateFontW(-11, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, NONANTIALIASED_QUALITY as u32, 0, wide("Tahoma").as_ptr());
    let (o1, o2) = (SelectObject(dc, b), SelectObject(dc, f));
    SetTextColor(dc, 0xFFFFFF);
    SetBkColor(dc, 0);
    let mut z: SIZE = zeroed();
    GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32, &mut z);
    TextOutW(dc, 0, 1, t.as_ptr(), t.len() as i32);
    GdiFlush();
    let w = z.cx.clamp(1, W);
    let d = std::slice::from_raw_parts(bits as *const u32, (W * HI) as usize);
    let out = (0..HI * w).map(|i| d[(i / w * W + i % w) as usize] & 255 > 127).collect();
    SelectObject(dc, o1); SelectObject(dc, o2);
    DeleteObject(b); DeleteObject(f); DeleteDC(dc);
    (w, HI, out)
}
struct Star { x: i32, y: i32, c: C, at: f32, pace: f32 }
struct Glint { x: i32, y: i32, w: i32, c: C, at: f32, pace: f32 }
/// The picture, w x h dots. What stands still is drawn once
pub struct Lake { pub w: i32, pub h: i32, line: i32, sky: Vec<u32>, hills: Vec<u32>, front: Vec<u32>, stars: Vec<Star>, glints: Vec<Glint>, shore: Vec<i32>, fire: (i32, i32), lamps: Vec<Lamp>, told: Vec<(bool, String)>, pub d: Vec<u32> }
impl Lake {
    pub fn new(w: i32, h: i32) -> Lake {
        let (w, h) = (w.max(64), h.max(64));
        let line = h * 278 / 450;
        let n = (w * h) as usize;
        let (mut sky, mut hills, mut front) = (vec![0u32; n], vec![0u32; n], vec![0u32; n]);
        fn put(b: &mut [u32], w: i32, h: i32, x: i32, y: i32, ww: i32, hh: i32, c: u32) { for j in y.max(0)..(y + hh).min(h) { for i in x.max(0)..(x + ww).min(w) { b[(j * w + i) as usize] = c } } }
        for y in 0..line { for x in 0..w { sky[(y * w + x) as usize] = ramp(y as f32 / line as f32, &SKY, x / 2, y / 2) } }
        // the sun, half behind the hills
        let (cx, cy, r) = (w * 47 / 80, line - 28, 46);
        for y in (cy - r).max(0)..line { for x in cx - r..=cx + r {
            if (x - cx).pow(2) + (y - cy).pow(2) <= r * r && !(y > cy - 6 && (y - cy).rem_euclid(8) < 2) && x >= 0 && x < w { sky[(y * w + x) as usize] = ramp((y - cy + r) as f32 / (2 * r) as f32, &SUN, x / 2, y / 2) }
        } }
        for (i, (amp, at, c)) in [(46.0f32, [0.4f32, 3.5, 2.1], FAR[0]), (28.0, [2.7, 5.2, 0.9], FAR[1]), (13.0, [3.9, 4.6, 5.6], FAR[2])].into_iter().enumerate() {
            for x in (0..w).step_by(2) {
                let u = x as f32;
                let y = line as f32 + 2.0 * i as f32 - amp * ((u * 0.011 + at[0]).sin().abs() + 0.5 * (u * 0.027 + at[1]).sin().abs() + 0.18 * (u * 0.09 + at[2]).sin().abs());
                let y = y as i32 / 2 * 2;
                put(&mut hills, w, h, x, y, 2, line - y, px(c));
            }
        }
        let mut dice = Dice(7);
        let stars = (0..w / 7).map(|_| Star { x: dice.n(0, w), y: dice.n(0, h * 130 / 450), c: [(255, 240, 240), (190, 180, 240), (120, 110, 180)][dice.n(0, 3) as usize], at: dice.f() * 6.3, pace: 0.3 + dice.f() * 1.4 }).collect();
        // land in front: shore, trees, a tent, wood for the fire
        let shore: Vec<i32> = (0..w).map(|x| { let u = (x / 2 * 2) as f32; ((h - 56) as f32 + 10.0 * (u * 0.012 + 1.0).sin() + 4.0 * (u * 0.05).sin()) as i32 / 2 * 2 }).collect();
        for x in 0..w {
            put(&mut front, w, h, x, shore[x as usize], 1, h, px(LAND));
            if dice.f() < 0.25 { put(&mut front, w, h, x, shore[x as usize] - 1, 1, 1, px((60, 30, 70))) }
        }
        let mut pine = |x: i32, b: i32, tall: i32, c: C| {
            put(&mut front, w, h, x - 1, b - 8, 3, 9, px((14, 9, 20)));
            for i in 0..tall {
                let half = (i as f32 * 0.30 * (0.62 + 0.38 * (i % 12) as f32 / 12.0)) as i32 / 2 * 2;
                put(&mut front, w, h, x - half, b - tall + i - 6, half * 2 + 1, 1, px(c));
            }
        };
        for (x, b, t, c) in [(94, 44, 58, (30, 18, 46)), (62, 40, 84, (26, 16, 40)), (26, 46, 120, (18, 11, 28))] { pine(x, h - b, t, c) }
        for (x, b, t, c) in [(124, 48, 44, (34, 20, 50)), (92, 46, 74, (30, 18, 46)), (56, 42, 108, (22, 13, 34)), (18, 40, 140, (16, 10, 26))] { pine(w - x, h - b, t, c) }
        let ground = |x: i32| shore[x.clamp(0, w - 1) as usize];
        let (tx, ty) = (w * 7 / 10, ground(w * 7 / 10) + 4);
        for i in 0..26 {
            put(&mut front, w, h, tx - i, ty - 26 + i, i + i / 2, 1, px((190, 48, 78)));
            put(&mut front, w, h, tx + i / 2, ty - 26 + i, i - i / 2 + 1, 1, px((120, 30, 64)));
            if i >= 10 { put(&mut front, w, h, tx - 7 - (i - 10) / 3, ty - 26 + i, (i - 10) / 3 * 2 + 1, 1, px((255, 190, 110))) }
        }
        let fire = (tx + 52, ground(tx + 52) + 4);
        put(&mut front, w, h, fire.0 - 9, fire.1 - 3, 19, 3, px((60, 34, 40)));
        put(&mut front, w, h, fire.0 - 6, fire.1 - 4, 12, 1, px((92, 50, 48)));
        let deep = h - 60 - line - 3;
        let glints = (0..w / 4).map(|_| { let y = dice.n(0, deep.max(2)); let wide = 14.0 + y as f32 * 0.55; let x = cx + ((dice.f() + dice.f() + dice.f() - 1.5) * 1.7 * wide) as i32; Glint { x, y: line + 3 + y, w: dice.n(3, 12), c: [(255, 196, 120), (255, 130, 100), (230, 90, 100)][dice.n(0, 3) as usize], at: dice.f() * 6.3, pace: 0.5 + dice.f() * 1.5 } }).collect();
        Lake { w, h, line, sky, hills, front, stars, glints, shore, fire, lamps: vec![], told: vec![], d: vec![0xff00_0000; n] }
    }
    /// What is to do, as it is now
    pub fn tell(&mut self, l: Vec<(bool, String)>) {
        if self.told == l { return; }
        const AT: [(i32, i32); 7] = [(232, 176), (200, 116), (274, 62), (528, 62), (604, 116), (572, 176), (640, 226)];
        self.lamps = l.iter().zip(AT).map(|((done, s), (x, y))| { let (w, h, word) = unsafe { word(s) }; Lamp { done: *done, w, h, word, x: self.w / 2 + (x - 400) * self.h / 450, y: y * self.h / 450 } }).collect();
        self.told = l;
    }
    fn hangs(&self, i: usize, t: f64) -> (i32, i32) { let l = &self.lamps[i]; (l.x, l.y + ((t * 0.8 + i as f64 * 1.7).sin() * 1.6).round() as i32) }
    /// The lanterns themselves: they are in the water too. Lit ones are joined by dots that wander
    fn lamps(&mut self, t: f64) {
        const SHAPE: [&str; 19] = [".......#.......", ".......#.......", "....#######....", "...#aaaaaaa#...", "..#aaabbbaaa#..", ".#aabbbbbbbaa#.", ".#aabbbcbbbaa#.", "#aabbbcccbbbaa#", "#aabbcccccbbaa#", "#aabbcccccbbaa#", "#aabbcccccbbaa#", ".#aabbcccbbaa#.", ".#aabbbbbbbaa#.", "..#aaabbbaaa#..", "...#aaaaaaa#...", "....#######....", ".......r.......", "......rrr......", ".......r......."];
        let (w, h) = (self.w, self.line);
        for i in 0..self.lamps.len() {
            let (x, y) = self.hangs(i, t);
            let on = self.lamps[i].done;
            if on {
                if self.lamps.get(i + 1).is_some_and(|n| n.done) {
                    let (x1, y1) = self.hangs(i + 1, t);
                    let n = ((x1 - x).abs().max((y1 - y).abs()) / 6).max(1);
                    for j in 0..n {
                        let f = (j as f64 + (t * 0.7).fract()) / n as f64;
                        let (a, b) = (x + ((x1 - x) as f64 * f) as i32, y + ((y1 - y) as f64 * f + (f * std::f64::consts::PI).sin() * 7.0) as i32);
                        for (a, b) in [(a, b), (a + 1, b)] { if a >= 0 && a < w && b >= 0 && b < h { self.d[(b * w + a) as usize] = px((255, 206, 130)) } }
                    }
                }
                let r = 24 + ((t * 1.6 + i as f64).sin() * 1.5) as i32;
                for b in (y - r).max(0)..(y + r + 1).min(h) { for a in (x - r).max(0)..(x + r + 1).min(w) {
                    let q = 1.0 - (((a - x).pow(2) + (b - y).pow(2)) as f32).sqrt() / r as f32;
                    if q <= 0.0 { continue; }
                    let c = &mut self.d[(b * w + a) as usize];
                    let q = (q * 4.0).ceil() / 4.0; // in steps
                    let f = |s: u32, v: f32| ((*c >> s & 255) + (v * q) as u32).min(255) << s;
                    *c = 0xff00_0000 | f(16, 120.0) | f(8, 62.0) | f(0, 14.0);
                } }
            }
            for (j, r) in SHAPE.iter().enumerate() { for (k, q) in r.bytes().enumerate() {
                let c = match (q, on) { (b'.', _) => continue, (b'#', true) => (120, 30, 40), (b'#', _) => (30, 20, 46), (b'a', true) => (244, 84, 60), (b'b', true) => (255, 160, 72), (b'c', true) => (255, 240, 176), (b'r', true) => (255, 110, 80), (b'a', _) => (74, 56, 96), (b'b', _) => (92, 72, 112), (b'c', _) => (108, 88, 126), _ => (74, 56, 96) };
                let (a, b) = (x - 7 + k as i32, y - 9 + j as i32);
                if a >= 0 && a < w && b >= 0 && b < h { self.d[(b * w + a) as usize] = px(c) }
            } }
        }
    }
    fn words(&mut self, t: f64) {
        for i in 0..self.lamps.len() {
            let (x, y) = self.hangs(i, t);
            let l = &self.lamps[i];
            let (x0, y0) = (x - l.w / 2, y + 11);
            let mut put = |x: i32, y: i32, c: C| if x >= 0 && x < self.w && y >= 0 && y < self.h { self.d[(y * self.w + x) as usize] = px(c) };
            let ink = |x: i32, y: i32| x >= 0 && y >= 0 && x < l.w && y < l.h && l.word[(y * l.w + x) as usize];
            for b in -1..=l.h { for a in -1..=l.w {
                if ink(a, b) { put(x0 + a, y0 + b, if l.done { (255, 222, 150) } else { (236, 226, 246) }) } else if (-1..=1).any(|q| (-1..=1).any(|p| ink(a + p, b + q))) { put(x0 + a, y0 + b, (26, 16, 42)) }
            } }
        }
    }
    /// The picture at this moment, in seconds
    pub fn draw(&mut self, t: f64) {
        let (w, h, line) = (self.w, self.h, self.line);
        let up = (line * w) as usize;
        self.d[..up].copy_from_slice(&self.sky[..up]);
        let d = &mut self.d;
        let mut put = |x: i32, y: i32, ww: i32, c: C| if y >= 0 && y < h { for i in x.max(0)..(x + ww).min(w) { d[(y * w + i) as usize] = px(c) } };
        for s in &self.stars { // most rest, some twinkle
            let b = ((t as f32 * s.pace + s.at).sin() * 0.5 + 0.5).powi(2);
            let k = 1.0 - 0.75 * b;
            put(s.x, s.y, 1, (24 + ((s.c.0 - 24) as f32 * k) as u8, 18 + ((s.c.1 - 18) as f32 * k) as u8, 52 + ((s.c.2 - 52) as f32 * k) as u8));
        }
        for (i, (x, y, long, c)) in [(250, 150, 110, (176, 58, 104)), (610, 120, 140, (120, 42, 104)), (380, 205, 90, (255, 150, 104)), (690, 190, 100, (224, 84, 96)), (120, 215, 120, (210, 72, 92))].into_iter().enumerate() {
            let x = ((x as f64 * w as f64 / 800.0 + t * (0.35 + 0.13 * i as f64)) as i32 + 160).rem_euclid(w + 320) - 160;
            let y = y * h / 450;
            for (j, k) in [0.35f32, 0.7, 1.0, 0.8].into_iter().enumerate() { let ww = (long as f32 * k) as i32 / 2 * 2; for q in 0..3 { put(x - ww / 2 + j as i32 * 4, y + j as i32 * 3 + q, ww, c) } }
        }
        // a star falls now and then
        let (nr, at) = ((t / 23.0) as u32, (t % 23.0) as f32);
        if at < 0.9 { let mut r = Dice(nr.wrapping_mul(7919) ^ 0x5bd1); r.f(); let (x, y) = (r.n(w / 6, w * 5 / 6), r.n(10, h / 6)); let g = (at * 90.0) as i32; for i in 0..14 { put(x + g - i, y + (g - i) / 2, 1, (255 - 9 * i as u8, 236 - 11 * i as u8, 240 - 8 * i as u8)) } }
        for i in 0..up { if self.hills[i] != 0 { self.d[i] = self.hills[i] } }
        self.lamps(t);
        // the lake: the same turned over, darker, in moving stripes
        let deepest = self.shore.iter().max().map_or(h, |m| (*m + 1).min(h));
        for y in line..deepest {
            let k = 0.62 - 0.25 * (y - line) as f32 / (h - line) as f32;
            let k = (k * 256.0) as u32;
            let band = (y - line) / 3;
            let move_x = ((t * 1.1 + band as f64 * 0.9).sin() * (0.8 + band as f64 * 0.05)).round() as i32 * 2;
            let from = (line - 1 - ((y - line) as f32 * 1.35) as i32 + if band & 1 == 1 { 1 } else { -1 }).clamp(0, line - 1);
            for x in 0..w {
                let c = self.d[(from * w + (x + move_x).clamp(0, w - 1)) as usize];
                let f = |s: u32, b: u32| (((c >> s & 255) * if s == 8 { k * 4 / 5 } else { k } >> 8) + b).min(255) << s; // a little less green: the sun stays warm in it
                self.d[(y * w + x) as usize] = 0xff00_0000 | f(16, 8) | f(8, 5) | f(0, 17);
            }
        }
        let d = &mut self.d;
        let mut put = |x: i32, y: i32, ww: i32, c: C| if y >= 0 && y < h { for i in x.max(0)..(x + ww).min(w) { d[(y * w + i) as usize] = px(c) } };
        for g in &self.glints {
            let b = (t as f32 * g.pace + g.at).sin();
            if b > -0.1 { let ww = ((g.w as f32) * (0.4 + 0.6 * b.max(0.0))) as i32 + 1; put(g.x + (g.w - ww) / 2, g.y, ww, g.c) }
        }
        for i in up..(w * h) as usize { if self.front[i] != 0 { self.d[i] = self.front[i] } }
        for i in ((line - 110).max(0) * w) as usize..up { if self.front[i] != 0 { self.d[i] = self.front[i] } } // the tops of the trees
        // fire, and what flies up from it
        let d = &mut self.d;
        let mut put = |x: i32, y: i32, ww: i32, c: C| if y >= 0 && y < h { for i in x.max(0)..(x + ww).min(w) { d[(y * w + i) as usize] = px(c) } };
        let (fx, fy) = self.fire;
        let beat = (t * 8.0) as i64;
        let mut r = Dice((beat as u32).wrapping_mul(2654435761));
        r.f();
        for (i, (ww, c)) in [(1, (255, 240, 180)), (2, (255, 220, 120)), (3, (255, 180, 80)), (4, (255, 130, 60)), (5, (240, 80, 60)), (4, (200, 50, 60))].into_iter().enumerate() {
            let (lean, more) = (if i < 4 { r.n(-1, 2) } else { 0 }, if i > 0 { r.n(-1, 2) } else { 0 });
            for q in 0..2 { put(fx - ww - more + lean, fy - 15 + i as i32 * 2 + q, (ww + more) * 2 + 1, c) }
        }
        if r.f() < 0.5 { put(fx + r.n(-1, 2), fy - 17, 1, (255, 240, 180)) }
        for i in 0..9 {
            let life = (t as f32 * 0.42 + i as f32 / 9.0).fract();
            let x = fx + ((i as f32 * 2.4 + life * 5.0).sin() * (3.0 + life * 9.0)) as i32;
            put(x, fy - 16 - (life * 46.0) as i32, 1, if life < 0.5 { (255, 200, 110) } else { (214, 90, 70) });
        }
        self.words(t);
    }
}

static ON: AtomicBool = AtomicBool::new(false);
static ALL: AtomicBool = AtomicBool::new(false);
static RUNS: AtomicBool = AtomicBool::new(false);
static ROUND: AtomicU32 = AtomicU32::new(0); // counts up when the screens or the choice changed
/// For whoever wants the colours of the background: each screen and its picture made small
static SMALL: Mutex<Vec<(RECT, i32, i32, Vec<u32>)>> = Mutex::new(vec![]);
/// 96 x 54 dots of what lies behind the icons there. Blue, green, red, nothing
pub fn small(r: &RECT, w: i32, h: i32) -> Option<Vec<u8>> {
    if !ON.load(Relaxed) { return None; }
    let l = SMALL.lock().unwrap();
    let (_, pw, ph, d) = l.iter().find(|x| (x.0.left, x.0.top) == (r.left, r.top))?;
    Some((0..w * h).flat_map(|i| { let c = d[((i / w) * ph / h * pw + (i % w) * pw / w) as usize]; [c as u8, (c >> 8) as u8, (c >> 16) as u8, 0] }).collect())
}
/// There or not, on the first screen or on all of them
pub fn set(on: bool, all: bool, test: bool) {
    static INK: AtomicU32 = AtomicU32::new(0);
    let ink = crate::tint::mark(1, crate::tint::WALL);
    let new = (ON.swap(on, Relaxed) != on) | (ALL.swap(all, Relaxed) != all) | (INK.swap(ink, Relaxed) != ink && on);
    if new { ROUND.fetch_add(1, Relaxed); }
    if on && !RUNS.swap(true, Relaxed) { std::thread::spawn(move || unsafe { live(test) }); }
}
/// The desktop was in other hands: behind the icons once more
pub fn again() { if ON.load(Relaxed) { ROUND.fetch_add(1, Relaxed); } }
/// The end of Duskayde: gone at once, so the desktop is whole
pub fn close() { ON.store(false, Relaxed); ROUND.fetch_add(1, Relaxed); for _ in 0..40 { if !RUNS.load(Relaxed) { break } std::thread::sleep(Duration::from_millis(15)) } }

struct Win { h: HWND, at: RECT, cell: i32, lake: Lake, old: Vec<u32>, seen: bool }
pub unsafe extern "system" fn screen(_: HMONITOR, _: HDC, r: *mut RECT, lp: LPARAM) -> BOOL { (*(lp as *mut Vec<RECT>)).push(*r); 1 }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => { ValidateRect(h, null()); let l = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Win; if !l.is_null() { (*l).old.clear(); (*l).show() } 0 }
        WM_DISPLAYCHANGE => { ROUND.fetch_add(1, Relaxed); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
/// Where a window has to go to lie behind the icons: in which one, and right behind which one
pub unsafe fn behind() -> Option<(HWND, HWND)> {
    let p = crate::guest::progman();
    if p.is_null() { return None; }
    let icons = wide("SHELLDLL_DefView");
    let mut out = 0;
    SendMessageTimeoutW(p, 0x052C, 0xD, 1, SMTO_NORMAL, 1000, &mut out); // the desktop makes room behind its icons, as for every program of this kind
    let d = FindWindowExW(p, null_mut(), icons.as_ptr(), null());
    if !d.is_null() && GetWindowLongPtrW(p, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0 { return Some((p, d)); } // new Windows 11
    let class = wide("WorkerW");
    let mut x = null_mut();
    loop { // before that: the window right behind the one with the icons
        x = FindWindowExW(null_mut(), x, class.as_ptr(), null());
        if x.is_null() { return None; }
        if !FindWindowExW(x, null_mut(), icons.as_ptr(), null()).is_null() { let w = FindWindowExW(null_mut(), x, class.as_ptr(), null()); return (!w.is_null()).then_some((w, HWND_TOP)); }
    }
}
impl Win {
    unsafe fn new(class: &[u16], at: RECT, home: Option<(HWND, HWND)>) -> Box<Win> {
        let (w, h) = (at.right - at.left, at.bottom - at.top);
        let cell = ((h as f32 / 450.0).round() as i32).max(1);
        let (mut x, style, parent, after) = match home { Some((p, a)) => { let mut o = POINT { x: at.left, y: at.top }; ScreenToClient(p, &mut o); (o, WS_CHILD, p, a) } None => (POINT { x: at.left, y: at.top }, WS_POPUP, null_mut(), HWND_BOTTOM) };
        // see-through inside the desktop: Windows allows it because of the note in icon/make.py
        let win = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class.as_ptr(), wide("Duskayde Background").as_ptr(), style, x.x, x.y, w, h, parent, null_mut(), GetModuleHandleW(null()), null());
        if home.is_none() { x = POINT { x: at.left, y: at.top } }
        SetLayeredWindowAttributes(win, 0, 255, LWA_ALPHA);
        let mut lake = Lake::new((w + cell - 1) / cell, (h + cell - 1) / cell);
        lake.tell(if LAMPS.load(Relaxed) { crate::stage::list() } else { vec![] });
        lake.draw(40.0);
        let mut b = Box::new(Win { h: win, at, cell, lake, old: vec![], seen: true });
        SetWindowLongPtrW(win, GWLP_USERDATA, &mut *b as *mut Win as isize);
        SetWindowPos(win, after, x.x, x.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        b.show();
        b
    }
    /// Only the stripes that are not as before go to the screen
    unsafe fn show(&mut self) {
        let (w, h) = (self.lake.w, self.lake.h);
        let dc = GetDC(self.h);
        SetStretchBltMode(dc, COLORONCOLOR);
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
        let new = self.old.len() != self.lake.d.len();
        const HIGH: i32 = 8;
        let mut y = 0;
        while y < h {
            let hh = HIGH.min(h - y);
            let (mut a, mut b) = (w, -1);
            if new { (a, b) = (0, w - 1) } else {
                for j in y..y + hh {
                    let (n, o) = (&self.lake.d[(j * w) as usize..((j + 1) * w) as usize], &self.old[(j * w) as usize..((j + 1) * w) as usize]);
                    if n == o { continue; }
                    a = a.min(n.iter().zip(o).position(|x| x.0 != x.1).unwrap_or(0) as i32);
                    b = b.max(n.iter().zip(o).rposition(|x| x.0 != x.1).unwrap_or(0) as i32);
                }
            }
            if b >= a {
                // only these rows are handed over: then their first one is the first of the picture
                bi.bmiHeader.biHeight = -hh;
                let c = self.cell;
                StretchDIBits(dc, a * c, y * c, (b - a + 1) * c, hh * c, a, 0, b - a + 1, hh, self.lake.d[(y * w) as usize..].as_ptr() as *const _, &bi, DIB_RGB_COLORS, SRCCOPY);
            }
            y += hh;
        }
        ReleaseDC(self.h, dc);
        self.old.clone_from(&self.lake.d);
    }
}
/// Is any part of the desktop to be seen on this screen? me: the window behind the icons
pub unsafe fn open(me: HWND, r: &RECT) -> bool {
    let mut b = [0u16; 40];
    (0..60).any(|i| {
        let p = POINT { x: r.left + (r.right - r.left) * (i % 10 * 2 + 1) / 20, y: r.top + (r.bottom - r.top) * (i / 10 * 2 + 1) / 12 };
        let h = GetAncestor(WindowFromPoint(p), GA_ROOT);
        let n = GetClassNameW(h, b.as_mut_ptr(), 40);
        h == me || h.is_null() || matches!(String::from_utf16_lossy(&b[..n.max(0) as usize]).as_str(), "Progman" | "WorkerW")
    })
}
unsafe fn live(test: bool) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let class = wide(if test { "DuskaydeSceneTest" } else { "DuskaydeScene" });
    let mut wc: WNDCLASSW = zeroed();
    (wc.hInstance, wc.lpszClassName) = (GetModuleHandleW(null()), class.as_ptr());
    wc.lpfnWndProc = Some(proc);
    RegisterClassW(&wc);
    let (mut wins, mut round, mut beat, start): (Vec<Box<Win>>, _, u32, _) = (vec![], u32::MAX, 0, std::time::Instant::now());
    let mut last = std::time::Instant::now() - Duration::from_secs(1);
    loop {
        let mut m: MSG = zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); }
        let on = ON.load(Relaxed);
        let lost = wins.iter().any(|w| IsWindow(w.h) == 0); // Explorer started again
        if round != ROUND.load(Relaxed) || lost {
            round = ROUND.load(Relaxed);
            for w in wins.drain(..) { if IsWindow(w.h) != 0 { SetWindowLongPtrW(w.h, GWLP_USERDATA, 0); DestroyWindow(w.h); } }
            SMALL.lock().unwrap().clear();
            if !on { RUNS.store(false, Relaxed); if !ON.load(Relaxed) || RUNS.swap(true, Relaxed) { return; } continue; }
            let home = if test { None } else { behind() };
            if home.is_none() && !test { round = u32::MAX; std::thread::sleep(Duration::from_millis(1500)); continue; } // no desktop yet
            let mut l: Vec<RECT> = vec![];
            EnumDisplayMonitors(null_mut(), null(), Some(screen), &mut l as *mut _ as LPARAM);
            l.sort_by_key(|r| (r.left != 0 || r.top != 0, r.left));
            if !ALL.load(Relaxed) { l.truncate(1) }
            for r in l { let w = Win::new(&class, r, home); SMALL.lock().unwrap().push((r, w.lake.w, w.lake.h, w.lake.d.clone())); wins.push(w) }
        }
        let t = start.elapsed().as_secs_f64() + 40.0;
        let due = last.elapsed().as_millis() >= 115; // a message may come between two pictures
        if due { last = std::time::Instant::now() }
        for w in wins.iter_mut().filter(|_| due) {
            if beat % 8 == 0 { w.seen = test || open(w.h, &w.at) }
            if w.seen { w.lake.tell(if LAMPS.load(Relaxed) { crate::stage::list() } else { vec![] }); w.lake.draw(t); w.show() }
        }
        if due { beat = beat.wrapping_add(1) }
        MsgWaitForMultipleObjectsEx(0, null(), if wins.iter().any(|w| w.seen) { 125 } else { 500 }, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        if !wins.iter().any(|w| w.seen) { beat = 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_lake_is_whole_and_moves() {
        for (w, h) in [(854, 480), (768, 432), (1147, 480), (400, 700), (64, 64)] {
            let mut l = Lake::new(w, h);
            l.draw(40.0);
            assert!(l.d.iter().all(|c| c >> 24 == 255));
            let a = l.d.clone();
            let n = std::time::Instant::now();
            for i in 0..20 { l.draw(41.0 + i as f64 * 0.125) }
            println!("{w}x{h}: {:.2} ms a picture", n.elapsed().as_secs_f64() * 50.0);
            let moved = a.iter().zip(&l.d).filter(|x| x.0 != x.1).count();
            assert!((moved > 0 || h < 300) && moved < a.len() / 2, "{moved}"); // so small a screen has no lake
            if let (Ok(o), 854) = (std::env::var("LAKE_OUT"), w) { std::fs::write(o, l.d.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect::<Vec<_>>()).unwrap() }
        }
    }
}
