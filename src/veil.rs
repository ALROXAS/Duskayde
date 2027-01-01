//! Duskayde 2.11 made Windows' own start menu see-through while ours was on. Windows' security took that for something bad and stopped
//! Duskayde, so it could not give the menu back. Now it is only given back, once, when Duskayde starts. Nothing else touches Windows' menu.
use crate::gfx::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub unsafe fn give_back() {
    let (class, mut h) = (wide("Windows.UI.Core.CoreWindow"), null_mut());
    loop {
        h = FindWindowExW(null_mut(), h, class.as_ptr(), null());
        if h.is_null() { break; }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let (mut a, mut f) = (255u8, 0u32);
        if ex as u32 & WS_EX_LAYERED != 0 && GetLayeredWindowAttributes(h, null_mut(), &mut a, &mut f) != 0 && f & LWA_ALPHA != 0 && a == 0 {
            SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
        }
    }
}
