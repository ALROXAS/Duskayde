//! Backgrounds the graphics card draws itself, a small program for each (fx/fx.hlsl). As sharp as the
//! screen; a graphics card that needs too long for that gets a coarser picture by itself.
use crate::{gfx::*, vc};
use std::{cell::Cell, ffi::c_void, ptr::{null, null_mut}, time::Instant};
use windows_sys::{core::GUID, Win32::Foundation::POINT};

/// key, name, the program, how many dots of the window one dot of the picture covers
pub const FX: [(&str, &str, &[u8], f32); 9] = [
    ("nebula", "NEBULA", include_bytes!("fx/nebula.cso"), 1.0), ("north", "NORTHERN LIGHTS", include_bytes!("fx/north.cso"), 1.0), ("hole", "BLACK HOLE", include_bytes!("fx/hole.cso"), 1.0),
    ("liquid", "LIQUID", include_bytes!("fx/liquid.cso"), 1.0), ("warp", "HYPERSPACE", include_bytes!("fx/warp.cso"), 1.0), ("grid", "NEON GRID", include_bytes!("fx/grid.cso"), 1.0),
    ("hexa", "HEXAGONS", include_bytes!("fx/hexa.cso"), 1.0), ("rain", "NEON RAIN", include_bytes!("fx/rain.cso"), 1.0), ("fire", "FIRE", include_bytes!("fx/fire.cso"), 1.0),
];
const VS: &[u8] = include_bytes!("fx/vs.cso");
const IID_TEX: GUID = GUID::from_u128(0x6f15aaf2_d208_4e89_9ab4_489535d34f9c);

#[repr(C)] struct Told { size: [f32; 4], a: [f32; 4], b: [f32; 4], m: [f32; 4] }
/// One background in one window
pub struct Fx { dev: Com, ctx: Com, vs: Com, ps: Com, told: Com, dots: Com, make: Com, surface: Com, pub v: Visual, fine: f32, size: (u32, u32), look: (Color, Color), slow_now: f32, at: Cell<f64>, when: Cell<Instant>, clock: [Com; 3], asked: Cell<u32>, slow: Cell<f32>, pub ms: Cell<f32>, pub mouse: Cell<(f32, f32)> }

impl Fx {
    /// None: the graphics card is too old for it
    pub unsafe fn new(g: &Gfx, kind: &str, look: (Color, Color)) -> Option<Fx> {
        let (_, _, code, fine) = FX.iter().find(|x| x.0 == kind)?;
        let (dev, dxgi) = g.device()?;
        let (mut ctx, mut vs, mut ps, mut told, mut make) = (null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        vc!(dev.0, 40, (*mut Ptr); &mut ctx);
        let ctx = Com(ctx);
        if vc!(dev.0, 12, (*const u8, usize, Ptr, *mut Ptr) -> i32; VS.as_ptr(), VS.len(), null_mut(), &mut vs) < 0 { return None; }
        let vs = Com(vs);
        if vc!(dev.0, 15, (*const u8, usize, Ptr, *mut Ptr) -> i32; code.as_ptr(), code.len(), null_mut(), &mut ps) < 0 { return None; }
        let ps = Com(ps);
        if vc!(dev.0, 3, (*const [u32; 6], Ptr, *mut Ptr) -> i32; &[64, 0, 4, 0, 0, 0], null_mut(), &mut told) < 0 { return None; }
        let told = Com(told);
        // the random numbers of fx.hlsl
        let mut n = 77u32;
        let r: Vec<u16> = (0..65536).map(|_| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 16) as u16 }).collect();
        let l: Vec<[u16; 4]> = (0..65536usize).map(|i| { let (x, y) = (i & 255, i >> 8); let v = |a: usize, b: usize| r[(y + b & 255) << 8 | (x + a & 255)]; [v(0, 0), v(1, 0), v(0, 1), v(1, 1)] }).collect();
        #[repr(C)] struct First { d: *const [u16; 4], row: u32, deep: u32 }
        let (mut t, mut dots) = (null_mut(), null_mut());
        if vc!(dev.0, 5, (*const [u32; 11], *const First, *mut Ptr) -> i32; &[256, 256, 1, 1, 11, 1, 0, 1, 8, 0, 0], &First { d: l.as_ptr(), row: 2048, deep: 0 }, &mut t) < 0 { return None; }
        let t = Com(t);
        if vc!(dev.0, 7, (Ptr, *const c_void, *mut Ptr) -> i32; t.0, null(), &mut dots) < 0 { return None; }
        let dots = Com(dots);
        // pictures for drawing with the graphics card, not with Direct2D like everything else here
        if vc!(g.comp.0, 7, (Ptr, *mut Ptr) -> i32; dxgi.0, &mut make) < 0 { return None; }
        let mut v = g.visual();
        g.fade(&mut v);
        let clock = [3u32, 2, 2].map(|kind| { let mut q = null_mut(); vc!(dev.0, 24, (*const [u32; 2], *mut Ptr) -> i32; &[kind, 0], &mut q); Com(q) });
        Some(Fx { dev, ctx, vs, ps, told, dots, make: Com(make), surface: Com(null_mut()), v, fine: *fine, size: (0, 0), look, slow_now: 1.0, at: Cell::new(-1.0), when: Cell::new(Instant::now()), clock, asked: Cell::new(0), slow: Cell::new(1.0), ms: Cell::new(0.0), mouse: Cell::new((0.0, 0.0)) })
    }
    /// The window is this big, in dots
    pub unsafe fn size(&mut self, w: f32, h: f32, k: f32) {
        let _ = k;
        // dot for dot as the screen; a very big window (4K) gets no more than 1.6 million dots
        let f = self.fine * self.slow.get() * (w * h / 1_600_000.0).sqrt().max(1.0);
        let n = |x: f32| ((x / f).round() as u32).clamp(16, 4096);
        let size = (n(w), n(h));
        self.slow_now = self.slow.get();
        if size != self.size {
            let mut s = null_mut();
            if vc!(self.make.0, 3, (u32, u32, u32, u32, *mut Ptr) -> i32; size.0, size.1, 87, 1, &mut s) < 0 { return; }
            self.surface = Com(s);
            vc!(self.v.v.0, 15, (Ptr) -> i32; s);
            (self.size, self.at) = (size, Cell::new(-1.0));
        }
        self.v.scale(w / size.0 as f32, h / size.1 as f32);
    }
    /// The picture of this second. Never more than about 60 a second, however fast the screen is.
    pub unsafe fn step(&self, time: f64, must: bool) {
        if self.surface.0.is_null() || (!must && self.at.get() >= 0.0 && (time == self.at.get() || self.when.get().elapsed().as_millis() < 14)) { return; }
        (self.at.set(time), self.when.set(Instant::now()));
        let (mut t, mut off) = (null_mut(), POINT { x: 0, y: 0 });
        if vc!(self.surface.0, 3, (*const c_void, *const GUID, *mut Ptr, *mut POINT) -> i32; null(), &IID_TEX, &mut t, &mut off) < 0 { return; }
        let t = Com(t);
        // every 150 pictures: how long did the graphics card need?
        let (n, ask) = (self.asked.get() + 1, !self.clock.iter().any(|q| q.0.is_null()));
        self.asked.set(n % 150);
        if ask && n == 20 { vc!(self.ctx.0, 27, (Ptr); self.clock[0].0); vc!(self.ctx.0, 28, (Ptr); self.clock[1].0); }
        self.draw(&t, (off.x as f32, off.y as f32), time);
        if ask && n == 20 { vc!(self.ctx.0, 28, (Ptr); self.clock[2].0); vc!(self.ctx.0, 28, (Ptr); self.clock[0].0); }
        if ask && n == 30 { if let Some(ms) = self.took() { self.ms.set(ms); if ms > 3.0 && self.slow.get() < 2.0 { self.slow.set(self.slow.get() + 0.5) } } }
        vc!(self.surface.0, 4, () -> i32;);
    }
    /// Milliseconds of the picture that was measured, when the card has the answer
    unsafe fn took(&self) -> Option<f32> {
        let (mut d, mut a, mut b) = ([0u64; 2], 0u64, 0u64);
        let get = |q: &Com, p: *mut u64, n: u32| vc!(self.ctx.0, 29, (Ptr, *mut u64, u32, u32) -> i32; q.0, p, n, 0) == 0;
        (get(&self.clock[0], d.as_mut_ptr(), 16) && get(&self.clock[1], &mut a, 8) && get(&self.clock[2], &mut b, 8) && d[1] as u32 == 0 && d[0] > 0).then(|| b.saturating_sub(a) as f32 * 1000.0 / d[0] as f32)
    }
    /// It turned out too much for this card: size() must be asked again
    pub fn changed(&self) -> bool { self.slow.get() != self.slow_now }
    unsafe fn draw(&self, t: &Com, off: (f32, f32), time: f64) {
        let (c, mut rt) = (self.ctx.0, null_mut());
        if vc!(self.dev.0, 9, (Ptr, *const c_void, *mut Ptr) -> i32; t.0, null(), &mut rt) < 0 { return; }
        let rt = Com(rt);
        let ((w, h), (a, b), m) = ((self.size.0 as f32, self.size.1 as f32), self.look, self.mouse.get());
        let d = Told { size: [w, h, (time % 5000.0) as f32, off.0], a: [a.0, a.1, a.2, off.1], b: [b.0, b.1, b.2, 1.0], m: [m.0, m.1, 1.0, 0.0] };
        vc!(c, 48, (Ptr, u32, *const c_void, *const Told, u32, u32); self.told.0, 0, null(), &d, 0, 0);
        vc!(c, 33, (u32, *const Ptr, Ptr); 1, &rt.0, null_mut());
        vc!(c, 44, (u32, *const [f32; 6]); 1, &[off.0, off.1, w, h, 0.0, 1.0]);
        vc!(c, 17, (Ptr); null_mut());
        vc!(c, 24, (u32); 4);
        vc!(c, 11, (Ptr, *const Ptr, u32); self.vs.0, null(), 0);
        vc!(c, 23, (Ptr, *const Ptr, u32); null_mut(), null(), 0);
        vc!(c, 9, (Ptr, *const Ptr, u32); self.ps.0, null(), 0);
        vc!(c, 16, (u32, u32, *const Ptr); 0, 1, &self.told.0);
        vc!(c, 8, (u32, u32, *const Ptr); 0, 1, &self.dots.0);
        vc!(c, 35, (Ptr, *const f32, u32); null_mut(), null(), 0xffff_ffff);
        vc!(c, 36, (Ptr, u32); null_mut(), 0);
        vc!(c, 43, (Ptr); null_mut());
        vc!(c, 13, (u32, u32); 3, 0);
        vc!(c, 33, (u32, *const Ptr, Ptr); 0, null(), null_mut());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every background draws something, moves, and is not too bright to read on. FX_OUT = folder for the pictures, FX_TIME = also how long one takes.
    #[test]
    fn broken_on_purpose() { assert_eq!(1, 2) }
    #[test]
    fn all_of_them_draw() {
        unsafe {
            let g = Gfx::new();
            let c = |x: u32| crate::store::hex(x);
            let out = std::env::var("FX_OUT").ok();
            let look = std::env::var("FX_LOOK").ok().and_then(|x| x.parse::<usize>().ok()).map_or((c(0xDC2649), c(0x788CE6)), |i| { let t = crate::store::THEMES[i].1; (c(t[0]), c(t[1])) });
            for (kind, ..) in FX {
                let mut f = Fx::new(&g, kind, look).expect(kind);
                let (w, h) = if std::env::var("FX_SMALL").is_ok() { (340u32, 370u32) } else { (900, 620) };
                (f.size, f.fine) = ((w, h), 1.0);
                let tex = |usage: u32, bind: u32, cpu: u32| { let mut t = null_mut(); assert!(vc!(f.dev.0, 5, (*const [u32; 11], Ptr, *mut Ptr) -> i32; &[w, h, 1, 1, 87, 1, 0, usage, bind, cpu, 0], null_mut(), &mut t) >= 0); Com(t) };
                let (a, b) = (tex(0, 32, 0), tex(3, 0, 0x20000));
                let mut seen: Vec<Vec<u8>> = vec![];
                for t in [41.3, 47.9] {
                    f.draw(&a, (0.0, 0.0), t);
                    vc!(f.ctx.0, 47, (Ptr, Ptr); b.0, a.0);
                    #[repr(C)] struct Map { d: *const u8, row: u32, deep: u32 }
                    let mut m = Map { d: null(), row: 0, deep: 0 };
                    assert!(vc!(f.ctx.0, 14, (Ptr, u32, u32, u32, *mut Map) -> i32; b.0, 0, 1, 0, &mut m) >= 0);
                    let p: Vec<u8> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(m.d.add(y * m.row as usize), w as usize * 4).to_vec()).collect();
                    vc!(f.ctx.0, 15, (Ptr, u32); b.0, 0);
                    if let Some(o) = &out { std::fs::write(format!("{o}/{kind}-{}.raw", seen.len()), &p).unwrap() }
                    seen.push(p);
                }
                let light = |p: &[u8]| p.chunks(4).map(|c| *c[..3].iter().max().unwrap() as f64).sum::<f64>() / (w * h) as f64 / 255.0;
                let moved = seen[0].iter().zip(&seen[1]).filter(|(a, b)| a.abs_diff(**b) > 8).count() as f64 / seen[0].len() as f64;
                if std::env::var("FX_TIME").is_ok() { // what a picture costs the graphics card and the processor
                    let n = std::time::Instant::now();
                    for i in 0..400 { f.draw(&a, (0.0, 0.0), i as f64) }
                    let cpu = n.elapsed().as_secs_f64() * 1000.0 / 400.0;
                    vc!(f.ctx.0, 47, (Ptr, Ptr); b.0, a.0);
                    let mut q = [0u64; 2];
                    vc!(f.ctx.0, 14, (Ptr, u32, u32, u32, *mut [u64; 2]) -> i32; b.0, 0, 1, 0, &mut q);
                    vc!(f.ctx.0, 15, (Ptr, u32); b.0, 0);
                    println!("{kind}: {:.3} ms a picture, processor {cpu:.3} ms", n.elapsed().as_secs_f64() * 1000.0 / 400.0);
                }
                println!("{kind}: light {:.3} moved {moved:.3}", light(&seen[0]));
                assert!(light(&seen[0]) > 0.015 && light(&seen[0]) < 0.5 && moved > 0.005, "{kind}");
            }
        }
    }
}
