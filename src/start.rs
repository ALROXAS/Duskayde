//! Duskayde's own start menu, on the Windows key. Windows' own stays: its button, or Ctrl + Esc.
//! Also the switches Windows itself has for its taskbar and start menu.
use crate::panel::MENU;
use crate::{bar::{CLSID_UIA, IID_UIA}, gfx::*, json::json, lists::ink, panel::*, scene::Scene, shell, sound::Ev, store::{App, Store}, updates, vc};
use std::{collections::{hash_map::DefaultHasher, HashMap}, fs, hash::{Hash, Hasher}, mem::{size_of, zeroed}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}, Condvar, Mutex}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64, Threading::{AttachThreadInput, GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST}}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

// ---------------------------------------------------------------- Windows' own switches
const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const START: &str = r"Software\Microsoft\Windows\CurrentVersion\Start";
const LOOK: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
/// name, where, value, choices, what Windows does without it
pub struct Win { pub name: &'static str, path: &'static str, value: &'static str, pub l: &'static [(u32, &'static str)], first: u32 }
const fn win(name: &'static str, path: &'static str, value: &'static str, l: &'static [(u32, &'static str)], first: u32) -> Win { Win { name, path, value, l, first } }
pub const BAR_WIN: usize = 7; // the first ones are about the taskbar
pub const WIN: [Win; 15] = [
    win("ICONS", ADV, "TaskbarAl", &[(1, "IN THE MIDDLE"), (0, "LEFT")], 1),
    win("SEARCH", r"Software\Microsoft\Windows\CurrentVersion\Search", "SearchboxTaskbarMode", &[(0, "HIDDEN"), (1, "ICON"), (3, "ICON + TEXT"), (2, "BOX")], 2),
    win("TASK VIEW", ADV, "ShowTaskViewButton", &[(0, "HIDDEN"), (1, "SHOWN")], 1),
    win("WINDOW NAMES", ADV, "TaskbarGlomLevel", &[(0, "NEVER"), (1, "UNTIL IT IS FULL"), (2, "ALWAYS")], 0),
    win("SMALL ICONS", ADV, "IconSizePreference", &[(2, "WHEN IT IS FULL"), (0, "ALWAYS"), (1, "NEVER")], 2),
    win("SECONDS", ADV, "ShowSecondsInSystemClock", &[(0, "HIDDEN"), (1, "IN THE CLOCK")], 0),
    win("WINDOWS' GLASS", LOOK, "EnableTransparency", &[(1, "ON"), (0, "OFF")], 1),
    win("ALL APPS AS", START, "AllAppsViewMode", &[(0, "GROUPS"), (1, "GRID"), (2, "LIST")], 0),
    win("ALL PINS OPEN", START, "ShowAllPinsList", &[(0, "OFF"), (1, "ON")], 0),
    win("NEW APPS", START, "ShowRecentList", &[(1, "SHOWN"), (0, "HIDDEN")], 1),
    win("MOST USED", START, "ShowFrequentList", &[(0, "HIDDEN"), (1, "SHOWN")], 0),
    win("RECENT FILES", ADV, "Start_TrackDocs", &[(1, "SHOWN"), (0, "HIDDEN")], 1),
    win("TIPS AND ADS", ADV, "Start_IrisRecommendations", &[(1, "SHOWN"), (0, "HIDDEN")], 1),
    win("ACCOUNT ALERTS", ADV, "Start_AccountNotifications", &[(1, "SHOWN"), (0, "HIDDEN")], 1),
    win("DARK OR LIGHT", LOOK, "SystemUsesLightTheme", &[(0, "DARK"), (1, "LIGHT COLOURS")], 1),
];
/// Tests write somewhere else, never into your Windows
fn place(w: &Win, test: bool) -> String { if test { w.path.replace(r"Microsoft\Windows", "DuskaydeTest") } else { w.path.into() } }
/// Which choice Windows has now
pub fn win_now(i: usize, test: bool) -> usize {
    let w = &WIN[i];
    let v = unsafe { shell::reg_num(&place(w, test), w.value) }.unwrap_or(w.first);
    w.l.iter().position(|x| x.0 == v).unwrap_or(0)
}
/// Another choice; what it was before is remembered once. False: Windows said no.
pub unsafe fn win_set(s: &mut Store, i: usize, j: usize, test: bool) -> bool {
    let (w, key) = (&WIN[i], format!("win_{}", WIN[i].value));
    let p = place(w, test);
    if s.text(&key).is_empty() { let old = shell::reg_num(&p, w.value).map_or("none".into(), |v| v.to_string()); s.put(&key, old) }
    let ok = shell::reg_put(&p, w.value, Some(w.l[j].0));
    if !test { say_so(w) }
    ok && win_now(i, test) == j
}
unsafe fn say_so(w: &Win) {
    let t = wide(if w.path == LOOK { "ImmersiveColorSet" } else { "TraySettings" });
    let mut r = 0;
    SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, t.as_ptr() as isize, SMTO_ABORTIFHUNG, 200, &mut r);
}
/// All of these as you had them before Duskayde changed them
pub unsafe fn win_back(s: &mut Store, l: std::ops::Range<usize>, test: bool) {
    for w in &WIN[l] {
        let key = format!("win_{}", w.value);
        let Some(old) = s.set.remove(&key).filter(|x| !x.is_empty()) else { continue };
        shell::reg_put(&place(w, test), w.value, old.parse().ok());
        if !test { say_so(w) }
    }
    s.save();
}

// ---------------------------------------------------------------- the Windows key
pub const KEY: u32 = WM_APP + 4;
pub const CARRY: usize = 7; // something is held over the Windows button
static PANEL: AtomicU64 = AtomicU64::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// A full-screen game is in front: the key does what Windows does with it.
pub static GAME: AtomicBool = AtomicBool::new(false);
/// The screen it fills
pub static GAME_AT: Mutex<Option<RECT>> = Mutex::new(None);
/// Nothing of ours listens to the mouse while it is in a game. A video that fills the other screen is no reason not to.
unsafe fn in_game() -> bool {
    if !GAME.load(Relaxed) { return false; }
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p) == 0 || GAME_AT.lock().unwrap().is_none_or(|r| inside(&r, &p))
}
/// The menu was asked for with the mouse, not with the key
static CLICKED: AtomicBool = AtomicBool::new(false);
/// The full-screen game you are in, if that is where the menu belongs. After a click it belongs where you clicked, and a video of a browser
/// on the other screen is no game.
unsafe fn my_game() -> Option<crate::game::Front> {
    let f = crate::game::front().filter(|f| f.full)?;
    let (mut p, mut b): (POINT, _) = (zeroed(), [0u16; 40]);
    GetCursorPos(&mut p);
    if inside(&f.screen, &p) { return Some(f); }
    let n = GetClassNameW(f.hwnd, b.as_mut_ptr(), 40).max(0) as usize;
    let class = String::from_utf16_lossy(&b[..n]);
    (!CLICKED.load(Relaxed) && !["Chrome_WidgetWin", "Mozilla"].iter().any(|x| class.starts_with(x))).then_some(f)
}
/// Our menu also over a game
pub static IN_GAMES: AtomicBool = AtomicBool::new(true);

/// What to do with a key
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Pass, Keep, Between, Late }
/// The Windows key, press by press. On the desktop Windows sees the key, with another one in between, so its own menu stays shut.
/// In a full-screen game that is not sure to work (a game of an administrator takes no keys from us): there Windows never sees the key at all,
/// only when another key follows it (Win + Shift + S) it gets it late.
struct WinKey { down: bool, alone: bool, kept: bool, last: u64 }
impl WinKey {
    /// held = this key was down already (it repeats); game = in a full-screen game, asked only when the Windows key goes down
    fn key(&mut self, win: bool, up: bool, held: bool, now: u64, ours: bool, game: impl FnOnce() -> bool) -> (Do, bool) {
        if !win {
            // a key you still hold in the game (walking) repeats, or comes up: that is no combination
            if self.down && !up && !held && self.alone {
                self.alone = false;
                // its end never came to us: a Windows key sent now would stay down for good, and Alt + Tab would be another combination
                if self.kept && now.saturating_sub(self.last) > 1500 { (self.down, self.kept) = (false, false); return (Do::Pass, false); }
                if self.kept { self.kept = false; return (Do::Late, false); }
            }
            return (Do::Pass, false);
        }
        if !up {
            if self.down && now.saturating_sub(self.last) > 1500 { self.down = false } // its end never came (the PC was locked)
            self.last = now;
            if !self.down { (self.down, self.alone, self.kept) = (true, true, ours && game()) }
            return (if self.kept { Do::Keep } else { Do::Pass }, false);
        }
        let (was, alone, kept) = (self.down, self.alone, self.kept);
        (self.down, self.kept) = (false, false);
        if kept { return (Do::Keep, alone); }
        if was && alone && ours { return (Do::Between, true); }
        (Do::Pass, false)
    }
    /// Win + D (or M) over a game, where Windows never saw the Windows key: it gets both now, late, once. After that all of it is for Windows
    fn desk(&mut self, held: bool, now: u64) -> bool {
        if !self.down || !self.kept || (self.alone && held) { return false; } // held before the Windows key: you walk with it
        self.kept = false;
        if now.saturating_sub(self.last) > 1500 { self.down = false; return false; } // the end of the Windows key never came
        self.alone = false;
        true
    }
}
/// Windows gets Win + D (or all = Win + M) itself: only then may it take the screen from a game that can't be made small. We look whether that
/// was enough, and help where it was not. from = 0: over who is in front
fn to_desk(all: bool, from: u64) {
    DESK_AT.store(unsafe { GetTickCount64() }, Relaxed);
    let press = PRESS.load(Relaxed);
    std::thread::spawn(move || unsafe {
        let front = GetForegroundWindow();
        // our menu is open over it, or its (hidden) window has the keyboard: the game is the one below
        let game = if from != 0 { from as HWND } else if front as u64 == WINDOW.load(Relaxed) { [&OVER_GAME, &FROM].iter().map(|x| x.load(Relaxed)).find(|x| *x != 0).unwrap_or(0) as HWND } else { front };
        let com = crate::gfx::co_start();
        let how = send_away(game, all, true, shell_desk, press);
        if let Some(d) = DIR.get() { say(d, &format!("Win + {} over {}{}: {how}, now in front {}", if all { "M" } else { "D" }, who(game), if from != 0 { " (keys hidden from us)" } else { "" }, who(GetForegroundWindow()))) }
        if com { crate::gfx::co_stop() }
    });
}
/// Windows' own "show the desktop" (it brings the windows back the second time), or all = every window small, which never brings any back
unsafe fn shell_desk(all: bool) -> bool {
    use windows_sys::core::GUID;
    const SHELL: GUID = GUID::from_u128(0x13709620_c279_11ce_a49e_444553540000);
    const SHELL4: GUID = GUID::from_u128(0xefd84b2d_4bcf_4298_be25_eb542a59fbda);
    if crate::tune::test().is_some() || cfg!(test) { return false; } // a test never touches the real desktop
    let mut p = null_mut();
    if windows_sys::Win32::System::Com::CoCreateInstance(&SHELL, null_mut(), 1, &SHELL4, &mut p) < 0 { return false; }
    let p = Com(p);
    if all { vc!(p.0, 14, () -> i32;) >= 0 } else { vc!(p.0, 41, () -> i32;) >= 0 }
}
/// The game is no longer to be seen: small, hidden, or Windows' desktop lies over it (so it does with windows that can't be made small)
unsafe fn is_away(game: HWND) -> bool {
    let d = crate::guest::desk();
    game.is_null() || IsWindow(game) == 0 || IsWindowVisible(game) == 0 || IsIconic(game) != 0 || !d.is_null() && over(d, game)
}
/// Sends the game away, step by step, and looks after each whether it went. theirs = Windows has the keys and is at it already
unsafe fn send_away(game: HWND, all: bool, theirs: bool, ask: unsafe fn(bool) -> bool, press: u32) -> String {
    let wait = |ms: u64| { let t = std::time::Instant::now(); while t.elapsed().as_millis() < ms as u128 { if is_away(game) { return true; } std::thread::sleep(std::time::Duration::from_millis(20)) } is_away(game) };
    // itself Windows' desktop, a taskbar: nothing to send away
    let known = !game.is_null() && !matches!(class_of(game).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
    let asked = theirs || ask(all);
    if !known { return format!("asked {asked}, no game"); }
    let mut how = format!("asked {asked}");
    let steps: [(&str, &dyn Fn()); 3] = [
        ("all small", &|| { ask(true); }),
        ("itself small", &|| { ShowWindowAsync(game, SW_MINIMIZE); }),
        ("forced small", &|| { ShowWindowAsync(game, SW_FORCEMINIMIZE); })];
    let mut gone = wait(if theirs { 600 } else { 400 });
    for (name, step) in steps {
        if gone { break; }
        if PRESS.load(Relaxed) != press { return how + ", pressed again"; } // you want it back, or it is the next one's turn
        step();
        gone = wait(300);
        how += &format!(", {name}");
    }
    // some games come back by themselves the moment they lose the screen
    let t = std::time::Instant::now();
    while gone && t.elapsed().as_millis() < 500 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        if PRESS.load(Relaxed) != press { return how + ", pressed again"; }
        if !is_away(game) { how += ", came back, small again"; ShowWindowAsync(game, SW_MINIMIZE); gone = wait(300); break; }
    }
    // it is small and still has the keyboard: the desktop gets it
    if gone && GetForegroundWindow() == game { SetForegroundWindow(crate::guest::desk()); }
    format!("{how}, the game {}", if !gone { "STAYED" } else if IsIconic(game) != 0 { "is small" } else { "is behind" })
}
static DESK_AT: AtomicU64 = AtomicU64::new(0); // when you last asked for the desktop
static PRESS: AtomicU32 = AtomicU32::new(0); // every D or M with the Windows key
static OVER_GAME: AtomicU64 = AtomicU64::new(0); // the game our menu is open over
/// Just now: nobody of ours may bring the game to the front again
unsafe fn desk_wanted() -> bool { let t = DESK_AT.load(Relaxed); t != 0 && GetTickCount64().saturating_sub(t) < 2500 }
static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
static WIN_KEY: Mutex<WinKey> = Mutex::new(WinKey { down: false, alone: false, kept: false, last: 0 });
/// Our menu is over a game right now, or just was
static LIFTED: AtomicBool = AtomicBool::new(false);
pub fn lifted() -> bool { LIFTED.load(Relaxed) }
static KEPT: AtomicU32 = AtomicU32::new(0x5B); // the left or the right Windows key
const TAG: usize = 0x4E44; // keys we send ourselves
unsafe fn send(l: &[(u16, bool)]) {
    if crate::tune::test().is_some() && std::env::var("DUSKAYDE_NOSEND").is_ok() { return; } // a test: as in a game that takes no keys from us
    let i: Vec<INPUT> = l.iter().map(|(k, up)| { let mut i: INPUT = zeroed(); i.r#type = INPUT_KEYBOARD; i.Anonymous.ki.wVk = *k; i.Anonymous.ki.dwExtraInfo = TAG; i.Anonymous.ki.dwFlags = if *up { KEYEVENTF_KEYUP } else { 0 } | if matches!(k, 0x5B | 0x5C) { KEYEVENTF_EXTENDEDKEY } else { 0 }; i }).collect();
    SendInput(i.len() as u32, i.as_ptr(), size_of::<INPUT>() as i32);
}
// A game (or any window) of an administrator: Windows keeps its keys from us, so the Windows key would open Windows' own menu. But Windows tells
// about the key itself as a hotkey, the moment it goes down, whoever is in front; its menu comes only when the key goes up. In between our
// (still hidden) menu window takes the keyboard, and from there on the key is seen like on the desktop. Nothing of Windows is touched.
static WINDOW: AtomicU64 = AtomicU64::new(0); // our menu's window
static FROM: AtomicU64 = AtomicU64::new(0); // who had the keyboard before
static NOTE: Mutex<String> = Mutex::new(String::new()); // for the small file
const HOT: i32 = 0x4E00;
unsafe fn blind() -> bool { // a test: as if the window in front were one of an administrator
    if crate::tune::test().is_none() || std::env::var("DUSKAYDE_BLIND").is_err() { return false; }
    let mut p = 0;
    GetWindowThreadProcessId(GetForegroundWindow(), &mut p);
    p != windows_sys::Win32::System::Threading::GetCurrentProcessId()
}
static FIRST: AtomicU64 = AtomicU64::new(0); // who was in front when the key went down
static TRIES: AtomicU32 = AtomicU32::new(0); // Windows said no: how often we ask again
const MASK: i32 = HOT + 2;
/// The key listener saw this very press itself. An older "down" is left over: its end went to a window that hides its keys from us.
fn seen_now(k: &WinKey, now: u64) -> bool { k.down && now.saturating_sub(k.last) < 400 }
/// When the menu gave the keyboard back to a game: a press in that very moment may begin with us and end in the game, unseen
static GAVE: AtomicU64 = AtomicU64::new(0);
unsafe fn seen() -> bool { let now = GetTickCount64(); now.saturating_sub(GAVE.load(Relaxed)) > 60 && seen_now(&WIN_KEY.lock().unwrap(), now) }
// A press we were only told about: what else was pressed before the keyboard became ours nobody tells us. Win + 3 of a Stream Deck is that fast, and
// then its end looks like the Windows key alone. But Windows brings the program of that combination to the front: that gives it away.
static BLIND: AtomicBool = AtomicBool::new(false);
static DOWN_AT: AtomicU32 = AtomicU32::new(0); // when the listener itself last saw the key go down
static PEND: AtomicU64 = AtomicU64::new(0); // a press sent by a program: until when we look whether another one comes to the front
#[derive(PartialEq, Debug)]
enum Told { Open, Wait, No }
/// front = who has the keyboard now, 0 = it is changing hands
fn told(blind: bool, sent: bool, front: u64, ours: u64, from: u64) -> Told {
    if !blind { return Told::Open; }
    if front != 0 && front != ours && front != from { return Told::No; }
    if sent { Told::Wait } else { Told::Open }
}
/// The hotkey tells of the very press the listener saw: they carry the same time. A quick one is over before the hotkey is read.
fn same_press(hot: u32, down: u32) -> bool { down != 0 && (hot.wrapping_sub(down) as i32).abs() <= 30 }
unsafe fn look_again(now: u64) {
    let until = PEND.load(Relaxed);
    if until == 0 { return; }
    match told(true, true, GetForegroundWindow() as u64, WINDOW.load(Relaxed), FROM.load(Relaxed)) {
        Told::No => { PEND.store(0, Relaxed); NOTE.lock().unwrap().clear() }
        _ if now >= until => { PEND.store(0, Relaxed); CLICKED.store(false, Relaxed); PostMessageW(PANEL.load(Relaxed) as HWND, KEY, 0, 0); }
        _ => {}
    }
}
fn note(t: String) { let mut n = NOTE.lock().unwrap(); if n.len() < 1500 { if !n.is_empty() { n.push_str(" | ") } n.push_str(&t) } }
unsafe fn who(h: HWND) -> String { format!("{:?} {:?}", crate::game::about(h).map(|x| x.exe), class_of(h)) }
unsafe fn stop_trying() { TRIES.store(0, Relaxed); UnregisterHotKey(null_mut(), MASK); }
unsafe fn pressed_unseen() {
    if TRIES.load(Relaxed) > 0 { stop_trying() }
    FIRST.store(GetForegroundWindow() as u64, Relaxed);
    if seen() || take() { return; } // seen already: the usual way
    // Windows gives the keyboard only to who had the last key or click, and a move of the mouse in the game is enough to lose that. A key that means
    // nothing, sent by us, makes it ours again; it comes back as a hotkey, so no program gets it.
    TRIES.store(12, Relaxed);
    RegisterHotKey(null_mut(), MASK, MOD_WIN, 0xE8);
    send(&[(0xE8, false), (0xE8, true)]);
}
/// Once more, every hundredth of a second for a moment
unsafe fn try_again() {
    let n = TRIES.load(Relaxed);
    if n == 0 { return; }
    if seen() { stop_trying(); return; }
    let f = GetForegroundWindow() as u64;
    if told(true, false, f, WINDOW.load(Relaxed), FIRST.load(Relaxed)) == Told::No { NOTE.lock().unwrap().clear(); stop_trying(); return; } // it was Win + something, and that is there now
    if class_of(GetForegroundWindow()) == "Windows.UI.Core.CoreWindow" { note(format!("too late at try {}", 13 - n)); stop_trying(); return; }
    if take() { note(format!("at try {}", 13 - n)); stop_trying() } else if n == 1 { note("gave up".into()); stop_trying() } else { TRIES.store(n - 1, Relaxed) }
}
/// Our menu window takes the keyboard. True: done, or there is nothing to do.
unsafe fn take() -> bool {
    let h = WINDOW.load(Relaxed) as HWND;
    let f = GetForegroundWindow();
    if h.is_null() { return true; }
    if f.is_null() || f == h { return false; } // it is changing hands right now: with ours the key would have been seen
    if crate::game::about(f).is_some_and(|x| x.full) && !IN_GAMES.load(Relaxed) { return true; }
    let mut k = WIN_KEY.lock().unwrap();
    let t = std::time::Instant::now();
    let ok = SetForegroundWindow(h) != 0; // it is ours some 4 ms later: asking who has it right now would say nobody
    if ok { *k = WinKey { down: true, alone: true, kept: false, last: GetTickCount64() }; AWAY.store(false, Relaxed); BLIND.store(true, Relaxed); FROM.store(f as u64, Relaxed) }
    drop(k);
    if ok || TRIES.load(Relaxed) == 0 {
        note(format!("key not seen, told by Windows: keyboard {} in {:.1} ms{}", if ok { "taken" } else { "NOT given" }, t.elapsed().as_secs_f32() * 1000.0, if ok { String::new() } else { format!(" by {}", who(f)) }));
    }
    ok
}
/// The same as our listener saw it: in a game the key never gets to Windows. After a while it was only let go unseen
unsafe fn holding() -> bool { let k = WIN_KEY.lock().unwrap(); k.down && GetTickCount64().saturating_sub(k.last) < 1500 }
unsafe fn held() -> bool { [0x5B, 0x5C].iter().any(|k| GetAsyncKeyState(*k) < 0) }
/// Win + a key of ours: the keyboard is ours for that moment, so who had it just before? That is the game.
pub unsafe fn came_from() -> Option<crate::game::Front> {
    let f = FROM.load(Relaxed) as HWND;
    if f.is_null() || !held() || IsWindow(f) == 0 { None } else { crate::game::about(f) }
}
/// It was Win + another key, or nothing came of it: the keyboard goes back, unless somebody else has it by now
static AWAY: AtomicBool = AtomicBool::new(false);
unsafe fn hand_back() {
    let f = FROM.load(Relaxed) as HWND;
    let h = WINDOW.load(Relaxed) as HWND;
    if f.is_null() || held() { return; }
    WIN_KEY.lock().unwrap().down = false;
    FROM.store(0, Relaxed);
    // Win + D or Win + M sent every window away: one that comes to the front again would bring them all back
    let away = AWAY.swap(false, Relaxed) || desk_wanted() || IsIconic(f) != 0;
    if IsWindowVisible(h) == 0 && GetForegroundWindow() == h { SetForegroundWindow(if away { crate::guest::desk() } else { f }); }
}
unsafe extern "system" fn hook(n: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if n == 0 && !blind() {
        let k = &*(lp as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != TAG {
            let up = matches!(wp as u32, WM_KEYUP | WM_SYSKEYUP);
            let held = GetAsyncKeyState(k.vkCode as i32) < 0;
            let in_games = IN_GAMES.load(Relaxed);
            let full = || LIFTED.load(Relaxed) || match crate::game::front() { Some(f) => f.full, None => covers().is_some() };
            let (win, sent) = (matches!(k.vkCode, 0x5B | 0x5C), k.flags & LLKHF_INJECTED != 0);
            if win && !up {
                DOWN_AT.store(k.time.max(1), Relaxed);
                PEND.store(0, Relaxed);
                if !WIN_KEY.lock().unwrap().down { BLIND.store(false, Relaxed); AWAY.store(false, Relaxed) }
            }
            if !win && !up && !held && matches!(k.vkCode, 0x44 | 0x4D) && WIN_KEY.lock().unwrap().down { PRESS.fetch_add(1, Relaxed); } // before anything looks after it
            if !win && !up && matches!(k.vkCode, 0x44 | 0x4D) && FROM.load(Relaxed) != 0 && { let k = WIN_KEY.lock().unwrap(); k.down && !k.kept } && !AWAY.swap(true, Relaxed) { to_desk(k.vkCode == 0x4D, FROM.load(Relaxed)) }
            // a key a program sent comes up, and we never saw it go down: that was the other half of the combination
            if !win && up && sent && BLIND.load(Relaxed) { WIN_KEY.lock().unwrap().alone = false }
            if !win && !up && matches!(k.vkCode, 0x44 | 0x4D) && ![0x10, 0x11, 0x12].iter().any(|m| GetAsyncKeyState(*m) < 0) {
                let d = WIN_KEY.lock().unwrap().desk(held, GetTickCount64());
                if d {
                    DOWN_AT.store(windows_sys::Win32::System::SystemInformation::GetTickCount().max(1), Relaxed);
                    send(&[(KEPT.load(Relaxed) as u16, false), (k.vkCode as u16, false)]);
                    to_desk(k.vkCode == 0x4D, 0);
                    return 1;
                }
            }
            let (what, open) = WIN_KEY.lock().unwrap().key(win, up, held, GetTickCount64(), in_games || !GAME.load(Relaxed), full);
            match what {
                Do::Between => send(&[(0xE8, false), (0xE8, true)]), // means nothing to any program
                // first the Windows key, then this one: the other way round Win + D would be only a D
                // Windows tells us of the key we send as of any other: it is no new press
                Do::Late => { DOWN_AT.store(windows_sys::Win32::System::SystemInformation::GetTickCount().max(1), Relaxed); send(&[(KEPT.load(Relaxed) as u16, false), (k.vkCode as u16, false)]); return 1; }
                _ => {}
            }
            if open {
                match told(BLIND.swap(false, Relaxed), sent, GetForegroundWindow() as u64, WINDOW.load(Relaxed), FROM.load(Relaxed)) {
                    Told::Open => { CLICKED.store(false, Relaxed); PostMessageW(PANEL.load(Relaxed) as HWND, KEY, 0, 0); }
                    Told::Wait => { PEND.store(GetTickCount64() + 150, Relaxed); PostThreadMessageW(GetCurrentThreadId(), KEY, 0, 0); }
                    Told::No => NOTE.lock().unwrap().clear(),
                }
            }
            if what == Do::Keep { KEPT.store(k.vkCode, Relaxed); return 1; }
        }
    }
    CallNextHookEx(null_mut(), n, wp, lp)
}
// The Windows button: our own menu on a left click. Nothing is put into Windows, the click just does not arrive there.
static MOUSE: AtomicBool = AtomicBool::new(false); // you want it
static HELD: AtomicBool = AtomicBool::new(false);
static STAYS: AtomicU64 = AtomicU64::new(0); // since when something is carried over the button; 1 = said already
static NEAR: AtomicU64 = AtomicU64::new(0); // when the mouse was last over a taskbar
/// Every taskbar and the button on it, as they are on the screen
static BUTTONS: Mutex<Vec<(RECT, RECT)>> = Mutex::new(vec![]);
static ASK: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
fn inside(r: &RECT, p: &POINT) -> bool { p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom }

unsafe extern "system" fn mouse(n: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if n == 0 && matches!(wp as u32, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP) {
        let p = (*(lp as *const MSLLHOOKSTRUCT)).pt;
        if wp as u32 == WM_LBUTTONUP {
            if HELD.swap(false, Relaxed) { CLICKED.store(true, Relaxed); PostMessageW(PANEL.load(Relaxed) as HWND, KEY, 0, 0); return 1; }
        } else if let Ok(l) = BUTTONS.try_lock() {
            if wp as u32 == WM_MOUSEMOVE {
                // carried here with the button down: the menu opens when you stay a moment, as Windows does it with its windows
                let over = GetAsyncKeyState(VK_LBUTTON as i32) < 0 && !HELD.load(Relaxed) && l.iter().any(|x| inside(&x.1, &p));
                if !over { STAYS.store(0, Relaxed) } else if STAYS.load(Relaxed) == 0 { STAYS.store(GetTickCount64(), Relaxed) }
            }
            if let Some((_, b)) = l.iter().find(|x| inside(&x.0, &p)) {
                // a window may lie over the taskbar: then the click is not for the button
                if wp as u32 == WM_LBUTTONDOWN && inside(b, &p) && on_taskbar(p) { HELD.store(true, Relaxed); return 1; }
                let now = GetTickCount64();
                if now - NEAR.load(Relaxed) > 250 { NEAR.store(now, Relaxed); if let Ok(mut a) = ASK.0.try_lock() { *a = true; ASK.1.notify_one() } }
            }
        }
    }
    CallNextHookEx(null_mut(), n, wp, lp)
}
unsafe fn on_taskbar(p: POINT) -> bool {
    let h = GetAncestor(WindowFromPoint(p), GA_ROOT);
    let mut b = [0u16; 40];
    let n = GetClassNameW(h, b.as_mut_ptr(), 40);
    matches!(String::from_utf16_lossy(&b[..n.max(0) as usize]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}
/// Where the Windows button is: asked when the mouse comes near, as the icons move when a program opens.
unsafe fn find_buttons(me: u64) {
    windows_sys::Win32::System::Com::CoInitializeEx(null(), 0);
    let (mut u, mut c) = (null_mut(), null_mut());
    if windows_sys::Win32::System::Com::CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u) < 0 { return; }
    let u = Com(u);
    #[repr(C)] struct Variant { kind: u64, v: *const u16, more: u64 }
    let id = Variant { kind: 8, v: SysAllocString(wide("StartButton").as_ptr()), more: 0 };
    if vc!(u.0, 23, (i32, *const Variant, *mut Ptr) -> i32; 30011, &id, &mut c) < 0 { return; }
    let c = Com(c);
    loop {
        if FINDER.load(Relaxed) != me { return; }
        FOUND_AT.store(GetTickCount64(), Relaxed);
        if MOUSE.load(Relaxed) && !in_game() {
            let mut l = vec![];
            let mut bars = vec![crate::guest::tray()];
            bars.extend(crate::guest::trays2());
            for h in bars {
                let (mut e, mut b, mut r, mut q): (Ptr, Ptr, RECT, RECT) = (null_mut(), null_mut(), zeroed(), zeroed());
                if h.is_null() || vc!(u.0, 6, (HWND, *mut Ptr) -> i32; h, &mut e) < 0 || e.is_null() { continue; }
                let e = Com(e);
                if vc!(e.0, 5, (i32, Ptr, *mut Ptr) -> i32; 4, c.0, &mut b) < 0 || b.is_null() { // a menu of the taskbar is open: the button is where it was
                    GetWindowRect(h, &mut r);
                    let old = BUTTONS.lock().unwrap().iter().find(|x| (x.0.left, x.0.top, x.0.right, x.0.bottom) == (r.left, r.top, r.right, r.bottom)).copied();
                    l.extend(old);
                    continue;
                }
                let b = Com(b);
                if vc!(b.0, 43, (*mut RECT) -> i32; &mut q) >= 0 && q.right > q.left { GetWindowRect(h, &mut r); l.push((r, q)) }
            }
            if FINDER.load(Relaxed) != me { return; }
            if !l.is_empty() { *BUTTONS.lock().unwrap() = l; }
        }
        let a = ASK.0.lock().unwrap();
        let (mut a, _) = ASK.1.wait_timeout_while(a, std::time::Duration::from_secs(4), |a| !*a).unwrap();
        *a = false;
    }
}
/// Which finder counts, and when it last came round: one that hangs in Windows is left behind for a new one
static FINDER: AtomicU64 = AtomicU64::new(0);
static FOUND_AT: AtomicU64 = AtomicU64::new(0);
fn new_finder() {
    let me = FINDER.fetch_add(1, Relaxed) + 1;
    FOUND_AT.store(unsafe { GetTickCount64() }, Relaxed);
    std::thread::spawn(move || unsafe { find_buttons(me) });
}
/// The click on the button too, or only the key
pub fn with_mouse(on: bool) {
    static RUNS: AtomicBool = AtomicBool::new(false);
    MOUSE.store(on, Relaxed);
    if on && !RUNS.swap(true, Relaxed) { new_finder(); }
}

/// Listens to the key on a thread of its own, so nothing we draw can ever slow your keys down.
pub unsafe fn listen(panel: HWND, on: bool) {
    PANEL.store(panel as u64, Relaxed);
    let t = THREAD.load(Relaxed);
    if on == (t != 0) { return; }
    if !on { THREAD.store(0, Relaxed); PostThreadMessageW(t, WM_QUIT, 0, 0); return; }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(GetCurrentThreadId());
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST); // also while the PC is busy starting
        WIN_KEY.lock().unwrap().down = false;
        let (mut h, mut fresh) = (SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(null()), 0), GetTickCount64());
        let mut m: MSG = zeroed();
        // the mouse only while it is not in a full-screen game: there nothing of ours listens to it
        let (tick, mut again, mut pend) = (SetTimer(null_mut(), 0, 100, None), 0, 0);
        for (i, k) in [0x5B, 0x5C].into_iter().enumerate() { RegisterHotKey(null_mut(), HOT + i as i32, MOD_WIN | MOD_NOREPEAT, k); }
        let (mut ms, mut since, mut taken): (HHOOK, u64, u32) = (null_mut(), 0, 0);
        loop {
            let (want, now) = (MOUSE.load(Relaxed) && !in_game(), GetTickCount64());
            // Windows drops a listener without a word when the PC was once too busy: a fresh one now and then
            // the same for the key, while nothing is held; the new one is there before the old one goes
            if now - fresh > 15_000 && !held() && FROM.load(Relaxed) == 0 && PEND.load(Relaxed) == 0 && !holding() {
                fresh = now;
                let n = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(null()), 0);
                if !n.is_null() { if !h.is_null() { UnhookWindowsHookEx(h); } h = n; { let mut k = WIN_KEY.lock().unwrap(); (k.down, k.kept) = (false, false) } }
            }
            if want && !ms.is_null() && now - since > 15_000 && !HELD.load(Relaxed) { UnhookWindowsHookEx(ms); ms = null_mut() }
            if want && ms.is_null() { since = now }
            if want && now > FOUND_AT.load(Relaxed) + 12_000 { new_finder() }
            if want && ms.is_null() { ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), GetModuleHandleW(null()), 0) }
            if !want && !ms.is_null() { UnhookWindowsHookEx(ms); ms = null_mut() }
            if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 { break; }
            if PEND.load(Relaxed) != 0 && pend == 0 { pend = SetTimer(null_mut(), 0, 10, None) }
            if pend != 0 { look_again(GetTickCount64()); if PEND.load(Relaxed) == 0 { KillTimer(null_mut(), pend); pend = 0 } }
            if m.message == WM_HOTKEY && m.wParam as i32 != MASK && same_press(m.time, DOWN_AT.load(Relaxed)) {} // seen already, and perhaps over
            else if m.message == WM_HOTKEY && m.wParam as i32 != MASK { pressed_unseen(); taken = 0; if TRIES.load(Relaxed) > 0 && again == 0 { again = SetTimer(null_mut(), 0, 10, None) } }
            else if m.message == WM_HOTKEY || (m.message == WM_TIMER && again != 0 && m.wParam == again) { try_again(); taken = 0 }
            if again != 0 && TRIES.load(Relaxed) == 0 { KillTimer(null_mut(), again); again = 0 }
            if m.message == WM_TIMER && m.wParam == tick && STAYS.load(Relaxed) > 1 && now > STAYS.load(Relaxed) + 400 {
                let mut p: POINT = zeroed();
                GetCursorPos(&mut p);
                let ok = GetAsyncKeyState(VK_LBUTTON as i32) < 0 && on_taskbar(p);
                STAYS.store(ok as u64, Relaxed);
                if ok { PostMessageW(PANEL.load(Relaxed) as HWND, KEY, CARRY, 0); }
            }
            // every tenth of a second; the menu gets three of them to come up after the key
            if m.message == WM_TIMER && m.wParam == tick && FROM.load(Relaxed) != 0 { taken = if held() { 0 } else { taken + 1 }; if taken > 3 { hand_back() } }
        }
        for i in 0..3 { UnregisterHotKey(null_mut(), HOT + i); }
        if !ms.is_null() { UnhookWindowsHookEx(ms); }
        if !h.is_null() { UnhookWindowsHookEx(h); }
    });
    THREAD.store(rx.recv().unwrap_or(0), Relaxed);
}

// ---------------------------------------------------------------- the menu
/// What is pinned in Windows' own start menu
static PINS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
#[derive(Clone, PartialEq, Debug)]
enum It { Size(bool, bool), Pin(usize), Prog(usize), Found(usize), Settings, Files, Windows, Power, Tasks, Off(usize), Add, Line(usize), Bin }
/// What the power button offers: name, sign, what it does
const OFF: [(&str, char, &str); 5] = [("LOCK", '\u{E72E}', "Everything stays open, your password opens it again"), ("SIGN OUT", '\u{F3B1}', "Closes your programs and leaves your account"), ("SLEEP", '\u{E708}', "Everything stays open and the PC rests"), ("RESTART", '\u{E777}', "Closes everything and starts Windows again"), ("SHUT DOWN", '\u{E7E8}', "Closes everything and turns the PC off")];
#[derive(Clone)]
enum What { App(App), Prog(String, String) }
impl What { fn name(&self) -> &str { match self { What::App(a) => &a.name, What::Prog(n, _) => n } } }
static PROGS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);

/// What a right click offers
#[derive(Clone, PartialEq, Debug)]
enum Offer { Open, Admin(String), Put, Out, Folder(PathBuf), Page(String), Remove }
impl Offer {
    fn sign(&self) -> char { match self { Offer::Open => '\u{E768}', Offer::Admin(_) => '\u{E7EF}', Offer::Put => '\u{E718}', Offer::Out => '\u{E77A}', Offer::Folder(_) => '\u{E838}', Offer::Page(_) => '\u{E946}', Offer::Remove => '\u{E74D}' } }
}
/// The panel a right click opens: what it is about, what it offers, the line you are on
struct Side { what: What, id: String, kind: &'static str, l: Vec<(&'static str, Offer)>, on: Option<usize> }
const SIDE: f32 = 292.0;
fn side_box(w: f32, h: f32) -> Rect { rect(w - SIDE - 12.0, TOP, SIDE, h - FOOT - TOP - 8.0) }
/// Line i, inside the panel
fn side_line(i: usize) -> Rect { rect(12.0, 172.0 + i as f32 * 46.0, SIDE - 24.0, 42.0) }
/// id = what opens it, file = the program behind it (a Store app has none: Windows runs those only one way)
fn offers(id: &str, file: Option<PathBuf>) -> Vec<(&'static str, Offer)> {
    let mut l = vec![("Open", Offer::Open)];
    if crate::find::sign(id).is_some() { return l; } // of Windows itself: nothing to remove
    let ends = |p: &Path, l: &[&str]| p.extension().is_some_and(|e| l.iter().any(|x| e.eq_ignore_ascii_case(x)));
    let own = !id.starts_with("shell:"); // a shortcut may carry its own start options, so it is the shortcut that is run
    if let Some(f) = &file {
        let runs = ends(f, &["exe", "bat", "cmd", "msc"]);
        if runs { l.push(("Run as administrator", Offer::Admin(if own { id.into() } else { f.to_string_lossy().into_owned() }))) }
        l.push(("Open file location", Offer::Folder(f.clone())));
        l.push(("Properties", Offer::Page(f.to_string_lossy().into_owned())));
    } else if own { l.push(("Open file location", Offer::Folder(id.into()))) }
    // a folder or a document of yours is nothing to uninstall
    if !own || file.as_ref().is_none_or(|f| !f.is_dir() && ends(f, &["exe", "bat", "cmd", "msc", "url"])) { l.push(("Uninstall...", Offer::Remove)) }
    l
}

// What you put into the menu yourself, and what you took out of it. A file on this PC: "+ name id" or "- name"
#[derive(Default, PartialEq, Debug)]
struct Mine { l: Vec<(String, String)>, out: Vec<String> }
static MINE: Mutex<Mine> = Mutex::new(Mine { l: vec![], out: vec![] });
impl Mine {
    fn read(t: &str) -> Mine {
        let mut m = Mine::default();
        for x in t.lines() { match x.split('\t').collect::<Vec<_>>()[..] { ["+", n, id] => m.l.push((n.into(), id.into())), ["-", n] => m.out.push(n.into()), _ => {} } }
        m
    }
    fn write(&self) -> String { self.l.iter().map(|x| format!("+\t{}\t{}", x.0, x.1)).chain(self.out.iter().map(|x| format!("-\t{x}"))).collect::<Vec<_>>().join("\n") }
    fn save(&self, dir: &Path) { crate::store::write(&dir.join("start-mine.txt"), &self.write()); }
}
fn same(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }
/// Its name in the menu: a document keeps its ending, a program or a folder needs none
fn name_of(p: &Path) -> String {
    let plain = !p.is_dir() && p.extension().is_some_and(|e| ["exe", "lnk", "url", "bat", "cmd"].iter().any(|x| e.eq_ignore_ascii_case(x)));
    (if plain { p.file_stem() } else { p.file_name() }).map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}
/// A shortcut is copied, so it stays in the menu when you clean your desktop. Anything else stays where it is
fn keep_link(dir: &Path, p: &Path) -> PathBuf {
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url")) || p.starts_with(dir) { return p.into(); }
    let (d, n) = (dir.join("Shortcuts").join("Start"), p.file_name().unwrap_or_default());
    let _ = fs::create_dir_all(&d);
    let to = (0..).map(|i| if i == 0 { d.join(n) } else { d.join(format!("{i} {}", n.to_string_lossy())) }).find(|x| !x.exists()).unwrap();
    if fs::copy(p, &to).is_ok() { to } else { p.into() }
}

pub struct Start {
    pub h: HWND, _target: Com, root: Visual, bg: Visual, scene: Scene, body: Visual, glow: Visual,
    k: f32, z: f32, w: f32, ht: f32, pub on: bool, pub rise: Glide, mv: u8, at: (i32, i32, i32, i32), time: f64, hidden_at: std::time::Instant,
    shown_at: std::time::Instant, rival: HWND, lift: Option<Lift>, // when it opened, who had the keyboard when the first moment was over
    pins: Vec<What>, car: usize, caret: Visual, blink: bool, progs: Vec<(String, String)>, found: Vec<What>, text: String, pick: usize, items: Vec<(Rect, It)>, hit: Option<It>,
    scroll: [f32; 2], most: [f32; 2], pics: HashMap<String, Com>, tracking: bool,
    page: Visual, pow: Glide, // the power page over everything
    card: Visual, slide: Glide, side: Option<Side>, // what a right click opens
    carried: bool, wait: u32, // files are over it; you may be on the way with some: it stays until you let go
}
fn off_box(i: usize, w: f32, h: f32) -> Rect { let c = ((w - 40.0) / 5.0).min(140.0); rect((w - c * 5.0) / 2.0 + i as f32 * c + 5.0, h / 2.0 - 70.0, c - 10.0, 140.0) }
const LEFT: f32 = 270.0;
const FOOT: f32 = 54.0;
const MK_CTRL: usize = 8; // in the message of the wheel
/// How big the list of all programs and what is found is: 1 = as it was made
fn list_z(s: &Store) -> f32 { (s.num("st_list", 100.0) / 100.0).clamp(0.7, 2.0) }
/// How wide the list of all programs is: bigger names need more room
fn left(s: &Store) -> f32 { LEFT + ((list_z(s) - 1.0) * 110.0).clamp(0.0, 90.0) }
fn per_line(side: f32, icon: f32) -> usize { (((side - 30.0) / icon) as usize).max(1) }
/// One step bigger or smaller: one icon less or more in a line
fn step_icon(side: f32, icon: f32, up: bool) -> f32 {
    let n = per_line(side, icon);
    let n = if up { n.saturating_sub(1).max(3) } else { (n + 1).min(10) };
    ((side - 30.0) / n as f32).floor().clamp(56.0, 200.0)
}
const TOP: f32 = 66.0;

fn pic_file(dir: &Path, id: &str) -> PathBuf { let mut h = DefaultHasher::new(); (id, 96).hash(&mut h); dir.join(r"Icons\Start").join(format!("{:016x}.png", h.finish())) }
/// Windows writes its pins out when asked; asked again only when you changed them.
fn read_pins(dir: &Path, progs: &[(String, String)]) -> Vec<(String, String)> {
    let f = dir.join("windows-pins.json");
    let own = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join(r"Packages\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\LocalState\start2.bin");
    let age = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    if age(&f).is_none() || age(&own) > age(&f) { updates::quiet("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", &format!("Export-StartLayout -Path '{}'", f.to_string_lossy().replace('\'', "''"))]); }
    pins(&fs::read_to_string(&f).unwrap_or_default(), progs)
}
fn pins(t: &str, progs: &[(String, String)]) -> Vec<(String, String)> {
    json(t).get("pinnedList").arr().iter().filter_map(|p| {
        let link = p.get("desktopAppLink").str();
        if !link.is_empty() {
            let mut s = link.to_string();
            for k in ["APPDATA", "ALLUSERSPROFILE", "USERPROFILE", "PUBLIC", "SystemRoot"] { s = s.replace(&format!("%{k}%"), &std::env::var(k).unwrap_or_default()) }
            let name = Path::new(&s).file_stem()?.to_string_lossy().trim_end_matches(" (Administrator)").trim_end_matches(" (IMM)").to_string();
            return Path::new(&s).exists().then_some((name, s));
        }
        let id = [p.get("packagedAppId").str(), p.get("desktopAppId").str()].into_iter().find(|x| !x.is_empty())?;
        let id = format!("shell:AppsFolder\\{id}");
        progs.iter().find(|x| x.1.eq_ignore_ascii_case(&id)).cloned()
    }).collect()
}
/// Reads the programs of Windows again and their icons, on a thread.
fn read_programs(dir: &Path, wait: u64) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Relaxed) { return; }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || unsafe {
        std::thread::sleep(std::time::Duration::from_millis(wait)); // the menu first
        windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
        crate::find::read();
        let l = shell::programs();
        let pins = read_pins(&dir, &l);
        let new = *PROGS.lock().unwrap() != l || *PINS.lock().unwrap() != pins;
        if new {
            *PROGS.lock().unwrap() = l.clone();
            *PINS.lock().unwrap() = pins.clone();
            let _ = fs::write(dir.join("start-programs.txt"), l.iter().map(|x| format!("{}\t{}", x.0, x.1)).collect::<Vec<_>>().join("\n"));
            updates::tell(10);
        }
        let _ = fs::create_dir_all(dir.join(r"Icons\Start"));
        let mut new = 0;
        let mine = MINE.lock().unwrap().l.clone();
        for (_, id) in pins.iter().chain(&l).chain(mine.iter().filter(|x| !x.1.starts_with("app:") && crate::find::sign(&x.1).is_none())) { let to = pic_file(&dir, id); if !to.exists() && shell::save_small(Path::new(id), &to) { new += 1 } }
        if new > 0 { updates::tell(10) }
        BUSY.store(false, Relaxed);
    });
}
/// As it was the last time: there at once, also while Windows is still starting
fn remembered(dir: &Path) -> bool {
    let l: Vec<(String, String)> = fs::read_to_string(dir.join("start-programs.txt")).unwrap_or_default().lines().filter_map(|x| x.split_once('\t')).map(|x| (x.0.into(), x.1.into())).collect();
    if l.is_empty() || !PROGS.lock().unwrap().is_empty() { return false; }
    *PINS.lock().unwrap() = pins(&fs::read_to_string(dir.join("windows-pins.json")).unwrap_or_default(), &l);
    *PROGS.lock().unwrap() = l;
    true
}

const SETTLE: u128 = 700; // ms
unsafe fn pressed() -> bool { [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(*k as i32) < 0) }
/// The keyboard goes to this window
pub unsafe fn grab(h: HWND) {
    if crate::tune::test().is_some() && std::env::var("DUSKAYDE_NOGRAB").is_ok() { return; }
    let f = GetForegroundWindow();
    if f != h && (SetForegroundWindow(h) == 0 || GetForegroundWindow() != h) && !f.is_null() && IsHungAppWindow(f) == 0 { // Windows gives the keyboard only to who has it: join that one for a moment
        let (other, me) = (GetWindowThreadProcessId(f, null_mut()), GetCurrentThreadId());
        if other != me && !(crate::tune::test().is_some() && std::env::var("DUSKAYDE_NOATTACH").is_ok()) && AttachThreadInput(me, other, 1) != 0 {
            SetForegroundWindow(h);
            AttachThreadInput(me, other, 0);
        }
    }
    SetFocus(h);
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if crate::P.is_null() { return DefWindowProcW(h, m, wp, lp); }
    let p = &mut *crate::P;
    let Some(s) = p.start.as_mut().filter(|s| s.h == h) else { return DefWindowProcW(h, m, wp, lp) };
    let q = s.k * s.z;
    let (x, y) = ((lp & 0xffff) as i16 as f32 / q, (lp >> 16 & 0xffff) as i16 as f32 / q);
    match m {
        // Right after it opens, Windows or another program may still pull the keyboard away: that is not you leaving. Timer 3 takes it back.
        // a press on the desktop or in a folder may be a file you bring here
        WM_ACTIVATE if wp & 0xffff == 0 && s.on && s.wait == 0 && p.s.on("st_add") && on_files() => { s.wait = 1; SetTimer(h, 6, 40, None); }
        WM_ACTIVATE => if wp & 0xffff == 0 && s.on && s.wait == 0 && (s.shown_at.elapsed().as_millis() > SETTLE || pressed()) { p.start_show(false) },
        WM_MOUSEMOVE => {
            if !s.tracking { s.tracking = true; TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
            let it = s.at(x, y);
            if let Some(d) = &mut s.side { let on = match it { Some(It::Line(i)) => Some(i), _ => None }; if on != d.on { d.on = on; s.draw_side(&p.g, p.tt[MENU]) } }
            else if it != s.hit { s.hit = it; if s.asks() { s.draw_page(&p.g, p.tt[MENU]) } else { s.light(&p.g, p.tt[MENU]) } }
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => { s.tracking = false; s.hit = None; if s.asks() { s.draw_page(&p.g, p.tt[MENU]) } else { s.light(&p.g, p.tt[MENU]) } }
        WM_LBUTTONUP if s.asks() => match s.at(x, y) { Some(it) => p.start_go(it), None => p.start_page(false) }, // beside the buttons: back
        WM_KEYDOWN if s.asks() => match wp as u16 {
            VK_ESCAPE | VK_BACK => p.start_page(false),
            VK_LEFT | VK_RIGHT | VK_TAB => {
                let n = OFF.len();
                s.hit = Some(It::Off(match (&s.hit, wp as u16 == VK_LEFT) { (Some(It::Off(i)), false) => (i + 1) % n, (Some(It::Off(i)), true) => (i + n - 1) % n, (_, false) => 0, _ => n - 1 }));
                s.draw_page(&p.g, p.tt[MENU]);
            }
            VK_RETURN if lp >> 30 & 1 == 0 => if let Some(it @ It::Off(_)) = s.hit.clone() { p.start_go(it) },
            _ => {}
        },
        WM_CHAR | WM_MOUSEWHEEL if s.asks() => {}
        // the panel is open: its lines, everything beside it closes it
        WM_LBUTTONDOWN if s.side.is_some() => {}
        WM_LBUTTONUP if s.side.is_some() => match s.at(x, y) { Some(It::Line(i)) => p.start_line(i), _ => if !s.on_side(x, y) { p.start_side(None) } },
        WM_MOUSEWHEEL if s.side.is_some() => {}
        WM_KEYDOWN if s.side.is_some() && matches!(wp as u16, VK_ESCAPE | VK_LEFT | VK_UP | VK_DOWN | VK_TAB | VK_RETURN) => {
            let Some(d) = &mut s.side else { return 0 };
            let n = d.l.len();
            match wp as u16 {
                VK_RETURN => if let (Some(i), 0) = (d.on, lp >> 30 & 1) { p.start_line(i) },
                VK_ESCAPE | VK_LEFT => p.start_side(None),
                k => { d.on = Some(match (d.on, k == VK_UP) { (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n, (None, false) => 0, _ => n - 1 }); s.draw_side(&p.g, p.tt[MENU]) }
            }
        }
        WM_CHAR if s.side.is_some() && matches!(wp, 13 | 27 | 9) => {}
        m if m == WM_APP + 9 && p.testing => { p.start_drag(if wp == 1 { crate::pocket::Over::Come } else { crate::pocket::Over::Go }); }
        WM_DROPFILES => { let l = shell::dropped(wp as _); p.start_files(l) } // a test drops like this
        WM_LBUTTONDOWN if !s.asks() && in_search(s.w, x, y) => { // the cursor goes where you click
            SetFocus(h);
            let n = s.text.chars().count();
            s.car = (0..=n).min_by_key(|i| ((s.caret_x(&p.g, *i) - x).abs() * 10.0) as i32).unwrap_or(n);
            s.draw_caret(&p.g, p.tt[MENU], true);
            SetTimer(h, 2, 530, None);
        }
        WM_LBUTTONUP => { if let Some(it) = s.at(x, y) { p.start_go(it) } }
        WM_RBUTTONUP if !s.asks() => if s.side.is_none() || !s.on_side(x, y) { match (s.under(x, y), p.s.on("st_right")) { (Some(it), true) => p.start_right(it), _ => p.start_side(None) } },
        WM_KEYDOWN if wp as u16 == VK_APPS && !s.found.is_empty() && p.s.on("st_right") => { let i = s.pick; p.start_right(It::Found(i)) } // the menu key: the same without a mouse
        WM_MOUSEWHEEL => {
            let mut pt = POINT { x: (lp & 0xffff) as i16 as i32, y: (lp >> 16 & 0xffff) as i16 as i32 };
            ScreenToClient(h, &mut pt);
            let c = (s.text.is_empty() && p.s.on("st_all") && pt.x as f32 / q > s.w - left(&p.s)) as usize;
            if wp & MK_CTRL != 0 && p.s.on("st_zoom") { let (list, up) = (c == 1 || !s.text.is_empty(), (wp >> 16) as i16 > 0); p.start_zoom(list, up); return 0; }
            s.scroll[c] = (s.scroll[c] - (wp >> 16) as i16 as f32 / 120.0 * 90.0).clamp(0.0, s.most[c]);
            p.start_draw();
        }
        WM_KEYDOWN => match wp as u16 {
            VK_ESCAPE => if s.text.is_empty() { p.start_show(false) } else { s.text.clear(); s.car = 0; p.start_find() },
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END => {
                let n = s.text.chars().count();
                let on = (wp as u16 == VK_RIGHT) != rtl(&s.text);
                s.car = match wp as u16 { VK_HOME => 0, VK_END => n, _ if on => (s.car + 1).min(n), _ => s.car.saturating_sub(1) };
                s.draw_caret(&p.g, p.tt[MENU], true);
            }
            VK_DELETE => if s.car < s.text.chars().count() { let i = s.byte(s.car); s.text.remove(i); p.start_find() },
            VK_RETURN => if !s.found.is_empty() { let i = s.pick; p.start_go(It::Found(i)) },
            VK_DOWN | VK_UP if !s.found.is_empty() => {
                let n = s.found.len();
                s.pick = if wp as u16 == VK_DOWN { (s.pick + 1) % n } else { (s.pick + n - 1) % n };
                p.start_draw();
            }
            _ => {}
        },
        WM_CHAR => {
            match char::from_u32(wp as u32) {
                Some('\u{8}') => { if s.car == 0 { return 0; } s.car -= 1; let i = s.byte(s.car); s.text.remove(i); }
                Some('\u{7f}') => { s.text.clear(); s.car = 0 } // Ctrl + Backspace
                Some(c) if !c.is_control() && s.text.chars().count() < 50 => { let i = s.byte(s.car); s.text.insert(i, c); s.car += 1 }
                _ => return 0,
            }
            p.start_find();
        }
        WM_SETCURSOR if lp & 0xffff == HTCLIENT as isize => {
            let mut pt: POINT = zeroed();
            GetCursorPos(&mut pt);
            ScreenToClient(h, &mut pt);
            SetCursor(LoadCursorW(null_mut(), if in_search(s.w, pt.x as f32 / q, pt.y as f32 / q) { IDC_IBEAM } else { IDC_ARROW }));
            return 1;
        }
        WM_TIMER if wp == 5 => p.start_lift(),
        WM_TIMER if wp == 3 => p.start_settle(),
        WM_TIMER if wp == 6 => p.start_wait(),
        WM_TIMER if wp == 2 => { let on = !s.blink; s.draw_caret(&p.g, p.tt[MENU], on) }
        WM_TIMER => { s.time += 0.033 * p.s.num("scene_speed", 100.0) as f64 / 100.0; s.scene.mend(); s.scene.step(&p.g, s.time); p.g.commit() }
        WM_CLOSE => p.start_show(false),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

/// The apps you want to see, Windows' pins first; none of them twice
fn shown(s: &Store) -> Vec<What> {
    let mut l: Vec<What> = vec![];
    let k = s.text("st_pins");
    if matches!(k, "" | "All" | "Win") { l.extend(PINS.lock().unwrap().iter().cloned().map(|x| What::Prog(x.0, x.1))) }
    let m = MINE.lock().unwrap();
    for (n, id) in &m.l {
        let app = id.strip_prefix("app:").and_then(|x| x.split_once('/')).map(|(v, f)| ["Games", "Apps", "Mods"].into_iter().find(|x| *x == v).and_then(|v| s.apps(v).into_iter().find(|a| a.file == f)));
        let w = match app { Some(None) => continue, Some(Some(a)) => What::App(a), None => What::Prog(n.clone(), id.clone()) };
        if !l.iter().any(|x| same(x.name(), n)) { l.push(w) }
    }
    let views: &[&'static str] = match k { "Win" => &[], "Games" => &["Games"], "Both" => &["Games", "Apps"], _ => &["Apps"] };
    for a in views.iter().flat_map(|v| s.apps(v)) { if !l.iter().any(|x| x.name().eq_ignore_ascii_case(&a.name)) { l.push(What::App(a)) } }
    l.retain(|x| !m.out.iter().any(|o| same(o, x.name())));
    l
}
/// The mouse is over the desktop or a folder
unsafe fn on_files() -> bool {
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    GetAsyncKeyState(VK_LBUTTON as i32) < 0 && matches!(class_of(GetAncestor(WindowFromPoint(p), GA_ROOT)).as_str(), "Progman" | "WorkerW" | "CabinetWClass")
}
fn rtl(t: &str) -> bool { t.chars().find(|c| c.is_alphabetic()).is_some_and(|c| ('\u{590}'..'\u{900}').contains(&c)) }
fn in_search(w: f32, x: f32, y: f32) -> bool { x > 18.0 && x < w - 18.0 && y > 12.0 && y < 60.0 }

impl Start {
    fn byte(&self, i: usize) -> usize { self.text.char_indices().nth(i).map_or(self.text.len(), |x| x.0) }
    /// Where the line you write at stands before letter i
    unsafe fn caret_x(&self, g: &Gfx, i: usize) -> f32 {
        // a space at the end has no width of its own: measured with a sign after it
        let wide = |t: &str| g.width(&format!("{t}."), 15.0, false) - g.width(".", 15.0, false);
        let a = wide(&self.text[..self.byte(i)]);
        64.0 + if rtl(&self.text) { wide(&self.text) - a } else { a }
    }
    unsafe fn draw_caret(&mut self, g: &Gfx, t: crate::store::Theme, on: bool) {
        self.blink = on;
        if self.on { SetTimer(self.h, 2, 530, None); } // a full beat after every letter
        let q = self.k * self.z;
        if on { g.paint(&self.caret, 2.0, 22.0, q, |p| p.fill(rect(0.0, 0.0, 2.0, 22.0), 1.0, t.red)); self.caret.at((self.caret_x(g, self.car) * q).round(), (25.0 * q).round()) } else { self.caret.at(-9000.0, 0.0) }
        g.commit();
    }
    pub fn still(&self) -> bool { self.rise.still() && self.pow.still() && self.slide.still() }
    /// The power page is open
    fn asks(&self) -> bool { self.pow.to > 0.0 }
    unsafe fn draw_page(&self, g: &Gfx, t: crate::store::Theme) {
        let (w, h) = (self.w, self.ht);
        g.paint(&self.page, w, h, self.k * self.z, |p| {
            p.fill(rect(0.0, 0.0, w, h), 0.0, t.bg.a(0.975));
            p.gradient(rect(0.0, 0.0, w, h), 0.0, (0.0, 0.0), (0.0, h), &[(0.0, t.steel.a(0.05)), (0.5, t.red.a(0.10)), (1.0, t.steel.a(0.05))]);
            p.gradient(rect(0.0, 0.0, w, 2.5), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
            p.stroke(rect(0.0, 0.0, w, h), 18.0, WHITE.a(0.12), 1.0);
            p.text("POWER", rect(0.0, h / 2.0 - 146.0, w, 30.0), 22.0, true, t.text, Al::C);
            p.gradient(rect(w / 2.0 - 34.0, h / 2.0 - 110.0, 68.0, 2.5), 1.2, (w / 2.0 - 34.0, 0.0), (w / 2.0 + 34.0, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
            for (i, (name, sign, _)) in OFF.iter().enumerate() {
                let (r, on, end) = (off_box(i, w, h), self.hit == Some(It::Off(i)), i == OFF.len() - 1);
                let c = if end || on { t.red } else { t.steel };
                p.gradient(r, 16.0, (0.0, r.t), (0.0, r.b), &if on { [(0.0, t.red.a(0.22)), (1.0, t.red.a(0.50))] } else { [(0.0, WHITE.a(0.07)), (1.0, WHITE.a(0.03))] });
                p.stroke(r, 16.0, if on { t.red } else if end { t.red.a(0.55) } else { WHITE.a(0.12) }, if on { 1.6 } else { 1.0 });
                let m = (r.l + r.r) / 2.0;
                p.fill(rect(m - 29.0, r.t + 20.0, 58.0, 58.0), 29.0, c.a(if on { 1.0 } else { 0.18 }));
                p.icon(*sign, rect(m - 29.0, r.t + 20.0, 58.0, 58.0), 24.0, if on { ink(t.red) } else { c });
                p.text(name, rect(r.l, r.t + 92.0, r.r - r.l, 24.0), 13.5, true, t.text, Al::C);
            }
            p.text(match &self.hit { Some(It::Off(i)) => OFF[*i].2, _ => "Esc, or a click beside the buttons, goes back" }, rect(0.0, h / 2.0 + 92.0, w, 24.0), 14.0, false, t.dim, Al::C);
        });
        g.commit();
    }
    fn at(&self, x: f32, y: f32) -> Option<It> {
        if self.asks() { return (0..OFF.len()).find(|i| { let r = off_box(*i, self.w, self.ht); x >= r.l && x < r.r && y >= r.t && y < r.b }).map(It::Off); }
        if let Some(d) = &self.side {
            let b = side_box(self.w, self.ht);
            return (0..d.l.len()).find(|i| { let r = side_line(*i); x - b.l >= r.l && x - b.l < r.r && y - b.t >= r.t && y - b.t < r.b }).map(It::Line);
        }
        self.under(x, y)
    }
    fn under(&self, x: f32, y: f32) -> Option<It> { self.items.iter().find(|(r, _)| x >= r.l && x < r.r && y >= r.t && y < r.b).map(|x| x.1.clone()) }
    fn on_side(&self, x: f32, y: f32) -> bool { let r = side_box(self.w, self.ht); x >= r.l && x < r.r && y >= r.t && y < r.b }
    fn key_of(w: &What) -> String { match w { What::App(a) => format!("{}/{}", a.view, a.file), What::Prog(_, id) => id.clone() } }
    /// The panel of a right click: the picture and name of what it is about, and a line for everything it offers
    unsafe fn draw_side(&self, g: &Gfx, t: crate::store::Theme) {
        let Some(d) = &self.side else { return };
        let b = side_box(self.w, self.ht);
        let (w, h) = (b.r - b.l, b.b - b.t);
        g.paint(&self.card, w, h, self.k * self.z, |p| {
            let r = rect(0.0, 0.0, w, h);
            p.fill(r, 16.0, t.bg.a(0.985));
            p.gradient(r, 16.0, (0.0, 0.0), (0.0, h), &[(0.0, t.red.a(0.20)), (0.36, t.steel.a(0.06)), (1.0, t.steel.a(0.03))]);
            p.edge(r, 16.0, (0.0, 0.0), (w, h), &[(0.0, t.red.a(0.95)), (1.0, t.steel.a(0.75))], 1.3);
            let m = w / 2.0;
            p.fill(rect(m - 42.0, 18.0, 84.0, 84.0), 20.0, WHITE.a(0.05));
            match self.pics.get(&Self::key_of(&d.what)) {
                Some(i) => p.image(i, rect(m - 30.0, 30.0, 60.0, 60.0), 1.0),
                None if crate::find::sign(&d.id).is_some() => p.icon(crate::find::sign(&d.id).unwrap(), rect(m - 42.0, 18.0, 84.0, 84.0), 36.0, t.text),
                None => p.text(&d.what.name().chars().take(1).collect::<String>(), rect(m - 42.0, 18.0, 84.0, 84.0), 34.0, true, t.text, Al::C),
            }
            p.text(d.what.name(), rect(16.0, 108.0, w - 32.0, 26.0), 16.5, true, t.text, Al::C);
            p.text(d.kind, rect(16.0, 132.0, w - 32.0, 18.0), 11.0, true, t.dim, Al::C);
            p.gradient(rect(m - 34.0, 157.0, 68.0, 2.5), 1.2, (m - 34.0, 0.0), (m + 34.0, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
            for (i, (n, o)) in d.l.iter().enumerate() {
                let (r, on) = (side_line(i), d.on == Some(i));
                let c = if on || matches!(o, Offer::Remove | Offer::Out) { t.red } else { t.steel };
                p.gradient(r, 11.0, (r.l, 0.0), (r.r, 0.0), &if on { [(0.0, t.red.a(0.42)), (1.0, t.red.a(0.12))] } else { [(0.0, WHITE.a(0.07)), (1.0, WHITE.a(0.03))] });
                p.stroke(r, 11.0, if on { t.red } else { WHITE.a(0.09) }, 1.0);
                let s = rect(r.l + 6.0, r.t + 6.0, 30.0, 30.0);
                p.fill(s, 9.0, c.a(if on { 1.0 } else { 0.18 }));
                p.icon(o.sign(), s, 14.0, if on { ink(t.red) } else { c });
                p.text(&n.to_uppercase(), rect(r.l + 48.0, r.t, r.r - r.l - 56.0, 42.0), 12.5, true, t.text, Al::L);
            }
            p.text("Esc, or a click beside it, closes this", rect(0.0, h - 28.0, w, 20.0), 11.0, false, t.dim, Al::C);
        });
        g.commit();
    }
    /// The light under the mouse
    unsafe fn light(&self, g: &Gfx, t: crate::store::Theme) {
        let Some((r, _)) = self.hit.as_ref().and_then(|h| self.items.iter().find(|x| x.1 == *h)) else { self.glow.at(-9000.0, 0.0); g.commit(); return };
        let (w, h, q) = (r.r - r.l, r.b - r.t, self.k * self.z);
        g.paint(&self.glow, w, h, q, |p| {
            p.gradient(rect(0.0, 0.0, w, h), 10.0, (0.0, 0.0), (0.0, h), &[(0.0, t.red.a(0.12)), (1.0, t.red.a(0.28))]);
            p.stroke(rect(0.0, 0.0, w, h), 10.0, t.red.a(0.7), 1.0);
        });
        self.glow.at(r.l * q, r.t * q);
        g.commit();
    }
    pub unsafe fn step(&mut self, dt: f32) {
        // the first frame already shows something, so it never feels late
        if self.mv == 3 { self.rise.v = self.rise.to } else { self.rise.step(dt, if self.on { 24.0 } else { 30.0 }) }
        if self.mv == 3 { self.pow.v = self.pow.to } else { self.pow.step(dt, 20.0) }
        let (o, q) = (self.pow.v, self.k * self.z);
        self.page.opacity(o);
        self.page.turn(1.06 - 0.06 * o, 0.0, self.w * q / 2.0, self.ht * q / 2.0);
        if o == 0.0 { self.page.at(-9000.0, 0.0) } else { self.page.at(0.0, 0.0) }
        if self.mv == 3 { self.slide.v = self.slide.to } else { self.slide.step(dt, 22.0) }
        let (o, b) = (self.slide.v, side_box(self.w, self.ht));
        self.card.opacity(o);
        if o == 0.0 { self.card.at(-9000.0, 0.0) } else { self.card.at(((b.l + (1.0 - o) * 60.0) * q).round(), (b.t * q).round()) }
        let e = self.rise.v;
        self.root.opacity(if self.on { (0.7 + e * 0.6).min(1.0) } else { e });
        let (w, h) = (self.at.2 as f32, self.at.3 as f32);
        self.root.at(0.0, if self.mv == 0 { (1.0 - e) * 26.0 * self.k } else { 0.0 });
        self.root.turn(if self.mv == 1 { 0.9 + 0.1 * e } else { 1.0 }, 0.0, w / 2.0, h);
        if !self.on && self.rise.still() {
            // the Windows key is down again already: its end must be seen by us, so the game gets the keyboard a moment later (hand_back)
            let keep = GetForegroundWindow() == self.h && WIN_KEY.lock().unwrap().down && held();
            if let Some(l) = self.lift.as_mut().filter(|l| l.owned) { // on its own again, and the game has the keyboard, not the taskbar
                (l.owned, l.n) = (false, 0);
                SetWindowLongPtrW(self.h, GWLP_HWNDPARENT, 0);
                if keep { FROM.store(l.game as u64, Relaxed) } else if GetForegroundWindow() == self.h { GAVE.store(GetTickCount64(), Relaxed); SetForegroundWindow(if desk_wanted() { crate::guest::desk() } else { l.game as HWND }); }
            }
            ShowWindow(self.h, SW_HIDE);
            if keep { SetForegroundWindow(self.h); } // hiding gives the keyboard to the next window
        }
    }
}

/// Our menu over a full-screen game. Windows keeps the taskbar under such a game whoever asks, but a window always comes with
/// the one it belongs to: while the menu is open it belongs to the taskbar.
struct Lift { bar: usize, game: usize, owned: bool, top: bool, there: bool, n: u32, asked: bool, back: u32 }
/// How evenly the menu came up or went away: the longest time without a new picture, and what took it. One line in the same small file
#[derive(Default)]
pub struct Pace { last: Option<std::time::Instant>, key: f32, n: u32, all: f32, worst: f32, over: u32, long: (u32, usize, f32) }
impl Pace {
    pub fn message(&mut self, m: &MSG, t: std::time::Instant) {
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        if m.message == KEY { self.key = ms } else if ms > self.long.2 { self.long = (m.message, m.wParam, ms) }
    }
    /// After every picture of ours
    pub unsafe fn frame(&mut self, p: &Panel) {
        let Some(s) = &p.start else { return };
        if self.last.is_none() { self.long = (0, 0, 0.0) } // what came before it does not count
        if let Some(l) = self.last {
            let ms = l.elapsed().as_secs_f32() * 1000.0;
            (self.n, self.all, self.worst) = (self.n + 1, self.all + ms, self.worst.max(ms));
            if ms > 14.0 { self.over += 1 }
        }
        self.last = Some(std::time::Instant::now());
        if !s.still() { return; }
        if self.n > 3 {
            say(&p.s.dir, &format!("{}: {} pictures in {:.0} ms, longest {:.1} ms, {} over 14 ms; key {:.1} ms; longest message {:#x} {} {:.1} ms{}", if s.on { "came up" } else { "went away" },
                self.n, self.all, self.worst, self.over, self.key, self.long.0, self.long.1, self.long.2, if s.lift.is_some() { "; over a game" } else { "" }));
        }
        *self = Pace::default();
    }
}
/// What happened when the menu opened over a game: a small file on this PC only, the last few hundred times
pub fn wrote(dir: &Path, t: &str) { say(dir, t) }
fn say(dir: &Path, t: &str) {
    let f = dir.join("start-log.txt");
    let mut all = std::fs::read_to_string(&f).unwrap_or_default();
    if all.len() > 60_000 { all = all.split_off(all.char_indices().find(|c| c.0 > 30_000).map_or(0, |c| c.0)) }
    let _ = std::fs::write(&f, format!("{all}{}  {t}\n", crate::shell::now()));
}
pub fn class_of(h: HWND) -> String { let mut b = [0u16; 60]; let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), 60) }.max(0) as usize; String::from_utf16_lossy(&b[..n]) }
/// Tells Windows' taskbar whether this window counts as full-screen. The question goes to the taskbar, the game never hears of it.
unsafe fn counts_as_full(game: HWND, yes: bool) -> bool {
    use windows_sys::core::GUID;
    const LIST: GUID = GUID::from_u128(0x56fdf344_fd6d_11d0_958a_006097c9a090);
    const LIST2: GUID = GUID::from_u128(0x602d4995_b13a_429b_a66e_1935e44f4317);
    let mut t = null_mut();
    if windows_sys::Win32::System::Com::CoCreateInstance(&LIST, null_mut(), 1, &LIST2, &mut t) < 0 { return false; }
    let t = Com(t);
    vc!(t.0, 3, () -> i32;) >= 0 && vc!(t.0, 8, (HWND, i32) -> i32; game, yes as i32) >= 0
}
/// The taskbar of the screen this window is on
unsafe fn bar_by(h: HWND) -> Option<HWND> {
    let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
    let first = crate::guest::tray();
    if !first.is_null() && MonitorFromWindow(first, MONITOR_DEFAULTTONEAREST) == m { return Some(first); }
    crate::guest::trays2().into_iter().find(|b| MonitorFromWindow(*b, MONITOR_DEFAULTTONEAREST) == m)
}
/// A full-screen window that covers the taskbar of the screen the mouse is on, whoever has the keyboard
unsafe fn covers() -> Option<HWND> {
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
    let mut h = GetTopWindow(null_mut());
    for _ in 0..2000 {
        if h.is_null() { return None; }
        if IsWindowVisible(h) != 0 && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == m {
            let mut b = [0u16; 40];
            let n = GetClassNameW(h, b.as_mut_ptr(), 40).max(0) as usize;
            if matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") { return None; } // seen first: nothing lies over it
            let clear = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & (WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP) != 0; // overlays
            if !clear && crate::game::about(h).is_some_and(|f| f.full) { return Some(h); }
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
    None
}
/// Whatever lies over the whole taskbar of the screen the mouse is on, also when it does not look like a full-screen game to us
unsafe fn hides_bar() -> Option<HWND> {
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    let bar = crate::guest::trays2().into_iter().chain([crate::guest::tray()]).find(|b| !b.is_null() && MonitorFromWindow(*b, MONITOR_DEFAULTTONEAREST) == MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST))?;
    let (mut b, mut r): (RECT, RECT) = (zeroed(), zeroed());
    GetWindowRect(bar, &mut b);
    if IsWindowVisible(bar) == 0 { return None; }
    let mut found = null_mut();
    for i in 1..4 {
        let h = GetAncestor(WindowFromPoint(POINT { x: b.left + (b.right - b.left) * i / 4, y: (b.top + b.bottom) / 2 }), GA_ROOT);
        if h.is_null() || h == bar || i > 1 && h != found { return None; }
        found = h;
    }
    GetWindowRect(found, &mut r);
    (r.left <= b.left && r.top <= b.top && r.right >= b.right && r.bottom >= b.bottom && crate::game::about(found).is_some()).then_some(found)
}
/// For the small file: how the taskbar and the game stand to each other
unsafe fn seen_bar(bar: HWND, game: HWND) -> String {
    use windows_sys::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
    let (mut b, mut g, mut a): (RECT, RECT, APPBARDATA) = (zeroed(), zeroed(), zeroed());
    GetWindowRect(bar, &mut b);
    GetWindowRect(game, &mut g);
    a.cbSize = size_of::<APPBARDATA>() as u32;
    let hides = crate::tune::test().is_none() && SHAppBarMessage(ABM_GETSTATE, &mut a) as u32 & ABS_AUTOHIDE != 0;
    let at = GetAncestor(WindowFromPoint(POINT { x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 }), GA_ROOT);
    let ex = |h: HWND| GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
    let r = |r: &RECT| [r.left, r.top, r.right, r.bottom];
    format!("taskbar {:?}{}{}{}, at its place {}; game {:?} style {:#x}{}{}", r(&b), if IsWindowVisible(bar) != 0 { "" } else { " HIDDEN" }, if hides { " hides by itself" } else { "" }, if ex(bar) { " topmost" } else { "" },
        if at == bar { "itself".into() } else { who(at) }, r(&g), GetWindowLongPtrW(game, GWL_STYLE) as u32, if IsZoomed(game) != 0 { " maximized" } else { "" }, if ex(game) { " topmost" } else { "" })
}
/// Does a lie over b?
pub unsafe fn over(a: HWND, b: HWND) -> bool {
    let (mut x, mut n) = (GetWindow(b, GW_HWNDPREV), 0);
    while !x.is_null() && n < 2000 { if x == a { return true; } x = GetWindow(x, GW_HWNDPREV); n += 1 }
    false
}
const STAY: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;

impl Panel {
    /// The menu is open over a full-screen game: is its taskbar there too? And after it: all as it was
    unsafe fn start_lift(&mut self) {
        let Some(s) = &mut self.start else { return };
        let Some(l) = &mut s.lift else { LIFTED.store(false, Relaxed); OVER_GAME.store(0, Relaxed); KillTimer(s.h, 5); return };
        let (bar, game) = (l.bar as HWND, l.game as HWND);
        let there = over(bar, game);
        let mut look = there != l.there;
        l.there = there;
        l.n += 1;
        if s.on {
            if matches!(l.n, 2 | 9) { say(&self.s.dir, &format!("  after {} ms: taskbar {}, keyboard {}", s.shown_at.elapsed().as_millis(), if there { "there" } else { "MISSING" }, if GetForegroundWindow() == s.h { "ours".to_string() } else { format!("NOT ours but {}", class_of(GetForegroundWindow())) })) }
            if l.n == 9 { say(&self.s.dir, &format!("  {}", seen_bar(bar, game))) }
            // the game kept the keyboard (one of an administrator may), so the taskbar did not come with the menu: ask for it
            if !there && l.n < 50 { l.asked = true; counts_as_full(game, false); SetWindowPos(bar, HWND_TOPMOST, 0, 0, 0, 0, STAY); }
            // a game that lies over everything: right under the taskbar until you are back in it
            if !there && l.n < 12 && GetWindowLongPtrW(game, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 { l.top = true; SetWindowPos(game, bar, 0, 0, 0, 0, STAY); }
        } else if !l.owned {
            if IsWindow(game) == 0 || IsIconic(game) != 0 { s.lift = None; look = true }
            else if crate::game::front().is_some_and(|f| f.hwnd == game) {
                l.back += 1;
                if there && l.asked && l.back < 15 { // Windows gets a moment to put it under the game by itself
                    if l.back > 2 { counts_as_full(game, true); SetWindowPos(bar, HWND_NOTOPMOST, 0, 0, 0, 0, STAY); SetWindowPos(bar, game, 0, 0, 0, 0, STAY); }
                } else {
                    if l.top { SetWindowPos(game, HWND_TOPMOST, 0, 0, 0, 0, STAY); }
                    s.lift = None;
                    look = true;
                }
            } else if !l.top && !l.asked && l.n > 30 { s.lift = None }
        }
        if s.lift.is_none() { LIFTED.store(false, Relaxed); OVER_GAME.store(0, Relaxed); KillTimer(s.h, 5); }
        if look { // its edge and logo with it, now and not half a second later
            let f = crate::game::front();
            if let Some(b) = &mut self.bar { b.step(f.as_ref()); }
            if let Some(l) = &mut self.logo { l.step(&self.g, f.as_ref()) }
        }
    }
    unsafe fn start_gone(&mut self) { WINDOW.store(0, Relaxed); if let Some(s) = self.start.take() { KillTimer(s.h, 1); if !self.testing { crate::pocket::takes(s.h, false, true) } DestroyWindow(s.h); } }
    /// Made again, in another language
    pub unsafe fn start_anew(&mut self) { if self.start.is_some() { self.start_gone(); self.start_menu() } }
    /// There or not, as the settings say
    pub unsafe fn start_menu(&mut self) {
        let on = self.s.on("st");
        let _ = DIR.set(self.s.dir.clone());
        with_mouse(on && self.s.on("st_mouse"));
        listen(self.h, on);
        if !on { self.start_gone(); return; }
        if self.start.is_some() { return; }
        let class = wide(if self.testing { "DuskaydeStartTest" } else { "DuskaydeStart" });
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(proc);
        (wc.hInstance, wc.lpszClassName, wc.hCursor) = (GetModuleHandleW(null()), class.as_ptr(), LoadCursorW(null_mut(), IDC_ARROW));
        RegisterClassW(&wc);
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class.as_ptr(), wide("Duskayde Start").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        WINDOW.store(h as u64, Relaxed);
        let g = &self.g;
        let (mut page, mut card) = (g.visual(), g.visual());
        g.fade(&mut page);
        g.fade(&mut card);
        if !self.testing { crate::pocket::takes(h, true, true) }
        *MINE.lock().unwrap() = Mine::read(&crate::store::text(&self.s.dir.join("start-mine.txt")));
        let (mut root, bg, scene, body, glow, caret) = (g.visual(), g.visual(), Scene::new(g, h), g.visual(), g.visual(), g.visual());
        g.fade(&mut root);
        for x in [&bg, &scene.root, &glow, &body, &caret, &card, &page] { root.add(x) }
        self.start = Some(Start { h, _target: g.attach(h, &root), root, bg, scene, body, glow, k: 1.0, z: 1.0, w: 0.0, ht: 0.0, on: false, rise: Glide::new(0.0), mv: 0, at: (0, 0, 0, 0), time: 0.0, hidden_at: std::time::Instant::now(), shown_at: std::time::Instant::now(), rival: null_mut(), lift: None,
            pins: vec![], car: 0, caret, blink: true, progs: vec![], found: vec![], text: String::new(), pick: 0, items: vec![], hit: None, scroll: [0.0; 2], most: [0.0; 2], pics: HashMap::new(), tracking: false, page, pow: Glide::new(0.0), card, slide: Glide::new(0.0), side: None, carried: false, wait: 0 });
        let had = remembered(&self.s.dir);
        self.start_ready(); // painted before you ask for it
        read_programs(&self.s.dir, if had { 6000 } else { 0 });
    }
    /// The Windows key
    pub unsafe fn start_key(&mut self) {
        let Some(s) = &self.start else { return };
        // the same key press already took the window away
        if !s.on && s.hidden_at.elapsed().as_millis() < 150 { return; }
        let on = !s.on;
        self.start_show(on);
        // closed by this very press: the next one counts, however soon it comes
        if let (false, Some(s)) = (on, &mut self.start) { s.hidden_at = s.hidden_at.checked_sub(std::time::Duration::from_secs(1)).unwrap_or(s.hidden_at) }
    }
    pub unsafe fn start_show(&mut self, on: bool) {
        let Some(s) = &mut self.start else { return };
        if s.on == on { return; }
        (s.on, s.rise.to) = (on, if on { 1.0 } else { 0.0 });
        self.last = std::time::Instant::now();
        if !on { s.hidden_at = self.last; (s.wait, s.carried) = (0, false); for i in [1, 2, 3, 6] { KillTimer(s.h, i); } self.play(Ev::Hide); return; }
        self.play(Ev::Show);
        let front = GetForegroundWindow();
        let game = my_game().map(|f| f.hwnd).or_else(|| covers()).or_else(|| hides_bar());
        if let Some(g) = game { say(&self.s.dir, &format!("open by {}, over {:?}, in front {:?}", if CLICKED.load(Relaxed) { "mouse" } else { "key" }, crate::game::about(g).map(|f| f.exe), class_of(front))) }
        { let mut n = NOTE.lock().unwrap(); if !n.is_empty() { say(&self.s.dir, &n); n.clear() } }
        self.start_ready();
        let Some(s) = &mut self.start else { return };
        if let Some(g) = game {
            // opened again before the last time was put back: what we changed then is still ours to undo
            let (top, asked) = s.lift.as_ref().filter(|l| l.game == g as usize).map_or((false, false), |l| (l.top, l.asked));
            s.lift = bar_by(g).map(|b| Lift { bar: b as usize, game: g as usize, owned: true, top, there: false, n: 0, asked, back: 0 });
            if s.lift.is_none() { say(&self.s.dir, "  no taskbar on this screen") }
            if let Some(l) = &s.lift { SetWindowLongPtrW(s.h, GWLP_HWNDPARENT, l.bar as isize); GAME.store(false, Relaxed) } // the taskbar is there now, and so is its button
        }
        (s.shown_at, s.rival) = (std::time::Instant::now(), null_mut());
        s.mv = if !self.s.on("motion") { 3 } else { match self.s.text("st_move") { "pop" => 1, "fade" => 2, "none" => 3, _ => 0 } };
        s.step(0.0);
        let (h1, (x, y, w, h)) = (s.h, s.at);
        self.g.commit();
        if self.start.as_ref().is_some_and(|s| s.wait > 0) { // you carry a file: the keyboard stays where the file comes from until you let go
            SetWindowPos(h1, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW | SWP_NOACTIVATE);
            SetTimer(h1, 6, 40, None);
        } else {
            SetWindowPos(h1, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW);
            grab(h1);
            SetTimer(h1, 3, 60, None);
        }
        SetTimer(h1, 2, 530, None);
        if let Some(g) = self.start.as_ref().and_then(|s| s.lift.as_ref()).map(|l| l.game as u64) { OVER_GAME.store(g, Relaxed); LIFTED.store(true, Relaxed); SetTimer(h1, 5, 100, None); self.start_lift() }
        if self.s.on("st_scene") { SetTimer(h1, 1, 33, None); }
        read_programs(&self.s.dir, 700); // a program you installed since then
    }
    /// Held over the Windows button with a file: open, so it can be let go here
    pub unsafe fn start_carried(&mut self) {
        if !self.s.on("st_add") || GetAsyncKeyState(VK_LBUTTON as i32) >= 0 { return; }
        let Some(s) = self.start.as_mut().filter(|s| !s.on) else { return };
        s.wait = 1;
        CLICKED.store(true, Relaxed);
        self.start_show(true);
    }
    /// You may be on the way with a file: open until the mouse button is up, and a moment more for the file to arrive
    unsafe fn start_wait(&mut self) {
        let Some(s) = self.start.as_mut().filter(|s| s.on && s.wait > 0) else { return };
        if GetAsyncKeyState(VK_LBUTTON as i32) < 0 { s.wait = 1; return; }
        s.wait += 1;
        let (mut p, r): (POINT, _) = (zeroed(), s.at);
        GetCursorPos(&mut p);
        if s.wait > 6 || !(p.x >= r.0 && p.x < r.0 + r.2 && p.y >= r.1 && p.y < r.1 + r.3) { self.start_show(false) }
    }
    /// Files come over the menu or leave it again
    pub unsafe fn start_drag(&mut self, o: crate::pocket::Over) -> bool {
        let on = self.s.on("st_add");
        let Some(s) = self.start.as_mut().filter(|s| s.on && !s.asks() && on) else { return false };
        s.carried = o == crate::pocket::Over::Come;
        if s.side.is_some() { self.start_side(None) }
        self.start_draw();
        true
    }
    /// They are put into the menu
    pub unsafe fn start_files(&mut self, l: Vec<PathBuf>) {
        if !self.s.on("st_add") { return; }
        let mut last = None;
        for p in l { let n = name_of(&p); if !n.is_empty() { last = Some(n.clone()); self.start_put(What::Prog(n, p.to_string_lossy().into_owned())); } }
        let Some(s) = &mut self.start else { return };
        (s.carried, s.wait) = (false, 0);
        KillTimer(s.h, 6);
        let h = s.h;
        s.text.clear();
        (s.car, s.found) = (0, vec![]);
        if let Some(n) = last { self.start_at(&n); self.play(Ev::On) }
        self.start_draw();
        if IsWindowVisible(h) != 0 { grab(h); }
    }
    /// The menu goes to this one and lights it up
    unsafe fn start_at(&mut self, name: &str) {
        let Some(s) = &mut self.start else { return };
        let Some(i) = s.pins.iter().position(|x| same(x.name(), name)) else { return };
        s.scroll[0] = 0.0;
        self.start_draw(); // knows then how far it can go
        let (all, z, lw) = (self.s.on("st_all"), self.s.num("st_icon", 92.0), left(&self.s));
        let Some(s) = &mut self.start else { return };
        let side = if all { s.w - lw } else { s.w };
        let n = per_line(side, z);
        let c = (side - 30.0) / n as f32 + 2.0;
        s.scroll[0] = (((i / n + 1) as f32 * c + 40.0) - (s.ht - FOOT - TOP)).clamp(0.0, s.most[0]);
        s.hit = Some(It::Pin(i));
    }
    /// What is in the menu gets bigger or smaller, the menu stays. list = all programs and what is found, else the icons
    unsafe fn start_zoom(&mut self, list: bool, up: bool) {
        let Some(s) = &self.start else { return };
        let (key, now, new) = if list { let z = (list_z(&self.s) * 10.0).round() * 10.0; ("st_list", z, (z + if up { 10.0 } else { -10.0 }).clamp(70.0, 200.0)) }
            else { let (z, side) = (self.s.num("st_icon", 92.0), if self.s.on("st_all") { s.w - left(&self.s) } else { s.w }); ("st_icon", z, step_icon(side, z, up)) };
        if now == new { return; }
        self.s.put(key, new.to_string());
        self.play(Ev::Tab);
        let c = (list && self.start.as_ref().is_some_and(|s| s.text.is_empty())) as usize;
        let Some(s) = &mut self.start else { return };
        let most = s.most[c];
        let part = if most > 0.0 { s.scroll[c] / most } else { 0.0 };
        self.start_draw(); // knows then how far it can go
        let Some(s) = &mut self.start else { return };
        for (i, m) in s.most.into_iter().enumerate() { s.scroll[i] = if i == c { part * m } else { s.scroll[i].min(m) } }
        self.start_draw()
    }
    /// One more in the menu; one that is there already is not there twice
    unsafe fn start_put(&mut self, w: What) {
        let (name, dir) = (w.name().to_string(), self.s.dir.clone());
        MINE.lock().unwrap().out.retain(|x| !same(x, &name));
        if !shown(&self.s).iter().any(|x| same(x.name(), &name)) {
            let id = match &w { What::App(a) => format!("app:{}/{}", a.view, a.file), What::Prog(_, id) if id.starts_with("shell:") || crate::find::sign(id).is_some() => id.clone(), What::Prog(_, id) => keep_link(&dir, Path::new(id)).to_string_lossy().into_owned() };
            MINE.lock().unwrap().l.push((name, id.clone()));
            if !id.starts_with("app:") && crate::find::sign(&id).is_none() {
                let to = pic_file(&dir, &id);
                std::thread::spawn(move || { crate::gfx::co_start(); let _ = fs::create_dir_all(to.parent().unwrap()); if !to.exists() && shell::save_small(Path::new(&id), &to) { updates::tell(10) } });
            }
        }
        MINE.lock().unwrap().save(&dir);
        let l = shown(&self.s);
        if let Some(s) = &mut self.start { s.pins = l }
    }
    /// Out of the menu. The program, the file and Windows' own menu stay as they are
    unsafe fn start_out(&mut self, name: &str) {
        let dir = self.s.dir.clone();
        {
            let mut m = MINE.lock().unwrap();
            for x in m.l.iter().filter(|x| same(&x.0, name)) { let p = Path::new(&x.1); if p.starts_with(dir.join("Shortcuts").join("Start")) { let _ = fs::remove_file(p); } } // our own copy of a shortcut
            m.l.retain(|x| !same(&x.0, name));
        }
        if shown(&self.s).iter().any(|x| same(x.name(), name)) { MINE.lock().unwrap().out.push(name.into()) }
        MINE.lock().unwrap().save(&dir);
        let l = shown(&self.s);
        if let Some(s) = &mut self.start { s.pins = l }
    }
    /// The + button: the window of Windows to pick from
    unsafe fn start_pick(&mut self) {
        self.start_show(false);
        let l = if self.testing { fs::read_to_string(self.s.dir.join("pick-test.txt")).unwrap_or_default().lines().map(PathBuf::from).collect() } else { shell::pick_of(null_mut(), "All files\0*.*\0Programs and shortcuts\0*.exe;*.lnk;*.url;*.bat;*.cmd\0", "Add to the start menu") };
        if l.is_empty() { return; }
        self.start_show(true);
        self.start_files(l);
    }
    /// The panel comes for this one, or goes
    unsafe fn start_side(&mut self, d: Option<Side>) {
        let t = self.tt[MENU];
        let Some(s) = &mut self.start else { return };
        if d.is_none() && s.side.is_none() { return; }
        s.slide.to = if d.is_some() { 1.0 } else { 0.0 };
        s.side = d;
        if s.side.is_some() { s.draw_side(&self.g, t) } else { s.hit = None; s.light(&self.g, t) }
        self.last = std::time::Instant::now();
        if s.mv == 3 { s.step(0.0); self.g.commit() }
    }
    /// The first moment after it opened: it keeps the keyboard, and is solid whatever the PC is busy with
    unsafe fn start_settle(&mut self) {
        let Some(s) = self.start.as_mut().filter(|s| s.on && s.wait == 0) else { return };
        let (h, ms, f) = (s.h, s.shown_at.elapsed().as_millis(), GetForegroundWindow());
        if ms > 320 && !s.rise.still() { s.rise.v = s.rise.to; s.step(0.0); self.g.commit() }
        if ms < SETTLE {
            if f != h { if pressed() { self.start_show(false) } else { grab(h) } }
            return;
        }
        if f == h { KillTimer(h, 3); return; } // from here on Windows tells when you leave
        // a window of an administrator does not give the keyboard away: the menu stays until you click beside it or go elsewhere
        if s.rival.is_null() { s.rival = f }
        let (mut p, r): (POINT, _) = (zeroed(), s.at);
        GetCursorPos(&mut p);
        if f != s.rival || (pressed() && !(p.x >= r.0 && p.x < r.0 + r.2 && p.y >= r.1 && p.y < r.1 + r.3)) { self.start_show(false) }
    }
    /// All of it painted for the screen you are on, while you don't see it yet
    pub unsafe fn start_ready(&mut self) {
        let Some(s) = &mut self.start else { return };
        s.pow = Glide::new(0.0);
        s.page.at(-9000.0, 0.0);
        (s.slide, s.side) = (Glide::new(0.0), None);
        s.card.at(-9000.0, 0.0);
        (s.text, s.car, s.hit, s.scroll, s.pick) = (String::new(), 0, None, [0.0; 2], 0);
        if shell::ANEW.swap(false, Relaxed) { s.pics.clear() }
        s.pins = shown(&self.s);
        s.progs.clone_from(&PROGS.lock().unwrap());
        // on the screen where you are working: in a game the one of the game, the mouse may be anywhere
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        let mut m: MONITORINFO = zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        let game = my_game();
        GetMonitorInfoW(match game { Some(f) => MonitorFromWindow(f.hwnd, MONITOR_DEFAULTTONEAREST), None => MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) }, &mut m);
        let (r, f) = (m.rcWork, m.rcMonitor);
        s.k = ((f.right - f.left) as f32 / 2560.0).min((f.bottom - f.top) as f32 / 1440.0).clamp(0.6, 4.0);
        s.z = self.s.num("st_size", 100.0) / 100.0;
        (s.w, s.ht) = (if self.s.on("st_all") { 880.0 } else { 610.0 }, 640.0);
        let q = (s.k * s.z).min((r.bottom - r.top) as f32 * 0.94 / s.ht).min((r.right - r.left) as f32 * 0.96 / s.w);
        s.z = q / s.k;
        let (w, h, gap) = ((s.w * q) as i32, (s.ht * q) as i32, (14.0 * s.k) as i32);
        let x = if self.s.text("st_place") == "left" { r.left + gap } else { (r.left + r.right - w) / 2 };
        let y = if self.s.text("st_place") == "mid" { (r.top + r.bottom - h) / 2 } else { r.bottom - h - gap };
        self.g.round_clip(&s.root, w as f32, h as f32, 18.0 * q);
        self.g.paint(&s.bg, 8.0, 8.0, 1.0, |p| p.fill(rect(-4.0, -4.0, 16.0, 16.0), 0.0, self.tt[MENU].bg.a(1.0 - self.s.clear("st_look"))));
        s.bg.scale(w as f32 / 8.0, h as f32 / 8.0);
        let (sw, sh, sk) = (w as f32 / s.k, h as f32 / s.k, s.k);
        s.scene.set(&self.g, &self.s, "st_look", self.s.num("st_light", 100.0) / 100.0, self.tt[MENU], sw, sh, sk);
        s.scene.step(&self.g, s.time);
        s.glow.at(-9000.0, 0.0);
        s.at = (x, y, w, h);
        self.start_draw();
    }
    pub unsafe fn start_news(&mut self) {
        let Some(s) = &mut self.start else { return };
        s.progs.clone_from(&PROGS.lock().unwrap());
        s.pins = shown(&self.s);
        if !s.on { self.start_ready() } else if s.text.is_empty() { self.start_draw() } else { self.start_find() }
    }
    /// What fits what you typed: names that begin with it, then words that do, then the rest
    unsafe fn start_find(&mut self) {
        let Some(s) = &mut self.start else { return };
        let q = s.text.trim().to_lowercase();
        (s.found, s.pick, s.scroll[0]) = (vec![], 0, 0.0);
        if s.side.take().is_some() { s.slide.to = 0.0; self.last = std::time::Instant::now() }
        if !q.is_empty() {
            let mut l: Vec<What> = ["Games", "Apps", "Mods"].iter().flat_map(|v| self.s.apps(v)).map(What::App).collect();
            for (n, id) in &s.progs { if !l.iter().any(|x| x.name().eq_ignore_ascii_case(n)) { l.push(What::Prog(n.clone(), id.clone())) } }
            let ask = crate::find::Ask::new(&q);
            let mut l: Vec<(u8, What)> = l.into_iter().map(|x| (ask.program(x.name(), match &x { What::Prog(_, id) => id, _ => "" }), x)).filter(|x| x.0 < 99).collect();
            if self.s.on("st_find") { for (r, h) in ask.windows() { if !l.iter().any(|x| same(x.1.name(), &h.name)) { l.push((r, What::Prog(h.name, h.id))) } } }
            l.sort_by_key(|x| x.0);
            l.truncate(40);
            s.found = l.into_iter().map(|x| x.1).collect();
        }
        self.start_draw();
    }
    unsafe fn start_draw(&mut self) {
        let Some(s) = &mut self.start else { return };
        let (w, h, t, all) = (s.w, s.ht, self.tt[MENU], self.s.on("st_all"));
        let find = !s.text.trim().is_empty();
        let (top, bottom) = (TOP, h - FOOT);
        // ---- where everything is
        let mut l: Vec<(Rect, It)> = vec![];
        let (lz, lw, zoom) = (list_z(&self.s), left(&self.s), self.s.on("st_zoom"));
        let side = if all && !find { w - lw } else { w };
        if find {
            for i in 0..s.found.len() { l.push((rect(18.0, top + 4.0 + i as f32 * 48.0 * lz - s.scroll[0], w - 36.0, 44.0 * lz), It::Found(i))) }
            s.most[0] = (s.found.len() as f32 * 48.0 * lz + 12.0 - (bottom - top)).max(0.0);
        } else {
            let n = per_line(side, self.s.num("st_icon", 92.0));
            let c = (side - 30.0) / n as f32;
            for i in 0..s.pins.len() { l.push((rect(18.0 + (i % n) as f32 * c, top + 32.0 + (i / n) as f32 * (c + 2.0) - s.scroll[0], c - 4.0, c - 2.0), It::Pin(i))) }
            s.most[0] = (s.pins.len().div_ceil(n) as f32 * (c + 2.0) + 40.0 - (bottom - top)).max(0.0);
            if all {
                for i in 0..s.progs.len() { l.push((rect(side + 10.0, top + 32.0 + i as f32 * 38.0 * lz - s.scroll[1], lw - 26.0, 36.0 * lz), It::Prog(i))) }
                s.most[1] = (s.progs.len() as f32 * 38.0 * lz + 40.0 - (bottom - top)).max(0.0);
            }
        }
        l.retain(|x| x.0.b > top + if find { 2.0 } else { 30.0 } && x.0.t < bottom);
        // nothing can be clicked under the lines above and below
        for x in &mut l { x.0.t = x.0.t.max(top + if find { 2.0 } else { 28.0 }); x.0.b = x.0.b.min(bottom - 2.0) }
        for (i, it) in [It::Power, It::Bin, It::Windows, It::Settings, It::Files, It::Tasks].into_iter().filter(|x| match x { It::Power => self.s.on("st_power"), It::Bin => self.s.on("st_bin"), It::Tasks => self.s.on("st_tasks"), _ => true }).enumerate() { l.push((rect(w - 58.0 - i as f32 * 44.0, h - 46.0, 38.0, 38.0), it)) }
        if !find && self.s.on("st_add") { l.push((rect(side - 48.0, top, 28.0, 28.0), It::Add)) }
        if !find && zoom {
            let x = side - if self.s.on("st_add") { 48.0 } else { 20.0 };
            l.extend([(rect(x - 60.0, top, 28.0, 28.0), It::Size(false, false)), (rect(x - 30.0, top, 28.0, 28.0), It::Size(false, true))]);
            if all { l.extend([(rect(w - 74.0, top, 28.0, 28.0), It::Size(true, false)), (rect(w - 44.0, top, 28.0, 28.0), It::Size(true, true))]) }
        }
        // ---- pictures
        for (_, it) in &l {
            let (key, f) = match it {
                It::Pin(i) => match &s.pins[*i] { What::App(a) => (format!("{}/{}", a.view, a.file), self.s.icon(a)), What::Prog(_, id) => (id.clone(), pic_file(&self.s.dir, id)) },
                It::Prog(i) => (s.progs[*i].1.clone(), pic_file(&self.s.dir, &s.progs[*i].1)),
                It::Found(i) => match &s.found[*i] { What::App(a) => (format!("{}/{}", a.view, a.file), self.s.icon(a)), What::Prog(_, id) => (id.clone(), pic_file(&self.s.dir, id)) },
                _ => continue,
            };
            if !s.pics.contains_key(&key) { if let Some(b) = self.g.load(&f.to_string_lossy()) { s.pics.insert(key, b); } }
        }
        let nothing = !find && s.pins.is_empty();
        // ---- paint
        let user = std::env::var("USERNAME").unwrap_or_default();
        let st = &*s;
        self.g.paint(&s.body, w, h, s.k * s.z, |p| {
            let pic = |key: &str, name: &str, r: Rect| match st.pics.get(key) { Some(b) => p.image(b, r, 1.0), None if crate::find::sign(key).is_some() => { let z = r.r - r.l; p.fill(r, z * 0.24, t.red.a(0.2)); p.icon(crate::find::sign(key).unwrap(), r, z * 0.52, t.text) } None => { p.fill(r, 8.0, t.steel.a(0.2)); p.text(&name.chars().take(1).collect::<String>(), r, (r.r - r.l) * 0.5, true, t.text, Al::C) } };
            let (c0, c1) = if find { (top, bottom) } else { (top + 28.0, bottom) };
            p.clip(rect(0.0, c0, w, c1 - c0), || {
                for (r, it) in &st.items_of(&l, find, top, side, self.s.num("st_icon", 92.0), lz) {
                    match it {
                        It::Pin(i) => {
                            let a = &st.pins[*i];
                            let (cw, ic) = (r.r - r.l, (r.r - r.l) * 0.5);
                            pic(&match a { What::App(a) => format!("{}/{}", a.view, a.file), What::Prog(_, id) => id.clone() }, a.name(), rect(r.l + (cw - ic) / 2.0, r.t + cw * 0.10, ic, ic));
                            let z = (cw / 93.0).clamp(0.84, 1.5); // the words grow with the icons
                            p.text(a.name(), rect(r.l + 3.0, r.t + cw * 0.67, cw - 6.0, 18.0 * z), 12.0 * z, false, t.text, Al::C);
                        }
                        It::Prog(i) => { let (n, id) = &st.progs[*i]; pic(id, n, rect(r.l + 8.0, r.t + 6.0 * lz, 24.0 * lz, 24.0 * lz)); p.text(n, rect(r.l + 18.0 + 24.0 * lz, r.t, r.r - r.l - 24.0 - 24.0 * lz, 36.0 * lz), 12.5 * lz, false, t.text, Al::L) }
                        It::Found(i) => {
                            let (key, what) = match &st.found[*i] { What::App(a) => (format!("{}/{}", a.view, a.file), a.view.to_uppercase()), What::Prog(_, id) => (id.clone(), if crate::find::sign(id).is_some() { crate::find::kind(id) } else { "PROGRAM" }.into()) };
                            if *i == st.pick { p.fill(*r, 10.0, t.red.a(0.24)); p.fill(rect(r.l, r.t + 12.0 * lz, 3.0, 20.0 * lz), 1.5, t.red) }
                            pic(&key, st.found[*i].name(), rect(r.l + 12.0, r.t + 7.0 * lz, 30.0 * lz, 30.0 * lz));
                            p.text(st.found[*i].name(), rect(r.l + 26.0 + 30.0 * lz, r.t, r.r - r.l - 140.0 - 30.0 * lz, 44.0 * lz), 15.0 * lz, true, t.text, Al::L);
                            p.text(&what, rect(r.r - 112.0, r.t, 100.0, 44.0 * lz), 11.0, true, t.dim, Al::R);
                        }
                        _ => {}
                    }
                }
            });
            p.gradient(rect(0.0, 0.0, w, 2.5), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
            p.stroke(rect(0.0, 0.0, w, h), 18.0, WHITE.a(0.12), 1.0);
            // the search
            let r = rect(18.0, 16.0, w - 36.0, 40.0);
            p.fill(r, 20.0, WHITE.a(0.07));
            p.stroke(r, 20.0, t.red.a(0.8), 1.0);
            p.icon('\u{E721}', rect(r.l + 10.0, r.t, 30.0, 40.0), 14.0, t.red);
            p.text(&if st.text.is_empty() { " Type to find a game, program or setting".to_string() } else { crate::ar::raw(&st.text) }, rect(r.l + 46.0, r.t, r.r - r.l - 60.0, 40.0), 15.0, false, if st.text.is_empty() { t.dim } else { t.text }, Al::L);
            if find {
                if st.found.is_empty() { p.text("Nothing has that name", rect(0.0, top + 40.0, w, 30.0), 14.0, false, t.dim, Al::C) }
            } else {
                p.text(match self.s.text("st_pins") { "Games" => "GAMES", "Both" => "GAMES AND APPS", "Apps" => "APPS", _ => "PINNED" }, rect(26.0, top + 2.0, 200.0, 24.0), 12.5, true, t.red, Al::L);
                if all {
                    p.fill(rect(side, top + 4.0, 1.0, bottom - top - 12.0), 0.0, WHITE.a(0.08));
                    p.text("ALL PROGRAMS", rect(side + 18.0, top + 2.0, 200.0, 24.0), 12.5, true, t.red, Al::L);
                }
            }
            if nothing { p.text("Drag something here, or use the + button", rect(0.0, top + 60.0, side, 30.0), 14.0, false, t.dim, Al::C) }
            if st.carried { // let go here
                let r = rect(14.0, top + 2.0, w - 28.0, bottom - top - 12.0);
                p.fill(r, 16.0, t.bg.a(0.86));
                p.fill(r, 16.0, t.red.a(0.12));
                p.stroke(r, 16.0, t.red, 2.0);
                let (x, y) = (w / 2.0, (r.t + r.b) / 2.0);
                p.fill(rect(x - 36.0, y - 64.0, 72.0, 72.0), 36.0, t.red);
                p.icon('\u{E710}', rect(x - 36.0, y - 64.0, 72.0, 72.0), 28.0, ink(t.red));
                p.text("LET GO TO ADD IT HERE", rect(0.0, y + 22.0, w, 28.0), 18.0, true, t.text, Al::C);
                p.text("The file itself stays where it is", rect(0.0, y + 50.0, w, 22.0), 13.0, false, t.dim, Al::C);
            }
            // the line at the bottom
            p.fill(rect(0.0, h - FOOT, w, FOOT), 0.0, Color(0.0, 0.0, 0.0, 0.28));
            p.fill(rect(20.0, h - 43.0, 32.0, 32.0), 16.0, t.red.a(0.85));
            p.text(&user.chars().take(1).collect::<String>().to_uppercase(), rect(20.0, h - 43.0, 32.0, 32.0), 15.0, true, ink(t.red), Al::C);
            p.text(&crate::ar::raw(&user), rect(62.0, h - 43.0, 220.0, 32.0), 14.0, true, t.text, Al::L);
            for (r, it) in &l {
                let g = match it { It::Power => '\u{E7E8}', It::Bin => '\u{E74D}', It::Windows => '\u{E713}', It::Files => '\u{E8B7}', It::Tasks => '\u{E9D9}', It::Add if !st.carried => '\u{E710}', It::Size(_, up) if !st.carried => if *up { '\u{E8A3}' } else { '\u{E71F}' }, _ => '\0' };
                if *it == It::Settings { p.neon((r.l + r.r) / 2.0, (r.t + r.b) / 2.0, 21.0, &t, false) }
                else if g != '\0' { p.icon(g, *r, if matches!(it, It::Add | It::Size(..)) { 13.0 } else { 16.0 }, match it { It::Add => t.red, It::Size(..) => t.dim, _ => t.text }) }
            }
        });
        s.items = l;
        if s.hit.as_ref().is_some_and(|h| !s.items.iter().any(|x| x.1 == *h)) { s.hit = None }
        s.light(&self.g, self.tt[MENU]);
        s.draw_caret(&self.g, self.tt[MENU], true);
    }
    /// The power page comes and goes
    unsafe fn start_page(&mut self, on: bool) {
        let Some(s) = &mut self.start else { return };
        (s.hit, s.pow.to) = (None, if on { 1.0 } else { 0.0 });
        if on { s.glow.at(-9000.0, 0.0); s.draw_page(&self.g, self.tt[MENU]) }
        self.last = std::time::Instant::now();
        if s.mv == 3 { s.step(0.0); self.g.commit() }
        self.play(Ev::Tab);
    }
    unsafe fn off(&mut self, i: usize) {
        self.start_show(false);
        if self.testing { let _ = fs::write(self.s.dir.join("power-test.txt"), OFF[i].0); return; } // a test never turns your PC off
        let (exe, a): (&str, &[&str]) = match i { 0 => ("rundll32.exe", &["user32.dll,LockWorkStation"]), 1 => ("shutdown.exe", &["/l"]), 2 => ("rundll32.exe", &["powrprof.dll,SetSuspendState", "0,1,0"]), 3 => ("shutdown.exe", &["/r", "/t", "0"]), _ => ("shutdown.exe", &["/s", "/t", "0"]) };
        let _ = Command::new(exe).args(a).creation_flags(0x0800_0000).spawn();
    }
    /// A right click on a game or program: what Windows' own menu offers for it
    unsafe fn start_right(&mut self, it: It) {
        let Some(s) = &mut self.start else { return };
        let what = match &it { It::Pin(i) => s.pins.get(*i).cloned(), It::Prog(i) => s.progs.get(*i).cloned().map(|x| What::Prog(x.0, x.1)), It::Found(i) => s.found.get(*i).cloned(), _ => None };
        let Some(what) = what else { return };
        if let It::Found(i) = it { if s.pick != i { s.pick = i; self.start_draw() } } // you see which one it is about
        self.start_offer(what);
    }
    unsafe fn start_offer(&mut self, what: What) {
        let id = match &what { What::App(a) => self.s.path(a).to_string_lossy().into_owned(), What::Prog(_, id) => id.clone() };
        let file = if crate::find::sign(&id).is_some() { None } else { shell::behind(&id) };
        let mut l = offers(&id, file.clone());
        if self.s.on("st_add") {
            let there = shown(&self.s).iter().any(|x| same(x.name(), what.name()));
            l.insert(1, if there { ("Remove from start menu", Offer::Out) } else { ("Add to start menu", Offer::Put) });
        }
        if self.testing { let _ = fs::write(self.s.dir.join("right-test.txt"), format!("{}\n{}", what.name(), l.iter().map(|x| format!("{} {:?}", x.0, x.1)).collect::<Vec<_>>().join("\n"))); }
        let kind = match &what {
            What::App(a) => match a.view { "Games" => "GAME", "Mods" => "MOD", _ => "APP" },
            _ if crate::find::sign(&id).is_some() => crate::find::kind(&id),
            _ if l.iter().any(|x| x.1 == Offer::Remove) => "PROGRAM",
            _ => if file.is_some_and(|f| f.is_dir()) { "FOLDER" } else { "FILE" },
        };
        self.start_side(Some(Side { what, id, kind, l, on: None }));
        self.play(Ev::Tab);
    }
    /// A line of the panel
    unsafe fn start_line(&mut self, i: usize) {
        let Some((what, id, o)) = self.start.as_ref().and_then(|s| s.side.as_ref()).and_then(|d| d.l.get(i).map(|x| (d.what.clone(), d.id.clone(), x.1.clone()))) else { return };
        match o {
            Offer::Put => { // the panel stays and says so: it can be taken out again right there
                self.start_put(what.clone());
                self.start_draw();
                self.start_offer(what);
                self.play(Ev::On);
                return;
            }
            Offer::Out => {
                self.start_out(what.name());
                self.start_side(None);
                self.start_draw();
                self.play(Ev::Off);
                return;
            }
            _ => {}
        }
        self.start_show(false);
        if self.testing { let _ = fs::write(self.s.dir.join("line-test.txt"), format!("{o:?}")); return; } // a test opens nothing
        match o {
            Offer::Open => match what { What::App(a) => self.launch_app(&a), _ => { self.play(Ev::Open); shell::run(&id) } },
            Offer::Admin(p) => { std::thread::spawn(move || { windows_sys::Win32::System::Com::CoInitializeEx(null(), 2); shell::run_as("runas", &p) }); } // waits for your yes to Windows' question
            Offer::Folder(p) => shell::show_in_folder(&p),
            Offer::Page(p) => shell::run_as("properties", &p),
            Offer::Remove => shell::run("ms-settings:appsfeatures"),
            Offer::Put | Offer::Out => {}
        }
    }
    unsafe fn start_go(&mut self, it: It) {
        if let It::Off(i) = it { self.off(i); return; }
        if it == It::Add { self.start_pick(); return; }
        if let It::Size(list, up) = it { return self.start_zoom(list, up); }
        if it == It::Power && self.s.on("st_page") { self.start_page(true); return; }
        let Some(s) = &self.start else { return };
        let h = s.h;
        let what = match &it { It::Pin(i) => s.pins.get(*i).cloned(), It::Prog(i) => s.progs.get(*i).cloned().map(|x| What::Prog(x.0, x.1)), It::Found(i) => s.found.get(*i).cloned(), _ => None };
        if it == It::Power {
            let mn = CreatePopupMenu();
            for (i, t) in ["Lock", "Sign out", "Sleep", "Restart", "Shut down"].iter().enumerate() { AppendMenuW(mn, MF_STRING, i + 1, crate::ar::wide(t).as_ptr()); }
            let mut pt: POINT = zeroed();
            GetCursorPos(&mut pt);
            let c = TrackPopupMenu(mn, TPM_RETURNCMD | TPM_BOTTOMALIGN, pt.x, pt.y, 0, h, null());
            DestroyMenu(mn);
            if c == 0 { return; }
            self.off(c as usize - 1);
            return;
        }
        self.start_show(false);
        match it {
            It::Settings => self.settings(0),
            It::Bin if self.testing => { let _ = fs::write(self.s.dir.join("line-test.txt"), "bin"); } // a test opens nothing
            It::Bin => shell::run("shell:RecycleBinFolder"),
            It::Files => shell::run("explorer.exe"),
            It::Windows => shell::run("ms-settings:"),
            It::Tasks => shell::run("taskmgr.exe"),
            _ => match what { Some(What::App(a)) => self.launch_app(&a), Some(What::Prog(_, id)) => { self.play(Ev::Open); shell::run(&id) } None => {} },
        }
    }
}
impl Start {
    /// The same lines with their full size, also those half under an edge
    fn items_of(&self, l: &[(Rect, It)], find: bool, top: f32, side: f32, icon: f32, lz: f32) -> Vec<(Rect, It)> {
        let n = per_line(side, icon);
        let c = (side - 30.0) / n as f32;
        l.iter().map(|(r, it)| (match it {
            It::Pin(i) => rect(r.l, top + 32.0 + (i / n) as f32 * (c + 2.0) - self.scroll[0], c - 4.0, c - 2.0),
            It::Prog(i) => rect(r.l, top + 32.0 + *i as f32 * 38.0 * lz - self.scroll[1], r.r - r.l, 36.0 * lz),
            It::Found(i) if find => rect(r.l, top + 4.0 + *i as f32 * 48.0 * lz - self.scroll[0], r.r - r.l, 44.0 * lz),
            _ => *r,
        }, it.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_go_step_by_step() {
        for side in [610.0f32, 540.0] {
            let mut z = 92.0;
            for up in [true, true, true, true, true, true, false, false, false, false, false, false, false, false, false] {
                let was = per_line(side, z);
                z = step_icon(side, z, up);
                assert_eq!(per_line(side, z), if up { (was - 1).max(3) } else { was + 1 }.min(((side - 30.0) / 56.0) as usize).min(10), "{side} {z} {up}");
            }
        }
    }
    #[test]
    fn a_combination_is_not_the_windows_key() {
        let (game, ours, discord) = (7, 9, 5);
        assert_eq!(told(false, true, discord, ours, 0), Told::Open); // the listener saw it all: nothing to doubt
        assert_eq!(told(true, false, ours, ours, game), Told::Open);
        assert_eq!(told(true, false, 0, ours, game), Told::Open);
        assert_eq!(told(true, false, discord, ours, game), Told::No);
        assert_eq!(told(true, true, discord, ours, game), Told::No);
        assert_eq!(told(true, true, ours, ours, game), Told::Wait);
        assert!(same_press(1000, 990) && same_press(5, u32::MAX - 5) && !same_press(1000, 900) && !same_press(10, 0));
    }
    #[test]
    fn windows_key() {
        let mut k = WinKey { down: false, alone: false, kept: false, last: 0 };
        let (win, other) = (true, false);
        // desktop: Windows sees it, a key in between, our menu
        assert_eq!(k.key(win, false, false, 10, true, || false), (Do::Pass, false));
        assert_eq!(k.key(win, true, true, 90, true, || false), (Do::Between, true));
        // desktop, Win + E: all of it is for Windows
        k.key(win, false, false, 200, true, || false);
        assert_eq!(k.key(other, false, false, 210, true, || false), (Do::Pass, false));
        assert_eq!(k.key(win, true, true, 290, true, || false), (Do::Pass, false));
        // game: Windows sees nothing at all, also while the key repeats and you walk (W held before it, let go in between)
        assert_eq!(k.key(win, false, false, 400, true, || true), (Do::Keep, false));
        assert_eq!(k.key(win, false, false, 900, true, || false), (Do::Keep, false));
        assert_eq!(k.key(other, false, true, 910, true, || true), (Do::Pass, false));
        assert_eq!(k.key(other, true, true, 920, true, || true), (Do::Pass, false));
        assert_eq!(k.key(win, true, false, 950, true, || true), (Do::Keep, true));
        // game, Win + Shift + S: Windows gets the key late, once, and its end
        k.key(win, false, false, 1000, true, || true);
        assert_eq!(k.key(other, false, false, 1010, true, || true), (Do::Late, false));
        assert_eq!(k.key(other, false, false, 1020, true, || true), (Do::Pass, false));
        assert_eq!(k.key(win, true, true, 1100, true, || true), (Do::Pass, false));
        // game, Win + D: Windows gets both late, once however long it is held, and the end of the Windows key; our menu nothing
        k.key(win, false, false, 1110, true, || true);
        assert_eq!((k.desk(false, 1120), k.desk(true, 1130)), (true, false));
        assert_eq!(k.key(win, true, true, 1150, true, || true), (Do::Pass, false));
        // you walk with D and press the Windows key: the menu, no desktop; and on the desktop itself all is for Windows
        k.key(win, false, false, 1160, true, || true);
        assert!(!k.desk(true, 1165));
        assert_eq!(k.key(win, true, true, 1170, true, || true), (Do::Keep, true));
        k.key(win, false, false, 1180, true, || false);
        assert!(!k.desk(false, 1185));
        k.key(win, true, true, 1190, true, || false);
        // IN GAMES TOO off, in a game: only Windows
        assert_eq!(k.key(win, false, false, 1200, false, || true), (Do::Pass, false));
        assert_eq!(k.key(win, true, true, 1250, false, || true), (Do::Pass, false));
        // Win + L took the end away: the next press is a new one
        k.key(win, false, false, 1300, true, || false);
        k.key(other, false, false, 1310, true, || false);
        assert_eq!(k.key(win, false, false, 9000, true, || true), (Do::Keep, false));
        assert_eq!(k.key(win, true, false, 9050, true, || true), (Do::Keep, true));
        // the end was lost in a game: the next key, Alt of Alt + Tab, or D to walk, is only itself
        k.key(win, false, false, 10_000, true, || true);
        assert_eq!(k.key(other, false, false, 12_000, true, || true), (Do::Pass, false));
        assert!(!k.down);
        k.key(win, false, false, 20_000, true, || true);
        assert_eq!((k.desk(false, 22_000), k.down), (false, false));
    }

    /// A full-screen window on a desktop of its own that nobody sees: it has to go, also one that Windows does not make small, and one that comes back
    #[test]
    fn the_game_goes_away() {
        #[link(name = "user32")] extern "system" { fn CreateDesktopW(n: *const u16, a: *const u8, b: *const u8, f: u32, m: u32, s: *const u8) -> *mut core::ffi::c_void; fn SetThreadDesktop(d: *mut core::ffi::c_void) -> i32; }
        static BACK: AtomicU32 = AtomicU32::new(0);
        unsafe extern "system" fn game(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if m == WM_SIZE && w == SIZE_MINIMIZED as usize && BACK.swap(0, Relaxed) == 1 { SetTimer(h, 1, 120, None); }
            if m == WM_TIMER { KillTimer(h, 1); ShowWindow(h, SW_RESTORE); }
            DefWindowProcW(h, m, w, l)
        }
        unsafe {
            let d = CreateDesktopW(wide("duskayde_away").as_ptr(), null(), null(), 0, 0x1000_0000, null()) as usize;
            assert!(d != 0 && std::thread::spawn(move || {
                assert!(SetThreadDesktop(d as _) != 0);
                let name = wide("AwayGame");
                let mut c: WNDCLASSW = zeroed();
                c.lpfnWndProc = Some(game); (c.lpszClassName, c.hInstance) = (name.as_ptr(), GetModuleHandleW(null()));
                RegisterClassW(&c);
                for (style, ex, back) in [(WS_POPUP, 0, 0), (WS_POPUP | WS_MAXIMIZE, WS_EX_TOPMOST, 0), (WS_OVERLAPPEDWINDOW, 0, 1)] {
                    let h = CreateWindowExW(ex, name.as_ptr(), name.as_ptr(), style | WS_VISIBLE, 0, 0, 800, 600, null_mut(), null_mut(), c.hInstance, null());
                    assert!(!h.is_null() && !is_away(h));
                    BACK.store(back, Relaxed);
                    let g = h as usize;
                    let t = std::thread::spawn(move || { SetThreadDesktop(d as _); send_away(g as HWND, false, false, shell_desk, 0) });
                    let mut m: MSG = zeroed();
                    while !t.is_finished() { while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(5)); }
                    let how = t.join().unwrap();
                    println!("{how}");
                    assert!(is_away(h) && how.ends_with("is small") && how.contains("came back") == (back == 1), "{how}");
                    DestroyWindow(h);
                }
            }).join().is_ok());
        }
    }

    #[test]
    fn left_over_press() {
        let k = |down, last| WinKey { down, alone: true, kept: false, last };
        assert!(seen_now(&k(true, 1000), 1003)); // the listener is told first, then the hotkey comes
        assert!(!seen_now(&k(true, 1000), 60_000)); // its end was never seen: this is a new press
        assert!(!seen_now(&k(false, 1000), 1003));
    }

    #[test]
    fn right_click_offers() {
        let n = |l: Vec<(&'static str, Offer)>| l.into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(n(offers(r"shell:AppsFolder\Microsoft.Store!App", None)), ["Open", "Uninstall..."]);
        let l = offers(r"C:\a\Game.lnk", Some(r"D:\g\Game.exe".into()));
        assert!(l.contains(&("Run as administrator", Offer::Admin(r"C:\a\Game.lnk".into()))) && l.contains(&("Open file location", Offer::Folder(r"D:\g\Game.exe".into()))));
        assert_eq!(n(offers(r"C:\a\Steam game.url", None)), ["Open", "Open file location", "Uninstall..."]);
        unsafe {
            windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
            let l = shell::programs();
            let with = l.iter().filter(|x| shell::behind(&x.1).is_some()).count();
            println!("{with} of {} have a file, e.g. {:?}", l.len(), l.iter().filter_map(|x| shell::behind(&x.1)).take(4).collect::<Vec<_>>());
            assert!(with > 5);
        }
    }
    #[test]
    fn your_own() {
        let m = Mine { l: vec![("Notes.txt".into(), r"D:\a b\Notes.txt".into())], out: vec!["Paint".into()] };
        assert_eq!(Mine::read(&m.write()), m);
        let d = std::env::temp_dir().join("nd-mine");
        fs::create_dir_all(d.join("My.Folder")).unwrap();
        assert_eq!((name_of(&d.join("My.Folder")).as_str(), name_of(Path::new(r"C:\x\Game.lnk")).as_str(), name_of(Path::new(r"C:\x\a.pdf")).as_str()), ("My.Folder", "Game", "a.pdf"));
        fs::write(d.join("G.url"), "x").unwrap();
        let (a, b) = (keep_link(&d.join("data"), &d.join("G.url")), keep_link(&d.join("data"), &d.join("G.url")));
        assert!(a != b && a.exists() && b.exists() && keep_link(&d.join("data"), &a) == a && keep_link(&d, Path::new("x.exe")) == Path::new("x.exe"));
        // a folder and a document cannot be uninstalled
        assert!(!offers("x", Some(d.join("My.Folder"))).iter().any(|x| x.1 == Offer::Remove) && !offers("x", Some(r"C:\a.pdf".into())).iter().any(|x| x.1 == Offer::Remove));
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn pins_are_read() {
        let l = vec![("Store".to_string(), r"shell:AppsFolder\Microsoft.Store!App".to_string())];
        assert_eq!(pins(r#"{"pinnedList":[{"packagedAppId":"microsoft.Store!App"},{"packagedAppId":"gone!x"},{"desktopAppLink":"%APPDATA%\\no such.lnk"}]}"#, &l), l);
        let d = std::env::temp_dir().join("nd-pins");
        fs::create_dir_all(&d).unwrap();
        unsafe { windows_sys::Win32::System::Com::CoInitializeEx(null(), 2); println!("{:?}", read_pins(&d, &shell::programs())) }
        let _ = fs::remove_dir_all(d);
    }
    /// Every program of Windows has a name and something that opens it, and an icon can be made.
    #[test]
    fn windows_programs() {
        unsafe {
            windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
            let t = std::time::Instant::now();
            let l = shell::programs();
            println!("{} programs in {:?}, e.g. {:?}", l.len(), t.elapsed(), &l[..6.min(l.len())]);
            assert!(l.len() > 20);
            let p = std::env::temp_dir().join("nd-icon.png");
            assert!(shell::save_small(Path::new(&l[0].1), &p) && fs::metadata(&p).unwrap().len() > 1000);
            let _ = fs::remove_file(p);
        }
    }
    /// Choices are written and come back as they were (in a place for tests, not your Windows).
    #[test]
    fn windows_switches() {
        let d = std::env::temp_dir().join("nd-win-test");
        fs::create_dir_all(&d).unwrap();
        let mut s = Store::empty();
        s.dir = d.clone();
        unsafe {
            for (i, w) in WIN.iter().enumerate() {
                let old = win_now(i, true);
                for j in 0..w.l.len() { assert!(win_set(&mut s, i, j, true), "{}", w.name) }
                win_back(&mut s, i..i + 1, true);
                assert_eq!(win_now(i, true), old);
                assert!(shell::reg_num(&place(w, true), w.value).is_none());
            }
        }
        for (i, w) in WIN.iter().enumerate() { println!("{}: {}", w.name, w.l[win_now(i, false)].1) }
        let _ = fs::remove_dir_all(d);
    }
}
