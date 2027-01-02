//! Drawing: Direct2D / DirectWrite / WIC, shown through DirectComposition. Called through their COM tables directly,
//! so the program needs no big library. Everything moving is a "visual" the GPU shifts: nothing is redrawn to animate.
use std::{ffi::c_void, ptr::{null, null_mut}};
use windows_sys::{core::GUID, Win32::{Foundation::{HWND, POINT}, System::Com::{CoCreateInstance, CoInitializeEx}}};

pub type Ptr = *mut c_void;

/// Calls method number $i of a COM object: vc!(obj, index, (arg types) -> ret; args)
#[macro_export]
macro_rules! vc {
    ($o:expr, $i:expr, ($($t:ty),*) $(-> $r:ty)?; $($a:expr),*) => {{
        let o = $o as *mut *mut *const std::ffi::c_void;
        let f: unsafe extern "system" fn(*mut std::ffi::c_void $(, $t)*) $(-> $r)? = std::mem::transmute(*(*o).add($i));
        f(o as *mut std::ffi::c_void $(, $a)*)
    }};
}

/// Owns one COM reference.
pub struct Com(pub Ptr);
impl Com { /// The same thing, held once more
    pub unsafe fn twin(&self) -> Com { vc!(self.0, 1, () -> u32;); Com(self.0) } }
impl Drop for Com {
    fn drop(&mut self) {
        if !self.0.is_null() { unsafe { vc!(self.0, 2, () -> u32;); } }
    }
}

#[link(name = "windows.0.52.0")]
extern "system" {
    fn D3D11CreateDevice(adapter: Ptr, kind: i32, sw: Ptr, flags: u32, levels: *const i32, n: u32, sdk: u32, dev: *mut Ptr, lvl: *mut i32, ctx: *mut Ptr) -> i32;
}
#[link(name = "windows.0.52.0")]
extern "system" { fn D2D1CreateDevice(dxgi: Ptr, props: *const c_void, dev: *mut Ptr) -> i32; }
#[link(name = "windows.0.52.0")]
extern "system" { fn DWriteCreateFactory(kind: i32, iid: *const GUID, out: *mut Ptr) -> i32; }
#[link(name = "windows.0.52.0")]
extern "system" { fn DCompositionCreateDevice2(dev: Ptr, iid: *const GUID, out: *mut Ptr) -> i32; }

const IID_DXGI: GUID = GUID::from_u128(0x54ec77fa_1377_44e6_8c32_88fd5f44c84c);
const IID_DCOMP: GUID = GUID::from_u128(0x5f4633fe_1e08_4cb8_8c75_ce24333f5602);
const IID_D2DCTX: GUID = GUID::from_u128(0xe8f7fe7a_191c_466d_ad95_975678bda998);
const IID_DWRITE: GUID = GUID::from_u128(0xb859ee5a_d838_4b5b_a2e8_1adc7d93db48);
const CLSID_WIC: GUID = GUID::from_u128(0xcacaf262_9370_4615_a13b_9f5539da4c0a);
const IID_WIC: GUID = GUID::from_u128(0xec5ec8a9_c395_4314_9c77_54d7a935ff70);
pub const PBGRA: GUID = GUID::from_u128(0x6fddc324_4e03_4bfe_b185_3d77768dc910);

#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)] pub struct Color(pub f32, pub f32, pub f32, pub f32);
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)] pub struct Rect { pub l: f32, pub t: f32, pub r: f32, pub b: f32 }
#[repr(C)] struct Round { r: Rect, rx: f32, ry: f32 }
type Mat = [f32; 6];

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { l: x, t: y, r: x + w, b: y + h } }
impl Color { pub fn a(self, a: f32) -> Color { Color(self.0, self.1, self.2, a) } }
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn ok(hr: i32, what: &str) { if hr < 0 { panic!("{what}: {hr:#x}") } }

pub unsafe fn wic() -> Option<Com> { let mut f = null_mut(); (CoCreateInstance(&CLSID_WIC, null_mut(), 1, &IID_WIC, &mut f) >= 0).then(|| Com(f)) }
/// A picture in memory, 4 bytes a dot
pub struct Pix { pub w: u32, pub h: u32, pub d: Vec<u8> }
/// For a thread that uses COM; true = it must be ended again
pub unsafe fn co_start() -> bool { CoInitializeEx(null(), 2) >= 0 }
pub unsafe fn co_stop() { windows_sys::Win32::System::Com::CoUninitialize() }
/// Reads a picture file on any thread, made smaller so that it still covers w x h. The window never waits for it.
pub unsafe fn pixels(path: &std::path::Path, w: u32, h: u32) -> Option<Pix> {
    let b = std::fs::read(path).ok()?;
    let st = windows_sys::Win32::UI::Shell::SHCreateMemStream(b.as_ptr(), b.len() as u32);
    if st.is_null() { return None; }
    let st = Com(st as Ptr);
    let (mut f, mut d, mut fr, mut cv, mut sc) = (null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
    if CoCreateInstance(&CLSID_WIC, null_mut(), 1, &IID_WIC, &mut f) < 0 { return None; }
    let f = Com(f);
    if vc!(f.0, 4, (Ptr, *const c_void, u32, *mut Ptr) -> i32; st.0, null(), 0, &mut d) < 0 { return None; }
    let d = Com(d);
    if vc!(d.0, 13, (u32, *mut Ptr) -> i32; 0, &mut fr) < 0 { return None; }
    let fr = Com(fr);
    if vc!(f.0, 10, (*mut Ptr) -> i32; &mut cv) < 0 { return None; }
    let cv = Com(cv);
    if vc!(cv.0, 8, (Ptr, *const GUID, u32, Ptr, f64, u32) -> i32; fr.0, &PBGRA, 0, null_mut(), 0.0, 0) < 0 { return None; }
    let (mut iw, mut ih) = (0u32, 0u32);
    if vc!(cv.0, 3, (*mut u32, *mut u32) -> i32; &mut iw, &mut ih) < 0 || iw == 0 || ih == 0 { return None; }
    let z = (w as f32 / iw as f32).max(h as f32 / ih as f32).min(1.0);
    let (w, h) = (((iw as f32 * z).round() as u32).max(1), ((ih as f32 * z).round() as u32).max(1));
    if vc!(f.0, 11, (*mut Ptr) -> i32; &mut sc) < 0 { return None; }
    let sc = Com(sc);
    if vc!(sc.0, 8, (Ptr, u32, u32, u32) -> i32; cv.0, w, h, 3) < 0 { return None; }
    let mut d = vec![0u8; w as usize * h as usize * 4];
    (vc!(sc.0, 7, (*const c_void, u32, u32, *mut u8) -> i32; null(), w * 4, d.len() as u32, d.as_mut_ptr()) >= 0).then_some(Pix { w, h, d })
}

/// shade: how dark the shadow under a text is, for backgrounds you can see through
/// face: another font for a while, empty = the usual one
/// flip: the window is seen in a mirror (Arabic, from the right), so what must not be is turned back
pub struct Gfx { pub flip: std::cell::Cell<bool>, pub face: std::cell::Cell<&'static str>, pub shade: std::cell::Cell<f32>, pub tint: std::cell::Cell<Option<crate::tint::Tint>>, pub form: std::cell::Cell<Form>, d3d: Com, _d2d: Com, dc: Com, dw: Com, wic: Com, pub comp: Com,
    /// Everything painted from now on comes softly over what was there, for so many seconds; nothing is seen before all of it is painted
    over: std::cell::Cell<f32>, soft: std::cell::RefCell<Vec<std::rc::Rc<Melt>>>, pub deep: std::cell::Cell<bool> }

#[derive(Clone, Copy, PartialEq)] pub enum Al { L, C, R }

static PATIENT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The graphics card may be away for up to 20 seconds: waits for it before the slow way is taken
pub fn patient() { PATIENT.store(40, std::sync::atomic::Ordering::Relaxed) }

impl Gfx {
    /// The driver was replaced or hung: nothing drawn from now on is ever seen. We start anew (fell.rs)
    pub unsafe fn alive(&self) { ok(vc!(self.d3d.0, 39, () -> i32;), "the graphics card went away") }
    pub unsafe fn new() -> Gfx {
        CoInitializeEx(null(), 2);
        let (mut d3d, mut dxgi, mut d2d, mut dc, mut dw, mut wic, mut comp) = (null_mut(), null_mut(), null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        // graphics card first, Windows' software renderer when there is none
        let mut left = PATIENT.load(std::sync::atomic::Ordering::Relaxed);
        while { let bad = D3D11CreateDevice(null_mut(), 1, null_mut(), 0x20, null(), 0, 7, &mut d3d, null_mut(), null_mut()) < 0; bad && left > 0 } { left -= 1; std::thread::sleep(std::time::Duration::from_millis(500)) }
        if d3d.is_null() {
            ok(D3D11CreateDevice(null_mut(), 5, null_mut(), 0x20, null(), 0, 7, &mut d3d, null_mut(), null_mut()), "d3d11");
        }
        let d3d = Com(d3d);
        ok(vc!(d3d.0, 0, (*const GUID, *mut Ptr) -> i32; &IID_DXGI, &mut dxgi), "dxgi");
        let dxgi = Com(dxgi);
        ok(D2D1CreateDevice(dxgi.0, null(), &mut d2d), "d2d");
        let d2d = Com(d2d);
        ok(vc!(d2d.0, 4, (u32, *mut Ptr) -> i32; 0, &mut dc), "d2d context");
        ok(DWriteCreateFactory(0, &IID_DWRITE, &mut dw), "dwrite");
        ok(CoCreateInstance(&CLSID_WIC, null_mut(), 1, &IID_WIC, &mut wic), "wic");
        ok(DCompositionCreateDevice2(d2d.0, &IID_DCOMP, &mut comp), "dcomp");
        Gfx { flip: Default::default(), face: Default::default(), shade: Default::default(), tint: Default::default(), form: std::cell::Cell::new(Form::NONE), d3d, _d2d: d2d, dc: Com(dc), dw: Com(dw), wic: Com(wic), comp: Com(comp), over: Default::default(), soft: Default::default(), deep: Default::default() }
    }

    /// The graphics card itself: Direct3D, DXGI
    pub unsafe fn device(&self) -> Option<(Com, Com)> {
        let ask = |id: &GUID| { let mut p = null_mut(); (vc!(self.d3d.0, 0, (*const GUID, *mut Ptr) -> i32; id, &mut p) >= 0).then(|| Com(p)) };
        Some((ask(&GUID::from_u128(0xdb6f6ddb_ac77_4e88_8253_819df9bbf140))?, ask(&IID_DXGI)?))
    }

    /// Shows a visual in a window, for as long as you keep what this returns.
    pub unsafe fn attach(&self, hwnd: HWND, root: &Visual) -> Com {
        let mut t = null_mut();
        ok(vc!(self.comp.0, 24, (HWND, i32, *mut Ptr) -> i32; hwnd, 1, &mut t), "target");
        vc!(t, 3, (Ptr) -> i32; root.v.0);
        Com(t)
    }
    pub unsafe fn commit(&self) { if self.over.get() == 0.0 { vc!(self.comp.0, 3, () -> i32;); } }
    /// Another look for all of it: f paints it anew, then the graphics card alone takes the old pictures away, at every refresh of the screen and all at the same time. cool() when the time is over
    pub unsafe fn melt(&self, secs: f32) { self.cool(); self.over.set(secs) }
    pub unsafe fn melted(&self) { self.over.set(0.0); self.commit() }
    pub unsafe fn cool(&self) { let l = std::mem::take(&mut *self.soft.borrow_mut()); if l.is_empty() { return; } for m in &l { m.end() } self.commit() }
    /// Opacity from a to b, soft at both ends
    unsafe fn glide(&self, v: &mut Visual, a: f32, b: f32, secs: f32) {
        self.fade(v);
        let mut x = null_mut();
        if vc!(self.comp.0, 23, (*mut Ptr) -> i32; &mut x) < 0 || x.is_null() { return v.opacity(b); }
        let (x, d) = (Com(x), b - a);
        vc!(x.0, 5, (f64, f32, f32, f32, f32) -> i32; 0.0, a, 0.0, 3.0 * d / (secs * secs), -2.0 * d / (secs * secs * secs));
        vc!(x.0, 8, (f64, f32) -> i32; secs as f64, b);
        if let Some(e) = &v.fx { vc!(e.0, 3, (Ptr) -> i32; x.0); }
    }
    /// Waits until the screen took the last commit: one step per screen refresh while something moves.
    pub unsafe fn wait(&self) { vc!(self.comp.0, 4, () -> i32;); }

    pub unsafe fn visual(&self) -> Visual {
        let mut v = null_mut();
        ok(vc!(self.comp.0, 6, (*mut Ptr) -> i32; &mut v), "visual");
        Visual { v: Com(v), fx: None, had: Default::default(), melt: Default::default() }
    }
    pub unsafe fn fade(&self, v: &mut Visual) {
        let mut e = null_mut();
        ok(vc!(self.comp.0, 21, (*mut Ptr) -> i32; &mut e), "effect");
        vc!(v.v.0, 10, (Ptr) -> i32; e);
        v.fx = Some(Com(e));
    }
    /// Something that turns by itself: the graphics card does it, no program has to
    pub unsafe fn wheel(&self) -> Com { let mut t = null_mut(); ok(vc!(self.comp.0, 12, (*mut Ptr) -> i32; &mut t), "wheel"); Com(t) }
    pub unsafe fn wheel_mid(&self, w: &Com, r: f32) { vc!(w.0, 6, (f32) -> i32; r); vc!(w.0, 8, (f32) -> i32; r); }
    /// From this angle on, so many degrees in a second; 0 = it stands
    pub unsafe fn wheel_turn(&self, w: &Com, from: f32, speed: f32) {
        if speed == 0.0 { vc!(w.0, 4, (f32) -> i32; from); return; }
        let mut a = null_mut();
        if vc!(self.comp.0, 23, (*mut Ptr) -> i32; &mut a) < 0 || a.is_null() { return; }
        let a = Com(a);
        vc!(a.0, 5, (f64, f32, f32, f32, f32) -> i32; 0.0, from, speed, 0.0, 0.0);
        vc!(w.0, 3, (Ptr) -> i32; a.0);
    }
    /// Rounded clip for a visual (and everything in it).
    pub unsafe fn round_clip(&self, v: &Visual, w: f32, h: f32, rad: f32) {
        let mut c = null_mut();
        ok(vc!(self.comp.0, 22, (*mut Ptr) -> i32; &mut c), "clip");
        let c = Com(c);
        for (i, x) in [(4, 0.0), (6, 0.0), (8, w), (10, h)] { vc!(c.0, i, (f32) -> i32; x); }
        for i in (12..=26).step_by(2) { vc!(c.0, i, (f32) -> i32; rad); }
        vc!(v.v.0, 13, (Ptr) -> i32; c.0);
    }

    /// Draws a picture once into GPU memory and puts it in the visual. k = screen scale.
    pub unsafe fn paint(&self, v: &Visual, w: f32, h: f32, k: f32, f: impl FnOnce(&Pen)) {
        self.deep.set(false);
        let s = self.sheet(w, h, k, f);
        self.put(v, s, ((w * k).ceil() as u32, (h * k).ceil() as u32));
    }
    unsafe fn put(&self, v: &Visual, s: Com, size: (u32, u32)) {
        let secs = self.over.get();
        let was = v.had.take();
        if let Some((old, _)) = was.filter(|x| secs > 0.0 && x.1 == size && size.0 > 2 && v.melting().is_none()) {
            let below = |a: f32, b: f32, t: f32, s: &Com| { let mut x = self.visual(); self.glide(&mut x, a, b, t); vc!(x.v.0, 15, (Ptr) -> i32; s.0); vc!(v.v.0, 16, (Ptr, i32, Ptr) -> i32; x.v.0, 1, null_mut()); x };
            // the old one lies over the new one and goes. What one can look through comes in quickly below it, so that it is never there twice; glass is simply there
            let out = below(1.0, 0.0, secs, &old);
            let new = (!self.deep.get()).then(|| below(0.0, 1.0, secs * 0.45, &s));
            if new.is_some() { vc!(v.v.0, 15, (Ptr) -> i32; null_mut()); }
            let m = std::rc::Rc::new(Melt { of: v.v.twin(), old: out, new, now: std::cell::RefCell::new(s.twin()), done: Default::default() });
            self.soft.borrow_mut().push(m.clone());
            *v.melt.borrow_mut() = Some(m);
            if self.deep.get() { v.show(&s) }
        } else { v.show(&s) }
        v.had.replace(Some((s, size)));
    }
    /// The same picture kept by itself: many visuals can show it
    pub unsafe fn sheet(&self, w: f32, h: f32, k: f32, f: impl FnOnce(&Pen)) -> Com {
        let (pw, ph) = (((w * k).ceil() as u32).clamp(1, 16384), ((h * k).ceil() as u32).clamp(1, 16384)); // bigger ones a graphics card refuses
        let mut s = null_mut();
        ok(vc!(self.comp.0, 8, (u32, u32, u32, u32, *mut Ptr) -> i32; pw, ph, 87, 1, &mut s), "surface");
        let s = Com(s);
        self.again(&s, k, f);
        s
    }
    /// Draws it anew
    pub unsafe fn again(&self, s: &Com, k: f32, f: impl FnOnce(&Pen)) {
        let (mut dc, mut off) = (null_mut(), POINT { x: 0, y: 0 });
        ok(vc!(s.0, 3, (*const c_void, *const GUID, *mut Ptr, *mut POINT) -> i32; null(), &IID_D2DCTX, &mut dc, &mut off), "begin");
        {
            let dc = Com(dc);
            let mut br = null_mut();
            let base: Mat = [k, 0.0, 0.0, k, off.x as f32, off.y as f32];
            vc!(dc.0, 30, (*const Mat); &base);
            vc!(dc.0, 47, (*const Color); &Color(0.0, 0.0, 0.0, 0.0));
            vc!(dc.0, 34, (u32); 2);
            ok(vc!(dc.0, 8, (*const Color, *const c_void, *mut Ptr) -> i32; &Color(1.0, 1.0, 1.0, 1.0), null(), &mut br), "brush");
            f(&Pen { dc: &dc, br: Com(br), g: self });
        }
        vc!(s.0, 4, () -> i32;);
    }

    unsafe fn font(&self, name: &str, size: f32, bold: bool) -> Option<Com> {
        let (name, heavy) = name.split_once('|').map_or((name, None), |(a, b)| (a, b.parse::<i32>().ok())); // "Segoe UI|200": as thin as that
        let (f, loc) = (wide(name), wide("en-us"));
        let mut tf = null_mut();
        (vc!(self.dw.0, 15, (*const u16, Ptr, i32, i32, i32, f32, *const u16, *mut Ptr) -> i32;
             f.as_ptr(), null_mut(), heavy.unwrap_or(if bold { 600 } else { 400 }), 0, 5, size, loc.as_ptr(), &mut tf) >= 0).then(|| Com(tf))
    }
    /// How wide a text will be.
    fn usual(&self) -> &'static str { match self.face.get() { "" => "Bahnschrift", f => f } }
    pub unsafe fn width(&self, s: &str, size: f32, bold: bool) -> f32 { self.width_in(self.usual(), s, size, bold) }
    pub unsafe fn width_in(&self, font: &str, s: &str, size: f32, bold: bool) -> f32 {
        let Some(tf) = self.font(font, size, bold) else { return 0.0 };
        let (t, mut l, mut m) = (crate::ar::wide(s), null_mut(), [0f32; 9]);
        if vc!(self.dw.0, 18, (*const u16, u32, Ptr, f32, f32, *mut Ptr) -> i32; t.as_ptr(), t.len() as u32 - 1, tf.0, 9999.0, 999.0, &mut l) < 0 { return 0.0; }
        let l = Com(l);
        vc!(l.0, 60, (*mut [f32; 9]) -> i32; &mut m);
        m[2]
    }

    /// A paragraph that wraps; ar = Arabic, read from the right. Its format, ready for the width.
    unsafe fn para_format(&self, size: f32, bold: bool, ar: bool) -> Option<Com> { self.para_in(if ar { "Segoe UI" } else { "Bahnschrift" }, size, bold, ar) }
    unsafe fn para_in(&self, font: &str, size: f32, bold: bool, ar: bool) -> Option<Com> {
        let tf = self.font(font, size, bold)?;
        vc!(tf.0, 3, (i32) -> i32; 0); // the start of the line: the right side in Arabic
        vc!(tf.0, 4, (i32) -> i32; 0);
        vc!(tf.0, 5, (i32) -> i32; 0);
        vc!(tf.0, 6, (i32) -> i32; ar as i32);
        Some(tf)
    }
    /// The translation over a game: its lines from its own side or in the middle
    unsafe fn said_format(&self, font: &str, size: f32, mid: bool) -> Option<Com> {
        let tf = self.para_in(if font.is_empty() { "Segoe UI" } else { font }, size, true, crate::tongues::right())?;
        if mid { vc!(tf.0, 3, (i32) -> i32; 2); }
        Some(tf)
    }
    pub unsafe fn said_height(&self, font: &str, s: &str, size: f32, w: f32) -> f32 { self.said_format(font, size, false).map_or(0.0, |tf| self.tall(&tf, s, w)) }
    /// How tall a paragraph is in this width
    pub unsafe fn para_height(&self, s: &str, size: f32, bold: bool, ar: bool, w: f32) -> f32 {
        let x = crate::ar::get(s);
        self.para_format(size, bold, ar || x.is_some()).map_or(0.0, |tf| self.tall(&tf, x.as_deref().unwrap_or(s), w))
    }
    unsafe fn tall(&self, tf: &Com, s: &str, w: f32) -> f32 {
        let (t, mut l, mut m) = (wide(s), null_mut(), [0f32; 9]);
        if vc!(self.dw.0, 18, (*const u16, u32, Ptr, f32, f32, *mut Ptr) -> i32; t.as_ptr(), t.len() as u32 - 1, tf.0, w, 9999.0, &mut l) < 0 { return 0.0; }
        let l = Com(l);
        vc!(l.0, 60, (*mut [f32; 9]) -> i32; &mut m);
        m[4].ceil()
    }
    /// A picture we made ourselves: in the colours of the user, like everything else of a theme
    pub unsafe fn bitmap(&self, p: &Pix) -> Option<Com> { match self.tint.get() { Some(t) => self.plain(&Pix { w: p.w, h: p.h, d: t.dots(&p.d) }), None => self.plain(p) } }
    /// A picture as it is: yours, a cover
    pub unsafe fn plain(&self, p: &Pix) -> Option<Com> {
        #[repr(C)] struct Props { format: u32, alpha: u32, x: f32, y: f32 }
        let mut b = null_mut();
        let size = p.w as u64 | (p.h as u64) << 32;
        (vc!(self.dc.0, 4, (u64, *const u8, u32, *const Props, *mut Ptr) -> i32; size, p.d.as_ptr(), p.w * 4, &Props { format: 87, alpha: 1, x: 96.0, y: 96.0 }, &mut b) >= 0).then(|| Com(b))
    }
    /// Something drawn once, kept as a picture
    pub unsafe fn still(&self, w: u32, h: u32, k: f32, f: impl FnOnce(&Pen)) -> Option<Com> {
        #[repr(C)] struct Props { format: u32, alpha: u32, x: f32, y: f32, how: u32, colours: Ptr }
        let (mut b, mut br) = (null_mut(), null_mut());
        if vc!(self.dc.0, 57, (u64, *const c_void, u32, *const Props, *mut Ptr) -> i32; w as u64 | (h as u64) << 32, null(), 0, &Props { format: 87, alpha: 1, x: 96.0, y: 96.0, how: 1, colours: null_mut() }, &mut b) < 0 { return None; }
        let b = Com(b);
        let one: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        vc!(self.dc.0, 74, (Ptr); b.0);
        vc!(self.dc.0, 48, (););
        vc!(self.dc.0, 30, (*const Mat); &[k, 0.0, 0.0, k, 0.0, 0.0]);
        vc!(self.dc.0, 47, (*const Color); &Color(0.0, 0.0, 0.0, 0.0));
        vc!(self.dc.0, 34, (u32); 2);
        ok(vc!(self.dc.0, 8, (*const Color, *const c_void, *mut Ptr) -> i32; &Color(1.0, 1.0, 1.0, 1.0), null(), &mut br), "brush");
        f(&Pen { dc: &self.dc, br: Com(br), g: self });
        vc!(self.dc.0, 30, (*const Mat); &one);
        let done = vc!(self.dc.0, 49, (Ptr, Ptr) -> i32; null_mut(), null_mut());
        vc!(self.dc.0, 74, (Ptr); null_mut());
        (done >= 0).then_some(b)
    }
    /// Picture file (png / jpg / ico) -> GPU bitmap.
    pub unsafe fn load(&self, path: &str) -> Option<Com> { self.load_sized(path).map(|x| x.0) }
    /// The picture and how big it is, in pixels
    pub unsafe fn load_sized(&self, path: &str) -> Option<(Com, f32, f32)> { self.read(path, false).map(|(b, w, h, _)| (b, w, h)) }
    /// The picture and the part of it that is not see-through (a logo with empty room around it)
    pub unsafe fn load_trim(&self, path: &str) -> Option<(Com, Rect)> { self.read(path, true).map(|(b, _, _, r)| (b, r)) }
    unsafe fn read(&self, path: &str, trim: bool) -> Option<(Com, f32, f32, Rect)> {
        // read into memory first: an open picture file could not be moved or renamed
        let b = std::fs::read(path).ok()?;
        let st = windows_sys::Win32::UI::Shell::SHCreateMemStream(b.as_ptr(), b.len() as u32);
        if st.is_null() { return None; }
        let st = Com(st as Ptr);
        let (mut d, mut fr, mut cv, mut out) = (null_mut(), null_mut(), null_mut(), null_mut());
        if vc!(self.wic.0, 4, (Ptr, *const c_void, u32, *mut Ptr) -> i32; st.0, null(), 0, &mut d) < 0 { return None; }
        let d = Com(d);
        if vc!(d.0, 13, (u32, *mut Ptr) -> i32; 0, &mut fr) < 0 { return None; }
        let fr = Com(fr);
        let (mut pw, mut ph) = (0u32, 0u32);
        if vc!(fr.0, 3, (*mut u32, *mut u32) -> i32; &mut pw, &mut ph) < 0 || pw == 0 || ph == 0 { return None; }
        if vc!(self.wic.0, 10, (*mut Ptr) -> i32; &mut cv) < 0 { return None; }
        let cv = Com(cv);
        if vc!(cv.0, 8, (Ptr, *const GUID, u32, Ptr, f64, u32) -> i32; fr.0, &PBGRA, 0, null_mut(), 0.0, 0) < 0 { return None; }
        let mut part = Rect { l: 0.0, t: 0.0, r: pw as f32, b: ph as f32 };
        if trim && (pw as u64) * (ph as u64) <= 16_000_000 {
            let mut px = vec![0u8; (pw * ph * 4) as usize];
            if vc!(cv.0, 7, (*const c_void, u32, u32, *mut u8) -> i32; null(), pw * 4, px.len() as u32, px.as_mut_ptr()) >= 0 {
                let (mut l, mut t, mut r, mut b) = (pw, ph, 0, 0);
                for y in 0..ph { for x in 0..pw { if px[((y * pw + x) * 4 + 3) as usize] > 24 { l = l.min(x); r = r.max(x + 1); t = t.min(y); b = b.max(y + 1) } } }
                if r > l && b > t { part = Rect { l: l as f32, t: t as f32, r: r as f32, b: b as f32 } }
            }
        }
        if vc!(self.dc.0, 5, (Ptr, *const c_void, *mut Ptr) -> i32; cv.0, null(), &mut out) < 0 { return None; }
        Some((Com(out), pw as f32, ph as f32, part))
    }
}

/// A picture on its way to another one
struct Melt { of: Com, old: Visual, new: Option<Visual>, now: std::cell::RefCell<Com>, done: std::cell::Cell<bool> }
impl Melt {
    unsafe fn end(&self) {
        self.done.set(true);
        vc!(self.of.0, 17, (Ptr) -> i32; self.old.v.0);
        if let Some(n) = &self.new { vc!(self.of.0, 15, (Ptr) -> i32; self.now.borrow().0); vc!(self.of.0, 17, (Ptr) -> i32; n.v.0); }
    }
}
pub struct Visual { pub v: Com, fx: Option<Com>, had: std::cell::RefCell<Option<(Com, (u32, u32))>>, melt: std::cell::RefCell<Option<std::rc::Rc<Melt>>> }
impl Visual {
    fn melting(&self) -> Option<std::rc::Rc<Melt>> { let mut m = self.melt.borrow_mut(); if m.as_ref().is_some_and(|m| m.done.get()) { *m = None } m.clone() }
    /// Shows this picture from now on
    pub unsafe fn show(&self, s: &Com) {
        self.had.take();
        if let Some(m) = self.melting() { m.now.replace(s.twin()); if let Some(n) = &m.new { vc!(n.v.0, 15, (Ptr) -> i32; s.0); return; } }
        vc!(self.v.0, 15, (Ptr) -> i32; s.0);
    }
    pub unsafe fn at(&self, x: f32, y: f32) {
        vc!(self.v.0, 4, (f32) -> i32; x);
        vc!(self.v.0, 6, (f32) -> i32; y);
    }
    pub unsafe fn scale(&self, sx: f32, sy: f32) {
        let m: Mat = [sx, 0.0, 0.0, sy, 0.0, 0.0];
        vc!(self.v.0, 8, (*const Mat) -> i32; &m);
        vc!(self.v.0, 11, (i32) -> i32; 1); // smooth when stretched
    }
    pub unsafe fn wheel(&self, w: &Com) { vc!(self.v.0, 7, (Ptr) -> i32; w.0); }
    /// Turned, squeezed and moved at once: x' = a x + c y + e, y' = b x + d y + f
    pub unsafe fn matrix(&self, m: [f32; 6]) { vc!(self.v.0, 8, (*const Mat) -> i32; &m); vc!(self.v.0, 11, (i32) -> i32; 1); }
    pub unsafe fn add(&self, child: &Visual) { vc!(self.v.0, 16, (Ptr, i32, Ptr) -> i32; child.v.0, 0, null_mut()); }
    pub unsafe fn remove(&self, child: &Visual) { vc!(self.v.0, 17, (Ptr) -> i32; child.v.0); }
    /// Bigger / smaller and turned (in radians) around a point of it.
    pub unsafe fn turn(&self, s: f32, a: f32, cx: f32, cy: f32) {
        let (c, n) = (s * a.cos(), s * a.sin());
        let m: Mat = [c, n, -n, c, cx - (cx * c - cy * n), cy - (cx * n + cy * c)];
        vc!(self.v.0, 8, (*const Mat) -> i32; &m);
        vc!(self.v.0, 11, (i32) -> i32; 1);
    }
    /// No longer see-through: costs the graphics card nothing extra then
    pub unsafe fn solid(&mut self) { if self.fx.take().is_some() { vc!(self.v.0, 10, (Ptr) -> i32; null_mut()); } }
    /// Bigger / smaller around a point of it.
    pub unsafe fn zoom(&self, s: f32, cx: f32, cy: f32) {
        let m: Mat = [s, 0.0, 0.0, s, cx * (1.0 - s), cy * (1.0 - s)];
        vc!(self.v.0, 8, (*const Mat) -> i32; &m);
        vc!(self.v.0, 11, (i32) -> i32; 1);
    }
    pub unsafe fn opacity(&self, a: f32) { if let Some(e) = &self.fx { vc!(e.0, 4, (f32) -> i32; a); } }
    pub unsafe fn clip(&self, r: Rect) { vc!(self.v.0, 14, (*const Rect) -> i32; &r); }
}

/// The shape of buttons, cards and rows: that of a theme (look of pixel.rs), 255 = round as always. dark: the ground is light, so what is light gets dark
#[derive(Clone, Copy, PartialEq)]
pub struct Form { pub look: u8, pub dark: bool }
impl Form { pub const NONE: Form = Form { look: 255, dark: false }; fn outline(&self, r: Rect, rad: f32) -> Option<Vec<[f32; 2]>> { if self.look == 255 { None } else { crate::skin::outline(self.look, r, rad) } } }
pub struct Pen<'a> { dc: &'a Com, br: Com, g: &'a Gfx }
/// The colours of the logo from the top down, made of the theme: the main colour in the light, the main colour, the second one
pub fn sunset_of(t: &crate::store::Theme) -> [Color; 3] {
    let up = |x: f32| x + (1.0 - x) * 0.42;
    [Color(up(t.red.0), up(t.red.1), up(t.red.2), 1.0), t.red.a(1.0), t.steel.a(1.0)]
}
const BANDS: [(f32, f32); 4] = [(-0.2917, 0.0125), (0.0333, 0.0875), (0.1188, 0.1688), (0.2125, 0.2917)];
/// The right edge of the D at this height; everything is a part of the side of the icon, 0 = its middle
pub fn sunset_edge(y: f32) -> f32 { -0.0125 + (0.2917f32 * 0.2917 - y * y).max(0.0).sqrt() }
pub const SUNSET_LEFT: f32 = -0.2417;
pub fn lighter(c: Color) -> Color { let up = |x: f32| x + (1.0 - x) * 0.42; Color(up(c.0), up(c.1), up(c.2), 1.0) }
/// The same logo for a small place, its lines wider: fills 0 to 1 from top to bottom
pub fn sunset_small() -> Vec<Vec<[f32; 2]>> {
    [(-0.2917, 0.015), (0.052, 0.108), (0.150, 0.206), (0.250, 0.2917)].iter().map(|&(a, b): &(f32, f32)| {
        let mut f = vec![[SUNSET_LEFT, b], [SUNSET_LEFT, a]];
        f.extend((0..=24).map(|i| { let y = a + (b - a) * i as f32 / 24.0; [sunset_edge(y), y] }));
        f.iter().map(|p| [(p[0] - 0.01875) / 0.5834 + 0.5, p[1] / 0.5834 + 0.5]).collect()
    }).collect()
}
/// The logo: a D that is the sun going down behind lines
fn sunset() -> [Vec<[f32; 2]>; 4] {
    BANDS.map(|(a, b)| { let mut f = vec![[SUNSET_LEFT, b], [SUNSET_LEFT, a]]; f.extend((0..=24).map(|i| { let y = a + (b - a) * i as f32 / 24.0; [sunset_edge(y), y] })); f })
}
impl Pen<'_> {
    pub fn g(&self) -> &Gfx { self.g }
    /// The colour as it comes out: in the colours of the user, dark on light where the ground is paper
    fn tone(&self, c: Color) -> Color {
        let c = self.g.tint.get().map_or(c, |t| t.color(c));
        if self.g.form.get().dark { crate::skin::dark(c) } else { c }
    }
    unsafe fn col(&self, c: Color) -> Ptr { let c = self.tone(c); vc!(self.br.0, 8, (*const Color); &c); self.br.0 }
    /// What f draws shows only inside this box.
    pub unsafe fn clip(&self, r: Rect, f: impl FnOnce()) {
        vc!(self.dc.0, 45, (*const Rect, i32); &r, 0);
        f();
        vc!(self.dc.0, 46, (););
    }
    pub unsafe fn fill(&self, r: Rect, rad: f32, c: Color) {
        if let Some(l) = self.g.form.get().outline(r, rad) { return self.polys(&[l], (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]); }
        vc!(self.dc.0, 19, (*const Round, Ptr); &Round { r, rx: rad, ry: rad }, self.col(c));
    }
    pub unsafe fn stroke(&self, r: Rect, rad: f32, c: Color, w: f32) {
        let r = Rect { l: r.l + w / 2.0, t: r.t + w / 2.0, r: r.r - w / 2.0, b: r.b - w / 2.0 };
        if let Some(mut l) = self.g.form.get().outline(r, rad) { l.push(l[0]); return self.line(&l, w, c); }
        vc!(self.dc.0, 18, (*const Round, Ptr, f32, Ptr); &Round { r, rx: rad, ry: rad }, self.col(c), w, null_mut());
    }
    unsafe fn stops(&self, s: &[(f32, Color)]) -> Com {
        let v: Vec<[f32; 5]> = s.iter().map(|(p, c)| { let c = self.tone(*c); [*p, c.0, c.1, c.2, c.3] }).collect();
        let mut o = null_mut();
        ok(vc!(self.dc.0, 9, (*const [f32; 5], u32, u32, u32, *mut Ptr) -> i32; v.as_ptr(), v.len() as u32, 0, 0, &mut o), "stops");
        Com(o)
    }
    pub unsafe fn gradient(&self, r: Rect, rad: f32, from: (f32, f32), to: (f32, f32), s: &[(f32, Color)]) {
        if let Some(l) = self.g.form.get().outline(r, rad) { return self.polys(&[l], from, to, s); }
        let st = self.stops(s);
        let (mut b, p) = (null_mut(), [from.0, from.1, to.0, to.1]);
        ok(vc!(self.dc.0, 10, (*const [f32; 4], *const c_void, Ptr, *mut Ptr) -> i32; &p, null(), st.0, &mut b), "linear");
        let b = Com(b);
        vc!(self.dc.0, 19, (*const Round, Ptr); &Round { r, rx: rad, ry: rad }, b.0);
    }
    /// Outline that runs from one colour to another.
    pub unsafe fn edge(&self, r: Rect, rad: f32, from: (f32, f32), to: (f32, f32), s: &[(f32, Color)], w: f32) {
        let st = self.stops(s);
        let (mut b, p) = (null_mut(), [from.0, from.1, to.0, to.1]);
        ok(vc!(self.dc.0, 10, (*const [f32; 4], *const c_void, Ptr, *mut Ptr) -> i32; &p, null(), st.0, &mut b), "linear");
        let b = Com(b);
        vc!(self.dc.0, 18, (*const Round, Ptr, f32, Ptr); &Round { r, rx: rad, ry: rad }, b.0, w, null_mut());
    }
    pub unsafe fn glow(&self, r: Rect, s: &[(f32, Color)]) {
        let st = self.stops(s);
        let p = [(r.l + r.r) / 2.0, (r.t + r.b) / 2.0, 0.0, 0.0, (r.r - r.l) / 2.0, (r.b - r.t) / 2.0];
        let mut b = null_mut();
        ok(vc!(self.dc.0, 11, (*const [f32; 6], *const c_void, Ptr, *mut Ptr) -> i32; &p, null(), st.0, &mut b), "radial");
        let b = Com(b);
        vc!(self.dc.0, 17, (*const Rect, Ptr); &r, b.0);
    }
    /// Everything in f stands this far to the right
    pub unsafe fn shift(&self, x: f32, f: impl FnOnce()) {
        let mut was: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        vc!(self.dc.0, 31, (*mut Mat); &mut was);
        let mut m = was;
        m[4] += x * was[0];
        vc!(self.dc.0, 30, (*const Mat); &m);
        f();
        vc!(self.dc.0, 30, (*const Mat); &was);
    }
    /// Everything in f through this: x' = a x + c y + e, y' = b x + d y + f
    pub unsafe fn by(&self, n: [f32; 6], f: impl FnOnce()) {
        let mut w: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        vc!(self.dc.0, 31, (*mut Mat); &mut w);
        let m: Mat = [n[0] * w[0] + n[1] * w[2], n[0] * w[1] + n[1] * w[3], n[2] * w[0] + n[3] * w[2], n[2] * w[1] + n[3] * w[3], n[4] * w[0] + n[5] * w[2] + w[4], n[4] * w[1] + n[5] * w[3] + w[5]];
        vc!(self.dc.0, 30, (*const Mat); &m);
        f();
        vc!(self.dc.0, 30, (*const Mat); &w);
    }
    /// In a window seen in a mirror: everything in f as it is, in the same place
    pub unsafe fn straight(&self, r: Rect, f: impl FnOnce()) {
        if !self.g.flip.replace(false) { return f(); }
        self.by([-1.0, 0.0, 0.0, 1.0, r.l + r.r, 0.0], f);
        self.g.flip.set(true)
    }
    fn swap(&self, al: Al) -> Al { match al { Al::L => Al::R, Al::R => Al::L, c => c } }
    /// Turned around a place
    pub unsafe fn turned(&self, x: f32, y: f32, a: f32, f: impl FnOnce()) { let (s, c) = a.sin_cos(); self.by([c, s, -s, c, x, y], f) }
    /// Everything in f is light: it only makes what is under it brighter
    pub unsafe fn lights(&self, f: impl FnOnce()) {
        vc!(self.dc.0, 78, (u32); 3);
        f();
        vc!(self.dc.0, 78, (u32); 0);
    }
    /// A line with round corners and ends
    pub unsafe fn bent(&self, l: &[[f32; 2]], wid: f32, c: Color) {
        #[repr(C)] struct How { a: u32, b: u32, dash: u32, join: u32, miter: f32, style: u32, off: f32 }
        let (mut f, mut st) = (null_mut(), null_mut());
        vc!(self.dc.0, 3, (*mut Ptr); &mut f);
        let f = Com(f);
        if vc!(f.0, 11, (*const How, *const f32, u32, *mut Ptr) -> i32; &How { a: 2, b: 2, dash: 0, join: 2, miter: 10.0, style: 0, off: 0.0 }, null(), 0, &mut st) < 0 { return; }
        let st = Com(st);
        self.stroke_of(l, wid, c, st.0)
    }
    /// Everything in f z times as big, its corner at this place
    pub unsafe fn within(&self, at: (f32, f32), z: f32, f: impl FnOnce()) {
        let mut was: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        vc!(self.dc.0, 31, (*mut Mat); &mut was);
        let m: Mat = [was[0] * z, 0.0, 0.0, was[3] * z, was[4] + at.0 * was[0], was[5] + at.1 * was[3]];
        vc!(self.dc.0, 30, (*const Mat); &m);
        f();
        vc!(self.dc.0, 30, (*const Mat); &was);
    }
    pub unsafe fn image(&self, b: &Com, r: Rect, a: f32) {
        if self.g.flip.get() { return self.straight(r, || self.image(b, r, a)); }
        vc!(self.dc.0, 26, (Ptr, *const Rect, f32, u32, *const c_void); b.0, &r, a, 1, null());
    }
    /// One part of a picture (in its own pixels) into r
    pub unsafe fn image_part(&self, b: &Com, r: Rect, from: Rect, a: f32) {
        if self.g.flip.get() { return self.straight(r, || self.image_part(b, r, from, a)); }
        vc!(self.dc.0, 26, (Ptr, *const Rect, f32, u32, *const Rect); b.0, &r, a, 1, &from);
    }
    /// Everything in f, only as far as this outline goes
    pub unsafe fn inside(&self, figs: &[Vec<[f32; 2]>], f: impl FnOnce()) {
        let Some(g) = self.shape(figs) else { return };
        #[repr(C)] struct Layer { b: Rect, mask: Ptr, edge: u32, m: Mat, a: f32, brush: Ptr, how: u32 }
        let far = 1e6;
        vc!(self.dc.0, 40, (*const Layer, Ptr); &Layer { b: Rect { l: -far, t: -far, r: far, b: far }, mask: g.0, edge: 0, m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], a: 1.0, brush: null_mut(), how: 0 }, null_mut());
        f();
        vc!(self.dc.0, 41, (););
    }
    /// A square picture, side dots wide, in r; of it only a slice (0 - 1) from the top, clockwise
    pub unsafe fn fan(&self, b: &Com, r: Rect, side: f32, part: f32) {
        let (cx, cy, rad, n) = ((r.l + r.r) / 2.0, (r.t + r.b) / 2.0, (r.r - r.l) * 0.72, 48);
        let mut l = vec![[cx, cy]];
        l.extend((0..=n).map(|i| { let a = part.clamp(0.0, 1.0) * std::f32::consts::TAU * i as f32 / n as f32; [cx + rad * a.sin(), cy - rad * a.cos()] }));
        let Some(g) = self.shape(&[l]) else { return };
        #[repr(C)] struct How { x: u32, y: u32, soft: u32 }
        #[repr(C)] struct Set { a: f32, m: Mat }
        let z = (r.r - r.l) / side;
        let mut q = null_mut();
        if vc!(self.dc.0, 7, (Ptr, *const How, *const Set, *mut Ptr) -> i32; b.0, &How { x: 0, y: 0, soft: 1 }, &Set { a: 1.0, m: [z, 0.0, 0.0, z, r.l, r.t] }, &mut q) < 0 { return; }
        let q = Com(q);
        self.clip(r, || { vc!(self.dc.0, 23, (Ptr, Ptr, Ptr); g.0, q.0, null_mut()); });
    }
    /// Part of a circle (0 - 1), from the top, clockwise.
    /// Round, whatever shape the buttons of the theme have
    pub unsafe fn disc(&self, r: Rect, c: Color) { let q = (r.r - r.l) / 2.0; vc!(self.dc.0, 19, (*const Round, Ptr); &Round { r, rx: q, ry: q }, self.col(c)); }
    pub unsafe fn ring(&self, x: f32, y: f32, rad: f32, wid: f32, part: f32, c: Color) {
        if part <= 0.0 { return; }
        let n = 96;
        let pt = |i: i32| { let a = part.min(1.0) * std::f32::consts::TAU * i as f32 / n as f32; [x + rad * a.sin(), y - rad * a.cos()] };
        let l: Vec<[f32; 2]> = (0..=n).map(pt).collect();
        self.line(&l, wid, c);
        if part < 1.0 { for p in [l[0], l[n as usize]] { self.fill(rect(p[0] - wid / 2.0, p[1] - wid / 2.0, wid, wid), wid / 2.0, c) } }
    }
    /// Duskayde's own sign, z wide with its middle at x, y, in the colours of the theme; hot: under the mouse
    pub unsafe fn neon(&self, x: f32, y: f32, z: f32, t: &crate::store::Theme, hot: bool) {
        if self.g.flip.get() { return self.straight(rect(x - z / 2.0, 0.0, z, 0.0), || self.neon(x, y, z, t, hot)); }
        let (main, c) = (t.red, sunset_of(t));
        let r = rect(x - z / 2.0, y - z / 2.0, z, z);
        self.fill(r, z * 0.24, main.a(if hot { 0.30 } else { 0.10 }));
        self.stroke(r, z * 0.24, main, (z * 0.055).max(1.3));
        let k = z * 1.12; // a little bigger than in the icon: here it is small
        self.polys(&sunset().map(|f| f.into_iter().map(|p| [x + (p[0] - 0.01) * k, y + p[1] * k]).collect()), (0.0, y - 0.29 * k), (0.0, y + 0.30 * k), &[(0.0, c[0]), (0.5, c[1]), (1.0, c[2])]);
    }
    /// A line through these points; closed when it ends where it began.
    pub unsafe fn line(&self, l: &[[f32; 2]], wid: f32, c: Color) { self.stroke_of(l, wid, c, null_mut()) }
    unsafe fn stroke_of(&self, l: &[[f32; 2]], wid: f32, c: Color, style: Ptr) {
        let (mut f, mut g, mut s) = (null_mut(), null_mut(), null_mut());
        vc!(self.dc.0, 3, (*mut Ptr); &mut f);
        let f = Com(f);
        if vc!(f.0, 10, (*mut Ptr) -> i32; &mut g) < 0 { return; }
        let g = Com(g);
        if vc!(g.0, 17, (*mut Ptr) -> i32; &mut s) < 0 { return; }
        let s = Com(s);
        let (p0, pn) = (l[0], l[l.len() - 1]);
        vc!(s.0, 5, (u64, u32); p0[0].to_bits() as u64 | (p0[1].to_bits() as u64) << 32, 1); // a point travels in one register
        vc!(s.0, 6, (*const [f32; 2], u32); l[1..].as_ptr(), l.len() as u32 - 1);
        vc!(s.0, 8, (u32); ((p0[0] - pn[0]).abs() + (p0[1] - pn[1]).abs() < 0.01) as u32);
        vc!(s.0, 9, () -> i32;);
        vc!(self.dc.0, 22, (Ptr, Ptr, f32, Ptr); g.0, self.col(c), wid, style);
    }
    /// Filled outlines, all with one gradient
    pub unsafe fn polys(&self, figs: &[Vec<[f32; 2]>], from: (f32, f32), to: (f32, f32), s: &[(f32, Color)]) {
        let Some(g) = self.shape(figs) else { return };
        if s.len() == 2 && s[0].1 == s[1].1 { vc!(self.dc.0, 23, (Ptr, Ptr, Ptr); g.0, self.col(s[0].1), null_mut()); return; } // one colour
        let st = self.stops(s);
        let (mut b, p) = (null_mut(), [from.0, from.1, to.0, to.1]);
        ok(vc!(self.dc.0, 10, (*const [f32; 4], *const c_void, Ptr, *mut Ptr) -> i32; &p, null(), st.0, &mut b), "linear");
        let b = Com(b);
        vc!(self.dc.0, 23, (Ptr, Ptr, Ptr); g.0, b.0, null_mut());
    }
    unsafe fn shape(&self, figs: &[Vec<[f32; 2]>]) -> Option<Com> {
        let (mut f, mut g, mut k) = (null_mut(), null_mut(), null_mut());
        vc!(self.dc.0, 3, (*mut Ptr); &mut f);
        let f = Com(f);
        if vc!(f.0, 10, (*mut Ptr) -> i32; &mut g) < 0 { return None; }
        let g = Com(g);
        if vc!(g.0, 17, (*mut Ptr) -> i32; &mut k) < 0 { return None; }
        let k = Com(k);
        for l in figs.iter().filter(|l| l.len() > 2) {
            let p0 = l[0];
            vc!(k.0, 5, (u64, u32); p0[0].to_bits() as u64 | (p0[1].to_bits() as u64) << 32, 0); // filled
            vc!(k.0, 6, (*const [f32; 2], u32); l[1..].as_ptr(), l.len() as u32 - 1);
            vc!(k.0, 8, (u32); 1);
        }
        vc!(k.0, 9, () -> i32;);
        Some(g)
    }
    /// One line of text in a box; too long = cut with "...".
    pub unsafe fn text(&self, s: &str, r: Rect, size: f32, bold: bool, c: Color, al: Al) {
        if self.g.flip.get() { return self.straight(r, || self.text(s, r, size, bold, c, self.swap(al))); }
        let q = self.g.shade.get();
        if q > 0.0 { for (x, y, a) in [(0.0, 1.0, 0.9), (1.0, 1.0, 0.6), (-1.0, 0.5, 0.45), (0.0, 2.0, 0.35)] { self.text_in(self.g.usual(), s, Rect { l: r.l + x, t: r.t + y, r: r.r + x, b: r.b + y }, size, bold, Color(0.0, 0.0, 0.0, a * q * c.3), al) } }
        self.text_in(self.g.usual(), s, r, size, bold, c, al)
    }
    /// Text with an edge around it: readable on any picture. o = thickness, 0 = none.
    pub unsafe fn edged(&self, font: &str, s: &str, r: Rect, size: f32, bold: bool, c: Color, al: Al, o: f32, edge: Color) {
        if self.g.flip.get() { return self.straight(r, || self.edged(font, s, r, size, bold, c, self.swap(al), o, edge)); }
        if o > 0.0 {
            let n = if o > 2.5 { 20 } else { 12 };
            for i in 0..n {
                let a = i as f32 * std::f32::consts::TAU / n as f32;
                let (x, y) = (o * a.cos(), o * a.sin());
                self.text_in(font, s, Rect { l: r.l + x, t: r.t + y, r: r.r + x, b: r.b + y }, size, bold, edge, al);
            }
        }
        self.text_in(font, s, r, size, bold, c, al);
    }
    /// One line that runs from one colour into another; it stands on the lower edge of r
    pub unsafe fn shaded(&self, font: &str, s: &str, r: Rect, size: f32, bold: bool, al: Al, from: (f32, f32), to: (f32, f32), stops: &[(f32, Color)]) {
        if self.g.flip.get() { return self.straight(r, || self.shaded(font, s, r, size, bold, self.swap(al), from, to, stops)); }
        let t = wide(s);
        let Some(tf) = self.g.font(font, size, bold) else { return };
        vc!(tf.0, 6, (i32) -> i32; 0);
        vc!(tf.0, 3, (i32) -> i32; match al { Al::L => 0, Al::R => 1, Al::C => 2 });
        vc!(tf.0, 4, (i32) -> i32; 1);
        vc!(tf.0, 5, (i32) -> i32; 1);
        let st = self.stops(stops);
        let (mut b, p) = (null_mut(), [from.0, from.1, to.0, to.1]);
        ok(vc!(self.dc.0, 10, (*const [f32; 4], *const c_void, Ptr, *mut Ptr) -> i32; &p, null(), st.0, &mut b), "linear");
        let b = Com(b);
        vc!(self.dc.0, 27, (*const u16, u32, Ptr, *const Rect, Ptr, u32, u32); t.as_ptr(), t.len() as u32 - 1, tf.0, &r, b.0, 0, 0);
    }
    /// Text over several lines; ar = Arabic, from the right
    pub unsafe fn para(&self, s: &str, r: Rect, size: f32, bold: bool, c: Color, ar: bool) {
        if self.g.flip.get() { return self.straight(r, || self.para(s, r, size, bold, c, ar)); }
        let x = crate::ar::get(s);
        let t = wide(x.as_deref().unwrap_or(s));
        let Some(tf) = self.g.para_format(size, bold, ar || x.is_some()) else { return };
        vc!(self.dc.0, 27, (*const u16, u32, Ptr, *const Rect, Ptr, u32, u32); t.as_ptr(), t.len() as u32 - 1, tf.0, &r, self.col(c), 0, 0);
    }
    /// o = the edge around it, 0 = none
    pub unsafe fn said(&self, font: &str, s: &str, r: Rect, size: f32, c: Color, mid: bool, o: f32) {
        let t = wide(s);
        let Some(tf) = self.g.said_format(font, size, mid) else { return };
        let put = |x: f32, y: f32, c: Color| { let r = Rect { l: r.l + x, t: r.t + y, r: r.r + x, b: r.b + y }; vc!(self.dc.0, 27, (*const u16, u32, Ptr, *const Rect, Ptr, u32, u32); t.as_ptr(), t.len() as u32 - 1, tf.0, &r, self.col(c), 0, 0); };
        if o > 0.0 { for i in 0..12 { let a = i as f32 * std::f32::consts::TAU / 12.0; put(o * a.cos(), o * a.sin(), Color(0.0, 0.0, 0.0, 0.9)) } }
        put(0.0, 0.0, c)
    }
    pub unsafe fn icon(&self, glyph: char, r: Rect, size: f32, c: Color) {
        if self.g.flip.get() && !matches!(glyph, '\u{E76B}' | '\u{E76C}' | '\u{E72A}' | '\u{E72B}') { return self.straight(r, || self.icon(glyph, r, size, c)); } // an arrow points the other way
        let f = if crate::win11() { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" };
        self.text_in(f, &glyph.to_string(), r, size, false, c, Al::C)
    }
    unsafe fn text_in(&self, font: &str, s: &str, r: Rect, size: f32, bold: bool, c: Color, al: Al) {
        let x = crate::ar::of(s);
        let t = wide(&x);
        let Some(tf) = self.g.font(font, size, bold) else { return };
        let right = crate::ar::on() && (matches!(x, std::borrow::Cow::Owned(_)) && x.contains(crate::ar::is_arabic) || crate::ar::from_right(&x)); // read from the right, it stays on the side it is on
        vc!(tf.0, 6, (i32) -> i32; right as i32);
        vc!(tf.0, 3, (i32) -> i32; match al { Al::L => right as i32, Al::R => !right as i32, Al::C => 2 });
        vc!(tf.0, 4, (i32) -> i32; 2);
        vc!(tf.0, 5, (i32) -> i32; 1);
        #[repr(C)] struct Trim { g: i32, d: u32, n: u32 }
        let mut sign = null_mut();
        vc!(self.g.dw.0, 20, (Ptr, *mut Ptr) -> i32; tf.0, &mut sign);
        let sign = Com(sign);
        vc!(tf.0, 9, (*const Trim, Ptr) -> i32; &Trim { g: 1, d: 0, n: 0 }, sign.0);
        vc!(self.dc.0, 27, (*const u16, u32, Ptr, *const Rect, Ptr, u32, u32); t.as_ptr(), t.len() as u32 - 1, tf.0, &r, self.col(c), 2, 0);
    }
}
