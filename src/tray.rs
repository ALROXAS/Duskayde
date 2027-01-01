//! The icon by the clock: menu, way back to the panel, and the small alerts.
use crate::{gfx::{sunset_edge, sunset_of, wide, SUNSET_LEFT}, store::Theme};
use std::{ffi::c_void, mem::{size_of, zeroed}, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Shell::*, WindowsAndMessaging::*}};

pub const CLICK: u32 = WM_APP + 2;
pub struct Tray { d: NOTIFYICONDATAW }

/// The logo without its frame, so it can be read at this size: a D that is the sun going down, in the colours of the theme. Drawn here, smooth at every size.
unsafe fn picture(t: &Theme) -> HICON {
    let c = sunset_of(t);
    let n = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) * 2;
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: n, biHeight: -n, biPlanes: 1, biBitCount: 32, ..zeroed() };
    let mut p: *mut c_void = null_mut();
    let bm = CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut p, null_mut(), 0);
    if p.is_null() { return LoadIconW(null_mut(), IDI_APPLICATION); }
    let px = std::slice::from_raw_parts_mut(p as *mut u32, (n * n) as usize);
    for (i, out) in px.iter_mut().enumerate() {
        let (mut a, mut sum) = (0.0f32, [0.0f32; 3]);
        for s in 0..16 {
            let x = (((i as i32 % n) as f32 + (s % 4) as f32 / 4.0 + 0.125) / n as f32 - 0.5) * 0.66 + 0.019;
            let y = (((i as i32 / n) as f32 + (s / 4) as f32 / 4.0 + 0.125) / n as f32 - 0.5) * 0.66;
            if x < SUNSET_LEFT || x > sunset_edge(y) || y.abs() > 0.2917 || [(0.015, 0.052), (0.108, 0.150), (0.206, 0.250)].iter().any(|l| (l.0..l.1).contains(&y)) { continue; }
            let q = (y + 0.2917) / 0.2917; // the lines are wider than in the big one
            let (from, to, q) = if q < 1.0 { (c[0], c[1], q) } else { (c[1], c[2], q - 1.0) };
            a += 1.0;
            for (o, (f, t)) in sum.iter_mut().zip([(from.0, to.0), (from.1, to.1), (from.2, to.2)]) { *o += f + (t - f) * q }
        }
        let v = |k: usize| ((sum[k] / a.max(1.0) * 255.0) as u32).min(255);
        *out = ((a / 16.0 * 255.0) as u32) << 24 | v(0) << 16 | v(1) << 8 | v(2);
    }
    let mask = CreateBitmap(n, n, 1, 1, null());
    let h = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: bm });
    DeleteObject(bm);
    DeleteObject(mask);
    h
}
fn put(to: &mut [u16], s: &str) {
    let t = wide(s);
    let n = t.len().min(to.len());
    to[..n].copy_from_slice(&t[..n]);
    to[n - 1] = 0;
}

impl Tray {
    pub unsafe fn new(h: HWND, c: &Theme) -> Tray {
        let mut d: NOTIFYICONDATAW = zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        (d.hWnd, d.uID, d.uCallbackMessage, d.hIcon) = (h, 1, CLICK, picture(c));
        put(&mut d.szTip, "Duskayde");
        let mut t = Tray { d };
        t.keep();
        t
    }
    /// Is it still there? If Windows lost it (its taskbar started anew), it comes back.
    pub unsafe fn keep(&mut self) {
        self.d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        if Shell_NotifyIconW(NIM_MODIFY, &self.d) == 0 { Shell_NotifyIconW(NIM_ADD, &self.d); }
    }
    /// The theme changed: here, and on the settings window if it is open
    pub unsafe fn colour(&mut self, c: &Theme, set: Option<HWND>) {
        let old = std::mem::replace(&mut self.d.hIcon, picture(c));
        self.keep();
        if let Some(h) = set { for i in 0..2 { SendMessageW(h, WM_SETICON, i, self.d.hIcon as isize); } }
        DestroyIcon(old);
    }
    pub fn icon(&self) -> HICON { self.d.hIcon }
    pub unsafe fn say(&mut self, title: &str, text: &str) {
        self.keep();
        let mut d = self.d;
        (d.uFlags, d.dwInfoFlags) = (NIF_INFO, NIIF_USER | NIIF_NOSOUND);
        put(&mut d.szInfoTitle, &crate::ar::of(title));
        put(&mut d.szInfo, &crate::ar::of(text));
        Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}
impl Drop for Tray { fn drop(&mut self) { unsafe { Shell_NotifyIconW(NIM_DELETE, &self.d); DestroyIcon(self.d.hIcon); } } }
