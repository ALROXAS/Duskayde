//! Reads text from the screen: a picture of a part of it (from outside, like any screenshot), and Windows' own text reader.
//! Everything stays on this PC.
use crate::{gfx::{Com, Ptr}, vc};
use std::{mem::zeroed, ptr::null_mut, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::Graphics::Gdi::*};

/// A piece of the screen, 4 bytes a dot (blue, green, red); x, y = where it lies on that screen
pub struct Shot { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub d: Vec<u8> }
impl Shot {
    pub fn dot(&self, x: i32, y: i32) -> [i32; 3] { let i = ((y * self.w + x) * 4) as usize; [self.d[i] as i32, self.d[i + 1] as i32, self.d[i + 2] as i32] }
    /// Rubs out a place (in dots of the screen)
    pub fn black(&mut self, l: i32, t: i32, r: i32, b: i32) {
        let (l, r) = ((l - self.x).clamp(0, self.w), (r - self.x).clamp(0, self.w));
        for y in (t - self.y).clamp(0, self.h)..(b - self.y).clamp(0, self.h) { self.d[((y * self.w + l) * 4) as usize..((y * self.w + r) * 4) as usize].fill(0) }
    }
}
pub fn light(p: [i32; 3]) -> i32 { (p[0] * 29 + p[1] * 150 + p[2] * 77) >> 8 }
/// Bright and without colour, as nearly all subtitles are
pub fn white(p: [i32; 3]) -> bool { light(p) > 170 && p.iter().max().unwrap() - p.iter().min().unwrap() < 70 }

/// left, top: the corner of the screen; the rest counts from there
pub unsafe fn shoot(left: i32, top: i32, x: i32, y: i32, w: i32, h: i32) -> Option<Shot> {
    if w < 8 || h < 8 { return None; }
    let scr = GetDC(null_mut());
    let dc = CreateCompatibleDC(scr);
    let mut bi: BITMAPINFO = zeroed();
    (bi.bmiHeader.biSize, bi.bmiHeader.biWidth, bi.bmiHeader.biHeight, bi.bmiHeader.biPlanes, bi.bmiHeader.biBitCount) = (size_of::<BITMAPINFOHEADER>() as u32, w, -h, 1, 32);
    let mut bits = null_mut();
    let bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let mut out = None;
    if !bm.is_null() {
        let old = SelectObject(dc, bm);
        if BitBlt(dc, 0, 0, w, h, scr, left + x, top + y, SRCCOPY) != 0 {
            GdiFlush();
            out = Some(Shot { x, y, w, h, d: std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec() });
        }
        SelectObject(dc, old);
        DeleteObject(bm);
    }
    DeleteDC(dc);
    ReleaseDC(null_mut(), scr);
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line { pub text: String, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub col: Option<[i32; 3]> }
impl Line { pub fn r(&self) -> f32 { self.x + self.w } pub fn b(&self) -> f32 { self.y + self.h } }

#[link(name = "windows.0.52.0")]
extern "system" {
    fn RoInitialize(kind: i32) -> i32;
    fn RoGetActivationFactory(name: Ptr, iid: *const GUID, out: *mut Ptr) -> i32;
    fn WindowsCreateString(s: *const u16, n: u32, out: *mut Ptr) -> i32;
    fn WindowsDeleteString(s: Ptr) -> i32;
    fn WindowsGetStringRawBuffer(s: Ptr, n: *mut u32) -> *const u16;
}
const OCR: GUID = GUID::from_u128(0x5bffa85a_3384_3540_9940_699120d428a8);
const LANG: GUID = GUID::from_u128(0x9b0252ac_0c27_44f8_b792_9793fb66c63e);
const BMP: GUID = GUID::from_u128(0xdf0385db_672f_4a9d_806e_c2442f343e86);
const BUF: GUID = GUID::from_u128(0x71af914d_c10f_484b_bc50_14bc623b3a27);
const BYTES: GUID = GUID::from_u128(0x905a0fef_bc53_11df_8c49_001e4fc686da);
pub const ASYNC: GUID = GUID::from_u128(0x00000036_0000_0000_c000_000000000046);

pub struct Hs(pub Ptr);
impl Hs { pub unsafe fn text(&self) -> String { let mut n = 0; let p = WindowsGetStringRawBuffer(self.0, &mut n); if n == 0 { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize)) } } unsafe fn new(s: &str) -> Hs { let (v, mut h): (Vec<u16>, Ptr) = (s.encode_utf16().collect(), null_mut()); WindowsCreateString(v.as_ptr(), v.len() as u32, &mut h); Hs(h) } }
impl Drop for Hs { fn drop(&mut self) { unsafe { WindowsDeleteString(self.0); } } }
pub unsafe fn factory(name: &str, iid: &GUID) -> Option<Com> { let mut p = null_mut(); (RoGetActivationFactory(Hs::new(name).0, iid, &mut p) >= 0 && !p.is_null()).then(|| Com(p)) }
pub unsafe fn get(o: &Com, i: usize) -> Option<Com> { let mut p = null_mut(); (vc!(o.0, i, (*mut Ptr) -> i32; &mut p) >= 0 && !p.is_null()).then(|| Com(p)) }
pub unsafe fn query(o: &Com, iid: &GUID) -> Option<Com> { let mut p = null_mut(); (vc!(o.0, 0, (*const GUID, *mut Ptr) -> i32; iid, &mut p) >= 0 && !p.is_null()).then(|| Com(p)) }
unsafe fn list(o: &Com) -> Vec<Com> {
    let mut n = 0u32;
    vc!(o.0, 7, (*mut u32) -> i32; &mut n);
    (0..n).filter_map(|i| { let mut p = null_mut(); (vc!(o.0, 6, (u32, *mut Ptr) -> i32; i, &mut p) >= 0 && !p.is_null()).then(|| Com(p)) }).collect()
}

/// Windows' text reader for English. Belongs to the thread that made it.
pub struct Reader { engine: Com, bmp: Com, buf: Com }
impl Reader {
    /// None = English is not among the languages Windows can read here
    pub unsafe fn new() -> Option<Reader> {
        RoInitialize(1);
        let (ocr, lang) = (factory("Windows.Media.Ocr.OcrEngine", &OCR)?, factory("Windows.Globalization.Language", &LANG)?);
        for tag in ["en-US", "en-GB", "en"] {
            let (t, mut l) = (Hs::new(tag), null_mut());
            if vc!(lang.0, 6, (Ptr, *mut Ptr) -> i32; t.0, &mut l) < 0 || l.is_null() { continue; }
            let (l, mut yes) = (Com(l), 0u8);
            vc!(ocr.0, 8, (Ptr, *mut u8) -> i32; l.0, &mut yes);
            let mut e = null_mut();
            if yes != 0 && vc!(ocr.0, 9, (Ptr, *mut Ptr) -> i32; l.0, &mut e) >= 0 && !e.is_null() {
                return Some(Reader { engine: Com(e), bmp: factory("Windows.Graphics.Imaging.SoftwareBitmap", &BMP)?, buf: factory("Windows.Storage.Streams.Buffer", &BUF)? });
            }
        }
        None
    }
    /// w x h dots of 4 bytes. Words far from each other on one line are buttons of their own.
    pub unsafe fn read(&self, w: i32, h: i32, d: &[u8]) -> Option<Vec<Line>> {
        let n = (w * h * 4) as u32;
        let mut b = null_mut();
        if vc!(self.buf.0, 6, (u32, *mut Ptr) -> i32; n, &mut b) < 0 || b.is_null() { return None; }
        let b = Com(b);
        vc!(b.0, 8, (u32) -> i32; n);
        let mut to: *mut u8 = null_mut();
        vc!(query(&b, &BYTES)?.0, 3, (*mut *mut u8) -> i32; &mut to);
        if to.is_null() || d.len() < n as usize { return None; }
        std::ptr::copy_nonoverlapping(d.as_ptr(), to, n as usize);
        let mut pic = null_mut();
        if vc!(self.bmp.0, 10, (Ptr, i32, i32, i32, i32, *mut Ptr) -> i32; b.0, 87, w, h, 2, &mut pic) < 0 || pic.is_null() { return None; }
        let (pic, mut op) = (Com(pic), null_mut());
        if vc!(self.engine.0, 6, (Ptr, *mut Ptr) -> i32; pic.0, &mut op) < 0 || op.is_null() { return None; }
        let op = Com(op);
        let (info, from) = (query(&op, &ASYNC)?, Instant::now());
        loop {
            let mut st = 0;
            vc!(info.0, 7, (*mut i32) -> i32; &mut st);
            if st == 1 { break; }
            if st > 1 || from.elapsed().as_secs() >= 5 { return None; }
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut out = vec![];
        for l in list(&get(&get(&op, 8)?, 6)?) {
            let mut words: Vec<Line> = vec![];
            for x in list(&get(&l, 6)?) {
                let (mut r, mut s, mut n) = ([0f32; 4], null_mut(), 0);
                vc!(x.0, 6, (*mut [f32; 4]) -> i32; &mut r);
                vc!(x.0, 7, (*mut Ptr) -> i32; &mut s);
                let s = Hs(s);
                let p = WindowsGetStringRawBuffer(s.0, &mut n);
                words.push(Line { text: String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize)), x: r[0], y: r[1], w: r[2], h: r[3], col: None });
            }
            let mid = |l: &[Line]| { let mut h: Vec<f32> = l.iter().map(|x| x.h).collect(); h.sort_by(f32::total_cmp); h[h.len() / 2] };
            if words.is_empty() { continue; }
            let gap = mid(&words) * 1.6;
            let mut from = 0;
            for i in 1..=words.len() {
                if i < words.len() && words[i].x - words[i - 1].r() <= gap { continue; }
                let g = &words[from..i];
                let (x, y) = (g.iter().map(|x| x.x).fold(9e9, f32::min), g.iter().map(|x| x.y).fold(9e9, f32::min));
                out.push(Line { text: g.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" "), x, y, w: g.iter().map(Line::r).fold(0.0, f32::max) - x, h: mid(g), col: None });
                from = i;
            }
        }
        Some(out)
    }
    /// Reads a picture of the screen; first only the white writing (most subtitles), everything when asked or when that finds nothing.
    pub unsafe fn screen(&self, s: &Shot, all: bool, most: i32) -> Vec<Line> {
        let step = ((s.h as f32 / most.max(1) as f32).round() as i32).max(1);
        let (w, h) = (s.w / step, s.h / step);
        let make = |f: &dyn Fn([i32; 3]) -> [u8; 4]| { let mut d = Vec::with_capacity((w * h * 4) as usize); for y in 0..h { for x in 0..w { d.extend(f(s.dot(x * step, y * step))) } } d };
        let mut l = self.read(w, h, &make(&|p| if white(p) { [0, 0, 0, 255] } else { [255; 4] })).unwrap_or_default();
        if all || l.is_empty() {
            for x in self.read(w, h, &make(&|p| [p[0] as u8, p[1] as u8, p[2] as u8, 255])).unwrap_or_default() {
                match l.iter_mut().find(|o| lap(o, &x) > 0.5) { None => l.push(x), Some(o) => if clean(&x.text) > clean(&o.text) { *o = x } }
            }
        }
        for x in &mut l { let k = step as f32; (x.x, x.y, x.w, x.h) = (x.x * k + s.x as f32, x.y * k + s.y as f32, x.w * k, x.h * k) }
        l.retain(|x| !x.text.trim().is_empty());
        l
    }
}
/// How much two lines lie over each other, of the smaller one
fn lap(a: &Line, b: &Line) -> f32 {
    let i = (a.r().min(b.r()) - a.x.max(b.x)).max(0.0) * (a.b().min(b.b()) - a.y.max(b.y)).max(0.0);
    i / (a.w * a.h).min(b.w * b.h).max(1.0)
}
fn clean(s: &str) -> i32 { s.chars().map(|c| if c.is_ascii_alphanumeric() || " .,'!?:;\"-()…’‘“”/%&".contains(c) { 1 } else { -4 }).sum() }

#[cfg(test)]
mod tests {
    use super::*;
    /// READ_PIC = a picture: what Windows reads in it, and how long it takes
    #[test]
    fn reads_picture() {
        let Ok(f) = std::env::var("READ_PIC") else { return };
        unsafe {
            crate::gfx::co_start();
            let p = crate::gfx::pixels(std::path::Path::new(&f), 4000, 4000).unwrap();
            let s = Shot { x: 0, y: 0, w: p.w as i32, h: p.h as i32, d: p.d };
            std::thread::spawn(move || {
                let r = Reader::new().expect("English");
                for all in [false, true] {
                    let t = Instant::now();
                    let l = r.screen(&s, all, 1440);
                    println!("READ all={all} {}x{} {} ms", s.w, s.h, t.elapsed().as_millis());
                    for x in l { println!("READ   {:?} at {:.0},{:.0} {:.0}x{:.0}", x.text, x.x, x.y, x.w, x.h) }
                }
                for (w, h) in [(1500, 320), (2560, 1440)] { let t = Instant::now(); let n = 5; for _ in 0..n { shoot(0, 0, 0, 0, w, h).unwrap(); } println!("READ picture {w}x{h} {} ms", t.elapsed().as_millis() / n); }
            }).join().unwrap();
        }
    }
}
