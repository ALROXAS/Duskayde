//! Pull a corner of the panel or the settings and all in it grows with the window: words, buttons, icons. The edges only make more room.
//! While you pull, the picture itself is stretched; when you let go everything is drawn sharp in its new size.
use crate::{panel::Panel, store::Store};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub const LEAST: f32 = 0.6;
const MOST: f32 = 3.0;
/// How much bigger you made what is in this window
pub fn of(s: &Store, key: &str) -> f32 { if s.on("zoom") { (s.num(key, 100.0) / 100.0).clamp(LEAST, MOST) } else { 1.0 } }
/// Dots of the screen for one point in this window
pub unsafe fn k(s: &Store, h: HWND, key: &str) -> f32 { crate::scale(h) * of(s, key) }

/// A window that is being pulled: its size and zoom when that began, how far it is now, by a corner or not
pub struct Pull { h: HWND, w: f32, t: f32, z: f32, pub part: f32, pub corner: bool }
/// How much bigger a window of w x t gets when the mouse wants a x b, no bigger than the screen
fn part(w: f32, t: f32, z: f32, a: f32, b: f32, room: (f32, f32)) -> f32 {
    let f = (a * w + b * t) / (w * w + t * t);
    f.min(MOST / z).min((room.0 / w).min(room.1 / t).max(1.0)).max((LEAST / z).min(1.0))
}

impl Panel {
    fn z_key(&self, h: HWND) -> &'static str { if h == self.h { "z_panel" } else { "z_set" } }
    pub unsafe fn pull_start(&mut self, h: HWND) {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        self.pull = Some(Pull { h, w: (r.right - r.left).max(1) as f32, t: (r.bottom - r.top).max(1) as f32, z: of(&self.s, self.z_key(h)), part: 1.0, corner: false });
    }
    /// True = this corner makes everything bigger, r is the window it gets
    pub unsafe fn pull_to(&mut self, h: HWND, edge: u32, r: &mut RECT) -> bool {
        if !self.s.on("zoom") || !matches!(edge, WMSZ_TOPLEFT | WMSZ_TOPRIGHT | WMSZ_BOTTOMLEFT | WMSZ_BOTTOMRIGHT) { return false; }
        let mut i: MONITORINFO = std::mem::zeroed();
        i.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        let Some(p) = self.pull.as_mut().filter(|p| p.h == h) else { return false };
        let f = part(p.w, p.t, p.z, (r.right - r.left) as f32, (r.bottom - r.top) as f32, ((i.rcWork.right - i.rcWork.left) as f32, (i.rcWork.bottom - i.rcWork.top) as f32));
        (p.part, p.corner) = (f, true);
        let (w, t) = ((p.w * f).round() as i32, (p.t * f).round() as i32);
        if matches!(edge, WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT) { r.left = r.right - w } else { r.right = r.left + w }
        if matches!(edge, WMSZ_TOPLEFT | WMSZ_TOPRIGHT) { r.top = r.bottom - t } else { r.bottom = r.top + t }
        true
    }
    /// How far this window is stretched right now
    pub fn pulled(&self, h: HWND) -> Option<f32> { self.pull.as_ref().filter(|p| p.h == h && p.corner).map(|p| p.part) }
    /// You let go: the new size is kept. True = everything has to be drawn again
    pub unsafe fn pull_end(&mut self, h: HWND) -> bool {
        let Some(p) = self.pull.take().filter(|p| p.h == h && p.corner) else { return false };
        self.zoom_put(self.z_key(h), p.z * p.part);
        true
    }
    fn zoom_put(&mut self, key: &str, z: f32) { let z = (z * 1000.0).round() / 10.0; self.s.put(key, if z == 100.0 { String::new() } else { z.to_string() }) }
    /// Another size was picked in the settings: what is in the windows changes, and a window that is too small for it grows
    pub unsafe fn zoomed(&mut self) {
        let k = k(&self.s, self.h, "z_panel");
        self.rescale(k);
        self.at_least(self.h);
        let h = self.set_h();
        if h != self.h { self.set_scale(); self.set_layout(); self.at_least(h) }
    }
    unsafe fn at_least(&self, h: HWND) {
        let (mut m, mut r): (MINMAXINFO, RECT) = (std::mem::zeroed(), std::mem::zeroed());
        SendMessageW(h, WM_GETMINMAXINFO, 0, &mut m as *mut _ as LPARAM);
        GetWindowRect(h, &mut r);
        let (w, t) = (r.right - r.left, r.bottom - r.top);
        if w < m.ptMinTrackSize.x || t < m.ptMinTrackSize.y { SetWindowPos(h, std::ptr::null_mut(), 0, 0, w.max(m.ptMinTrackSize.x), t.max(m.ptMinTrackSize.y), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); crate::panel::keep_on_screen(h) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grows_evenly() {
        let r = (2560.0, 1400.0);
        assert_eq!(part(900.0, 600.0, 1.0, 1350.0, 900.0, r), 1.5);
        assert_eq!(part(900.0, 600.0, 1.0, 9000.0, 6000.0, r), 1400.0 / 600.0); // the screen ends it
        assert_eq!(part(300.0, 200.0, 2.0, 3000.0, 2000.0, r), 1.5); // three times is the most
        assert_eq!(part(900.0, 600.0, 1.0, 9.0, 6.0, r), 0.6);
        assert_eq!(part(900.0, 600.0, 0.6, 9.0, 6.0, r), 1.0); // already the smallest
        assert_eq!(part(2600.0, 1500.0, 1.0, 2600.0, 1500.0, r), 1.0); // bigger than the screen already: it stays
    }
}
