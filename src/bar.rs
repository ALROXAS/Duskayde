//! Taskbar as floating boxes. Nothing is put into Windows: we ask where the icons are (UI Automation, what screen
//! readers use), cut the taskbar window to rounded boxes around them, and lay our own coloured box under it.
use crate::{deck, game::Front, gfx::*, loads, mini, readings::{self, Now}, store::{hex, Store, Theme}, vc, wall};
use std::{mem::zeroed, mem::size_of, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{
    Foundation::*, Graphics::Gdi::*, System::{Com::{CoCreateInstance, CoInitializeEx}, LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64},
    UI::WindowsAndMessaging::*,
}};

pub const CLSID_UIA: GUID = GUID::from_u128(0xff48dba4_60ef_4201_aa87_54103eef594e);
pub const IID_UIA: GUID = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);
pub const CHANGED: u32 = WM_APP + 1; // 10, 11: a click on the strip, left and right
pub const HEARD: u32 = WM_APP + 20; // the microphone was switched
pub const SOON: usize = 13; // the timer of the panel: the strip once more, shortly after a click

static ON: AtomicBool = AtomicBool::new(false);
static ALL: AtomicBool = AtomicBool::new(false); // the other screens too
static GAME: AtomicBool = AtomicBool::new(false); // a full-screen game is in front: nothing to look at
static RUNS: AtomicBool = AtomicBool::new(false);
static FAST: AtomicU64 = AtomicU64::new(0); // look often until this time: a program was opened or closed
static ROUND: AtomicI32 = AtomicI32::new(13); // how you want the boxes: corners, room at the sides, where a new box begins
static PADS: AtomicI32 = AtomicI32::new(8);
static GAP: AtomicI32 = AtomicI32::new(30);
static SHAPE: AtomicI32 = AtomicI32::new(0); // 0 a box around each group, 1 one bar over the whole width, 2 one that floats
static CLEAR: AtomicBool = AtomicBool::new(false); // no box, no edge
static RIM: AtomicBool = AtomicBool::new(false); // only the line is drawn now, no glass: over Windows' own
/// See-through: of Windows' taskbar only a small tile around each icon stays. Its window, the last answer, what stays now
static TILES: Mutex<Vec<(usize, Vec<[i32; 4]>, Vec<[i32; 4]>)>> = Mutex::new(vec![]);
static WX: Mutex<Vec<(usize, [i32; 4])>> = Mutex::new(vec![]); // the weather that has to go, on a taskbar in one piece
static LAST: Mutex<Vec<(usize, i32, Vec<[i32; 4]>)>> = Mutex::new(vec![]); // how each one is cut now
/// 1: Windows' taskbar is really clear (TranslucentTB does that, a free program of its own). Then nothing has to be cut away
static BARE: AtomicI32 = AtomicI32::new(0);
pub unsafe fn helper() -> HWND { if crate::tune::test().is_some() { return null_mut(); } FindWindowW(wide("TTB_WorkerWindow").as_ptr(), null()) }
/// See-through, but something dark stays behind the icons: what is missing, and the button that helps. (says, button, what it opens)
pub type Help = (&'static str, &'static str, &'static str);
const HELP: [Help; 3] = [
    ("The dark spots behind the icons are Windows' own. The free program TranslucentTB takes them away: get it and open it once.", "SHOW IT IN THE STORE", "ms-windows-store://pdp/?productid=9PF4KZ2VN4W9"),
    ("The dark spots behind the icons stay because TranslucentTB is not running. Start it, and tick Open at boot in its menu.", "START TRANSLUCENTTB", r"shell:AppsFolder\28017CharlesMilette.TranslucentTB_v826wp6bftszj!TranslucentTB"),
    ("TranslucentTB runs, but the taskbar is not clear. Its sign by the clock: Desktop, Clear. Or start it once more.", "", ""),
];
pub unsafe fn help() -> Option<Help> {
    let n = if let Some(d) = crate::tune::test() { std::fs::read_to_string(d.join("ttb.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0) }
        else if !helper().is_null() { if BARE.load(Relaxed) == 1 { 9 } else { 2 } }
        else { std::env::var("LOCALAPPDATA").is_ok_and(|d| std::path::Path::new(&d).join(r"Packages\28017CharlesMilette.TranslucentTB_v826wp6bftszj").is_dir()) as usize };
    HELP.get(n).copied()
}
/// Is a window as large as it can be on the screen of this taskbar? Then TranslucentTB may show another glass, as you set it there
unsafe fn filled(bar: HWND) -> bool {
    unsafe extern "system" fn each(h: HWND, x: LPARAM) -> i32 {
        let x = &mut *(x as *mut (HMONITOR, bool));
        if IsWindowVisible(h) != 0 && IsZoomed(h) != 0 && IsIconic(h) == 0 && !crate::game::hides(h) && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == x.0 { x.1 = true }
        !x.1 as i32
    }
    let mut x = (MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), false);
    EnumWindows(Some(each), &mut x as *mut _ as LPARAM);
    x.1
}
/// The left end of the taskbar is always cut off, two dots wide: does it look the same on both sides of that cut?
unsafe fn bare(r: &RECT) -> bool {
    let dc = GetDC(null_mut());
    let n = r.bottom - r.top;
    let col = |c: u32| [c & 255, c >> 8 & 255, c >> 16 & 255].map(|v| v as i32);
    let far = |a: u32, b: u32| col(a).iter().zip(col(b)).map(|(a, b)| (a - b).abs()).sum::<i32>();
    let off = (2..8).filter(|i| { let y = r.top + n * i / 10; far(GetPixel(dc, r.left, y), GetPixel(dc, r.left + 3, y)) > 36 }).count();
    ReleaseDC(null_mut(), dc);
    off < 3
}
/// After a start of the PC that program sometimes waits for a word that never comes: it is told to look at the taskbar again
unsafe fn ask_clear(now: &[HWND], tries: &mut (u32, u64, u64)) {
    let (h, t) = (helper(), GetTickCount64());
    if !CLEAR.load(Relaxed) || h.is_null() { if BARE.swap(0, Relaxed) != 0 { fresh() } *tries = (0, 0, 0); return; }
    if t < tries.2 { return; }
    tries.2 = t + 4000;
    if BARE.load(Relaxed) == 0 { if tries.0 == 0 || t > tries.1 { BARE.store(1, Relaxed); fresh(); tries.2 = t + 900; } return; } // first believed, then seen
    let Some(bar) = now.iter().find(|b| IsWindowVisible(**b) != 0 && !filled(**b)) else { return };
    let mut r: RECT = zeroed();
    GetWindowRect(*bar, &mut r);
    if !crate::logo::seen(&RECT { left: r.left + 3, right: r.left + 9, ..r }) || bare(&r) { return; }
    if tries.0 < 3 { PostMessageW(h, RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), 0, 0); tries.0 += 1; } // seldom, and not for ever
    else { BARE.store(0, Relaxed); *tries = (1, t + 300_000, t); fresh() }
}
/// The tiles of these buttons, for a taskbar this high: one for each program, one for all the small signs that stand side by side
fn tiles(v: &[(i32, i32)], wide: i32, ht: i32) -> Vec<[i32; 4]> {
    let k = ht as f32 / 48.0;
    let px = |v: f32| (v * k).round() as i32;
    let mut b: Vec<(i32, i32)> = v.iter().copied().filter(|(a, b)| ((b - a) as f32 / k) >= 16.0
        && v.iter().filter(|x| **x != (*a, *b) && x.0 >= *a && x.1 <= *b && x.1 - x.0 >= px(16.0)).count() < 2).collect(); // or it only holds others
    b.sort();
    b.dedup();
    let icon = |(a, b): (i32, i32)| (38.0..52.0).contains(&((b - a) as f32 / k));
    let mut l: Vec<((i32, i32), bool)> = vec![]; // from, to; a program alone
    for x in b {
        match l.last_mut() { Some((o, one)) if x.0 - o.1 <= px(4.0) && !(*one && icon(x)) => { *o = (o.0, o.1.max(x.1)); *one = false } _ => l.push((x, icon(x))) }
    }
    // the clock and the signs get room at both sides; what would nearly touch then is one tile
    let mut out: Vec<([i32; 4], bool)> = vec![];
    for ((a, b), one) in l {
        let m = (a + b) / 2;
        let (mut a, b) = if one { (m - px(19.0), m + px(19.0)) } else { ((a - px(9.0)).max(px(3.0)), (b + px(9.0)).min(wide - px(3.0)).max(b - px(2.0))) };
        if let Some((o, was)) = out.last_mut() {
            if !one && !*was && a - o[2] < px(8.0) { o[2] = o[2].max(b); continue; }
            if !one { a = a.max(o[2] + px(6.0)) } else if !*was { o[2] = o[2].min(a - px(6.0)) }
        }
        out.push(([a, px(2.0), b, px(46.0)], one));
    }
    out.into_iter().map(|x| x.0).filter(|x| x[2] > x[0]).collect()
}
/// The colour Windows gives its taskbar, at each tile. Without TranslucentTB the tiles show it: their edge is drawn in it, soft
static SKIN: Mutex<Vec<(usize, Vec<([i32; 4], [i32; 3])>)>> = Mutex::new(vec![]);
fn off(a: &[i32; 3], b: &[i32; 3]) -> i32 { (0..3).map(|i| (a[i] - b[i]).abs()).sum() }
/// One under the mouse is lighter for a moment: that one gets the colour of the others
fn even(l: &mut [[i32; 3]]) {
    if l.is_empty() { return; }
    let mid = [0, 1, 2].map(|i| { let mut v: Vec<i32> = l.iter().map(|c| c[i]).collect(); v.sort(); v[v.len() / 2] });
    for c in l { if off(c, &mid) > 24 { *c = mid } }
}
/// Do tiles stay, because the taskbar is not really clear?
pub fn tiled_now() -> bool { CLEAR.load(Relaxed) && BARE.load(Relaxed) != 1 }
/// Looks at the colours again. True: others than before
unsafe fn skin(bar: HWND) -> bool {
    let Some(l) = TILES.lock().unwrap().iter().find(|x| x.0 == bar as usize && x.1 == x.2).map(|x| x.1.clone()) else { let mut l = SKIN.lock().unwrap(); let n = l.len(); l.retain(|x| x.0 != bar as usize); return l.len() != n };
    let mut r: RECT = zeroed();
    GetWindowRect(bar, &mut r);
    let (k, y) = ((r.bottom - r.top) as f32 / 48.0, (r.top + r.bottom) / 2);
    let mut c: Vec<[i32; 3]> = if let Some(d) = crate::tune::test() {
        let v = std::fs::read_to_string(d.join("skin.txt")).ok().and_then(|t| u32::from_str_radix(t.trim(), 16).ok()).unwrap_or(0x202024);
        l.iter().map(|_| [16, 8, 0].map(|s| (v >> s & 255) as i32)).collect()
    } else {
        if l.first().is_some_and(|b| !crate::logo::seen(&RECT { left: r.left + b[0], right: r.left + b[2], ..r })) { return false; }
        let dc = GetDC(null_mut());
        let v = l.iter().map(|b| GetPixel(dc, r.left + b[0] + (3.0 * k).round() as i32, y)).map(|c| [0, 8, 16].map(|s| (c >> s & 255) as i32)).collect();
        ReleaseDC(null_mut(), dc);
        v
    };
    even(&mut c);
    let new: Vec<_> = l.into_iter().zip(c).collect();
    let mut all = SKIN.lock().unwrap();
    if all.iter().any(|x| x.0 == bar as usize && x.1.len() == new.len() && x.1.iter().zip(&new).all(|(a, b)| a.0 == b.0 && off(&a.1, &b.1) < 9)) { return false; }
    all.retain(|x| x.0 != bar as usize);
    all.push((bar as usize, new));
    true
}
/// A soft edge over the rough one Windows cuts, and a thin light on it
unsafe fn seams(q: &Pen, bar: usize, k: f32) {
    for (b, c) in SKIN.lock().unwrap().iter().filter(|x| x.0 == bar).flat_map(|x| &x.1) {
        let b = b.map(|v| v as f32 / k);
        let o = Rect { l: b[0] - 1.2, t: b[1] - 1.2, r: b[2] + 1.2, b: b[3] + 1.2 };
        q.stroke(o, TILE + 1.0, Color(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0), 2.6);
        q.stroke(o, TILE + 1.0, Color(1.0, 1.0, 1.0, 0.09), 1.0);
    }
}
const TILE: f32 = 11.0; // how round a tile is
/// True: another cut. While the icons walk both places stay
fn tiled(bar: usize, new: Vec<[i32; 4]>) -> bool {
    let mut l = TILES.lock().unwrap();
    let Some(x) = l.iter_mut().find(|x| x.0 == bar) else { l.push((bar, new.clone(), new)); return true };
    let mut show = new.clone();
    let walked = x.1 != x.2;
    if x.1 != new { show.extend(x.1.iter().copied()); show.sort(); show.dedup(); FAST.fetch_max(unsafe { GetTickCount64() } + 900, Relaxed); }
    x.1 = new;
    let other = x.2 != show || walked;
    x.2 = show;
    other
}
/// Fills this window the screen of that taskbar? Nothing you can click through, and nothing of Windows or of us
unsafe fn fills(h: HWND, screen: &RECT) -> bool {
    let mut r: RECT = zeroed();
    IsWindowVisible(h) != 0 && IsIconic(h) == 0 && GetWindowRect(h, &mut r) != 0 && r.left <= screen.left && r.top <= screen.top && r.right >= screen.right && r.bottom >= screen.bottom
        && GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 && !crate::game::hides(h) && (IsZoomed(h) == 0 || same(&r, screen) && works_less(h)) && crate::game::about(h).is_some_and(|f| same(&f.screen, screen))
}
/// A film in a browser that was maximized before still counts as maximized, but now it goes over the place of the taskbar. A taskbar that hides by itself has no such place
unsafe fn works_less(h: HWND) -> bool {
    let mut m: MONITORINFO = zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
    !same(&m.rcWork, &m.rcMonitor)
}
unsafe fn screen_of(h: HWND) -> RECT {
    let mut m: MONITORINFO = zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
    m.rcMonitor
}
/// Something that fills the screen lies over this taskbar, also while you are in a window on the other screen
pub unsafe fn covered(bar: HWND) -> bool {
    let (screen, mut x, mut n) = (screen_of(bar), GetWindow(bar, GW_HWNDPREV), 0);
    while !x.is_null() && n < 2000 { if fills(x, &screen) { return true; } x = GetWindow(x, GW_HWNDPREV); n += 1 }
    false
}
/// What you would see at the place of this taskbar without it: a window that fills the screen?
unsafe fn beneath(bar: HWND, screen: &RECT) -> Option<HWND> {
    let (mut own, mut x, mut n) = (zeroed(), GetWindow(bar, GW_HWNDNEXT), 0);
    GetWindowRect(bar, &mut own);
    while !x.is_null() && n < 2000 {
        let (mut r, mut o): (RECT, RECT) = (zeroed(), zeroed());
        if IsWindowVisible(x) != 0 && IsIconic(x) == 0 && GetWindowRect(x, &mut r) != 0 && IntersectRect(&mut o, &r, &own) != 0 {
            if fills(x, screen) { return Some(x); }
            if !crate::game::hides(x) && GetWindowLongPtrW(x, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 && crate::game::about(x).is_some() { return None; }
        }
        x = GetWindow(x, GW_HWNDNEXT);
        n += 1
    }
    None
}
/// A taskbar that stays over a game or a film though you are on the other screen
struct Stuck { bar: usize, full: usize, since: Instant, tries: u32, down: bool, other: Option<Instant>, fell: Instant } // fell: when we put it down last; other: since when you are in another window there
static STUCK: Mutex<Vec<Stuck>> = Mutex::new(vec![]);
const QUIET: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
/// Twice a second. As Windows means it: what fills a screen has it for itself, until you go to that taskbar or to another window there
pub unsafe fn sink() {
    let mut l = STUCK.lock().unwrap();
    let front = crate::game::front().map(|f| f.hwnd);
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    let bars = taskbars();
    l.retain(|x| bars.contains(&(x.bar as HWND)));
    for bar in bars {
        let (screen, mut r) = (screen_of(bar), zeroed());
        GetWindowRect(bar, &mut r);
        let at = l.iter().position(|x| x.bar == bar as usize);
        let elsewhere = |full: HWND| front.is_some_and(|f| f == full || !same(&screen_of(f), &screen));
        if let Some(i) = at.filter(|i| l[*i].down) { // we put it down: up again when that window is gone, small, or you are in another one there
            let full = l[i].full as HWND;
            let there = front.is_some() && !elsewhere(full);
            l[i].other = if there { l[i].other.or(Some(Instant::now())) } else { None };
            // some games hand the keyboard to and fro all the time: the more often it came up, the longer it waits
            let long = l[i].other.is_some_and(|t| t.elapsed() >= Duration::from_millis([400, 400, 4000, 15000][l[i].tries.min(3) as usize]));
            if IsWindow(full) == 0 || !fills(full, &screen) || long {
                if GetWindowLongPtrW(bar, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0 { SetWindowPos(bar, HWND_TOPMOST, 0, 0, 0, 0, QUIET); }
                (l[i].down, l[i].other, l[i].since) = (false, None, Instant::now()); // it still counts
                continue;
            }
        }
        let full = if IsWindowVisible(bar) != 0 && !(crate::tune::test().is_none() && PtInRect(&r, p) != 0) { beneath(bar, &screen).filter(|f| elsewhere(*f)) } else { None };
        let Some(full) = full else { if let Some(i) = at.filter(|i| !l[*i].down) { l[i].since = Instant::now() } continue };
        let i = match at.filter(|i| l[*i].full == full as usize) {
            Some(i) => { if l[i].fell.elapsed().as_secs() > 60 { l[i].tries = 0 } i }
            None => { // the same game with a new window is no new game
                let mut p = [0u32; 2];
                if let Some(i) = at { GetWindowThreadProcessId(l[i].full as HWND, &mut p[0]); GetWindowThreadProcessId(full, &mut p[1]); }
                let tries = at.filter(|i| l[*i].fell.elapsed().as_secs() < 60 && (p[0] == 0 || p[0] == p[1])).map_or(0, |i| l[i].tries);
                l.retain(|x| x.bar != bar as usize);
                l.push(Stuck { bar: bar as usize, full: full as usize, since: Instant::now(), tries, down: false, other: None, fell: Instant::now() });
                continue
            }
        };
        if l[i].since.elapsed() < Duration::from_millis(900) || l[i].tries >= 3 { continue; } // Windows itself first; and no fight with it
        SetWindowPos(bar, HWND_NOTOPMOST, 0, 0, 0, 0, QUIET);
        SetWindowPos(bar, full, 0, 0, 0, 0, QUIET);
        (l[i].since, l[i].fell, l[i].down) = (Instant::now(), Instant::now(), true);
        l[i].tries += 1;
    }
}
/// How it can look: what is saved, its name
pub const SHAPES: [(&str, &str); 3] = [("", "BOXES"), ("full", "WHOLE WIDTH"), ("one", "FLOATING")];
/// The one bar of the other two shapes, on a taskbar this wide and high
fn whole(w: i32, h: i32) -> Option<[i32; 4]> {
    let px = |v: f32| (v * h as f32 / 48.0).round() as i32;
    match SHAPE.load(Relaxed) { 1 => Some([0, 0, w, h]), 2 => Some([px(6.0), px(4.0), w - px(6.0), h - px(3.0)]), _ => None }
}
static NO_WEATHER: AtomicI32 = AtomicI32::new(0); // the strip takes the place of Windows' weather: 0 nowhere, 1 on the first taskbar, 2 on all
static FRESH: AtomicBool = AtomicBool::new(false); // cut all of them again
static BELL: deck::Bell = deck::Bell::new();
/// Our boxes: the taskbar, the window under it
static UNDER: Mutex<Vec<(usize, usize)>> = Mutex::new(vec![]);
static SLIDE: AtomicU64 = AtomicU64::new(0); // the icons are on their way until then
static PANEL: AtomicU64 = AtomicU64::new(0);
/// Every taskbar: its window, and the boxes on it (from its own corner)
static BARS: Mutex<Vec<(usize, Vec<[i32; 4]>)>> = Mutex::new(vec![]);

fn same(a: &RECT, b: &RECT) -> bool { (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom) }

unsafe fn taskbars() -> Vec<HWND> {
    let mut v = vec![];
    let h = crate::guest::tray();
    if !h.is_null() { v.push(h) }
    if ALL.load(Relaxed) {
        v.extend(crate::guest::trays2())
    }
    v
}

/// A button on the taskbar, from its left end. Full-height ones only: not the bar itself, not the pictures in them, not the old hidden parts.
/// And only what lies on it: a menu that comes out of the taskbar (right click on Start) counts as a part of it for Windows.
fn button(r: &RECT, bar: &RECT) -> Option<(i32, i32)> {
    let (w, ht) = (bar.right - bar.left, bar.bottom - bar.top);
    let (a, b) = (r.left - bar.left, r.right - bar.left);
    (b - a > 4 && b - a < w / 4 && r.bottom - r.top >= ht * 3 / 4 && a >= 0 && b <= w + 2 && r.top >= bar.top - 4 && r.bottom <= bar.bottom + 4).then_some((a, b))
}
const WEATHER: &str = "WidgetsButton"; // its name inside Windows, whatever the language
/// Without the weather (Windows' widgets): it gets no box, so it is cut away and cannot be clicked. What lies inside it goes too.
fn no_weather(v: Vec<(i32, i32, bool)>) -> Vec<(i32, i32)> {
    let w: Vec<_> = v.iter().filter(|x| x.2).map(|x| (x.0, x.1)).collect();
    v.into_iter().filter(|x| !w.iter().any(|w| x.0 >= w.0 && x.1 <= w.1)).map(|x| (x.0, x.1)).collect()
}
/// Where the buttons of a taskbar are, joined to groups.
/// "started": the taskbars whose Start button we saw. While a menu of the taskbar is open, Windows tells of no button on it at all: then nothing is known, and all stays as it is.
unsafe fn boxes(uia: &Com, h: HWND, started: &mut Vec<usize>, spots: &mut Vec<crate::pxbar::Spot>) -> Option<Vec<[i32; 4]>> {
    // a test has its own taskbar, without a button Windows could tell of: "program,from,to|..."
    if let Some(t) = crate::tune::test().and_then(|d| std::fs::read_to_string(d.join("spots.txt")).ok().or_else(|| std::env::var("DUSKAYDE_SPOTS").ok())) {
        let l: Vec<crate::pxbar::Spot> = t.split('|').filter_map(|x| { let mut p = x.rsplitn(3, ','); let (b, a) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?); Some((p.next()?.to_string(), a, b)) }).collect();
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        if crate::pxbar::WANT.load(Relaxed) { spots.extend(l.iter().filter(|x| x.0 != "start").cloned()) }
        if CLEAR.load(Relaxed) && tiled(h as usize, tiles(&l.iter().map(|x| (x.1, x.2)).collect::<Vec<_>>(), r.right - r.left, r.bottom - r.top)) { LAST.lock().unwrap().retain(|x| x.0 != h as usize) }
        return group(l.iter().map(|x| (x.1, x.2)).collect(), r.right - r.left, r.bottom - r.top);
    }
    let (mut ask, mut all, mut el, mut l, mut n) = (null_mut(), null_mut(), null_mut(), null_mut(), 0);
    if vc!(uia.0, 20, (*mut Ptr) -> i32; &mut ask) < 0 { return None; }
    let ask = Com(ask);
    vc!(ask.0, 3, (i32) -> i32; 30011); // its name inside Windows
    let px = crate::pxbar::WANT.load(Relaxed);
    if px { for p in [30012, 30005] { vc!(ask.0, 3, (i32) -> i32; p); } } // and its kind, and what it says
    vc!(ask.0, 3, (i32) -> i32; 30001); // the place of each button, all in one question
    if vc!(uia.0, 21, (*mut Ptr) -> i32; &mut all) < 0 { return None; }
    let all = Com(all);
    if vc!(uia.0, 6, (HWND, *mut Ptr) -> i32; h, &mut el) < 0 || el.is_null() { return None; }
    let el = Com(el);
    if vc!(el.0, 8, (i32, Ptr, Ptr, *mut Ptr) -> i32; 4, all.0, ask.0, &mut l) < 0 || l.is_null() { return None; }
    let l = Com(l);
    vc!(l.0, 3, (*mut i32) -> i32; &mut n);
    let mut bar: RECT = zeroed();
    GetWindowRect(h, &mut bar);
    let (w, ht) = (bar.right - bar.left, bar.bottom - bar.top);
    if w < ht * 4 || n == 0 { return None; } // not a taskbar lying at the bottom
    let mut v = vec![];
    let mut start = false;
    for i in 0..n {
        let (mut e, mut r): (Ptr, RECT) = (null_mut(), zeroed());
        if vc!(l.0, 4, (i32, *mut Ptr) -> i32; i, &mut e) < 0 || e.is_null() { continue; }
        let e = Com(e);
        if vc!(e.0, 75, (*mut RECT) -> i32; &mut r) < 0 { continue; }
        let Some(b) = button(&r, &bar) else { continue };
        let mut id: *mut u16 = null_mut();
        let mut weather = false;
        if vc!(e.0, 61, (*mut *mut u16) -> i32; &mut id) >= 0 && !id.is_null() {
            let n = SysStringLen(id) as usize;
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(id, n));
            start |= name == "StartButton";
            weather = name == WEATHER || cfg!(test) && std::env::var("DK_WX").is_ok_and(|x| name.contains(&x));
            SysFreeString(id);
            let mut kind: *mut u16 = null_mut();
            if px && vc!(e.0, 62, (*mut *mut u16) -> i32; &mut kind) >= 0 && !kind.is_null() {
                let class = String::from_utf16_lossy(std::slice::from_raw_parts(kind, SysStringLen(kind) as usize));
                SysFreeString(kind);
                if let Some(s) = crate::pxbar::spot(&name, &class) {
                    let mut says: *mut u16 = null_mut();
                    if vc!(e.0, 55, (*mut *mut u16) -> i32; &mut says) >= 0 && !says.is_null() {
                        crate::pxbar::says(&s, String::from_utf16_lossy(std::slice::from_raw_parts(says, SysStringLen(says) as usize)));
                        SysFreeString(says);
                    }
                    spots.push((s, b.0, b.1));
                }
            }
        }
        v.push((b.0, b.1, weather));
    }
    let known = started.contains(&(h as usize));
    if start && !known { started.push(h as usize) }
    if !start && known { return None; }
    let gone = match NO_WEATHER.load(Relaxed) { 0 => false, 1 => h == crate::guest::tray(), _ => true };
    if !gone { v.iter_mut().for_each(|x| x.2 = false) }
    let mut wx = WX.lock().unwrap();
    wx.retain(|x| x.0 != h as usize);
    if let Some(x) = v.iter().find(|x| x.2) { wx.push((h as usize, [x.0, 0, x.1, ht])) }
    drop(wx);
    let v = no_weather(v);
    if CLEAR.load(Relaxed) && tiled(h as usize, tiles(&v, w, ht)) { LAST.lock().unwrap().retain(|x| x.0 != h as usize) }
    group(v, w, ht)
}
/// Buttons close to each other share a box
fn group(mut v: Vec<(i32, i32)>, w: i32, ht: i32) -> Option<Vec<[i32; 4]>> {
    v.sort();
    let s = ht as f32 / 48.0;
    let px = |v: f32| (v * s).round() as i32;
    let mut out: Vec<[i32; 4]> = vec![];
    for (a, b) in v {
        match out.last_mut() { Some(o) if a - o[2] < px(GAP.load(Relaxed) as f32) => o[2] = o[2].max(b), _ => out.push([a, px(4.0), b, ht - px(3.0)]) }
    }
    if SHAPE.load(Relaxed) == 1 { for o in &mut out { (o[1], o[3]) = (0, ht) } }
    for o in &mut out { o[0] = (o[0] - px(PADS.load(Relaxed) as f32)).max(px(5.0)); o[2] = (o[2] + px(PADS.load(Relaxed) as f32)).min(w - px(5.0)) }
    (!out.is_empty()).then_some(out)
}

/// Whole again
unsafe fn uncut(h: HWND) { LAST.lock().unwrap().retain(|x| x.0 != h as usize); SetWindowRgn(h, null_mut(), 1); }
unsafe fn cut(h: HWND, l: &[[i32; 4]], again: bool) {
    let mut bar: RECT = zeroed();
    GetWindowRect(h, &mut bar);
    let (clear, high) = (CLEAR.load(Relaxed), bar.bottom - bar.top);
    let open = clear && BARE.load(Relaxed) == 1;
    let l = if open { vec![[2, 0, bar.right - bar.left, high]] } else if clear { TILES.lock().unwrap().iter().find(|x| x.0 == h as usize).map_or_else(|| l.to_vec(), |x| x.2.clone()) }
        else if let Some(o) = whole(bar.right - bar.left, high) { vec![o] } else { l.to_vec() };
    let round = if open { 0 } else if clear { TILE as i32 } else { ROUND.load(Relaxed) };
    let wx = WX.lock().unwrap().iter().find(|x| x.0 == h as usize).map(|x| x.1).filter(|_| !clear && SHAPE.load(Relaxed) > 0);
    {
        let mut last = LAST.lock().unwrap();
        let now: Vec<_> = l.iter().copied().chain(wx).collect();
        if last.iter().any(|x| x.0 == h as usize && x.1 == round && x.2 == now) { return; } // it is cut like that
        last.retain(|x| x.0 != h as usize);
        last.push((h as usize, round, now));
    }
    let d = high * 2 * round.max(0) / 48;
    let all = CreateRectRgn(0, 0, 0, 0);
    for b in &l {
        let r = CreateRoundRectRgn(b[0], b[1], b[2] + 1, b[3] + 1, d, d);
        if round < 0 { // EMBER: hollow corners, so Windows' own dark stays inside the gold line
            let c = (bar.bottom - bar.top) * 8 / 48;
            for (x, y) in [(b[0], b[1]), (b[2] + 1, b[1]), (b[0], b[3] + 1), (b[2] + 1, b[3] + 1)] { let e = CreateEllipticRgn(x - c, y - c, x + c + 1, y + c + 1); CombineRgn(r, r, e, RGN_DIFF); DeleteObject(e); }
        }
        CombineRgn(all, all, r, RGN_OR);
        DeleteObject(r);
    }
    if let Some(b) = wx { let r = CreateRectRgn(b[0], b[1], b[2], b[3]); CombineRgn(all, all, r, RGN_DIFF); DeleteObject(r); }
    SetWindowRgn(h, all, again as i32); // Windows owns the shape now
}
/// Boxes on their way to another size
struct Glide { bar: usize, now: Vec<[f32; 4]>, fast: Vec<[f32; 4]>, to: Vec<[i32; 4]>, step: Instant, pull: f32 }
/// Taskbar moves that were not smooth: steps, and the longest one. For the report
pub static SLOWEST: Mutex<Vec<(u64, u64)>> = Mutex::new(vec![]);
static GLIDES: Mutex<Vec<Glide>> = Mutex::new(vec![]);
impl Glide {
    /// A spring that never swings over, as quick as Windows' own icons. True: there
    fn walk(&mut self, by: f32) -> bool {
        let mut rest = true;
        for ((now, fast), to) in self.now.iter_mut().zip(&mut self.fast).zip(&self.to) {
            for i in 0..4 {
                let (w, d) = (self.pull, now[i] - to[i] as f32);
                let (e, c) = ((-w * by).exp(), fast[i] + w * d);
                now[i] = to[i] as f32 + (d + c * by) * e;
                fast[i] = (fast[i] - w * c * by) * e;
                rest &= (now[i] - to[i] as f32).abs() < 0.4 && fast[i].abs() < 12.0;
            }
        }
        rest
    }
}
/// The boxes go to this size, from where they are
unsafe fn go(bar: usize, from: &[[i32; 4]], to: Vec<[i32; 4]>, pull: f32) {
    let mut l = GLIDES.lock().unwrap();
    match l.iter_mut().find(|x| x.bar == bar) {
        Some(x) => (x.to, x.pull) = (to, pull),
        None => l.push(Glide { bar, now: from.iter().map(|b| b.map(|v| v as f32)).collect(), fast: vec![[0.0; 4]; from.len()], to, step: Instant::now(), pull }),
    }
    drop(l);
    deck::beat(PANEL.load(Relaxed) as HWND, 80);
}
/// One step of all of them, with every picture of the screen. True: more to come
pub unsafe fn glide() -> bool {
    let mut l = GLIDES.lock().unwrap();
    if !ON.load(Relaxed) { l.clear(); return false; }
    let mut cuts = vec![];
    l.retain_mut(|x| {
        let by = x.step.elapsed().as_secs_f32().min(0.03);
        x.step = Instant::now();
        let there = x.walk(by);
        let now: Vec<[i32; 4]> = if there { x.to.clone() } else { x.now.iter().map(|b| b.map(|v| v.round() as i32)).collect() };
        cuts.push((x.bar, now, there));
        !there
    });
    let more = !l.is_empty();
    drop(l);
    for (bar, now, there) in cuts {
        let mut b = BARS.lock().unwrap();
        let Some(x) = b.iter_mut().find(|x| x.0 == bar) else { continue };
        if x.1 == now && !there { continue; }
        x.1 = now.clone();
        drop(b); // nobody waits for the taskbar meanwhile
        let t = Instant::now();
        cut(bar as HWND, &now, there);
        static SLOW: AtomicU64 = AtomicU64::new(0); // how long Windows took for one step, at worst
        static STEPS: AtomicU64 = AtomicU64::new(0);
        SLOW.fetch_max(t.elapsed().as_millis() as u64, Relaxed);
        STEPS.fetch_add(1, Relaxed);
        if there { let (n, ms) = (STEPS.swap(0, Relaxed), SLOW.swap(0, Relaxed)); if ms > 15 { SLOWEST.lock().unwrap().push((n, ms)) } }
        if !ON.load(Relaxed) { uncut(bar as HWND); } // switched off at this very moment
        else if there { PostMessageW(PANEL.load(Relaxed) as HWND, CHANGED, 0, 0); } // the strip beside them finds its place
    }
    more
}
/// The whole taskbar again, as Windows made it.
pub unsafe fn restore() {
    ON.store(false, Relaxed);
    GLIDES.lock().unwrap().clear();
    for (h, _) in BARS.lock().unwrap().drain(..) { uncut(h as HWND); }
    for x in STUCK.lock().unwrap().drain(..).filter(|x| x.down) { SetWindowPos(x.bar as HWND, HWND_TOPMOST, 0, 0, 0, 0, QUIET); } // a film had it below itself
}

/// The taskbar was in other hands: look at it again from the start
pub unsafe fn fresh() { FRESH.store(true, Relaxed); FAST.store(GetTickCount64() + 4000, Relaxed); BELL.ring() }
/// The icons move or are about to: look now, not in a second
static STIR: AtomicU64 = AtomicU64::new(0);
/// When we ask after that. Each question keeps Windows busy for some 30 ms, and its icons stumble when we ask on and on
const ASK: [u64; 7] = [0, 120, 350, 600, 1000, 1600, 2400];
pub unsafe fn soon() { STIR.store(GetTickCount64(), Relaxed); if ON.load(Relaxed) { BELL.ring() } }
/// Where the box around this place of the screen begins
pub unsafe fn edge(bar: usize, x: i32) -> i32 {
    let mut r: RECT = zeroed();
    GetWindowRect(bar as HWND, &mut r);
    BARS.lock().unwrap().iter().find(|b| b.0 == bar).and_then(|b| b.1.iter().find(|o| (o[0]..o[2]).contains(&(x - r.left)))).map_or(i32::MIN, |o| r.left + o[0] + 1)
}
/// The icons slide: the boxes follow them closely
pub unsafe fn slide() { SLIDE.store(GetTickCount64() + 60, Relaxed) }
/// The Start button at this place goes so far: the icons stand around the middle, so the box grows or shrinks as much on both sides. Nobody has to be asked for that
pub unsafe fn lean(bar: usize, start: i32, by: i32) {
    if !ON.load(Relaxed) { return; }
    slide();
    let mut r: RECT = zeroed();
    GetWindowRect(bar as HWND, &mut r);
    let l = BARS.lock().unwrap();
    let Some(here) = l.iter().find(|x| x.0 == bar).map(|x| x.1.clone()) else { return };
    drop(l);
    let to = GLIDES.lock().unwrap().iter().find(|g| g.bar == bar).map_or_else(|| here.clone(), |g| g.to.clone());
    if let Some(b) = leant(&to, start - r.left, by) { if here.len() == b.len() { go(bar, &here, b, if by < 0 { 32.0 } else { 24.0 }) } }
}
fn leant(l: &[[i32; 4]], start: i32, by: i32) -> Option<Vec<[i32; 4]>> {
    let i = l.iter().position(|b| (b[0]..b[2]).contains(&start))?;
    let mut l = l.to_vec();
    (l[i][0], l[i][2]) = (l[i][0] + by, l[i][2] - by);
    let gap = GAP.load(Relaxed);
    let free = l[i][0] >= 0 && l[i][2] - l[i][0] > 40 && l.get(i + 1).is_none_or(|n| n[0] - l[i][2] > gap); // else two boxes may become one
    free.then_some(l)
}
/// Our boxes right under their taskbar, whatever came between
pub unsafe fn under() {
    let l = UNDER.lock().unwrap().clone();
    for (bar, h) in l {
        let (bar, h) = (bar as HWND, h as HWND);
        if IsWindowVisible(h) != 0 && IsWindowVisible(bar) != 0 && GetWindow(bar, GW_HWNDNEXT) != h { SetWindowPos(h, bar, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }
}
/// The boxes only got smaller: the icons still slide together, they wait for them
fn smaller(old: &[[i32; 4]], new: &[[i32; 4]]) -> bool { old != new && new.iter().all(|n| old.iter().any(|o| o[0] <= n[0] && o[2] >= n[2] && (o[1], o[3]) == (n[1], n[3]))) }
/// After a hard stop: every taskbar whole again.
pub unsafe fn mend() {
    let was = ALL.swap(true, Relaxed);
    for h in taskbars() { uncut(h); }
    ALL.store(was, Relaxed);
}

unsafe fn look() {
    CoInitializeEx(null(), 0);
    let mut u = null_mut();
    if CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u) < 0 { return; }
    let u = Com(u);
    let mut wait: Vec<(usize, Instant, Vec<[i32; 4]>)> = vec![]; // smaller boxes, and since when they are that small
    let mut grew: Vec<(usize, Instant)> = vec![]; // the icons still come out: what looks smaller now is only the way there
    let mut slid: Vec<(usize, Instant)> = vec![]; // Windows told where they go, and now they go
    let mut asked = 0;
    let mut tries = (0, 0, 0);
    let (mut last, mut shape, mut started): (Vec<(usize, RECT)>, _, Vec<usize>) = (vec![], 0, vec![]);
    loop {
        let (t, stir) = (GetTickCount64(), STIR.load(Relaxed));
        let next = ASK.iter().skip(crate::logo::on() as usize).map(|x| stir + x).find(|x| *x > asked).unwrap_or(asked + if t < FAST.load(Relaxed) { 200 } else { 1000 });
        let next = next.max(SLIDE.load(Relaxed) + 40); // never while the icons are on their way
        if t < next { BELL.wait((next - t).min(1000) as u32); continue; }
        asked = t;
        if !ON.load(Relaxed) { last.clear(); continue; }
        if GAME.load(Relaxed) { continue; }
        if FRESH.swap(false, Relaxed) { last.clear(); LAST.lock().unwrap().clear() }
        if shape != ROUND.load(Relaxed) { shape = ROUND.load(Relaxed); last.clear() }
        let now = taskbars();
        ask_clear(&now, &mut tries);
        let mut changed = false;
        let mut spots: Vec<(usize, Vec<crate::pxbar::Spot>)> = crate::pxbar::FOUND.lock().unwrap().iter().filter(|x| now.contains(&(x.0 as HWND))).cloned().collect();
        for h in &now {
            if IsWindowVisible(*h) == 0 { continue; } // another program put it away: it stays as it is until it is back
            let mut sp = vec![];
            let Some(b) = boxes(&u, *h, &mut started, &mut sp) else { continue };
            spots.retain(|x| x.0 != *h as usize);
            spots.push((*h as usize, sp));
            let mut r: RECT = zeroed();
            GetWindowRect(*h, &mut r);
            let mut l = BARS.lock().unwrap();
            if !ON.load(Relaxed) { break; }
            let k = *h as usize;
            let placed = last.iter().any(|x| x.0 == k && same(&x.1, &r));
            let here = l.iter().find(|x| x.0 == k).filter(|_| placed).map(|x| x.1.clone());
            // on their way: what counts is where they go
            let old = here.as_ref().map(|h| GLIDES.lock().unwrap().iter().find(|g| g.bar == k).map_or_else(|| h.clone(), |g| g.to.clone()));
            if CLEAR.load(Relaxed) && here.is_some() { cut(*h, &b, true) } // the tiles by themselves
            if tiled_now() && skin(*h) { changed = true }
            let of = |v: &Vec<(usize, Instant)>, ms: u64| v.iter().any(|x| x.0 == k && x.1.elapsed() < Duration::from_millis(ms));
            if old.as_ref() == Some(&b) { if wait.iter().any(|x| x.0 == k) && !of(&grew, 700) { slid.retain(|x| x.0 != k); slid.push((k, Instant::now())) } wait.retain(|x| x.0 != k); continue; }
            if old.as_ref().is_some_and(|o| smaller(o, &b)) {
                // a program closed: Windows first tells where the icons will be, a quarter of a second later they go, step by step
                if !of(&grew, 700) && wait.iter().any(|x| x.0 == k && x.2 != b) { slid.retain(|x| x.0 != k); slid.push((k, Instant::now())) }
                let now = of(&slid, 700);
                let since = wait.iter().find(|x| x.0 == k && x.2 == b).map(|x| x.1);
                if since.is_none() && !now { wait.retain(|x| x.0 != k); wait.push((k, Instant::now(), b)); FAST.fetch_max(GetTickCount64() + 800, Relaxed); continue; }
                if !now && since.is_none_or(|t| t.elapsed() < Duration::from_millis(320)) { continue; }
            } else if old.is_some() { grew.retain(|x| x.0 != k); grew.push((k, Instant::now())) }
            wait.retain(|x| x.0 != k);
            // the same boxes in another size: softly, together with the icons
            if let (Some(h), Some(o)) = (&here, &old) { if o.len() == b.len() && h.len() == b.len() {
                let pull = if smaller(o, &b) { 24.0 } else { 32.0 };
                let h = h.clone();
                drop(l);
                go(k, &h, b, pull);
                continue;
            } }
            GLIDES.lock().unwrap().retain(|x| x.bar != k);
            cut(*h, &b, true);
            l.retain(|x| x.0 != k);
            l.push((k, b));
            last.retain(|x| x.0 != k);
            last.push((k, r));
            changed = true;
        }
        // the other screen was switched off, or Windows' taskbar started anew
        let mut l = BARS.lock().unwrap();
        for x in l.iter().filter(|x| !now.contains(&(x.0 as HWND))) { uncut(x.0 as HWND); changed = true }
        l.retain(|x| now.contains(&(x.0 as HWND)));
        drop(l);
        changed |= crate::pxbar::note(if crate::pxbar::WANT.load(Relaxed) { spots } else { vec![] });
        if changed { PostMessageW(PANEL.load(Relaxed) as HWND, CHANGED, 0, 0); }
    }
}
fn glass(s: &Store) -> bool { s.on("bar_dark") && !RIM.load(Relaxed) }
/// A small taskbar with six programs, as it is with these settings (samples.rs)
pub unsafe fn sample(p: &Pen, s: &Store, t: Theme, b: Rect) {
    let mut z = s.clone();
    for k in ["bar_dark", "bar_line"] { z.set.insert(k.into(), "1".into()); }
    for k in ["bar_clear", "bar_c1", "bar_c2", "bar_c3"] { z.set.remove(k); }
    let was = RIM.swap(false, Relaxed);
    crate::dusk::aim(None, crate::tint::BAR, (b.r + b.l, b.b + b.t));
    frame(p, &z, b, [t.steel, t.red], t.bg);
    RIM.store(was, Relaxed);
    let round = if crate::mix::bar(&z) == 1 { 0.0 } else { 6.0 };
    for (i, c) in [0xFF6A3D, 0x6C7BFF, 0x4FC3F7, 0xE27155, 0x7BE495, 0xFFD166].into_iter().enumerate() { p.fill(rect(b.l + 15.0 + i as f32 * 33.6, (b.t + b.b) / 2.0 - 11.0, 22.0, 22.0), round, hex(c)) }
}
/// One bar from side to side: glass with a coloured line on top
unsafe fn sheet(q: &Pen, s: &Store, w: f32, [c1, c2]: [Color; 2], c3: Color) {
    let (dark, line) = (glass(s), s.on("bar_line"));
    let b = rect(0.0, 0.0, w, 48.0);
    let down = |t: Color, e: Color| if dark { q.gradient(b, 0.0, (0.0, 0.0), (0.0, 48.0), &[(0.0, t), (1.0, e)]) };
    let _t = crate::tint::on(q.g(), crate::mix::bar(s), crate::tint::BAR);
    if crate::mix::has(s, "ag_bar") {
        if dark { crate::dusk::glass(q, b, 0.0, 0.0, 1.0, 1.0) }
        if line { crate::dusk::line(q, 0.0, w, 0.0, 1.8, 1.0, crate::dusk::pal()) }
    } else if crate::mix::has(s, "px_bar") {
        if dark { q.fill(b, 0.0, c3.a(1.0)) }
        if line { q.fill(rect(0.0, 0.0, w, 2.0), 0.0, c2) }
    } else if crate::mix::has(s, "in_bar") {
        let ink = crate::stage::rgb(31, 28, 29, 1.0);
        if dark { q.fill(rect(0.0, 2.0, w, 46.0), 0.0, ink.a(0.96)) }
        if line { crate::pixel::paper::brush(q, &mut crate::stage::Dice(w as u64 + 7), -4.0, w as f64 + 4.0, 2.6, 4.2, crate::stage::rgb(233, 221, 194, 1.0), 1.0, 1.0) }
    } else if crate::mix::has(s, "rt_bar") { // torn off, not quite straight
        let f = [0.0, 5.0, w as f64 * 0.46, 1.5, w as f64 * 0.47, 4.5, w as f64, 1.5, w as f64, 48.0, 0.0, 48.0];
        if dark { crate::uproar::poly(q, &f, crate::uproar::BLACK, None) }
        if line { q.line(&[[0.0, 5.0], [w * 0.46, 1.5], [w * 0.47, 4.5], [w, 1.5]], 2.4, crate::uproar::PAPER); q.line(&[[w * 0.02, 46.5], [w * 0.98, 45.0]], 2.4, crate::uproar::RED) }
    } else if crate::mix::has(s, "sg_bar") || crate::mix::has(s, "gx_bar") || crate::mix::has(s, "em_bar") {
        let c = |r, g, b, a| crate::stage::rgb(r, g, b, a);
        let (l, a, m, z) = if crate::mix::has(s, "sg_bar") { ([c(38, 58, 150, 0.95), c(10, 14, 54, 0.95)], hex(0x5D74CF), hex(0xDFE6FF), hex(0x5D74CF)) }
            else if crate::mix::has(s, "gx_bar") { ([c(30, 34, 70, 0.95), c(6, 8, 22, 0.95)], hex(0xFFD6B4), hex(0x7E8AC8), hex(0x78B4FF)) }
            else { ([c(24, 16, 18, 0.95), c(10, 7, 9, 0.95)], crate::ember::GOLD.a(0.45), crate::ember::GOLD, crate::ember::GOLD.a(0.45)) };
        down(l[0], l[1]);
        if line { q.gradient(rect(0.0, 0.0, w, 1.8), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, a), (0.5, m), (1.0, z)]); if crate::mix::has(s, "em_bar") { q.fill(rect(0.0, 4.4, w, 0.8), 0.0, crate::ember::GOLD.a(0.3)) } }
    } else {
        let (k, thick, glow) = (s.num("bar_alpha", 78.0) / 100.0, s.num("bar_edge", 1.5), s.num("bar_glow", 0.0) / 100.0);
        down(c3.a(k * 0.88), c3.a((k * 1.12).min(1.0)));
        if line {
            let mid = Color((c1.0 + c2.0) / 2.0, (c1.1 + c2.1) / 2.0, (c1.2 + c2.2) / 2.0, 1.0);
            q.gradient(rect(0.0, 0.0, w, 16.0), 0.0, (0.0, 0.0), (0.0, 16.0), &[(0.0, mid.a(0.10 + glow * 0.25)), (1.0, mid.a(0.0))]); // it shines a little into the glass
            q.gradient(rect(0.0, 0.0, w, thick), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, c1), (1.0, c2)]);
        }
    }
}
/// One box as you want them: dark, a coloured edge, a soft light around it
unsafe fn frame(q: &Pen, s: &Store, b: Rect, [c1, c2]: [Color; 2], c3: Color) {
    let _t = crate::tint::on(q.g(), crate::mix::bar(s), crate::tint::BAR);
    if RIM.load(Relaxed) && crate::mix::has(s, "px_bar") { return if s.on("bar_line") { q.stroke(Rect { l: b.l - 1.0, t: b.t - 1.0, r: b.r + 1.0, b: b.b + 1.0 }, 0.0, c2, 2.0) }; }
    if crate::mix::has(s, "ag_bar") { // its glass, the last light on the lower edge
        let round = s.num("bar_round", 13.0);
        if glass(s) { crate::dusk::glass(q, b, round + 4.0, (round - 5.0).max(round * 0.4), 0.8, 1.0) }
        if s.on("bar_line") { crate::dusk::line(q, b.l + 4.0, b.r - 4.0, b.b - 1.8, 1.8, 1.0, crate::dusk::pal()) }
        return;
    }
    if crate::mix::has(s, "px_bar") { // square, one colour, whole dots
        q.fill(Rect { l: b.l - 2.0, t: b.t - 2.0, r: b.r + 2.0, b: b.b + 2.0 }, 0.0, if s.on("bar_line") { c2 } else { c3.a(1.0) });
        return q.fill(b, 0.0, c3.a(1.0));
    }
    if crate::mix::has(s, "in_bar") { // one stroke of ink over, one under it
        let (x, w) = (b.l as f64 - 2.0, (b.r - b.l) as f64 + 4.0);
        let mut d = crate::stage::Dice(w as u64 + 7);
        let c = crate::stage::rgb(31, 28, 29, 1.0);
        if glass(s) { q.fill(Rect { l: b.l - 2.0, t: b.t - 1.0, r: b.r + 2.0, b: b.b + 1.0 }, 0.0, c.a(0.96)) }
        if s.on("bar_line") {
            crate::pixel::paper::brush(q, &mut d, x, x + w, b.t as f64 - 0.5, 4.5, crate::stage::rgb(233, 221, 194, 1.0), 1.0, 1.0);
            crate::pixel::paper::brush(q, &mut d, x + w, x, b.b as f64 + 0.5, 4.0, crate::ink::RED, 1.0, 4.0);
        }
        return;
    }
    if crate::mix::has(s, "rt_bar") { // a black shard
        let (l, t, r, e) = (b.l as f64 - 3.0, b.t as f64 - 2.0, b.r as f64 + 3.0, b.b as f64 + 2.0);
        let f = [l, t + 3.0, r, t, r - 4.0, e - 2.0, l + 5.0, e];
        if glass(s) { crate::uproar::poly(q, &f, crate::uproar::BLACK, None) }
        if s.on("bar_line") { crate::uproar::poly(q, &f, crate::uproar::BLACK.a(0.0), Some((crate::uproar::PAPER, 2.4))); q.line(&[[l as f32 + 8.0, e as f32 + 0.6], [r as f32 - 5.0, e as f32 - 1.4]], 2.6, crate::uproar::RED) }
        return;
    }
    if crate::mix::has(s, "sg_bar") || crate::mix::has(s, "gx_bar") { // a blue pane, or dark glass
        let (round, sg) = (s.num("bar_round", 13.0), crate::mix::has(s, "sg_bar"));
        let c = |r, g, b| crate::stage::rgb(r, g, b, 0.95);
        if glass(s) { q.gradient(b, round, (0.0, b.t), (0.0, b.b), &if sg { [(0.0, c(38, 58, 150)), (1.0, c(10, 14, 54))] } else { [(0.0, c(30, 34, 70)), (1.0, c(6, 8, 22))] }) }
        if s.on("bar_line") {
            let o = Rect { l: b.l - 1.0, t: b.t - 1.0, r: b.r + 1.0, b: b.b + 1.0 };
            if sg { q.stroke(o, round + 1.0, hex(0xDFE6FF), 1.8); q.stroke(Rect { l: b.l + 2.5, t: b.t + 2.5, r: b.r - 2.5, b: b.b - 2.5 }, (round - 2.5).max(0.0), hex(0x5D74CF), 1.0) }
            else { q.edge(o, round + 1.0, (b.l, 0.0), (b.r, 0.0), &[(0.0, hex(0xFFD6B4)), (0.5, hex(0x7E8AC8)), (1.0, hex(0x78B4FF))], 1.5) }
        }
        return;
    }
    if crate::mix::has(s, "em_bar") { // hollow corners, gold
        let o = |x: f32, i: f64| crate::pixel::gold::outline((b.l - x) as f64, (b.t - x) as f64, (b.r - b.l + x * 2.0) as f64, (b.b - b.t + x * 2.0) as f64, i, 8.0);
        if glass(s) { q.polys(&o(2.0, 0.0).l, (0.0, b.t), (0.0, b.b), &[(0.0, crate::stage::rgb(24, 16, 18, 0.95)), (1.0, crate::stage::rgb(10, 7, 9, 0.95))]) }
        if s.on("bar_line") { q.line(&o(2.0, 0.8).l[0], 1.5, crate::ember::GOLD); q.line(&o(2.0, 3.6).l[0], 0.8, crate::ember::GOLD.a(0.35)) }
        return;
    }
    let (round, dark, thick, glow) = (s.num("bar_round", 13.0), s.num("bar_alpha", 78.0) / 100.0, s.num("bar_edge", 1.5), s.num("bar_glow", 0.0) / 100.0);
    if glass(s) { q.fill(b, round, c3.a(dark)) }
    if s.on("bar_line") {
        let e = thick - 0.2;
        for i in 0..if glow > 0.0 { 4 } else { 0 } { // a soft light outside the edge
            let x = e + 3.2 - i as f32 * 0.8;
            let o = Rect { l: b.l - x, t: b.t - x, r: b.r + x, b: b.b + x };
            q.edge(o, round + x, (b.l, 0.0), (b.r, 0.0), &[(0.0, c1.a(glow * 0.22)), (1.0, c2.a(glow * 0.22))], 3.2 - i as f32 * 0.8);
        }
        let o = Rect { l: b.l - e, t: b.t - e, r: b.r + e, b: b.b + e };
        q.edge(o, round + e, (b.l, 0.0), (b.r, 0.0), &[(0.0, c1), (1.0, c2)], thick);
    }
}
/// Over a taskbar in one piece: a window without anything of its own to click on, which belongs to the taskbar, so it never sinks under it
struct Top { h: HWND, _target: Com, root: Visual, rim: Visual }
struct Plate { top: Option<Top>, hands: HWND, whole: Visual, one: Option<[i32; 4]>, base: Visual, light: Visual, shine: Option<crate::shine::Shine>, spin: (Visual, Com, String), strip: Option<[i32; 4]>, what: (f32, Vec<mini::Part>), bar: usize, h: HWND, _target: Com, root: Visual, body: Visual, parts: Vec<(Visual, [i32; 4])>, mini: Visual, shown: String, l: Vec<[i32; 4]>, wave: Option<Wave> }
/// The light with the sound: narrow lights side by side, each only made taller or lower. at = how tall each is, was = what the graphics card has
struct Wave { all: Visual, cols: Vec<Visual>, at: Vec<f32>, was: Vec<i32>, k: f32, tints: [Color; 2] }
pub const WAVE: usize = 12; // the timer of the panel for it
const STEP: f32 = 15.0; // from one to the next, for a taskbar 48 high
const TALL: f32 = 27.0;
/// Which band a light at x shows: the low tones in the middle of its box, the high ones at both ends. None: not in a box
fn band(x: f32, l: &[[i32; 4]], k: f32) -> Option<usize> {
    let b = l.iter().find(|b| x >= b[0] as f32 + 9.0 * k && x <= b[2] as f32 - 9.0 * k)?;
    let far = ((x - (b[0] + b[2]) as f32 / 2.0) / ((b[2] - b[0]) as f32 / 2.0)).abs();
    Some(((far * (crate::listen::BANDS - 3) as f32) as usize).min(crate::listen::BANDS - 1))
}
impl Plate {
    unsafe fn shut(&self) { if let Some(t) = &self.top { deck::close(t.h) } deck::close(self.hands); deck::close(self.h) }
    /// What lives goes over the taskbar: Windows' own glass would hide it. Without any light the boxes need no such window
    unsafe fn lift(&mut self, g: &Gfx, class: &[u16], at: &RECT, lights: bool) {
        let all = [&self.light, &self.mini, &self.spin.0];
        match (self.one.is_some() || lights, &self.top) {
            (true, None) => {
                let h = deck::make(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, class, "Duskayde Light", self.bar as HWND);
                SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
                let (root, rim) = (g.visual(), g.visual());
                root.add(&rim);
                for v in all { self.root.remove(v); root.add(v) }
                self.top = Some(Top { h, _target: g.attach(h, &root), root, rim });
            }
            (false, Some(t)) => {
                for v in all { t.root.remove(v); self.root.add(v) }
                deck::close(t.h);
                self.top = None;
            }
            _ => {}
        }
        if let Some(t) = &self.top { SetWindowPos(t.h, null_mut(), at.left, at.top, at.right - at.left, at.bottom - at.top, SWP_NOACTIVATE | SWP_NOZORDER); }
    }
}
/// Our coloured boxes under the taskbar.
pub struct Bar { plates: Vec<Plate>, class: Vec<u16>, top: Vec<u16>, hands: Vec<u16>, lit: Vec<Lit>, since: Instant, pics: mini::Pics }
/// The colours out of the background: from which, to which, now
struct Lit { bar: usize, from: [Color; 2], to: [Color; 2], now: [Color; 2] }

/// A window with nothing in it, right over the strip: it only takes the clicks
unsafe extern "system" fn hands(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let mut r: RECT = zeroed();
            GetWindowRect(h, &mut r);
            let (x, y) = (r.left + (lp & 0xffff) as i16 as i32, r.top + (lp >> 16 & 0xffff) as i16 as i32);
            PostMessageW(PANEL.load(Relaxed) as HWND, CHANGED, if m == WM_LBUTTONUP { 10 } else { 11 }, (x & 0xffff | (y & 0xffff) << 16) as LPARAM);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
impl Bar {
    pub unsafe fn new(panel: HWND, test: bool) -> Bar {
        PANEL.store(panel as u64, Relaxed);
        ON.store(true, Relaxed);
        FAST.store(GetTickCount64() + 2500, Relaxed);
        if !RUNS.swap(true, Relaxed) {
            std::thread::spawn(|| look());
        }
        deck::ear();
        let class = wide(if test { "DuskaydeBarTest" } else { "DuskaydeBar" });
        let mut wc: WNDCLASSW = zeroed();
        (wc.hInstance, wc.lpszClassName) = (GetModuleHandleW(null()), class.as_ptr());
        wc.lpfnWndProc = Some(DefWindowProcW);
        RegisterClassW(&wc);
        let top = wide(if test { "DuskaydeTopTest" } else { "DuskaydeTop" });
        wc.lpszClassName = top.as_ptr();
        RegisterClassW(&wc);
        let hands_ = wide(if test { "DuskaydeHandsTest" } else { "DuskaydeHands" });
        wc.lpfnWndProc = Some(hands);
        (wc.lpszClassName, wc.hCursor) = (hands_.as_ptr(), LoadCursorW(null_mut(), IDC_ARROW));
        RegisterClassW(&wc);
        Bar { plates: vec![], class, top, hands: hands_, lit: vec![], since: Instant::now(), pics: vec![] }
    }
    pub fn other_screens(on: bool) { if ALL.swap(on, Relaxed) != on { FAST.store(unsafe { GetTickCount64() } + 2500, Relaxed) } }
    /// Corners, room and gap as the settings say
    pub unsafe fn shape(s: &Store) {
        let mut new = false;
        let square = crate::mix::has(s, "px_bar");
        mini::PIXEL.store(square, Relaxed);
        let sharp = square || crate::mix::has(s, "em_bar") || crate::mix::has(s, "in_bar") || crate::mix::has(s, "rt_bar");
        let icons = crate::pxbar::READY && square && s.on("px_icons") && s.on("bar");
        let icons = icons || s.on("bar") && s.on("bar_halo"); // where each program is
        if crate::pxbar::WANT.swap(icons, Relaxed) != icons { FAST.store(GetTickCount64() + 1500, Relaxed) }
        let shape = SHAPES.iter().position(|x| x.0 == s.text("bar_shape")).unwrap_or(0) as i32;
        let other = SHAPE.swap(shape, Relaxed) != shape;
        if CLEAR.swap(s.on("bar_clear"), Relaxed) != s.on("bar_clear") || other { fresh(); new = true }
        let sharp = sharp || shape == 1;
        for (a, k, d) in [(&ROUND, if sharp { "" } else { "bar_round" }, if crate::mix::has(s, "em_bar") && shape != 1 { -1.0 } else if sharp { 0.0 } else { 13.0 }), (&PADS, "bar_pad", 8.0), (&GAP, "bar_gap", 30.0)] { let v = s.num(k, d) as i32; new |= a.swap(v, Relaxed) != v }
        let w = if !s.on("bar_mini") || !s.on("bar_mini_wx") { 0 } else if s.on("bar_mini_all") { 2 } else { 1 };
        new |= NO_WEATHER.swap(w, Relaxed) != w;
        if new { FAST.store(GetTickCount64() + 1500, Relaxed) }
        let auto = s.on("bar") && s.on("bar_auto") && s.on("bar_line");
        if wall::WANT.swap(auto, Relaxed) && !auto { wall::FOUND.lock().unwrap().retain(|x| x.0 == 0) }
        if auto { Self::watch(PANEL.load(Relaxed) as HWND) }
    }
    /// Someone looks at the background from now on, and tells this window
    pub fn watch(panel: HWND) {
        PANEL.store(panel as u64, Relaxed);
        wall::start(|| BARS.lock().unwrap().iter().map(|b| b.0).collect(), || GAME.load(Relaxed), || unsafe { PostMessageW(PANEL.load(Relaxed) as HWND, CHANGED, 1, 0); })
    }
    pub fn own(s: &Store, t: &Theme) -> [Color; 2] { [("bar_c1", t.steel), ("bar_c2", t.red)].map(|(k, c)| u32::from_str_radix(s.text(k), 16).map_or(c, hex)) }
    /// The two colours of the edge of one taskbar right now
    pub fn colours(&self, bar: usize, s: &Store, t: &Theme) -> [Color; 2] { self.lit.iter().find(|x| x.bar == bar && x.now[0].3 > 0.0).map_or(Self::own(s, t), |x| x.now) }
    /// New colours came out of the background
    pub fn turn(&mut self) {
        for x in &mut self.lit { x.from = x.now }
        for (bar, c) in wall::FOUND.lock().unwrap().iter().filter(|x| x.0 != 0) {
            match self.lit.iter_mut().find(|x| x.bar == *bar) { Some(x) => x.to = *c, None => self.lit.push(Lit { bar: *bar, from: *c, to: *c, now: [Color(0.0, 0.0, 0.0, -1.0); 2] }) }
        }
        self.since = Instant::now();
    }
    /// AFTERGLOW: on the way to the colours of another background
    pub unsafe fn dusk(&mut self, g: &Gfx, s: &Store, t: Theme) { for i in 0..self.plates.len() { self.boxes(g, s, &t, i, true) } g.commit() }
    /// A step to the new colours; true: there
    pub unsafe fn fade(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        if !s.on("bar_auto") { return true; }
        let f = (self.since.elapsed().as_millis() as f32 / 1400.0).min(1.0);
        let e = f * f * (3.0 - 2.0 * f);
        let own = Self::own(s, &t);
        for x in &mut self.lit {
            if x.now[0].3 < 0.0 { x.from = own } // the first time: from your own colours
            x.now = [0, 1].map(|i| { let (a, b) = (x.from[i], x.to[i]); let m = |a: f32, b: f32| a + (b - a) * e; Color(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), 1.0) });
        }
        self.draw(g, s, t);
        f >= 1.0
    }
    pub unsafe fn close(&mut self) {
        restore();
        readings::STRIP.store(false, Relaxed);
        loads::STRIP.store(false, Relaxed);
        UNDER.lock().unwrap().clear();
        crate::logo::MORE.lock().unwrap().clear();
        crate::media::also(1, false);
        crate::ears::leave(PANEL.load(Relaxed) as HWND);
        for p in self.plates.drain(..) { p.shut() }
    }

    /// Draws the boxes again: they moved, or other colours.
    pub unsafe fn draw(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let bars = BARS.lock().unwrap().clone();
        if !s.on("bar_auto") { self.lit.clear() }
        self.plates.retain(|p| { let keep = bars.iter().any(|b| b.0 == p.bar); if !keep { p.shut() } keep });
        for (bar, l) in bars {
            if !self.plates.iter().any(|p| p.bar == bar) {
                let h = deck::make(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED, &self.class, "Duskayde Bar", null_mut());
                SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
                let hands = deck::make(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, &self.hands, "Duskayde Strip", null_mut()); // not one of the taskbar: Windows would tell us of it as a button
                let (root, whole, body, base, light, mini, spin, wheel) = (g.visual(), g.visual(), g.visual(), g.visual(), g.visual(), g.visual(), g.visual(), g.wheel());
                for v in [&whole, &body, &base, &light, &mini, &spin] { root.add(v) }
                spin.wheel(&wheel);
                self.plates.push(Plate { top: None, hands, whole, one: None, base, light, shine: None, spin: (spin, wheel, String::new()), strip: None, what: (0.0, vec![]), bar, h, _target: g.attach(h, &root), root, body, parts: vec![], mini, shown: String::new(), l: vec![], wave: None });
            }
            let p = self.plates.iter_mut().find(|p| p.bar == bar).unwrap();
            (p.shown, p.l) = ("again".into(), l.clone());
            let mut r: RECT = zeroed();
            GetWindowRect(bar as HWND, &mut r);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            SetWindowPos(p.h, null_mut(), r.left, r.top, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
            let i = self.plates.iter().position(|p| p.bar == bar).unwrap();
            self.boxes(g, s, &t, i, true);
        }
        *UNDER.lock().unwrap() = self.plates.iter().map(|p| (p.bar, p.h as usize)).collect();
        self.strip(g, s, t);
        self.over();
        g.commit();
        if !GAME.load(Relaxed) { self.step(None); }
    }

    /// These have to stay over their taskbar; the ear for its moves looks after them
    fn over(&self) {
        let l = self.plates.iter().flat_map(|p| [p.top.as_ref().map(|t| (p.bar, t.h as usize)), p.strip.map(|_| (p.bar, p.hands as usize))]).flatten().collect::<Vec<_>>();
        let mut m = crate::logo::MORE.lock().unwrap();
        if *m != l { *m = l; drop(m); unsafe { crate::logo::raise() } }
    }
    /// The two colours of the light
    fn wave_tints(&self, bar: usize, s: &Store, t: &Theme) -> [Color; 2] {
        for (k, a, b) in [("em_bar", 0xD9822B, 0xF3C46A), ("in_bar", 0xE9DDC2, 0xD2392E), ("rt_bar", 0xF4F1EA, 0xF0202E), ("sg_bar", 0x5FB0F0, 0xFFC857), ("gx_bar", 0x78B4FF, 0xFFD6B4), ("ag_bar", 0, 0)] { if crate::mix::has(s, k) { if k == "ag_bar" { let c = crate::dusk::pal(); return [c.b, c.a]; } let t = crate::tint::of(crate::mix::bar(s), crate::tint::BAR); return [a, b].map(|c| t.map_or(hex(c), |t| t.color(hex(c)))); } }
        self.colours(bar, s, t)
    }
    /// One step of all the light. Back: in how many ms the next one is due
    pub unsafe fn wave(&mut self, g: &Gfx, s: &Store, t: &Theme) -> u32 {
        if GAME.load(Relaxed) || self.plates.iter().all(|p| IsWindowVisible(p.h) == 0) { return if self.wave_off(g) { 60 } else { 1000 }; }
        let (sound, mouse, halo) = (s.on("bar_wave"), s.on("bar_light"), s.on("bar_halo"));
        let bars = sound && s.text("bar_wavel") == "bars";
        let mut next = if bars { self.columns(g, s, t) } else { for p in &mut self.plates { if let Some(w) = p.wave.take() { p.light.remove(&w.all) } } 300 };
        let water = sound && !bars;
        if !water && !mouse && !halo { for p in &mut self.plates { if let Some(x) = p.shine.take() { x.off(&p.light) } } g.commit(); return next; }
        let loud = water.then(crate::listen::bands);
        let front = GetForegroundWindow();
        let tints: Vec<[Color; 2]> = self.plates.iter().map(|p| self.wave_tints(p.bar, s, t)).collect();
        let square = crate::mix::has(s, "px_bar");
        let round = if square || ["em_bar", "in_bar", "rt_bar"].iter().any(|k| crate::mix::has(s, k)) { 0.0 } else { s.num("bar_round", 13.0) };
        let mut new = false;
        for (p, c) in self.plates.iter_mut().zip(tints) {
            if IsWindowVisible(p.h) == 0 { continue; }
            let mut r: RECT = zeroed();
            GetWindowRect(p.h, &mut r);
            let k = (r.bottom - r.top) as f32 / 48.0;
            if k <= 0.0 { continue; }
            let l: Vec<[i32; 4]> = match p.one { Some(o) => vec![o], None => p.l.iter().copied().chain(p.strip).collect() };
            let full = SHAPE.load(Relaxed) == 1;
            let n = crate::shine::Now { still: if water { 0.2 } else { 0.0 }, soft: 0.55, over: if p.one.is_some() { p.strip.iter().map(|b| (b[0] as f32 / k, b[2] as f32 / k, 0.38)).chain(p.l.iter().map(|b| (b[0] as f32 / k, b[2] as f32 / k, 0.26))).collect() } else { vec![(-1e6, 1e6, 0.6)] }, words: p.one.is_none() && p.strip.is_some(), l: &l, k, c, round: if full { 0.0 } else { round }, square, loud, mouse: mouse.then(|| crate::shine::mouse(p.bar as HWND)), front: halo.then(|| crate::pxbar::place(p.bar, front)) };
            let light = &p.light;
            let (more, drawn) = p.shine.get_or_insert_with(|| crate::shine::Shine::new(g, light)).step(g, &n);
            if more { next = next.min(33) } else if water { next = next.min(50) }
            new |= drawn;
        }
        if new { g.commit() }
        if mouse || halo { next.min(120) } else { next }
    }
    /// The sound as lights side by side
    unsafe fn columns(&mut self, g: &Gfx, s: &Store, t: &Theme) -> u32 {
        let loud = crate::listen::bands();
        let tints: Vec<[Color; 2]> = self.plates.iter().map(|p| self.wave_tints(p.bar, s, t)).collect();
        let (mut busy, mut new) = (loud.iter().any(|v| *v > 0.01), false);
        for (p, c) in self.plates.iter_mut().zip(tints) {
            if IsWindowVisible(p.h) == 0 { continue; }
            let mut r: RECT = zeroed();
            GetWindowRect(p.h, &mut r);
            let k = (r.bottom - r.top) as f32 / 48.0;
            let n = ((r.right - r.left) as f32 / (STEP * k).max(1.0)) as usize;
            if k <= 0.0 || n > 1000 { continue; }
            let near = |a: &[Color; 2], b: &[Color; 2]| a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() < 0.04);
            if p.wave.as_ref().is_some_and(|w| w.k != k || w.cols.len() != n || !near(&w.tints, &c)) { if let Some(w) = p.wave.take() { p.light.remove(&w.all) } }
            let Some(w) = &mut p.wave else {
                if !busy { continue; } // made when there is something to hear
                let all = g.visual();
                let square = crate::mix::has(s, "px_bar");
                let looks: Vec<Com> = (0..12).map(|i| { // the colours from the left to the right
                    let f = i as f32 / 11.0;
                    let m = Color(c[0].0 + (c[1].0 - c[0].0) * f, c[0].1 + (c[1].1 - c[0].1) * f, c[0].2 + (c[1].2 - c[0].2) * f, 1.0);
                    g.sheet(5.0, TALL, k, |q| if square { q.fill(rect(0.0, 0.0, 4.0, TALL), 0.0, m.a(0.5)) } else { q.gradient(rect(0.0, 0.0, 5.0, TALL), 0.0, (0.0, 0.0), (0.0, TALL), &[(0.0, m.a(0.08)), (0.35, m.a(0.34)), (1.0, m.a(0.62))]) })
                }).collect();
                let cols: Vec<Visual> = (0..n).map(|j| { let v = g.visual(); v.show(&looks[j * 11 / n.max(1)]); v.scale(1.0, 0.0); all.add(&v); v }).collect();
                p.light.add(&all);
                p.wave = Some(Wave { all, at: vec![0.0; n], was: vec![0; n], cols, k, tints: c });
                new = true;
                continue;
            };
            for j in 0..n {
                let x = (j as f32 + 0.5) * STEP * k;
                let goal = band(x, p.one.as_ref().map_or(&p.l[..], std::slice::from_ref), k).map_or(0.0, |b| (loud[b] * 0.75 + loud[(b + j % 3) % crate::listen::BANDS] * 0.25).clamp(0.0, 1.0)) * if p.l.iter().any(|b| x >= b[0] as f32 && x < b[2] as f32) { 0.5 } else { 1.0 }; // low over the icons
                let v = &mut w.at[j];
                *v += (goal - *v) * if goal > *v { 0.42 } else { 0.13 }; // up at once, down calmly
                if *v < 0.012 { *v = 0.0 }
                busy |= *v > 0.0;
                let now = (*v * TALL * k * 2.0) as i32; // half dots
                if w.was[j] == now { continue; }
                w.was[j] = now;
                let z = now as f32 / (TALL * k * 2.0);
                let low = p.one.as_ref().or(p.l.first()).map_or(44.0 * k, |b| b[3] as f32 - 2.0 * k);
                w.cols[j].matrix([1.0, 0.0, 0.0, z, (x - 2.5 * k).round(), low - TALL * k * z]);
                new = true;
            }
        }
        if new { g.commit() }
        if busy { 33 } else { 300 }
    }
    /// Away at once. True: there was something
    pub unsafe fn wave_off(&mut self, g: &Gfx) -> bool {
        let mut any = false;
        for p in &mut self.plates { if let Some(w) = p.wave.take() { p.light.remove(&w.all); any = true } if let Some(x) = p.shine.take() { x.off(&p.light); any = true } }
        if any { g.commit() }
        any
    }
    /// Only the boxes that are on their way. True: something changed
    pub unsafe fn flow(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        let bars = BARS.lock().unwrap().clone();
        let mut new = false;
        for (bar, l) in bars {
            let Some(i) = self.plates.iter().position(|p| p.bar == bar && p.l != l) else { continue };
            self.plates[i].l = l;
            self.boxes(g, s, &t, i, false);
            new = true;
        }
        new
    }
    /// Each box is a small picture of its own: only the one that changed is drawn
    unsafe fn boxes(&mut self, g: &Gfx, s: &Store, t: &Theme, i: usize, all: bool) {
        let c = self.colours(self.plates[i].bar, s, t);
        let p = &mut self.plates[i];
        let c3 = u32::from_str_radix(s.text("bar_c3"), 16).map_or(t.bg, hex);
        let mut r: RECT = zeroed();
        GetWindowRect(p.bar as HWND, &mut r);
        let k = (r.bottom - r.top) as f32 / 48.0;
        if k <= 0.0 { return; }
        let clear = s.on("bar_clear");
        let dusk = crate::mix::has(s, "ag_bar");
        let aim = |l: i32, w: i32| if dusk { crate::dusk::aim(Some(RECT { left: r.left + l, top: r.top, right: r.left + l + w, bottom: r.bottom }), crate::tint::BAR, (w as f32 / k, 48.0)) };
        if all {
            aim(0, r.right - r.left);
            p.one = whole(r.right - r.left, r.bottom - r.top);
            p.lift(g, &self.top, &r, tiled_now() || ["bar_wave", "bar_light", "bar_halo"].iter().any(|k| s.on(k)));
            let w = (r.right - r.left) as f32 / k;
            match p.one {
                Some(_) if clear => g.paint(&p.whole, 1.0, 1.0, 1.0, |_| {}),
                Some([0, ..]) => g.paint(&p.whole, w, 48.0, k, |q| sheet(q, s, w, c, c3)),
                Some(o) => { let o = o.map(|v| v as f32 / k); g.paint(&p.whole, w, 48.0, k, |q| frame(q, s, Rect { l: o[0], t: o[1], r: o[2], b: o[3] }, c, c3)) }
                None => g.paint(&p.whole, 1.0, 1.0, 1.0, |_| {}),
            }
            if let (Some(t), true) = (&p.top, tiled_now()) { g.paint(&t.rim, w, 48.0, k, |q| seams(q, p.bar, k)) }
            else if let (Some(t), Some(o)) = (&p.top, p.one) {
                RIM.store(true, Relaxed);
                let o = o.map(|v| v as f32 / k);
                if clear { g.paint(&t.rim, 1.0, 1.0, 1.0, |_| {}) } else { g.paint(&t.rim, w, 48.0, k, |q| if o[0] == 0.0 { sheet(q, s, w, c, c3) } else { frame(q, s, Rect { l: o[0], t: o[1], r: o[2], b: o[3] }, c, c3) }) }
                RIM.store(false, Relaxed);
            } else if let Some(t) = &p.top { g.paint(&t.rim, 1.0, 1.0, 1.0, |_| {}) }
        }
        let none = clear || p.one.is_some();
        while p.parts.len() > p.l.len() { let x = p.parts.pop().unwrap(); p.body.remove(&x.0) }
        while p.parts.len() < p.l.len() { let v = g.visual(); p.body.add(&v); p.parts.push((v, [0; 4])) }
        let m = (10.0 * k).ceil() as i32; // room for the edge and its light
        for ((v, was), b) in p.parts.iter_mut().zip(&p.l) {
            if !all && was == b { continue; }
            v.at((b[0] - m) as f32, 0.0);
            if none { if all { g.paint(v, 1.0, 1.0, 1.0, |_| {}) } } else if all || (b[2] - b[0], b[1], b[3]) != (was[2] - was[0], was[1], was[3]) {
                aim(b[0] - m, b[2] - b[0] + 2 * m);
                let (l, r) = (m as f32 / k, (b[2] - b[0] + m) as f32 / k);
                g.paint(v, r + l, 48.0, k, |q| frame(q, s, Rect { l, t: b[1] as f32 / k, r, b: b[3] as f32 / k }, c, c3));
            }
            *was = *b;
        }
    }

    /// The thin strip with readings and downloads, in the free place of the taskbar. Twice a second; draws only what changed. The caller commits.
    pub unsafe fn strip(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        let first = crate::guest::tray() as usize;
        let on = s.on("bar_mini");
        let here = |p: &Plate| on && (p.bar == first || s.on("bar_mini_all")) && IsWindowVisible(p.h) != 0;
        let any = self.plates.iter().any(|p| here(p)); // nobody sees it (a game): nothing is read for it
        readings::STRIP.store(any && (s.on("bar_mini_use") || s.on("bar_mini_net")), Relaxed);
        loads::STRIP.store(any && s.on("bar_mini_down"), Relaxed);
        if any { readings::start(); loads::start(&s.dir) }
        crate::media::also(1, any && s.on("bar_song"));
        let me = PANEL.load(Relaxed) as HWND;
        if any && s.on("bar_mic") { if crate::ears::free() { crate::ears::start(me, HEARD) } } else if !s.on("bar_mic") || !on { crate::ears::leave(me) }
        let song = if any && s.on("bar_song") { crate::media::now() } else { None };
        let (now, l, turn) = if any { (readings::now(), loads::now(), (crate::shell::utc() / 4) as usize) } else { (Now::default(), vec![], 0) };
        let own = Self::own(s, &t);
        let c3 = u32::from_str_radix(s.text("bar_c3"), 16).map_or(t.bg, hex);
        let (clear, right) = (s.on("bar_clear"), s.text("bar_side") == "right");
        let mut drawn = false;
        mini::pictures(g, &mut self.pics, if s.on("bar_mini_down") { &l } else { &[] }, song.as_ref().and_then(|m| m.art.as_ref()));
        for p in &mut self.plates {
            let wanted = on && (p.bar == first || s.on("bar_mini_all"));
            if wanted && !here(p) && p.shown != "again" { continue; }
            let mut r: RECT = zeroed();
            GetWindowRect(p.bar as HWND, &mut r);
            let k = (r.bottom - r.top) as f32 / 48.0;
            if k <= 0.0 { continue; }
            let w = (r.right - r.left) as f32 / k;
            let boxes: Vec<_> = p.l.iter().map(|b| (b[0] as f32 / k, b[2] as f32 / k)).collect();
            let what = if wanted { mini::fit(w, &boxes, mini::parts(s, &now, &l, turn), right) } else { None };
            let key = what.as_ref().map_or(String::new(), |(x, v)| mini::key(*x, v));
            if key == p.shown { continue; }
            p.shown = key;
            drawn = true;
            let Some((x, v)) = what else {
                g.paint(&p.mini, 1.0, 1.0, 1.0, |_| {});
                g.paint(&p.base, 1.0, 1.0, 1.0, |_| {});
                g.paint(&p.spin.0, 1.0, 1.0, 1.0, |_| {});
                (p.spin.2, p.strip, p.what) = (String::new(), None, (0.0, vec![]));
                ShowWindow(p.hands, SW_HIDE);
                continue
            };
            let c = self.lit.iter().find(|x| x.bar == p.bar && x.now[0].3 > 0.0).map_or(own, |x| x.now);
            let m = 8.0; // room for the edge and its light
            p.mini.at(((x - m) * k).round(), 0.0);
            let wide = mini::wide(&v);
            p.base.at(((x - m) * k).round(), 0.0); // the box by itself: the light lies between it and the words
            if clear || p.one.is_some() { g.paint(&p.base, 1.0, 1.0, 1.0, |_| {}) } else { g.paint(&p.base, wide + 2.0 * m, 48.0, k, |q| frame(q, s, rect(m, mini::TOP, wide, mini::HIGH), c, c3)) }
            let was = g.shade.replace(if clear || !s.on("bar_dark") { 0.9 } else { 0.0 }); // on the bare background: a shadow under the writing
            g.paint(&p.mini, wide + 2.0 * m, 48.0, k, |q| {
                mini::draw(q, m, &v, &self.pics, c, t.text, if clear { t.text.a(0.82) } else { t.dim });
            });
            g.shade.set(was);
            // the record is a picture of its own: the graphics card turns it
            let place = mini::record(x, &v).map(|(at, song)| (at, song.plays, format!("{k} {:?} {} {c:?}", song.art, song.turn), song.art.clone()));
            match place {
                Some((at, plays, key, art)) => {
                    let z = mini::DISC;
                    p.spin.0.at((at - z / 2.0) * k, (24.5 - z / 2.0) * k);
                    let (was, runs) = p.spin.2.split_once('#').unwrap_or(("", ""));
                    if was != key { g.wheel_mid(&p.spin.1, z / 2.0 * k); let pic = art.as_ref().and_then(|f| self.pics.iter().find(|p| p.0 == *f)).and_then(|p| p.1.as_ref()); g.paint(&p.spin.0, z, z, k, |q| mini::disc(q, pic, c)) }
                    let now = if plays { "1" } else { "0" };
                    if runs != now { g.wheel_turn(&p.spin.1, 0.0, if plays { 100.0 } else { 0.0 }) }
                    p.spin.2 = format!("{key}#{now}");
                }
                None => if !p.spin.2.is_empty() { g.paint(&p.spin.0, 1.0, 1.0, 1.0, |_| {}); p.spin.2.clear() },
            }
            let px = |v: f32| (v * k).round() as i32;
            let b = [px(x), px(mini::TOP), px(x + wide), px(mini::TOP + mini::HIGH)];
            p.strip = Some(b);
            SetWindowPos(p.hands, null_mut(), r.left + b[0], r.top + b[1], b[2] - b[0], b[3] - b[1], SWP_NOACTIVATE | SWP_NOZORDER | if IsWindowVisible(p.h) != 0 { SWP_SHOWWINDOW } else { 0 });
            p.what = (x, v);
        }
        self.over();
        drawn
    }

    /// Which piece of the strip lies at this place of the screen
    pub unsafe fn piece(&self, x: i32, y: i32) -> Option<&'static str> {
        let p = self.plates.iter().find(|p| { let mut r: RECT = zeroed(); GetWindowRect(p.hands, &mut r); IsWindowVisible(p.hands) != 0 && PtInRect(&r, POINT { x, y }) != 0 })?;
        let mut r: RECT = zeroed();
        GetWindowRect(p.bar as HWND, &mut r);
        let at = (x - r.left) as f32 / ((r.bottom - r.top) as f32 / 48.0);
        mini::places(p.what.0, &p.what.1).into_iter().find(|q| at >= q.1 && at < q.2).map(|q| q.0)
    }
    /// All the pieces you see now
    pub fn pieces(&self) -> Vec<&'static str> { self.plates.iter().flat_map(|p| p.what.1.iter().map(|x| x.piece())).collect() }
    /// Right under its taskbar, wherever that goes: over a game with it, and away with it. Often after another window came to the front, else twice a second. True: something changed
    pub unsafe fn step(&mut self, f: Option<&Front>) -> bool {
        let mut new = false;
        // only when it fills the screen of every taskbar we look after: a video on the other one does not count
        let away = f.is_some_and(|f| f.full && self.plates.iter().all(|p| { let mut m: MONITORINFO = zeroed(); m.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(MonitorFromWindow(p.bar as HWND, MONITOR_DEFAULTTONEAREST), &mut m); same(&f.screen, &m.rcMonitor) }));
        let away = away || !self.plates.is_empty() && self.plates.iter().all(|p| covered(p.bar as HWND));
        if GAME.swap(away, Relaxed) && !away { FAST.store(GetTickCount64() + 1000, Relaxed) }
        for p in &self.plates {
            let bar = p.bar as HWND;
            let (mut r, mut m): (RECT, MONITORINFO) = (zeroed(), zeroed());
            m.cbSize = size_of::<MONITORINFO>() as u32;
            GetWindowRect(bar, &mut r);
            GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut m);
            let hidden = IsWindowVisible(bar) == 0 || r.top >= m.rcMonitor.bottom - 4 
                || covered(bar); // the taskbar itself is under the game, whoever has the keyboard
            if hidden { new |= ShowWindow(p.h, SW_HIDE) != 0; ShowWindow(p.hands, SW_HIDE); if let Some(t) = &p.top { ShowWindow(t.h, SW_HIDE); } continue; }
            if IsWindowVisible(p.h) == 0 || GetWindow(bar, GW_HWNDNEXT) != p.h {
                SetWindowPos(p.h, bar, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                new = true;
            }
            for h in [p.strip.map(|_| p.hands), p.top.as_ref().map(|t| t.h)].into_iter().flatten() { if IsWindowVisible(h) == 0 { SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_SHOWWINDOW); new = true } }
        }
        if new { crate::logo::raise() }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lights_stay_in_their_box() {
        let l = [[100, 4, 400, 44], [600, 4, 700, 44]];
        assert_eq!((band(50.0, &l, 1.0), band(500.0, &l, 1.0), band(104.0, &l, 1.0)), (None, None, None));
        assert_eq!(band(250.0, &l, 1.0), Some(0)); // the low ones in the middle
        assert_eq!(band(120.0, &l, 1.0), band(380.0, &l, 1.0));
        assert!(band(385.0, &l, 1.0) > band(300.0, &l, 1.0));
    }
    #[test]
    fn the_strip_takes_the_place_of_the_weather() {
        let v = vec![(0, 180, true), (8, 60, false), (900, 944, false), (944, 988, false), (2300, 2560, false)];
        let l = no_weather(v.clone());
        assert_eq!(l, [(900, 944), (944, 988), (2300, 2560)]); // with what lies in it
        assert_eq!(no_weather(v.iter().map(|x| (x.0, x.1, false)).collect()).len(), 5); // switched off: all stays
        let f = |l: &[(i32, i32)]| mini::spot(2560.0, &l.iter().map(|x| (x.0 as f32, x.1 as f32)).collect::<Vec<_>>(), 400.0, false).unwrap();
        assert!(f(&l) < 10.0); // at the left end, where the weather was
        assert!(f(&[(0, 180), (900, 988), (2300, 2560)]) > 180.0);
    }
    #[test]
    fn a_box_leans_on_both_sides() {
        let l = [[10, 4, 200, 45], [900, 4, 1500, 45], [2230, 4, 2550, 45]];
        assert_eq!(leant(&l, 910, -22), Some(vec![l[0], [878, 4, 1522, 45], l[2]]));
        assert_eq!(leant(&l, 910, 22), Some(vec![l[0], [922, 4, 1478, 45], l[2]]));
        assert_eq!((leant(&l, 600, -22), leant(&l, 910, -720)), (None, None)); // no box there; it would touch the next one
    }
    #[test]
    fn tiles_around_the_icons() {
        let l = tiles(&[(100, 144), (144, 188), (100, 188), (300, 332), (300, 300 + 8)], 2560, 48); // the second one but two only holds the icons
        assert_eq!(l, [[103, 2, 141, 46], [147, 2, 185, 46], [291, 2, 341, 46]]);
        // the signs by the clock, one of them as wide as a program, and the clock: one tile
        assert_eq!(tiles(&[(2100, 2132), (2132, 2164), (2164, 2210), (2210, 2280), (2290, 2370)], 2560, 48), [[2091, 2, 2379, 46]]);
        // room to the end of the screen but not over it, and never into the program beside it
        assert_eq!(tiles(&[(100, 144), (150, 300), (2400, 2558)], 2560, 48), [[103, 2, 141, 46], [147, 2, 309, 46], [2391, 2, 2557, 46]]);
        assert_eq!(tiles(&[(100, 260), (272, 316)], 2560, 48), [[91, 2, 269, 46], [275, 2, 313, 46]]);
    }
    #[test]
    fn the_one_under_the_mouse_looks_like_the_others() {
        let mut l = [[32, 32, 36], [33, 32, 36], [90, 90, 95], [32, 34, 40]];
        even(&mut l);
        assert_eq!((l[2], l[3]), ([33, 34, 40], [32, 34, 40]));
    }
    #[test]
    fn boxes_glide() {
        let mut g = Glide { bar: 1, now: vec![[900.0, 4.0, 1500.0, 45.0]], fast: vec![[0.0; 4]], to: vec![[878, 4, 1522, 45]], step: Instant::now(), pull: 32.0 };
        let (mut last, mut n) = (900.0, 0);
        while !g.walk(1.0 / 170.0) {
            n += 1;
            assert!(g.now[0][0] <= last && g.now[0][0] >= 877.9 && last - g.now[0][0] < 3.0 && g.now[0][1] == 4.0); // always on, never over, no jump
            if n == 13 { assert!(g.now[0][0] < 889.0) } // before the icons, which are half way after 90 ms
            last = g.now[0][0];
        }
        assert!((20..60).contains(&n), "{n}");
        g.to = vec![[900, 4, 1500, 45]]; // turned around on the way
        for _ in 0..80 { g.walk(1.0 / 60.0); }
        assert!((g.now[0][0] - 900.0).abs() < 0.4);
    }
    #[test]
    fn boxes_wait_only_when_they_shrink() {
        let old = [[900, 4, 1500, 45], [2300, 4, 2550, 45]];
        assert!(smaller(&old, &[[922, 4, 1478, 45], [2300, 4, 2550, 45]]) && !smaller(&old, &old));
        assert!(!smaller(&old, &[[880, 4, 1520, 45], [2300, 4, 2550, 45]]) && !smaller(&old, &[[922, 5, 1478, 60]]));
    }
    /// Looks at the real taskbar, changes nothing: another button plays the weather (DK_WX: a part of its name)
    #[test]
    #[ignore]
    fn a_real_button_goes() {
        unsafe {
            CoInitializeEx(null(), 0);
            let mut u = null_mut();
            assert!(CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u) >= 0);
            let u = Com(u);
            GAP.store(0, Relaxed); PADS.store(0, Relaxed);
            let h = taskbars()[0];
            let see = |n| { NO_WEATHER.store(n, Relaxed); boxes(&u, h, &mut vec![], &mut vec![]).unwrap() };
            let (a, b) = (see(0), see(1));
            println!("with {a:?}\nwithout {b:?}");
            let wide = |l: &[[i32; 4]]| l.iter().map(|x| x[2] - x[0]).sum::<i32>();
            assert!(wide(&b) < wide(&a));
        }
    }
    /// Only reads: where the button of the window in front is
    #[test]
    #[ignore]
    fn the_front_has_a_place() {
        unsafe {
            CoInitializeEx(null(), 0);
            let mut u = null_mut();
            assert!(CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u) >= 0);
            let u = Com(u);
            crate::pxbar::WANT.store(true, Relaxed);
            let h = taskbars()[0];
            let mut l = vec![];
            boxes(&u, h, &mut vec![], &mut l);
            println!("SPOTS {}", l.len());
            crate::pxbar::note(vec![(h as usize, l)]);
            println!("FRONT {:?}", crate::pxbar::place(h as usize, GetForegroundWindow()));
        }
    }
    /// Only reads: what Windows calls the buttons of the taskbar
    #[test]
    #[ignore]
    fn names_of_buttons() {
        unsafe {
            CoInitializeEx(null(), 0);
            let mut u = null_mut();
            assert!(CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u) >= 0);
            let u = Com(u);
            let (mut ask, mut all, mut el, mut l, mut n) = (null_mut(), null_mut(), null_mut(), null_mut(), 0);
            vc!(u.0, 20, (*mut Ptr) -> i32; &mut ask);
            let ask = Com(ask);
            for p in [30011, 30001, 30012] { vc!(ask.0, 3, (i32) -> i32; p); }
            vc!(u.0, 21, (*mut Ptr) -> i32; &mut all);
            let all = Com(all);
            vc!(u.0, 6, (HWND, *mut Ptr) -> i32; taskbars()[0], &mut el);
            let el = Com(el);
            vc!(el.0, 8, (i32, Ptr, Ptr, *mut Ptr) -> i32; 4, all.0, ask.0, &mut l);
            let l = Com(l);
            vc!(l.0, 3, (*mut i32) -> i32; &mut n);
            for i in 0..n {
                let (mut e, mut r): (Ptr, RECT) = (null_mut(), zeroed());
                vc!(l.0, 4, (i32, *mut Ptr) -> i32; i, &mut e);
                let e = Com(e);
                vc!(e.0, 75, (*mut RECT) -> i32; &mut r);
                let s = |at: usize| { let mut b: *mut u16 = null_mut(); if at == 61 { vc!(e.0, 61, (*mut *mut u16) -> i32; &mut b); } else { vc!(e.0, 62, (*mut *mut u16) -> i32; &mut b); } if b.is_null() { return String::new(); } let t = String::from_utf16_lossy(std::slice::from_raw_parts(b, SysStringLen(b) as usize)); SysFreeString(b); t };
                println!("B {} | {} | {},{} {}x{}", s(61), s(62), r.left, r.top, r.right - r.left, r.bottom - r.top);
            }
        }
    }
    #[test]
    fn menus_are_no_buttons() {
        let r = |l, t, rr, b| RECT { left: l, top: t, right: rr, bottom: b };
        for (x, y, k) in [(0, 1392, 2), (2560, 1722, 3)] { // 100 % and 150 %
            let bar = r(x, y, x + 1280 * k, y + 24 * k);
            assert_eq!(button(&r(x + 500, y, x + 544, y + 24 * k), &bar), Some((500, 544)));
            assert_eq!(button(&r(x + 500, y - 200, x + 800, y - 160), &bar), None); // a line of the right-click menu
            assert_eq!(button(&r(x + 500, y - 20, x + 800, y + 24 * k - 20), &bar), None);
            assert_eq!(button(&bar, &bar), None);
        }
    }
}
