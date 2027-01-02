//! Your own picture or GIF as a background. A thread reads it; the window only takes the next picture when it is time.
use crate::{gfx::*, vc};
use std::{path::{Path, PathBuf}, ptr::{null, null_mut}, sync::{mpsc::*, Arc}, time::{Duration, Instant}};

type Frame = (Arc<Pix>, u32); // the picture, and for how many milliseconds
const KEEP: usize = 64 << 20; // a GIF up to this size in memory is read once; a bigger one again in every round
pub struct Photo { rx: Receiver<Frame>, pub v: Visual, size: (f32, f32), seen: (f32, f32), z: f32, last: Option<Arc<Pix>>, due: Instant, shown: bool }

impl Photo {
    /// w x h: dots it has to cover
    pub unsafe fn new(g: &Gfx, f: PathBuf, w: f32, h: f32) -> Photo {
        let (tx, rx) = sync_channel(2);
        std::thread::spawn(move || { let co = co_start(); read(&f, w as u32, h as u32, &tx); if co { co_stop() } });
        let mut v = g.visual();
        g.fade(&mut v);
        let mut p = Photo { rx, v, size: (1.0, 1.0), seen: (1.0, 1.0), z: 1.0, last: None, due: Instant::now(), shown: false };
        if let Ok(x) = p.rx.recv_timeout(Duration::from_millis(600)) { p.show(g, x) }
        p
    }
    unsafe fn show(&mut self, g: &Gfx, (p, ms): Frame) {
        let p = if p.w.max(p.h) > MOST { Arc::new(middle(&p)) } else { p };
        self.size = (p.w as f32, p.h as f32);
        self.last = Some(p);
        self.draw(g);
        let now = Instant::now();
        self.due = if now.duration_since(self.due).as_millis() > 200 { now } else { self.due } + Duration::from_millis(ms as u64);
        self.shown = true;
    }
    /// Drawn as big as it is seen, so the edges stay soft; of a long one only the middle that can be seen: a graphics card has no room for more than 16384 dots
    unsafe fn draw(&self, g: &Gfx) {
        let Some((b, (w, h))) = self.last.as_ref().and_then(|p| Some((g.bitmap(p)?, (self.size.0 * self.z, self.size.1 * self.z)))) else { return };
        let (sw, sh) = self.seen;
        g.paint(&self.v, sw, sh, 1.0, |q| q.image(&b, rect((sw - w) / 2.0, (sh - h) / 2.0, w, h), 1.0));
    }
    /// Covers w x h, "more" times bigger. Says how big the part of it is that is there, always its middle
    pub unsafe fn fit(&mut self, g: &Gfx, w: f32, h: f32, more: f32) -> (f32, f32) {
        let z = (w / self.size.0).max(h / self.size.1) * more;
        let seen = ((self.size.0 * z).min(w * more + 2.0), (self.size.1 * z).min(h * more + 2.0));
        if (z - self.z).abs() > 0.0001 || seen != self.seen { (self.z, self.seen) = (z, seen); self.draw(g) }
        seen
    }
    pub unsafe fn step(&mut self, g: &Gfx) {
        if self.shown && Instant::now() < self.due { return; }
        if let Ok(x) = self.rx.try_recv() { self.show(g, x) }
    }
}

const MOST: u32 = 8192;
/// The middle of a picture that is too long for a graphics card
fn middle(p: &Pix) -> Pix {
    let (w, h) = (p.w.min(MOST), p.h.min(MOST));
    let (x, y) = ((p.w - w) / 2, (p.h - h) / 2);
    Pix { w, h, d: (y..y + h).flat_map(|r| { let a = (r as usize * p.w as usize + x as usize) * 4; &p.d[a..a + w as usize * 4] }).copied().collect() }
}

/// Is it a picture Windows can open?
pub unsafe fn opens(f: &Path) -> bool { pixels(f, 32, 32).is_some() }

unsafe fn read(f: &Path, w: u32, h: u32, tx: &SyncSender<Frame>) {
    let gif = std::fs::read(f).ok().filter(|b| b.starts_with(b"GIF8"));
    let parts = gif.as_ref().map_or(vec![], |b| layout(b).1);
    if parts.len() < 2 { if let Some(p) = pixels(f, w.max(64), h.max(64)) { let _ = tx.send((Arc::new(p), u32::MAX >> 4)); } return; }
    let b = gif.unwrap();
    let (cw, ch) = layout(&b).0;
    let mut kept: Vec<Frame> = vec![];
    let keep = cw as usize * ch as usize * 4 * parts.len() <= KEEP;
    loop {
        let Some(d) = Decoder::new(&b) else { return };
        let mut full = vec![0u8; cw as usize * ch as usize * 4];
        let mut any = false;
        for (i, q) in parts.iter().enumerate() {
            let before = (q.after == 3).then(|| full.clone());
            if let Some(p) = d.frame(i as u32) {
                any = true;
                for y in 0..p.h.min(ch.saturating_sub(q.y)) {
                    for x in 0..p.w.min(cw.saturating_sub(q.x)) {
                        let s = (y * p.w + x) as usize * 4;
                        if p.d[s + 3] > 127 { let t = ((y + q.y) * cw + x + q.x) as usize * 4; full[t..t + 4].copy_from_slice(&p.d[s..s + 4]) }
                    }
                }
            }
            let x = (Arc::new(Pix { w: cw, h: ch, d: full.clone() }), q.ms);
            if keep { kept.push(x.clone()) }
            if tx.send(x).is_err() { return; }
            if let Some(b) = before { full = b } else if q.after == 2 {
                for y in q.y..(q.y + q.h).min(ch) { let a = (y * cw + q.x.min(cw)) as usize * 4; let e = (y * cw + (q.x + q.w).min(cw)) as usize * 4; full[a..e].fill(0) }
            }
        }
        if !any { return; }
        if keep { drop(d); drop(b); loop { for x in &kept { if tx.send(x.clone()).is_err() { return; } } } }
    }
}

/// Every picture of a GIF for a small place: the empty room around all of them gone, the longer side n dots. Empty = it does not move
pub fn small(f: &Path, n: u32) -> Vec<(Pix, u32)> {
    let Some(((cw, ch), l)) = std::fs::read(f).ok().filter(|b| b.starts_with(b"GIF8")).map(|b| layout(&b)) else { return vec![] };
    if l.len() < 2 || cw == 0 || ch == 0 || cw as u64 * ch as u64 > 16_000_000 { return vec![]; }
    let (tx, rx) = sync_channel(2);
    let g = f.to_path_buf();
    std::thread::spawn(move || unsafe { let co = co_start(); read(&g, cw, ch, &tx); if co { co_stop() } });
    // the first round: where anything is
    let (mut x0, mut y0, mut x1, mut y1) = (cw, ch, 0, 0);
    for _ in 0..l.len() {
        let Ok((p, _)) = rx.recv() else { return vec![] };
        for y in 0..ch { for x in 0..cw { if p.d[((y * cw + x) * 4 + 3) as usize] > 24 { (x0, x1, y0, y1) = (x0.min(x), x1.max(x + 1), y0.min(y), y1.max(y + 1)) } } }
    }
    if x1 <= x0 { return vec![]; }
    let (w, h) = (x1 - x0, y1 - y0);
    let z = (w.max(h) as f32 / n as f32).max(1.0);
    let (nw, nh) = (((w as f32 / z).round() as u32).max(1), ((h as f32 / z).round() as u32).max(1));
    // the second: made small, every dot the middle of those it stands for
    (0..l.len().min(600)).map_while(|_| rx.recv().ok()).map(|(p, ms)| {
        let mut d = Vec::with_capacity((nw * nh * 4) as usize);
        for y in 0..nh { for x in 0..nw {
            let (a, b) = (x0 + x * w / nw, x0 + ((x + 1) * w / nw).max(x * w / nw + 1));
            let (c, e) = (y0 + y * h / nh, y0 + ((y + 1) * h / nh).max(y * h / nh + 1));
            let mut s = [0u32; 4];
            for v in c..e { for u in a..b { let i = ((v * cw + u) * 4) as usize; for k in 0..4 { s[k] += p.d[i + k] as u32 } } }
            let m = (e - c) * (b - a);
            d.extend(s.map(|v| ((v + m / 2) / m) as u8));
        } }
        (Pix { w: nw, h: nh, d }, ms)
    }).collect()
}

/// One picture of a GIF: its place, how long it stays, what happens to it after (2 = wiped, 3 = as it was before)
#[derive(Debug, PartialEq, Clone, Copy)]
struct Part { x: u32, y: u32, w: u32, h: u32, ms: u32, after: u8 }
/// Walks through the blocks of a GIF: its size, its pictures. A broken one gives what came before the break.
fn layout(b: &[u8]) -> ((u32, u32), Vec<Part>) {
    let n = |i: usize| b.get(i).map_or(0, |x| *x as usize);
    let two = |i: usize| (n(i) | n(i + 1) << 8) as u32;
    let table = |f: usize| if f & 128 != 0 { 3 << ((f & 7) + 1) } else { 0 };
    let (size, mut i) = ((two(6), two(8)), 13 + table(n(10)));
    let skip = |mut i: usize| { while n(i) != 0 { i += n(i) + 1 } i + 1 };
    let (mut l, mut ms, mut after) = (vec![], 100, 0);
    while i < b.len() {
        match n(i) {
            0x21 => { if n(i + 1) == 0xF9 { after = (n(i + 3) >> 2 & 7) as u8; ms = match two(i + 4) { 0 | 1 => 100, t => t * 10 } } i = skip(i + 2) }
            0x2C => {
                l.push(Part { x: two(i + 1), y: two(i + 3), w: two(i + 5), h: two(i + 7), ms, after });
                (ms, after) = (100, 0);
                i = skip(i + 10 + table(n(i + 9)) + 1);
            }
            _ => break,
        }
    }
    (size, l)
}

struct Decoder { f: Com, d: Com }
impl Decoder {
    unsafe fn new(b: &[u8]) -> Option<Decoder> {
        let st = windows_sys::Win32::UI::Shell::SHCreateMemStream(b.as_ptr(), b.len() as u32);
        if st.is_null() { return None; }
        let (st, f, mut d) = (Com(st as Ptr), wic()?, null_mut());
        (vc!(f.0, 4, (Ptr, *const std::ffi::c_void, u32, *mut Ptr) -> i32; st.0, null(), 0, &mut d) >= 0).then(|| Decoder { f, d: Com(d) })
    }
    unsafe fn frame(&self, i: u32) -> Option<Pix> {
        let (mut fr, mut cv, mut w, mut h) = (null_mut(), null_mut(), 0u32, 0u32);
        if vc!(self.d.0, 13, (u32, *mut Ptr) -> i32; i, &mut fr) < 0 { return None; }
        let fr = Com(fr);
        if vc!(self.f.0, 10, (*mut Ptr) -> i32; &mut cv) < 0 { return None; }
        let cv = Com(cv);
        if vc!(cv.0, 8, (Ptr, *const windows_sys::core::GUID, u32, Ptr, f64, u32) -> i32; fr.0, &PBGRA, 0, null_mut(), 0.0, 0) < 0 { return None; }
        if vc!(cv.0, 3, (*mut u32, *mut u32) -> i32; &mut w, &mut h) < 0 { return None; }
        let mut d = vec![0u8; w as usize * h as usize * 4];
        (vc!(cv.0, 7, (*const std::ffi::c_void, u32, u32, *mut u8) -> i32; null(), w * 4, d.len() as u32, d.as_mut_ptr()) >= 0).then_some(Pix { w, h, d })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 4 x 4: a full red picture, then a small blue one at (2, 2) that is wiped, then a green dot at (0, 0)
    fn gif() -> Vec<u8> {
        let mut b = b"GIF89a\x04\x00\x04\x00\x91\x00\x00".to_vec();
        b.extend([0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 255, 0]);
        for (x, y, n, c, ms, after) in [(0u8, 0u8, 4u8, 1u8, 5u8, 1u8), (2, 2, 2, 2, 20, 2), (0, 0, 1, 3, 0, 1)] {
            b.extend([0x21, 0xF9, 4, after << 2, ms, 0, 0, 0, 0x2C, x, 0, y, 0, n, 0, n, 0, 0, 2]);
            // codes of 3 bits: clear before every dot, so the code size never grows
            let (mut bits, mut v) = (0u32, vec![]);
            let mut acc = 0u64;
            for code in (0..n as usize * n as usize).flat_map(|_| [4u64, c as u64]).chain([5]) { acc |= code << bits; bits += 3; while bits >= 8 { v.push(acc as u8); acc >>= 8; bits -= 8 } }
            if bits > 0 { v.push(acc as u8) }
            b.push(v.len() as u8); b.extend(v); b.push(0);
        }
        b.push(0x3B);
        b
    }
    #[test]
    fn a_long_one_keeps_its_middle() {
        let p = Pix { w: 2, h: MOST + 4, d: (0..(MOST + 4) * 2).flat_map(|i| (i / 2).to_le_bytes()).collect() };
        let m = middle(&p);
        assert_eq!((m.w, m.h, m.d.len(), &m.d[..4], &m.d[m.d.len() - 4..]), (2, MOST, MOST as usize * 8, &2u32.to_le_bytes()[..], &(MOST + 1).to_le_bytes()[..]));
    }
    #[test]
    fn a_gif_is_put_together() {
        let b = gif();
        let (s, l) = layout(&b);
        assert_eq!((s, l.len(), l[0].ms, l[1], l[2].ms), ((4, 4), 3, 50, Part { x: 2, y: 2, w: 2, h: 2, ms: 200, after: 2 }, 100));
        let f = std::env::temp_dir().join("nd-test.gif");
        std::fs::write(&f, b).unwrap();
        let (tx, rx) = sync_channel(2);
        let g = f.clone();
        std::thread::spawn(move || unsafe { co_start(); read(&g, 100, 100, &tx) });
        for round in 0..3 {
            let l: Vec<Frame> = (0..3).map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
            let dot = |i: usize, x: usize, y: usize| { let a = (y * 4 + x) * 4; let p = &l[i].0.d; [p[a + 2], p[a + 1], p[a], p[a + 3]] };
            assert_eq!((dot(0, 3, 3), dot(1, 3, 3), dot(1, 0, 0), dot(2, 0, 0), dot(2, 3, 3)), ([255, 0, 0, 255], [0, 0, 255, 255], [255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 0, 0]), "round {round}");
        }
        let l = small(&f, 2);
        assert_eq!((l.len(), l[0].0.w, l[0].0.h, l[0].1, &l[0].0.d[..4], &l[1].0.d[12..]), (3, 2, 2, 50, &[0u8, 0, 255, 255][..], &[255u8, 0, 0, 255][..]));
        layout(&[0x21; 40]); layout(b"GIF89a"); // broken ones end
    }
}
