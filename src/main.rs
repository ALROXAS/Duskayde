//! Duskayde in Rust: the app panel. One window, no Rainmeter, no Python.
#![windows_subsystem = "windows"]
#[macro_use] #[cfg_attr(private, path = "../private/extra.rs")] mod extra; // first: its macros
mod api; mod ar; mod dusk; mod afterglow;
mod mt; // the translator: mt, read, words, tr, trwin
mod read;
mod words;
mod smart;
mod tr;
mod tongues;
mod trget;
mod trwin;
mod mic; mod micset; mod micui; mod own; mod hear; mod moving; #[allow(dead_code)] #[path = "../sound/src/eq.rs"] mod eq; mod rnn; mod dsp; mod fit;
mod veil;
mod bar;
mod logo;
mod wall;
mod extras;
mod fps;
mod game;
mod gfx;
mod json;
mod fell;
mod leftover;
mod lists;
mod mini; mod shine;
mod mods;
mod news;
mod support;
mod guide; mod hello; mod bye;
mod thanks;
mod explain;
mod find;
mod convert;
mod overlay;
mod panel;
mod place;
mod gone;
mod pc;
mod power;
mod readings;
mod recap;
mod notch;
mod media; mod ytm;
mod pocket;
mod ears;
mod keep; mod joy; mod steam; mod echo;
mod fx;
mod scene;
mod photo;
mod mix;
mod paint;
mod safe;
mod samples;
mod skin;
mod tint;
mod skyline; mod pixel;
mod pxwall; mod stage; mod ember; mod ink; mod glass; mod uproar; mod galaxy; mod marks; mod listen; use mic::noise; mod tone;
mod themes;
mod pxbar;
mod click;
mod selfup;
mod loads;
mod settings;
mod call; mod card;
mod deep;
mod shell; mod shut;
mod sound;
mod start;
mod store;
mod hours;
mod tray;
mod tune;
mod updates;
mod widget;
mod guest; mod deck;
mod zoom;
use gfx::wide;
use panel::*;
use std::{fs, mem::{size_of, zeroed}, path::PathBuf, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::*, Threading::{CreateMutexW, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL}},
    UI::{Accessibility::{SetWinEventHook, HWINEVENTHOOK}, Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

/// Belongs to the desktop, so "show desktop" leaves it there
unsafe fn own(h: HWND) { SetWindowLongPtrW(h, GWLP_HWNDPARENT, guest::desk() as isize); }
static mut AGAIN: u32 = 0; // Windows made a new taskbar
pub static mut P: *mut Panel = null_mut();

pub fn win11() -> bool {
    #[link(name = "windows.0.52.0")]
    extern "system" { fn RtlGetVersion(v: *mut u32) -> i32; }
    let mut v = [0u32; 69];
    v[0] = 276;
    unsafe { RtlGetVersion(v.as_mut_ptr()) };
    v[3] >= 22000
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_NCCALCSIZE { return 0; } // no Windows frame: the panel is the whole window
    if P.is_null() { return DefWindowProcW(h, m, wp, lp); }
    let p = &mut *P;
    let (lx, ly) = ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32);
    let (x, y) = (lx as f32 / p.k, ly as f32 / p.k);
    match m {
        WM_NCHITTEST => { // any edge or corner resizes, the top bar moves: Windows does both itself, like any window
            let mut r: RECT = zeroed();
            GetWindowRect(h, &mut r);
            let e = (8.0 * p.k) as i32;
            let c = e * 2;
            let (l, rt, t, b) = (lx < r.left + e, lx >= r.right - e, ly < r.top + e, ly >= r.bottom - e);
            let (cl, cr, ct, cb) = (lx < r.left + c, lx >= r.right - c, ly < r.top + c, ly >= r.bottom - c);
            let z = if (t && cl) || (l && ct) { HTTOPLEFT }
                else if (t && cr) || (rt && ct) { HTTOPRIGHT }
                else if (b && cl) || (l && cb) { HTBOTTOMLEFT }
                else if cb && cr { HTBOTTOMRIGHT }
                else if l { HTLEFT } else if rt { HTRIGHT } else if t { HTTOP } else if b { HTBOTTOM }
                else {
                    let (x, y) = ((lx - r.left) as f32 / p.k, (ly - r.top) as f32 / p.k);
                    if y < HEAD && p.at(x, y) == Hit::None { HTCAPTION } else { HTCLIENT }
                };
            return z as LRESULT;
        }
        WM_GETMINMAXINFO => {
            let i = &mut *(lp as *mut MINMAXINFO);
            let k = if p.pulled(h).is_some() { scale(h) * zoom::LEAST } else { p.k };
            i.ptMinTrackSize = POINT { x: (MIN.0 * k) as i32, y: (MIN.1 * k) as i32 };
            return 0;
        }
        WM_WINDOWPOSCHANGING => { // stays on the desktop, under your windows
            let w = &mut *(lp as *mut WINDOWPOS);
            if w.flags & SWP_NOZORDER == 0 && !p.raised && !p.float { guest::low(w) }
            guest::stays(w);
            return 0;
        }
        WM_ENTERSIZEMOVE => { p.pull_start(h); return 0; }
        WM_SIZING => if p.pull_to(h, wp as u32, &mut *(lp as *mut RECT)) { return 1; },
        WM_SIZE => { p.hover(Hit::None); if let Some(f) = p.pulled(h) { p.stretch(f) } else { p.layout() } return 0; }
        WM_EXITSIZEMOVE => {
            let new = p.pull_end(h);
            let k = zoom::k(&p.s, h, "z_panel");
            if new { p.stretch(1.0); if k == p.k { p.layout() } }
            p.rescale(k); p.keep_on_screen(); guest::moved(h); p.save();
            return 0;
        }
        WM_DISPLAYCHANGE => { p.rescale(zoom::k(&p.s, h, "z_panel")); p.keep_on_screen(); return 0; }
        WM_MOUSEACTIVATE => return if p.float { MA_ACTIVATE } else { MA_NOACTIVATE } as LRESULT,
        WM_KEYDOWN if wp == 27 && p.float && !p.typing() => { p.pages_close(); return 0; }
        WM_SYSCOMMAND if wp & 0xFFF0 == SC_CLOSE as usize && p.float => { p.pages_close(); return 0; } // Alt + F4 closes PANEL, not Duskayde
        WM_MOUSEMOVE => {
            if !p.tracking && !p.testing { // in a test the mouse is somewhere else
                p.tracking = true;
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            p.mouse(x, y, wp & 1 != 0);
            return 0;
        }
        WM_MOUSELEAVE => { p.tracking = false; if !p.dragging() { p.hover(Hit::None) } return 0; }
        WM_LBUTTONDOWN => { p.press(x, y); return 0; }
        WM_LBUTTONUP => { p.release(); return 0; }
        WM_CAPTURECHANGED => { p.drop_tile(false); return 0; }
        WM_MOUSEWHEEL => { p.wheel((wp >> 16) as i16 as f32 / 120.0, wp & 8 != 0); return 0; }
        WM_RBUTTONUP => { p.menu(x, y); return 0; }
        WM_CHAR => { p.key(char::from_u32(wp as u32).unwrap_or('\0')); return 0; }
        WM_KILLFOCUS => { p.typing_done(false); return 0; }
        WM_DROPFILES => { let l = shell::dropped(wp as HDROP); p.add(l); return 0; }
        WM_COPYDATA => return convert::asked(lp),
        WM_TIMER => { match wp { 2 if p.start.as_ref().is_some_and(|s| s.on && !s.rise.still()) || p.notch.as_ref().is_some_and(|n| n.runs()) => {} // the menu or the notch first, half a second later again
            6 | 7 => p.follow(wp == 7),
            logo::TURN => if let Some(l) = &mut p.logo { l.turn(&p.g) },
            bar::WAVE => p.bar_wave(), bar::SOON => p.strip_soon(true), 4 => p.bar_fade(), samples::STEP => p.samples_step(), dusk::FADE => p.dusk_done(), 2 => p.watch(), 3 => p.card_due(), _ => p.tick() } return 0; }
        bar::HEARD => { p.strip_soon(false); return 0; }
        bar::CHANGED if wp >= 10 => { p.strip_press(wp == 11, (lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32); return 0; }
        bar::CHANGED => { if wp == 2 { p.taskbar_step() } else if wp == 1 { p.bar_colours(); p.lights_news() } else { p.taskbar() } return 0; }
        updates::CHANGED => { if wp == dusk::NEWS { p.dusk_news() } else if wp == keep::NEWS { p.keep_news() } else if wp == keep::NEWS + 1 { PostMessageW(h, WM_CLOSE, 0, 0); } else if wp == tr::NEWS { p.tr_news() } else if wp == mic::NEWS { p.mic_news() } else if wp == mic::LEVELS { p.mic_loud() } else if wp == own::NEWS { p.own_news() } else if wp == convert::NEWS { p.conv_news() } else if wp == gone::NEWS { p.gone_news() } else if wp == 11 { p.card_news() } else if wp == 12 { p.progs_news() } else if wp == 10 { p.start_news() } else { p.list_news(wp) } return 0; }
        click::DONE => { p.cut_done(); return 0; }
        logo::MOVED => { p.logo_paint(); return 0; }
        start::KEY => { if wp == start::CARRY { p.start_carried() } else { p.start_key() } return 0; }
        WM_HOTKEY => { p.hot(wp); return 0; }
        selfup::NEWS => { p.up_news(); return 0; }
        tray::CLICK => { match lp as u32 { WM_LBUTTONUP => p.settings(if p.s.on("ov") && wp != 2 { 1 } else { 0 }), WM_RBUTTONUP => p.tray_menu(), _ => {} } return 0; }
        WM_ENDSESSION => { if wp != 0 { DestroyWindow(h); } return 0; } // Windows shuts down: it destroys no windows itself, so the goodbye comes from here
        WM_DESTROY => { convert::end(); p.bye(); PostQuitMessage(0); return 0; }
        _ if m == AGAIN && m != 0 => { if !p.raised && !p.float { own(h) } if let Some(w) = &p.widget { own(w.h) } if let Some(x) = &p.pixel { for b in &x.l { own(b.h) } } p.tray_icon(); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}

/// Another window came to the front: the overlay looks right away, not half a second later.
unsafe extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { if !P.is_null() { PostMessageW((*P).h, WM_TIMER, 7, 0); PostMessageW((*P).h, WM_TIMER, 2, 0); } }

/// The clock window: all of it moves, every edge sizes.
unsafe extern "system" fn clockproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_NCCALCSIZE { return 0; }
    if m == WM_WINDOWPOSCHANGING {
        let w = &mut *(lp as *mut WINDOWPOS);
        if w.flags & SWP_NOZORDER == 0 && (P.is_null() || !(*P).pixel.as_mut().and_then(|p| p.of(h)).is_some_and(|b| b.over())) { guest::low(w) }
        guest::stays(w);
        return 0;
    }
    if m == WM_MOUSEACTIVATE { return MA_NOACTIVATE as LRESULT; }
    if m == WM_NCHITTEST {
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        let (x, y, e) = ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32, (8.0 * scale(h)) as i32);
        let near = |a: i32, b: i32, d: i32| if a < d { 0 } else if b <= d { 2 } else { 1 };
        let (cx, cy) = (near(x - r.left, r.right - x, e * 2), near(y - r.top, r.bottom - y, e * 2));
        let (sx, sy) = (near(x - r.left, r.right - x, e), near(y - r.top, r.bottom - y, e));
        let z = if cx != 1 && cy != 1 { [[HTTOPLEFT, 0, HTTOPRIGHT], [0; 3], [HTBOTTOMLEFT, 0, HTBOTTOMRIGHT]][cy][cx] }
            else if sx != 1 { [HTLEFT, 0, HTRIGHT][sx] } else if sy != 1 { [HTTOP, 0, HTBOTTOM][sy] } else { HTCAPTION };
        let z = if z == HTCAPTION && !P.is_null() && (*P).pixel.as_mut().and_then(|p| p.of(h)).is_some_and(|b| b.touch(x - r.left, y - r.top)) { HTCLIENT } else { z };
        return z as LRESULT;
    }
    if P.is_null() { return DefWindowProcW(h, m, wp, lp); }
    let p = &mut *P;
    if p.pixel.as_mut().is_some_and(|x| x.of(h).is_some()) { return boxproc(p, h, m, wp, lp); }
    let Some(w) = p.widget.as_mut().filter(|w| w.h == h) else { return DefWindowProcW(h, m, wp, lp) };
    match m {
        WM_TIMER => w.second(&p.g, &p.s, p.tt[panel::CLOCK]),
        WM_SIZE => w.sized(&p.g, &p.s, p.tt[panel::CLOCK]),
        WM_SIZING => { w.pull(wp as u32, &mut *(lp as *mut RECT)); return 1; }
        WM_EXITSIZEMOVE => { w.moved(&mut p.s); guest::moved(h) }
        WM_DISPLAYCHANGE => { w.fit(&p.g, &p.s, p.tt[panel::CLOCK]); panel::keep_on_screen(h) }
        WM_NCRBUTTONUP => {
            let mn = CreatePopupMenu();
            AppendMenuW(mn, MF_STRING, 1, ar::wide("Settings").as_ptr());
            AppendMenuW(mn, MF_POPUP, panel::kinds_menu(&scene::KINDS2, (*P).s.text("w_scene"), 100) as usize, ar::wide("Background").as_ptr());
            AppendMenuW(mn, MF_STRING, 2, ar::wide("Hide clock").as_ptr());
            let mut pt: POINT = zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(h);
            let c = TrackPopupMenu(mn, TPM_RETURNCMD, pt.x, pt.y, 0, h, null());
            DestroyMenu(mn);
            match c { 1 => (*P).settings(3), 2 => { (*P).s.flip("widget"); (*P).clock(); (*P).layout() } 100..=130 => (*P).look_pick("w_scene", scene::KINDS2[c as usize - 100].0, h), _ => {} }
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

/// The same for a box of the pixel look
unsafe fn boxproc(p: &mut Panel, h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let t = p.tt[panel::CLOCK];
    let y = (lp >> 16 & 0xffff) as i16 as i32;
    let Some(x) = p.pixel.as_mut() else { return 0 };
    let Some(b) = x.of(h) else { return 0 };
    match m {
        WM_TIMER if wp == 2 && matches!(b.kind, pixel::Kind::Disc | pixel::Kind::Dial) => { b.step(&p.g, &p.s, t); return 0; }
        WM_TIMER if wp == 2 => { b.burn(&p.g, &p.s); return 0; }
        WM_TIMER => { x.second(h, &p.g, &mut p.s, t); return 0; }
        WM_SIZING => { b.pull(wp as u32, &mut *(lp as *mut RECT)); return 1; }
        WM_SIZE => { b.step(&p.g, &p.s, t); return 0; }
        WM_DISPLAYCHANGE if guest::here() => panel::keep_on_screen(h), // its place is kept for later
        WM_DISPLAYCHANGE => { x.home(h, &p.s); guest::moved(h) } // another resolution for a game: its place is kept for later
        WM_EXITSIZEMOVE => { x.moved(h, &mut p.s); guest::moved(h) }
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_CAPTURECHANGED if b.kind == pixel::Kind::Disc => { if m == WM_MOUSEMOVE && wp & 1 == 0 { return 0; } b.disc_mouse(match m { WM_LBUTTONDOWN => 0, WM_MOUSEMOVE => 1, WM_LBUTTONUP => 2, _ => 3 }, (lp & 0xffff) as i16 as i32, y); b.step(&p.g, &p.s, t); return 0; }
        WM_LBUTTONDOWN => b.click(&mut p.s, y),
        WM_LBUTTONUP => { if let Some(a) = b.game(y).filter(|a| p.s.on("px_play") && p.s.path(a).is_file()) { p.launch_app(&a) } return 0; }
        WM_CHAR => b.key(&mut p.s, char::from_u32(wp as u32).unwrap_or('\0')),
        WM_KILLFOCUS => b.done(&mut p.s, true),
        WM_NCRBUTTONUP | WM_RBUTTONUP => {
            let kind = b.kind;
            let task = if m == WM_RBUTTONUP && matches!(kind, pixel::Kind::Todo | pixel::Kind::Again) { b.hit(y).filter(|i| *i != usize::MAX) } else { None };
            return p.box_menu(h, kind, task);
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    if let Some(x) = p.pixel.as_mut() { if let Some(b) = x.of(h) { b.step(&p.g, &p.s, t) } x.apart() }
    0
}

/// Same size rule as Duskayde: made for 2560 x 1440, grows and shrinks with the screen.
pub unsafe fn scale(h: HWND) -> f32 {
    let mut i: MONITORINFO = zeroed();
    i.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i) == 0 { return 1.0; } // no screen right now
    let r = i.rcMonitor;
    ((r.right - r.left) as f32 / 2560.0).min((r.bottom - r.top) as f32 / 1440.0).clamp(0.6, 4.0)
}

pub fn docs() -> PathBuf {
    let mut b = [0u16; 260];
    unsafe { SHGetFolderPathW(null_mut(), 5, null_mut(), 0, b.as_mut_ptr()) };
    PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(0)]))
}

/// For the setup: the running Duskayde goes away as if you closed it. gone = it is being removed: what it changed in Windows goes back too.
unsafe fn leave(gone: bool) {
    let test = std::env::var("DUSKAYDE_DATA").ok();
    let cls = wide(if test.is_some() { "DuskaydePanelTest" } else { "DuskaydePanel" });
    let h = FindWindowW(cls.as_ptr(), null());
    if !h.is_null() {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let p = windows_sys::Win32::System::Threading::OpenProcess(0x0010_0000, 0, pid); // to wait for its end
        PostMessageW(h, WM_CLOSE, 0, 0);
        windows_sys::Win32::System::Threading::WaitForSingleObject(p, 10_000);
    }
    if !gone { return; }
    let dir = test.as_ref().map_or_else(|| std::env::current_exe().unwrap_or_default().with_file_name("data"), PathBuf::from);
    if !dir.join("settings.txt").exists() { return; }
    let mut s = store::Store::open(dir.clone(), &docs());
    if let Some(t) = extras::boost(&dir, false) { let _ = t.join(); }
    if extras::plain(&s) { extras::desk(&s) } // the copies it put on the desktop
    start::win_back(&mut s, 0..start::WIN.len(), test.is_some());
    joy::alone_with(&mut s, false);
    ar::set(&s);
    bye::filter();
    echo::away(&dir);
    steam::away(&dir);
    convert::menu(false);
    if test.is_none() { if s.num("bar_cut", 0.0) > 0.0 { bar::mend() } shell::autostart_gone(); extras::borders(&dir, false, s.theme().red, 1.0); std::thread::sleep(Duration::from_millis(1500)) }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() == 3 && a[1] == "--admin" { std::process::exit(deep::obey(&a[2]) as i32) } // started by ourselves, after Windows asked you
    if a.len() == 2 && a[1] == fell::WHOLE { unsafe { if std::env::var("DUSKAYDE_DATA").is_err() { bar::mend() } } return; }
    if a.len() == 5 && a[1] == "--bring" { keep::helper(&a[2..]); return; }
    if a.len() == 5 && a[1] == "--guard" { selfup::guard(&a[2..]); return; }
    if a.len() == 4 && a[1] == "--convert" { // the right click on a file
        let c = wide(if std::env::var("DUSKAYDE_DATA").is_ok() { "DuskaydePanelTest" } else { "DuskaydePanel" });
        unsafe { convert::from_menu(FindWindowW(c.as_ptr(), null()), &a[2], &a[3]) }
        return;
    }
    if a.len() == 3 && a[1] == "--key" { // a button that starts a program does what the key does; Duskayde has to run already
        let c = wide(if std::env::var("DUSKAYDE_DATA").is_ok() { "DuskaydePanelTest" } else { "DuskaydePanel" });
        if let Some(i) = store::KEY_WORDS.iter().position(|k| *k == a[2]) { unsafe { let h = FindWindowW(c.as_ptr(), null()); if !h.is_null() { PostMessageW(h, WM_HOTKEY, i + 1, 0); } } }
        return;
    }
    let fallen = fell::after(&a);
    unsafe { veil::give_back() } // after 2.11, which may have been stopped before it could
    if a.len() == 2 && matches!(a[1].as_str(), "--close" | "--uninstall") { unsafe { leave(a[1] == "--uninstall") }; return; }
    unsafe {
        // DUSKAYDE_DATA = another data folder (for testing without touching yours)
        let test = std::env::var("DUSKAYDE_DATA").ok();
        CreateMutexW(null(), 0, wide(if test.is_some() { "Local\\DuskaydeTest" } else { "Local\\Duskayde" }).as_ptr());
        let logon = std::env::args().any(|a| a == "--logon");
        if GetLastError() == ERROR_ALREADY_EXISTS && logon { return; } // both ways of starting with Windows came
        if GetLastError() == ERROR_ALREADY_EXISTS { // opened again while it runs: show the settings
            let h = FindWindowW(wide(if test.is_some() { "DuskaydePanelTest" } else { "DuskaydePanel" }).as_ptr(), null());
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(h, tray::CLICK, 2, WM_LBUTTONUP as isize);
            return;
        }
        // with the desktop, but not before it: up to a minute
        for i in 0..if logon { 2000 } else { 0 } {
            if !guest::progman().is_null() && (IsWindowVisible(guest::tray()) != 0 || i > 500) { break; } // another program may keep the taskbar hidden
            std::thread::sleep(Duration::from_millis(30));
        }
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); // your click comes before background work
        AGAIN = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let exe = std::env::current_exe().unwrap_or_default();
        let dir = test.as_ref().map_or_else(|| exe.with_file_name("data"), PathBuf::from);
        if test.is_none() { keep::finish(&dir) }
        fell::watch(&dir, &a);
        if fallen { gfx::patient() } // a new driver needs a moment
        let cfg = if test.is_some() { dir.join("panel.cfg") } else { exe.with_file_name("panel.cfg") };
        let c: Vec<f32> = fs::read_to_string(&cfg).unwrap_or_default().split_whitespace().filter_map(|x| x.parse().ok()).collect();
        let first = c.len() < 6;
        let inst = GetModuleHandleW(null());
        let cls = wide(if test.is_some() { "DuskaydePanelTest" } else { "DuskaydePanel" });
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wndproc);
        (wc.hInstance, wc.lpszClassName, wc.hCursor) = (inst, cls.as_ptr(), LoadCursorW(null_mut(), IDC_ARROW));
        RegisterClassW(&wc);
        let clock = wide(if test.is_some() { "DuskaydeClockTest" } else { "DuskaydeClock" });
        wc.lpfnWndProc = Some(clockproc);
        wc.lpszClassName = clock.as_ptr();
        RegisterClassW(&wc);
        settings::register(&wide(if test.is_some() { "DuskaydeSettingsTest" } else { "DuskaydeSettings" }));
        let (x, y, w, h) = if first { (80, 80, 820, 560) } else { (c[0] as i32, c[1] as i32, c[2] as i32, c[3] as i32) };
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls.as_ptr(), wide("Duskayde").as_ptr(),
            WS_POPUP | WS_THICKFRAME, x, y, w, h, null_mut(), null_mut(), inst, null());
        // belongs to the desktop, so "show desktop" (Win + D) leaves it there
        own(hwnd);
        let k = scale(hwnd);
        if first { SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, (820.0 * k) as i32, (560.0 * k) as i32, SWP_NOMOVE | SWP_NOACTIVATE); }
        let (tab, size) = if first { (0, 112.0) } else { ((c[5] as usize).min(LAST), c[4].clamp(SIZE.0, SIZE.1)) };
        let ic = dir.join("Icons");
        shell::fill_old(&ic, &["Apps", "Games", "Mods", "Vault"], "filled.txt");
        std::thread::spawn(move || shell::fill_old(&ic, &["Start", "Small files"], "filled-small.txt")); // hundreds
        let mut st = store::Store::open(dir, &docs());
        let setup = a.iter().position(|x| x == "--setup").and_then(|i| a.get(i + 1)).cloned();
        if let Some(x) = &setup { st.picked(x) } // before the first window shows
        let k = k * zoom::of(&st, "z_panel");
        P = Box::into_raw(Box::new(Panel::new(hwnd, st, cfg, clock, test.is_some(), tab, size, k)));
        let me = exe.to_string_lossy().to_string();
        (*P).mic_guard();
        own::watch();
        if test.is_none() {
            if (*P).s.on("autostart") {
                let moved = (*P).s.text("task") != me;
                if !shell::autostart_stays(moved) { (*P).s.put("autostart", "0".into()) } else if moved { (*P).s.put("task", me) }
            }
            shell::no_task()
        }
        { let on = (*P).s.on("conv_menu"); std::thread::spawn(move || convert::menu(on && convert::tool().is_some())); }
        if let Some(d) = (*P).s.dir.join("boost.txt").exists().then(|| (*P).s.dir.clone()) { extras::boost(&d, false); } // a game ended while we were away: a new one switches it on again
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, null_mut(), Some(front_changed), 0, 0, 0);
        (*P).keep_on_screen();
        SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | if extras::plain(&(*P).s) || !(*P).resident() { 0 } else { SWP_SHOWWINDOW });
        (*P).tick();
        if first && (test.is_none() || std::env::var("DUSKAYDE_FIRST").is_ok()) { (*P).hello(0) } // the very first start: pick what you want
        else if test.is_none() || std::env::var("DUSKAYDE_FIRST").is_ok() { hello::KNOWN.store(true, std::sync::atomic::Ordering::Relaxed); (*P).hello_due = hello::due(&(*P).s) } // who had it before sees them once too
        // after an update: what it brought, once
        if news::order((*P).s.num("news_seen", 0.0) as u32) < news::order(news::NEWEST) {
            (*P).s.put("news_seen", news::NEWEST.to_string());
            (*P).news_due = !first && (*P).s.on("news") && (test.is_none() || std::env::var("DUSKAYDE_NEWS").is_ok());
        }
        // what was picked in the setup: --setup desk,auto
        if let Some(x) = &setup {
            if x.contains("desk") && (*P).s.from_desktop() > 0 { (*P).reload(); (*P).layout() }
            if x.contains("auto") && !(*P).s.on("autostart") { (*P).s.flip("autostart"); (*P).s.put("task", exe.to_string_lossy().to_string()) }
        }
        selfup::tidy();
        if test.is_none() { shell::new_name() }
        if a.len() == 3 && a[1] == "--brought" && (*P).s.text("hello").is_empty() { (*P).hello_due = None; (*P).s.put("hello", "done".into()); } // a backup from before the first steps
        if a.len() == 3 && a[1] == "--brought" { if let Some(t) = &mut (*P).tray {
            if a[2] == "1" { t.say("Your backup is back", "The settings you had before are saved in Duskayde Backups") } else { t.say("The backup could not be brought back", "Everything stayed as it was") }
        } }
        if let Some(v) = a.get(2).and_then(|v| v.parse().ok()).map(selfup::name) { if let Some(t) = &mut (*P).tray {
            if a[1] == "--updated" { t.say(&format!("Duskayde is now {}", selfup::name(selfup::VERSION)), "Everything of yours stayed as it was") }
            if a[1] == "--went-back" { t.say(&format!("Duskayde {v} did not run on this PC"), "The version before is back. Nothing is lost") }
        } }
        let mut m: MSG = zeroed();
        let mut pace = start::Pace::default();
        loop {
            if (*P).gliding() { // something glides: one step per screen refresh
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if m.message == WM_QUIT { return; }
                    TranslateMessage(&m);
                    let t = Instant::now();
                    DispatchMessageW(&m);
                    pace.message(&m, t);
                    if let Some(n) = &mut (*P).notch { n.took(m.message, m.wParam, t.elapsed().as_secs_f32() * 1000.0) }
                }
                let t = Instant::now();
                (*P).step();
                if let Some(n) = &mut (*P).notch { n.took(1, 0, t.elapsed().as_secs_f32() * 1000.0) } // 1 = drawing, 2 = waiting for the screen
                let t = Instant::now();
                (*P).g.wait();
                if let Some(n) = &mut (*P).notch { n.took(2, 0, t.elapsed().as_secs_f32() * 1000.0) }
                pace.frame(&*P);
            } else {
                if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 { return; }
                TranslateMessage(&m);
                let t = Instant::now();
                DispatchMessageW(&m);
                pace.message(&m, t);
                if (*P).gliding() { // just started: the first step must not jump
                    let now = Instant::now();
                    (*P).last = (*P).last.max(now.checked_sub(Duration::from_millis(16)).unwrap_or(now));
                }
            }
        }
    }
}
