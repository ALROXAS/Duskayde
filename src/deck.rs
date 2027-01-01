//! A quiet thread of its own for the windows that lie over and under the taskbar. It only waits for news about the taskbar, so it answers at once even while
//! the rest of Duskayde is busy, and the taskbar never has to wait for us.
use crate::{bar, gfx::wide, logo};
use std::{mem::zeroed, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, mpsc, OnceLock}};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Threading::{CreateEventW, SetEvent, WaitForSingleObject}}, UI::{Accessibility::{SetWinEventHook, HWINEVENTHOOK}, WindowsAndMessaging::*}};

const MAKE: u32 = WM_APP + 1;
const DROP: u32 = WM_APP + 2;
const LISTEN: u32 = WM_APP + 3;
struct Want { ex: u32, class: *const u16, name: *const u16, owner: HWND }

unsafe extern "system" fn deckproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    static SHELL: OnceLock<u32> = OnceLock::new();
    match m {
        MAKE => {
            let w = &*(lp as *const Want);
            let new = |owner| CreateWindowExW(w.ex, w.class, w.name, WS_POPUP, 0, 0, 10, 10, owner, null_mut(), GetModuleHandleW(null()), null());
            let n = new(w.owner);
            return if n.is_null() && !w.owner.is_null() { new(null_mut()) } else { n } as LRESULT;
        }
        DROP => return DestroyWindow(wp as HWND) as LRESULT,
        LISTEN => { listen(); return 0; }
        // a window opened, closed or wants to be seen: the icons are about to move
        _ if m == *SHELL.get_or_init(|| RegisterWindowMessageW(wide("SHELLHOOK").as_ptr())) => { if matches!(wp & 0x7fff, 1 | 2) || wp == 0x8006 { stir() } return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}
/// The window that takes the orders of the others
unsafe fn deck() -> HWND {
    static DECK: OnceLock<usize> = OnceLock::new();
    *DECK.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let class = wide("DuskaydeDeck");
            let mut wc: WNDCLASSW = zeroed();
            (wc.hInstance, wc.lpszClassName) = (GetModuleHandleW(null()), class.as_ptr());
            wc.lpfnWndProc = Some(deckproc);
            RegisterClassW(&wc);
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), wc.hInstance, null());
            RegisterShellHookWindow(h);
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(front_changed), 0, 0, 0);
            let _ = tx.send(h as usize);
            let mut m: MSG = zeroed();
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { DispatchMessageW(&m); }
        });
        rx.recv().unwrap_or(0)
    }) as HWND
}
/// A window that belongs to this thread. Owned by the taskbar it lies over it at every moment: Windows moves the two as one
pub unsafe fn make(ex: u32, class: &[u16], name: &str, owner: HWND) -> HWND {
    let name = wide(name);
    let w = Want { ex, class: class.as_ptr(), name: name.as_ptr(), owner };
    SendMessageW(deck(), MAKE, 0, &w as *const _ as LPARAM) as HWND
}
pub unsafe fn close(h: HWND) { if IsWindow(h) != 0 { SendMessageW(deck(), DROP, h as WPARAM, 0); } }
/// Explorer may have started anew: listen to its taskbar
pub unsafe fn ear() { SendMessageW(deck(), LISTEN, 0, 0); }

unsafe fn listen() {
    static REORDER: AtomicU64 = AtomicU64::new(0);
    let mut pid = 0;
    GetWindowThreadProcessId(crate::guest::tray(), &mut pid);
    if pid != 0 && REORDER.swap(pid as u64, Relaxed) != pid as u64 { SetWinEventHook(EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER, null_mut(), Some(lifted), pid, 0, 0); }
}
unsafe extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { stir(); logo::raise(); }
unsafe extern "system" fn lifted(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { logo::raise() }
unsafe fn stir() { logo::soon(); bar::soon() }

static BEAT: Bell = Bell::new();
static UNTIL: AtomicU64 = AtomicU64::new(0);
static ASKED: AtomicBool = AtomicBool::new(false);
/// Something on the taskbar moves: one step with every picture of the screen, for so long. Costs nothing while all is still
pub unsafe fn beat(panel: HWND, ms: u64) {
    use windows_sys::Win32::{Graphics::Dwm::DwmFlush, System::{SystemInformation::GetTickCount64, Threading::*}};
    static TO: AtomicU64 = AtomicU64::new(0);
    static RUNS: AtomicBool = AtomicBool::new(false);
    TO.store(panel as u64, Relaxed);
    UNTIL.fetch_max(GetTickCount64() + ms, Relaxed);
    if !RUNS.swap(true, Relaxed) {
        std::thread::spawn(|| {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
            loop {
                while GetTickCount64() < UNTIL.load(Relaxed) {
                    let t = std::time::Instant::now();
                    if DwmFlush() < 0 || t.elapsed().as_micros() < 300 { std::thread::sleep(std::time::Duration::from_millis(5)) } // no pictures right now
                    if bar::glide() { UNTIL.fetch_max(GetTickCount64() + 60, Relaxed); }
                    if !ASKED.swap(true, Relaxed) && PostMessageW(TO.load(Relaxed) as HWND, bar::CHANGED, 2, 0) == 0 { ASKED.store(false, Relaxed) }
                }
                BEAT.wait(60_000);
            }
        });
    }
    BEAT.ring();
}
/// The step was taken, the next one may come
pub fn shown() { ASKED.store(false, Relaxed) }

/// Sleeps, but can be woken
pub struct Bell(OnceLock<usize>);
impl Bell {
    pub const fn new() -> Bell { Bell(OnceLock::new()) }
    unsafe fn h(&self) -> HANDLE { *self.0.get_or_init(|| CreateEventW(null(), 0, 0, null()) as usize) as HANDLE }
    pub unsafe fn ring(&self) { SetEvent(self.h()); }
    pub unsafe fn wait(&self, ms: u32) { WaitForSingleObject(self.h(), ms); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bell_wakes() { unsafe {
        static B: Bell = Bell::new();
        let t = std::time::Instant::now();
        B.ring();
        B.wait(5000);
        assert!(t.elapsed().as_millis() < 1000);
        B.wait(30);
        assert!(t.elapsed().as_millis() >= 20);
    } }
}
