//! PIXEL TASKBAR: over every icon of the taskbar the same icon out of big dots, and the clock in the letters of the pixel look. Nothing is changed in
//! Windows: small windows lie over the pictures only, the click goes through to the real button, and the line under a running program stays Windows' own.
use crate::{gfx::*, logo, pixel::Dots, store::{Store, Theme}, vc};
use std::{collections::HashMap, mem::{size_of, zeroed}, path::Path, ptr::{null, null_mut}, sync::{atomic::AtomicBool, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime}, UI::{Shell::SHCreateItemFromParsingName, WindowsAndMessaging::*}};

/// On hold since 2026-12-28, at the user's wish: the icons and the clock stay Windows' own. To bring it back: true here, and px_icons again in
/// OPTS (store.rs), in the part PIXEL and beside px_bar in the clicks (settings.rs)
pub const READY: bool = false;
/// The look at the taskbar (bar.rs) shall also note the programs on it
pub static WANT: AtomicBool = AtomicBool::new(false);
/// What stands on a taskbar: which program ("" = the clock), from where to where
pub type Spot = (String, i32, i32);
pub static FOUND: Mutex<Vec<(usize, Vec<Spot>)>> = Mutex::new(vec![]);
const N: usize = 14; // dots an icon is wide
type Dot = Option<Color>;
static ICONS: Mutex<Option<HashMap<String, Option<Vec<Dot>>>>> = Mutex::new(None);
/// What a button says: "title of its window - 1 running window"
static SAYS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
/// Programs without a picture so far: how often it was looked for, and when to look again
static LATER: Mutex<Option<HashMap<String, (u32, Instant)>>> = Mutex::new(None);
pub fn says(id: &str, s: String) { if !id.is_empty() { SAYS.lock().unwrap().get_or_insert_with(HashMap::new).insert(id.into(), s); } }

/// Out of the name Windows gives a button, and its kind
pub fn spot(id: &str, class: &str) -> Option<String> {
    if class == "SystemTray.OmniButton" { return Some(String::new()); }
    id.strip_prefix("Appid: ").map(|x| x.to_string())
}
/// Its icon in few dots: the middle colour of each square, a little stronger, in steps
fn dots(p: &Pix) -> Option<Vec<Dot>> {
    let (w, h) = (p.w as usize, p.h as usize);
    let solid = |x: usize, y: usize| p.d[(y * w + x) * 4 + 3] > 40;
    let (mut a, mut b, mut c, mut e) = (w, h, 0, 0);
    for y in 0..h { for x in 0..w { if solid(x, y) { a = a.min(x); b = b.min(y); c = c.max(x + 1); e = e.max(y + 1) } } }
    if c <= a || e <= b { return None; }
    let side = (c - a).max(e - b);
    let (ox, oy) = (a as i32 - (side - (c - a)) as i32 / 2, b as i32 - (side - (e - b)) as i32 / 2);
    Some((0..N * N).map(|i| {
        let (x0, x1) = (i % N * side / N, (i % N + 1) * side / N);
        let (y0, y1) = (i / N * side / N, (i / N + 1) * side / N);
        let (mut s, mut n) = ([0u32; 4], 0u32);
        for y in y0..y1.max(y0 + 1) { for x in x0..x1.max(x0 + 1) {
            let (x, y) = (x as i32 + ox, y as i32 + oy);
            n += 1;
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { continue; }
            for (k, v) in s.iter_mut().enumerate() { *v += p.d[(y as usize * w + x as usize) * 4 + k] as u32 }
        } }
        let al = s[3] as f32 / n as f32 / 255.0;
        if al < 0.45 { return None; }
        let f = |k: usize| { let v = s[k] as f32 / s[3] as f32; ((v * 9.0).round() / 9.0).clamp(0.0, 1.0) }; // the colours are multiplied already
        Some(Color(f(2), f(1), f(0), 1.0))
    }).collect())
}
/// The picture Windows has for a program of the taskbar
unsafe fn icon(id: &str) -> Option<Pix> {
    const IMG: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0xbcc18b79_ba16_442f_80c4_8a59c30c463b);
    let of = |name: &str| {
        let (mut it, mut bm) = (null_mut(), null_mut::<core::ffi::c_void>());
        if SHCreateItemFromParsingName(wide(name).as_ptr(), null_mut(), &IMG, &mut it) < 0 { return None; }
        let it = Com(it);
        if vc!(it.0, 3, (SIZE, i32, *mut *mut core::ffi::c_void) -> i32; SIZE { cx: 112, cy: 112 }, 4, &mut bm) < 0 { return None; }
        let mut i: BITMAP = zeroed();
        GetObjectW(bm, size_of::<BITMAP>() as i32, &mut i as *mut _ as *mut _);
        let (w, h) = (i.bmWidth, i.bmHeight.abs());
        let mut d = vec![0u8; (w * h * 4) as usize];
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
        let dc = GetDC(null_mut());
        let ok = GetDIBits(dc, bm, 0, h as u32, d.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        ReleaseDC(null_mut(), dc);
        DeleteObject(bm);
        if d.chunks(4).all(|c| c[3] == 0) { d.chunks_mut(4).for_each(|c| c[3] = 255) }
        (ok != 0).then_some(Pix { w: w as u32, h: h as u32, d })
    };
    of(&format!("shell:AppsFolder\\{id}")).or_else(|| file(id).and_then(|f| of(&f)))
        .or_else(|| pinned(id).and_then(|f| of(&f))).or_else(|| running(id).and_then(|f| of(&f)))
}
/// The file, when the name is a path. Windows writes its own folders as a number: {6D80...}\Git\git.exe
unsafe fn file(id: &str) -> Option<String> {
    if Path::new(id).is_absolute() { return Some(id.into()); }
    let (num, rest) = id.strip_prefix('{')?.split_once('}')?;
    let n = u128::from_str_radix(&num.replace('-', ""), 16).ok()?;
    let mut p = null_mut();
    if windows_sys::Win32::UI::Shell::SHGetKnownFolderPath(&windows_sys::core::GUID::from_u128(n), 0, null_mut(), &mut p) < 0 || p.is_null() { return None; }
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|i| *p.add(*i) != 0).count()));
    windows_sys::Win32::System::Com::CoTaskMemFree(p as *const _);
    Some(s + rest)
}
/// Is this the window of that button? " - " comes after its title
fn same(says: &str, title: &str) -> bool { title.trim().len() > 1 && says.strip_prefix(title).is_some_and(|r| r.starts_with(" - ")) }
#[repr(C)]
struct Key(windows_sys::core::GUID, u32);
const APP_ID: Key = Key(windows_sys::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), 5);
const STORE: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99);
/// The program's own name for the taskbar, out of a shortcut or a window
unsafe fn app_id(st: *mut core::ffi::c_void) -> Option<String> {
    if st.is_null() { return None; }
    let st = Com(st);
    let mut v = [0u64; 3]; // a PROPVARIANT
    if vc!(st.0, 5, (*const Key, *mut u64) -> i32; &APP_ID, v.as_mut_ptr()) < 0 { return None; }
    let p = v[1] as *const u16;
    let s = (v[0] as u16 == 31 && !p.is_null()).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|i| *p.add(*i) != 0).count())));
    if v[0] as u16 == 31 { windows_sys::Win32::System::Com::CoTaskMemFree(p as *const _) }
    s
}
/// Some programs (Steam) are not in Windows' list under this name: their shortcut on the taskbar is asked
unsafe fn pinned(id: &str) -> Option<String> {
    fn links(d: &Path, deep: u8, l: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) {
            if e.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) { l.push(e.to_string_lossy().into()) } else if deep > 0 && e.is_dir() { links(&e, deep - 1, l) }
        }
    }
    let (roam, all) = (std::env::var("APPDATA").ok()?, std::env::var("ProgramData").unwrap_or_default());
    let mut l = vec![];
    links(&Path::new(&roam).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"), 0, &mut l);
    for d in [&roam, &all] { links(&Path::new(d).join(r"Microsoft\Windows\Start Menu\Programs"), 2, &mut l) }
    l.iter().find(|f| {
        let mut st = null_mut();
        windows_sys::Win32::UI::Shell::PropertiesSystem::SHGetPropertyStoreFromParsingName(wide(f).as_ptr(), null_mut(), 0, &STORE, &mut st);
        app_id(st).as_deref() == Some(id)
    }).or_else(|| l.iter().find(|f| called(id, f))).cloned()
}
/// A shortcut without that name inside: Valve.Steam.Client is the one called Steam
fn called(id: &str, file: &str) -> bool {
    let n = Path::new(file).file_stem().map_or(String::new(), |x| x.to_string_lossy().to_lowercase());
    n.len() > 3 && id.split('.').any(|p| p.to_lowercase() == n)
}
/// Or its open window
unsafe fn running(id: &str) -> Option<String> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 { if IsWindowVisible(h) != 0 { (*(l as *mut Vec<HWND>)).push(h) } 1 }
    let mut l: Vec<HWND> = vec![];
    EnumWindows(Some(each), &mut l as *mut _ as LPARAM);
    let says = SAYS.lock().unwrap().as_ref().and_then(|m| m.get(id)).cloned().unwrap_or_default();
    let h = l.iter().find(|h| {
        let mut st = null_mut();
        windows_sys::Win32::UI::Shell::PropertiesSystem::SHGetPropertyStoreForWindow(**h, &STORE, &mut st);
        app_id(st).as_deref() == Some(id)
    }).or_else(|| l.iter().find(|h| { // a program can keep that name to itself: then by the title
        let mut t = [0u16; 400];
        let n = InternalGetWindowText(**h, t.as_mut_ptr(), 400);
        same(&says, &String::from_utf16_lossy(&t[..n.max(0) as usize]))
    })).copied()?;
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    Some(crate::game::path_of(pid)).filter(|f| !f.is_empty())
}
/// A program out of the Store carries its name itself: Claude_pzs8sxrjxfjjc!Claude
unsafe fn store_id(pid: u32) -> Option<String> {
    use windows_sys::Win32::System::Threading::OpenProcess;
    #[link(name = "kernel32")]
    extern "system" { fn GetApplicationUserModelId(p: HANDLE, n: *mut u32, s: *mut u16) -> i32; }
    let p = OpenProcess(0x1000, 0, pid); // only its name
    if p.is_null() { return None; }
    let (mut b, mut n) = ([0u16; 260], 260u32);
    let ok = GetApplicationUserModelId(p, &mut n, b.as_mut_ptr()) == 0;
    CloseHandle(p);
    (ok && n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
}
/// Where the button of this window is on that taskbar: from, to
pub unsafe fn place(bar: usize, h: HWND) -> Option<(i32, i32)> {
    static LAST: Mutex<(usize, String, String)> = Mutex::new((0, String::new(), String::new())); // the window, its own name, its file
    let (id, exe) = if let Some(d) = crate::tune::test() { (std::fs::read_to_string(d.join("front.txt")).unwrap_or_default().trim().to_string(), String::new()) } else {
        let mut l = LAST.lock().unwrap();
        if l.0 != h as usize {
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == std::process::id() { return None; }
            let mut st = null_mut();
            windows_sys::Win32::UI::Shell::PropertiesSystem::SHGetPropertyStoreForWindow(h, &STORE, &mut st);
            *l = (h as usize, app_id(st).filter(|x| !x.is_empty()).or_else(|| store_id(pid)).unwrap_or_default(), crate::game::path_of(pid));
        }
        (l.1.clone(), l.2.clone())
    };
    let f = FOUND.lock().unwrap();
    let l: Vec<&Spot> = f.iter().find(|x| x.0 == bar)?.1.iter().filter(|x| !x.0.is_empty()).collect();
    let mut t = [0u16; 400];
    let hit = l.iter().find(|x| !id.is_empty() && x.0.eq_ignore_ascii_case(&id));
    let hit = if exe.is_empty() { hit } else { hit.or_else(|| l.iter().find(|x| file(&x.0).is_some_and(|f| f.eq_ignore_ascii_case(&exe)) || called(&x.0, &exe))).or_else(|| {
        let n = InternalGetWindowText(h, t.as_mut_ptr(), 400);
        let title = String::from_utf16_lossy(&t[..n.max(0) as usize]);
        let says = SAYS.lock().unwrap();
        l.iter().find(|x| says.as_ref().and_then(|m| m.get(&x.0)).is_some_and(|s| same(s, &title)))
    }) };
    hit.map(|x| (x.1, x.2))
}
/// Called by the look at the taskbar, on its thread. True: something is new
pub unsafe fn note(l: Vec<(usize, Vec<Spot>)>) -> bool {
    if !READY { *FOUND.lock().unwrap() = l; return false; } // only for the light under a program
    let mut got = false;
    for id in l.iter().flat_map(|x| &x.1).map(|x| &x.0).filter(|x| !x.is_empty()) {
        if ICONS.lock().unwrap().get_or_insert_with(HashMap::new).get(id).is_some_and(|d| d.is_some()) { continue; }
        let tries = LATER.lock().unwrap().as_ref().and_then(|m| m.get(id)).copied();
        if tries.is_some_and(|t| Instant::now() < t.1) { continue; }
        let d = icon(id).and_then(|p| dots(&p));
        if d.is_some() { got = true } else { // just installed, or its window is not open yet: again later, more and more seldom
            let n = tries.map_or(0, |t| t.0);
            LATER.lock().unwrap().get_or_insert_with(HashMap::new).insert(id.clone(), (n + 1, Instant::now() + Duration::from_secs(4 << n.min(6))));
        }
        ICONS.lock().unwrap().get_or_insert_with(HashMap::new).insert(id.clone(), d);
    }
    let mut f = FOUND.lock().unwrap();
    let new = got || *f != l;
    *f = l;
    new
}

struct Win { bar: usize, id: String, h: HWND, _target: Com, _root: Visual, body: Visual, at: RECT, shown: String }
pub struct PxBar { wins: Vec<Win>, class: Vec<u16>, beat: u32 }
impl PxBar {
    pub unsafe fn new(panel: HWND, test: bool) -> PxBar {
        logo::hook(panel);
        let class = wide(if test { "DuskaydeIconTest" } else { "DuskaydeIcon" });
        let mut wc: WNDCLASSW = zeroed();
        (wc.hInstance, wc.lpszClassName) = (GetModuleHandleW(null()), class.as_ptr());
        wc.lpfnWndProc = Some(DefWindowProcW);
        RegisterClassW(&wc);
        PxBar { wins: vec![], class, beat: 0 }
    }
    pub unsafe fn close(&mut self) {
        logo::MORE.lock().unwrap().clear();
        for w in self.wins.drain(..) { DestroyWindow(w.h); }
    }
    /// Every icon and clock where it is now
    pub unsafe fn draw(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let found: Vec<(usize, Spot)> = FOUND.lock().unwrap().iter().flat_map(|(b, l)| l.iter().map(|x| (*b, x.clone()))).collect();
        self.wins.retain(|w| { let keep = found.iter().any(|f| f.0 == w.bar && f.1.0 == w.id); if !keep { DestroyWindow(w.h); } keep });
        for (bar, (id, a, b)) in found {
            if !id.is_empty() && ICONS.lock().unwrap().as_ref().and_then(|m| m.get(&id)).is_none_or(|d| d.is_none()) { continue; } // no picture: Windows' own stays
            let mut r: RECT = zeroed();
            if GetWindowRect(bar as HWND, &mut r) == 0 { continue; }
            let k = (r.bottom - r.top) as f32 / 48.0;
            let px = |v: f32| (v * k).round() as i32;
            let at = if id.is_empty() {
                let spare = if (b - a) as f32 / k > 92.0 { 26.0 } else { 0.0 }; // the bell on the right stays free
                RECT { left: r.left + a + px(3.0), top: r.top + px(6.0), right: r.left + b - px(3.0 + spare), bottom: r.top + px(43.0) }
            } else {
                let n = px(2.0).max(1) * N as i32 + px(2.0) * 2;
                let (x, y) = (r.left + (a + b) / 2 - n / 2, r.top + px(24.0) - n / 2);
                RECT { left: x, top: y, right: x + n, bottom: y + n }
            };
            if !self.wins.iter().any(|w| w.bar == bar && w.id == id) {
                let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST,
                    self.class.as_ptr(), wide("Duskayde Icon").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
                SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
                let (root, body) = (g.visual(), g.visual());
                root.add(&body);
                self.wins.push(Win { bar, id: id.clone(), h, _target: g.attach(h, &root), _root: root, body, at: zeroed(), shown: String::new() });
            }
            let w = self.wins.iter_mut().find(|w| w.bar == bar && w.id == id).unwrap();
            w.at = at;
            w.shown.clear();
            SetWindowPos(w.h, HWND_TOPMOST, at.left, at.top, at.right - at.left, at.bottom - at.top, SWP_NOACTIVATE);
        }
        *logo::MORE.lock().unwrap() = self.wins.iter().map(|w| (w.bar, w.h as usize)).collect();
        self.paint(g, s, t);
        self.step(g, s, t);
    }
    unsafe fn paint(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let mut d: SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        let full = s.on("w_24h");
        let time = if full { format!("{:02}:{:02}", d.wHour, d.wMinute) } else { format!("{}:{:02}", (d.wHour + 11) % 12 + 1, d.wMinute) };
        let date = format!("{}/{}", d.wDay, d.wMonth);
        let back = Color(t.bg.0, t.bg.1, t.bg.2, 1.0);
        let mut drawn = false;
        for w in &mut self.wins {
            let key = if w.id.is_empty() { format!("{time} {date} {} {:?} {:?}", d.wHour / 12, back, t.text) } else { format!("{:?}", back) } + &format!("{}", w.at.right - w.at.left);
            if key == w.shown { continue; }
            (w.shown, drawn) = (key, true);
            let mut r: RECT = zeroed();
            GetWindowRect(w.bar as HWND, &mut r);
            let k = (r.bottom - r.top) as f32 / 48.0;
            let (ww, hh) = ((w.at.right - w.at.left) as f32, (w.at.bottom - w.at.top) as f32);
            let cell = (2.0 * k).round().max(1.0);
            if w.id.is_empty() {
                g.paint(&w.body, ww, hh, 1.0, |p| {
                    p.fill(rect(0.0, 0.0, ww, hh), 0.0, back);
                    let q = Dots { p, d: cell };
                    let room = (ww / cell) as i32;
                    q.right(&time, room - if full { 1 } else { 8 }, 1, t.text);
                    if !full { let half = Dots { p, d: (cell / 2.0).max(1.0).floor() }; half.text(if d.wHour < 12 { "AM" } else { "PM" }, (room * cell as i32) / half.d as i32 - 12, 2 + 7, 1, t.steel) }
                    q.right(&date, room - 1, 10, t.steel);
                });
            } else {
                let icons = ICONS.lock().unwrap();
                let Some(Some(l)) = icons.as_ref().and_then(|m| m.get(&w.id)) else { continue };
                let (mut c, mut n) = ([0.0f32; 3], 0.0f32);
                for x in l.iter().flatten() { c[0] += x.0; c[1] += x.1; c[2] += x.2; n += 1.0 }
                let of = |i: usize, b: f32| b * 0.8 + c[i] / n.max(1.0) * 0.17;
                let tile = Color(of(0, t.bg.0), of(1, t.bg.1), of(2, t.bg.2), 1.0); // a dark square in the icon's own colour
                g.paint(&w.body, ww, hh, 1.0, |p| {
                    p.fill(rect(0.0, 0.0, ww, hh), 0.0, tile);
                    let m = ((ww - cell * N as f32) / 2.0).floor();
                    for (i, x) in l.iter().enumerate() { if let Some(x) = x { p.fill(rect(m + (i % N) as f32 * cell, m + (i / N) as f32 * cell, cell, cell), 0.0, *x) } }
                });
            }
        }
        if drawn { g.commit() }
    }
    /// Twice a second, and often after another window came up: only over the taskbar itself
    pub unsafe fn step(&mut self, g: &Gfx, s: &Store, t: Theme) {
        self.beat += 1;
        for w in &self.wins {
            let bar = w.bar as HWND;
            let (mut r, mut m): (RECT, MONITORINFO) = (zeroed(), zeroed());
            m.cbSize = size_of::<MONITORINFO>() as u32;
            GetWindowRect(bar, &mut r);
            GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut m);
            let hidden = IsWindowVisible(bar) == 0 || r.top >= m.rcMonitor.bottom - 4 || w.at.top < r.top || w.at.bottom > r.bottom || !logo::seen(&w.at);
            if hidden { ShowWindow(w.h, SW_HIDE); } else if IsWindowVisible(w.h) == 0 { ShowWindow(w.h, SW_SHOWNOACTIVATE); }
        }
        self.paint(g, s, t);
        logo::raise();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buttons_have_their_program() {
        assert_eq!(spot("Appid: Brave", "Taskbar.TaskListButtonAutomationPeer").as_deref(), Some("Brave"));
        assert_eq!(spot("SystemTrayIcon", "SystemTray.OmniButton").as_deref(), Some(""));
        assert!(spot("StartButton", "ToggleButton").is_none() && spot("SystemTrayIcon", "SystemTray.OmniButtonRight").is_none());
    }
    #[test]
    fn a_shortcut_is_known_by_its_name() {
        assert!(called("Valve.Steam.Client", r"C:\x\Steam.lnk") && called("Parsec", r"C:\x\Parsec.lnk"));
        assert!(!called("Valve.Steam.Client", r"C:\x\Steam Support.lnk") && !called("a.app", r"C:\x\app.lnk"));
    }
    #[test]
    fn a_path_with_a_number_is_a_file() {
        unsafe {
            let f = file(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\charmap.exe").unwrap();
            assert!(Path::new(&f).exists(), "{f}");
            assert_eq!(file(r"C:\a\b.exe").as_deref(), Some(r"C:\a\b.exe"));
            assert!(file("Brave").is_none() && file(r"{12}\a.exe").is_none());
        }
    }
    #[test]
    fn a_button_is_known_by_its_title() {
        assert!(same("Notes.txt - Editor - 1 running window", "Notes.txt - Editor") && !same("Notes pinned", "Notes") && !same("a - 1 running window", ""));
    }
    /// By hand: a program that keeps its name to itself is found by the title of its window. Only reads
    #[test]
    #[ignore]
    fn by_title() {
        unsafe {
            co_start();
            let t = std::env::var("PX_TITLE").unwrap();
            says("nobody.knows.this", format!("{t} - 1 running window"));
            println!("BY TITLE {:?} picture {}", running("nobody.knows.this"), icon("nobody.knows.this").and_then(|p| dots(&p)).is_some());
        }
    }
    #[test]
    fn an_icon_becomes_dots() {
        let (w, h) = (112usize, 112usize);
        let mut d = vec![0u8; w * h * 4];
        for y in 20..90 { for x in 30..60 { d[(y * w + x) * 4..][..4].copy_from_slice(&[0, 0, 255, 255]) } } // a red one, taller than wide
        let l = dots(&Pix { w: 112, h: 112, d }).unwrap();
        assert_eq!(l.len(), N * N);
        assert!(l[N * 7].is_none() && l[N * 7 + 7].is_some_and(|c| c.0 > 0.95 && c.1 < 0.05)); // free at the side, red in the middle
        assert!(l[7].is_some() && l[N * (N - 1) + 7].is_some()); // from top to bottom
        assert!(dots(&Pix { w: 2, h: 2, d: vec![0; 16] }).is_none());
    }
    /// By hand: the icons of the real taskbar as a picture. Only reads
    #[test]
    #[ignore]
    fn real_icons() {
        unsafe {
            co_start();
            for id in std::env::var("PX_IDS").unwrap_or_default().split('|') {
                let l = icon(id).and_then(|p| dots(&p));
                println!("ICON {id}|{}", l.map_or("none".into(), |l| l.iter().map(|c| c.map_or("-".into(), |c| format!("{:02x}{:02x}{:02x}", (c.0 * 255.0) as u8, (c.1 * 255.0) as u8, (c.2 * 255.0) as u8))).collect::<Vec<_>>().join(",")));
            }
        }
    }
}
