//! The colours of your background: what is really behind the icons, a moving one of Wallpaper Engine too.
use crate::{gfx::*, store::Theme};
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::Duration};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST}, UI::WindowsAndMessaging::*};

const W: i32 = 96;
const H: i32 = 54;
pub static WANT: AtomicBool = AtomicBool::new(false);
/// Duskayde itself wants the colours of the first screen, they are kept under 0
pub static ALL: AtomicBool = AtomicBool::new(false);
/// A game lies over the first screen
pub static BUSY: AtomicBool = AtomicBool::new(false);
static RUNS: AtomicBool = AtomicBool::new(false);
/// For every taskbar: the colour for the left side and for the right side
pub static FOUND: Mutex<Vec<(usize, [Color; 2])>> = Mutex::new(vec![]);

/// The background of one screen, made small. Blue, green, red, nothing.
pub unsafe fn small(r: &RECT) -> Option<Vec<u8>> {
    if let Some(f) = std::env::var_os("DUSKAYDE_WALL") { co_start(); return pixels(std::path::Path::new(&f), W as u32, H as u32).filter(|p| (p.w, p.h) == (W as u32, H as u32)).map(|p| p.d); } // tests: this picture
    if let Some(d) = crate::stage::small(r).or_else(|| crate::pxwall::small(r, W, H)) { return Some(d); } // our own one lies there
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let p = crate::guest::progman();
    let class = wide("WorkerW");
    // it lies in the desktop's window; older Windows: a window of its own, the one without the icons in it
    let mut v = vec![FindWindowExW(p, null_mut(), class.as_ptr(), null())];
    let mut x = null_mut();
    loop {
        x = FindWindowExW(null_mut(), x, class.as_ptr(), null());
        if x.is_null() { break }
        if IsWindowVisible(x) != 0 && !GetWindow(x, GW_CHILD).is_null() && FindWindowExW(x, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()).is_null() { v.push(x) }
    }
    v.push(p);
    let dc = GetDC(null_mut());
    let (a, b) = (CreateCompatibleDC(dc), CreateCompatibleDC(dc));
    let little = CreateCompatibleBitmap(dc, W, H);
    let o2 = SelectObject(b, little);
    let mut out = None;
    for q in v.into_iter().filter(|q| !q.is_null()) {
        let mut at: RECT = zeroed();
        GetWindowRect(q, &mut at);
        if at.left > r.left || at.top > r.top || at.right < r.right || at.bottom < r.bottom { continue; }
        // it lies over all screens and is always drawn from its corner: up to the end of this screen is enough
        let (x, y) = (r.left - at.left, r.top - at.top);
        let big = CreateCompatibleBitmap(dc, x + w, y + h);
        let o1 = SelectObject(a, big);
        let ok = windows_sys::Win32::Storage::Xps::PrintWindow(q, a, 2) != 0; // 2: what other programs drew into it too
        if ok { SetStretchBltMode(b, HALFTONE); StretchBlt(b, 0, 0, W, H, a, x, y, w, h, SRCCOPY); }
        SelectObject(a, o1);
        DeleteObject(big);
        if !ok { continue; }
        let mut bi: BITMAPINFO = zeroed();
        (bi.bmiHeader.biSize, bi.bmiHeader.biWidth, bi.bmiHeader.biHeight, bi.bmiHeader.biPlanes, bi.bmiHeader.biBitCount) = (size_of::<BITMAPINFOHEADER>() as u32, W, -H, 1, 32);
        let mut d = vec![0u8; (W * H * 4) as usize];
        GetDIBits(b, little, 0, H as u32, d.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        if d.chunks(4).any(|c| c[0].max(c[1]).max(c[2]) > 24) { out = Some(d); break }
    }
    SelectObject(b, o2);
    DeleteObject(little);
    DeleteDC(a); DeleteDC(b);
    ReleaseDC(null_mut(), dc);
    out
}

/// Hue 0..1, how colourful, how bright
fn hsv(c: &[u8]) -> (f32, f32, f32) {
    let (b, g, r) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    if d < 0.001 { return (0.0, 0.0, hi); }
    let h = if hi == r { (g - b) / d } else if hi == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
    ((h / 6.0).rem_euclid(1.0), d / hi, hi)
}
fn rgb(h: f32, s: f32, v: f32) -> Color {
    let f = |n: f32| { let k = (n + h * 6.0) % 6.0; v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) };
    Color(f(5.0), f(3.0), f(1.0), 1.0)
}
const BINS: usize = 24;
/// The colour of the left half and of the right half that stands out most, bright enough for a thin line.
pub fn two(d: &[u8], w: usize) -> [Color; 2] {
    let mut sum = [[[0.0f32; 4]; BINS]; 2]; // weight, hue (from the middle of its bin), colourful, bright
    let mut light = [[0.0f32; 2]; 2];
    for (i, c) in d.chunks(4).enumerate() {
        let (side, (h, s, v)) = ((i % w * 2 / w).min(1), hsv(c));
        light[side][0] += v; light[side][1] += 1.0;
        let k = s * s * v * v; // pale and dark dots say little
        let b = (h * BINS as f32) as usize % BINS;
        let q = &mut sum[side][b];
        q[0] += k; q[1] += k * (h * BINS as f32 - b as f32); q[2] += k * s; q[3] += k * v;
    }
    let mut taken: Option<usize> = None;
    [0, 1].map(|side| {
        let l = &sum[side];
        let at = |i: usize| l[(i + BINS) % BINS][0] + 0.5 * (l[(i + 1) % BINS][0] + l[(i + BINS - 1) % BINS][0]);
        // the other side prefers another colour, so the line runs from one to the other
        let far = |i: usize| taken.map_or(1.0, |t| { let d = i.abs_diff(t); if d.min(BINS - d) < 3 { 0.25 } else { 1.0 } });
        let best = (0..BINS).max_by(|a, b| (at(*a) * far(*a)).total_cmp(&(at(*b) * far(*b)))).unwrap();
        let (n, q) = (light[side][1].max(1.0), l[best]);
        if q[0] / n < 0.001 { let v = (light[side][0] / n * 0.5 + 0.55).min(0.95); return Color(v, v, v, 1.0); } // black and white
        taken = Some(best);
        rgb((best as f32 + q[1] / q[0]) / BINS as f32, (q[2] / q[0] * 1.15).clamp(0.45, 0.9), (q[3] / q[0] * 1.3).clamp(0.85, 1.0))
    })
}
/// A whole theme out of the two colours: they are made to go with white writing, the rest is a breath of them
pub fn theme(c: [Color; 2]) -> Theme {
    let hue = |c: &Color| hsv(&[c.2, c.1, c.0].map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8));
    let ((h, s, v), (h2, s2, v2)) = (hue(&c[1]), hue(&c[0]));
    let mut red = rgb(h, s, v);
    let lum = |c: &Color| c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11;
    let at_least = |c: Color, x: f32| { let l = lum(&c); if l >= x { return c; } let q = (x - l) / (1.0 - l); let m = |a: f32| a + (1.0 - a) * q; Color(m(c.0), m(c.1), m(c.2), 1.0) }; // names and numbers are written in them on dark
    let light = lum(&red);
    if light > 0.6 { let q = 0.6 / light; red = Color(red.0 * q, red.1 * q, red.2 * q, 1.0) }
    // the same on both sides: the second one goes a little further round, so a run of colours stays one
    let steel = if apart(&c[0], &c[1]) < 0.16 { rgb((h + if (0.11..0.22).contains(&h) { -0.05 } else { 0.07 }).rem_euclid(1.0), s * 0.8, if s < 0.02 { 0.95 } else { 1.0 }) } else { rgb(h2, s2, v2) };
    let q = s.min(0.6);
    let (red, steel) = (at_least(red, 0.32), at_least(steel, 0.45));
    Theme { red, steel, text: rgb(h, q * 0.10, 0.96), dim: rgb(h, q * 0.36, 0.70), bg: rgb(h, q * 0.85, 0.09) }
}
fn apart(a: &Color, b: &Color) -> f32 { (a.0 - b.0).abs().max((a.1 - b.1).abs()).max((a.2 - b.2).abs()) }

/// Looks every few seconds while it is wanted; "busy" = a game is in front. Tells the window when the colours changed.
pub fn start(bars: fn() -> Vec<usize>, busy: fn() -> bool, tell: fn()) {
    if RUNS.swap(true, Relaxed) { return; }
    std::thread::spawn(move || unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
        let mut n = 0;
        let mut maybe: Option<[Color; 2]> = None;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let (edges, all) = (WANT.load(Relaxed), ALL.load(Relaxed));
            if !edges && !all { n = 0; continue; }
            if busy() || BUSY.load(Relaxed) { continue; }
            n += 1;
            let mut l = if edges { bars() } else { vec![] };
            if all { l.push(0) }
            let (l, known) = (l, FOUND.lock().unwrap().iter().map(|x| x.0).collect::<Vec<_>>());
            if n % 12 != 1 && !(all && maybe.is_some() && n % 2 == 0) && l.iter().all(|b| known.contains(b)) { continue; }
            let mut new = false;
            let mut had: Vec<(RECT, [Color; 2])> = vec![]; // two of them on one screen: looked at once
            for b in &l {
                let mut m: MONITORINFO = zeroed();
                m.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(if *b == 0 { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(*b as HWND, MONITOR_DEFAULTTONEAREST) }, &mut m) == 0 { continue; }
                let r = m.rcMonitor;
                let c = match had.iter().find(|x| (x.0.left, x.0.top) == (r.left, r.top)) { Some(x) => x.1, None => { let Some(c) = small(&r).map(|d| two(&d, W as usize)) else { continue }; had.push((r, c)); c } };
                let mut f = FOUND.lock().unwrap();
                // a moving background changes a little all the time: only a clear change counts
                if f.iter().any(|x| x.0 == *b && apart(&x.1[0], &c[0]).max(apart(&x.1[1], &c[1])) < 0.14) { if *b == 0 { maybe = None } continue; }
                // all of Duskayde changes only for something that stays: seen twice, a second apart
                if *b == 0 && f.iter().any(|x| x.0 == 0) && !maybe.replace(c).is_some_and(|m| apart(&m[0], &c[0]).max(apart(&m[1], &c[1])) < 0.2) { continue; }
                if *b == 0 { maybe = None }
                f.retain(|x| x.0 != *b);
                f.push((*b, c));
                new = true;
            }
            FOUND.lock().unwrap().retain(|x| l.contains(&x.0));
            if new { tell() }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pic(f: impl Fn(usize) -> [u8; 3]) -> Vec<u8> { (0..96 * 54).flat_map(|i| { let c = f(i % 96); [c[2], c[1], c[0], 0] }).collect() }
    #[test]
    fn colours_of_both_sides() {
        let [a, b] = two(&pic(|x| if x < 48 { [10, 30, 120] } else { [120, 20, 10] }), 96);
        assert!(a.2 > 0.8 && a.0 < 0.4 && b.0 > 0.8 && b.2 < 0.4, "{a:?} {b:?}");
        let [a, b] = two(&pic(|_| [90, 90, 90]), 96); // grey stays grey, and can be seen
        assert!(a.0 == a.2 && a.0 > 0.6 && apart(&a, &b) < 0.01, "{a:?}");
        let [a, b] = two(&pic(|_| [0, 120, 40]), 96);
        assert!(apart(&a, &b) < 0.01 && a.1 > 0.8, "{a:?} {b:?}");
        // mostly blue everywhere with some red on the right: blue to red
        let [a, b] = two(&pic(|x| if x % 4 == 0 && x > 48 { [160, 20, 30] } else { [20, 40, 120] }), 96);
        assert!(a.2 > a.0 && b.0 > b.2, "{a:?} {b:?}");
        two(&vec![0; 96 * 54 * 4], 96);
    }
    #[test]
    fn themes_can_be_read() {
        let light = |c: &Color| c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11;
        for i in 0..200 {
            let c = |k: usize| rgb((i * k % 97) as f32 / 97.0, (i % 10) as f32 / 10.0, 0.85 + (i % 4) as f32 * 0.05);
            let t = theme([c(7), c(13)]);
            assert!(light(&t.red) <= 0.61 && light(&t.red) > 0.31 && light(&t.steel) > 0.44 && light(&t.text) > 0.85 && light(&t.bg) < 0.1 && (0.5..0.8).contains(&light(&t.dim)), "{i} {t:?}");
            assert!(apart(&t.red, &t.steel) > 0.04, "{i} {t:?}");
        }
    }
    /// DUSKAYDE_PICS=<file;file> cargo test swatches -- --ignored --nocapture
    #[test] #[ignore]
    fn swatches() {
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            co_start();
            let hexs = |c: [Color; 2]| c.map(|c| format!("{:02x}{:02x}{:02x}", (c.0 * 255.0) as u8, (c.1 * 255.0) as u8, (c.2 * 255.0) as u8)).join(" ");
            let r = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
            let t = std::time::Instant::now();
            let d = small(&r);
            if let Some(d) = &d { std::fs::write(std::env::temp_dir().join("nd-wall.raw"), d).unwrap() }
            println!("DESKTOP {} {:?}", d.map_or("none".into(), |d| hexs(two(&d, W as usize))), t.elapsed());
            for f in std::env::var("DUSKAYDE_PICS").unwrap_or_default().split(';').filter(|f| !f.is_empty()) {
                let p = pixels(std::path::Path::new(f), 96, 54).unwrap();
                println!("PIC {f}|{}", hexs(two(&p.d, p.w as usize)));
            }
        }
    }
}
