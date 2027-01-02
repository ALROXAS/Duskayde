//! NEON NOTCH: a small black shape at the top of the screen. Point at it and it opens: what plays, your last games, readings, quick
//! buttons. Closed it draws only when something in it changes. Two windows: the one you see lets every click through and never changes its
//! size, so nothing jumps while the shape moves; the one that takes the mouse is never bigger than the shape, so nothing next to it is blocked.
//! It moves on springs, one step per refresh of the screen, and goes on from where it is when you change your mind halfway.
use crate::panel::NOTCH;
use crate::{ears::{self, Ears}, game::{self, Front}, gfx::*, loads, extra, media::{self, Do, Prog, Song}, panel::{Glide, Panel, WHITE}, pocket::{self, face, Over}, readings, sound::Ev, store::{App, Store, Theme}, widget::{bytes, glyph}};
use std::{mem::{size_of, zeroed}, path::PathBuf, ptr::{null, null_mut}, sync::atomic::Ordering::Relaxed, time::Instant};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime}, UI::{Input::KeyboardAndMouse::SetCapture, WindowsAndMessaging::*}};

#[path = "isle.rs"] mod isle;
pub use isle::{at_first, colour_key, DESIGNS, NAVS, RIMS};
#[path = "board.rs"] mod board;
pub use board::{usual, BIG, SMALL, TINY};
#[path = "talk.rs"] mod talk;
#[path = "mixer.rs"] mod mixer;
use mixer::{Mixer, MATE, VOL};
pub use talk::OVER as CALLS;
use talk::FACES;

const HIGH: f32 = 34.0; // closed
const NOTE: f32 = 48.0; // closed, with news in it
pub const OW: f32 = 560.0; // open
const OH: f32 = 218.0;
const PILL: f32 = 10.0; // a pill hangs this far under the edge
const ROOM: f32 = 24.0; // left free around it in the window you see
const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
pub const SHAPES: [(&str, &str); 3] = [("notch", "NOTCH"), ("pill", "PILL"), ("bar", "BAR")];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { Translate, Overlay, Sound, Copied, Timer, Panel, Downloads, Convert, Settings }
const TOOLS: [(Tool, char, &str); 9] = [(Tool::Translate, '\u{E8C1}', "TRANSLATE"), (Tool::Overlay, '\u{E9D9}', "OVERLAY"), (Tool::Sound, '\u{E767}', "SOUND"), (Tool::Copied, '\u{E8C8}', "COPIED"), (Tool::Timer, '\u{E916}', "TIMER"), (Tool::Panel, '\u{E8A0}', "PANEL"), (Tool::Downloads, '\u{E896}', "DOWNLOADS"), (Tool::Convert, '\u{E8AB}', "CONVERT"), (Tool::Settings, '\u{E713}', "SETTINGS")];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hot { None, Page(usize), Pin, Back, Toggle, Next, Seek, Mute, Loud, Game(usize), Tool(Tool),
    File(usize), FileX(usize), All, Convert, Empty, Clip(usize), ClipX(usize), Forget, Prog(usize), ProgLoud(usize), Min(u32), Start, Reset, More, Less, Mic, Out, OutList, Dev(usize), Last, Again, Mixed, Side,
    SongMute, SongLoud, Ago, Ahead, Cover, Focus, Break, Bat, Small(u8), Cal, CalBack, CalOn, CalNow, Gear, Vol(usize), VolName(usize), VolBar(usize), VolMore, CallGo, CallMic, CallEar, CallEnd, CallSide(bool) }
/// 4 to 6 open from TOOLS, 7 and 8 from HOME
const CALL: usize = 11; // the call you are in
const PAGES: [(&str, &str); 12] = [("", "HOME"), ("notch_games", "GAMES"), ("notch_tools", "TOOLS"), ("notch_shelf", "SHELF"), ("notch_sound", "SOUND"), ("notch_copy", "COPIED"), ("notch_timer", "TIMER"), ("notch_out", "OUTPUT"), extra::PAGE, ("notch_power", "DEVICES"), ("notch_board", "BOARD"), ("notch_call", "CALL")];
const MINUTES: [u32; 6] = [5, 10, 15, 25, 45, 60];
const PICS: u32 = WM_APP + 1; // new pictures are there
const PAPER: u32 = WM_APP + 2; // a test copied something
const CLIPBOARD: u32 = 0x31d;
const HEARD: u32 = WM_APP + 3; // the sound of this PC changed
const POWER: u32 = WM_APP + 9; // a battery changed
const JOY: u32 = WM_APP + 10; // a button of the controller
/// Something new: the closed notch grows and says it for a moment. force: also over a game
struct Note { icon: char, text: String, small: String, part: Option<f32>, bad: bool, force: bool, till: Instant, dev: Option<crate::power::Dev> }
/// A device in a few words
fn dev(o: &ears::Out) -> String { if o.name.is_empty() { o.kind.clone() } else { o.name.clone() } }
fn worn(o: Option<&ears::Out>) -> char { if o.is_some_and(|o| o.worn) { '\u{E7F6}' } else { '\u{E7F5}' } }
/// "2 h 5 m"
fn q_of(l: &[(Hot, f32)], h: Hot) -> f32 { l.iter().find(|x| x.0 == h).map_or(0.0, |x| x.1) }
fn hours(m: f64) -> String { let m = m as u32; if m >= 60 { format!("{}h {:02}m", m / 60, m % 60) } else { format!("{m}m") } }
unsafe fn draw_mic(p: &Pen, r: Rect, size: f32, off: bool, on: Color, bad: Color) {
    p.icon('\u{E720}', r, size, if off { bad } else { on });
    if off { let (x, y, q) = ((r.l + r.r) / 2.0, (r.t + r.b) / 2.0, size * 0.5); p.line(&[[x - q, y - q], [x + q, y + q]], size * 0.11, bad) }
}

/// What lies under the place of the notch
#[derive(Clone, Copy, PartialEq, Debug)]
enum Under { Free, Big, Full }

pub struct Notch {
    pub h: HWND, view: HWND, _target: Com, _root: Visual, shape: Visual, shell: Visual, shut: Visual, old: Visual, inner: Visual, mark: Visual, head: Visual, body: Visual, back: Visual, // old, back: what was there before, on its way out
    k: f32, screen: RECT, closed: f32, size: (f32, f32), speed: (f32, f32), moving: bool, leaving: bool, last: Instant, // screen scale, width when closed, the shape right now
    turn: f32, dir: f32, drew: usize, swap: f32, was_wide: f32, who: String, tab: Glide, marked: String, level: Glide, heat: Vec<(Hot, f32)>, pace: (u32, Option<Instant>, f32, f32), gaps: Vec<f32>, slow: (u32, usize, f32), // pages and news change softly; the light under the mouse; how evenly it moved
    seat: Glide, calm: bool, bare: bool, // who stands first on the page of the call; it stays over a game and the mouse goes through it; nothing behind it there
    pub open: bool, pin: bool, inside: Option<Instant>, away: Option<Instant>, hot: Hot, page: usize,
    under: Under, shown: bool, forced: bool, edge: Option<Instant>, polls: u32, moves: bool,
    key: String, keyo: String, art: Option<(PathBuf, u32, Option<Com>)>, games: Vec<(App, Option<Com>)>, vol: Option<(f32, bool)>, down: Option<Hot>,
    next: Option<usize>, off: usize, files: Vec<PathBuf>, clips: Vec<String>, mix: Vec<Prog>, asked: Instant, pics: std::collections::HashMap<PathBuf, Com>, grab: Option<(f32, f32)>, said: Option<Instant>, dragged: bool, wave: Visual, bars: [f32; 5], waves: bool, high: f32, note: Option<Note>, ears: Option<Ears>, keyed: Option<Instant>, born: Instant, ends: Vec<String>, played: (f64, f64), counted: Option<Instant>, side: extra::Side,
    kind: u8, dusk: bool, lev: f32, names: Vec<f32>, voices: Vec<(String, f32, f32)>, hush: Option<Instant>, faces: std::collections::HashMap<PathBuf, Option<Com>>, tint: Option<Color>, wash: Option<Com>, ear: (Visual, Visual), eared: String, went: (f32, f32), vol_page: Mixer, bats: Vec<crate::power::Dev>, told: Vec<String>, song: Option<Prog>, turns: f32, lasts: String, own: isle::Own, extra: bool, pitch: f32, first: f32, signs: bool, months: i32, strip: bool, game: HWND, known: game::Known, heard: Vec<(String, Instant)>, // strip: your call over this game, heard: who talked last
    // off: scrolled by this many
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_MOUSEACTIVATE { return MA_NOACTIVATE as LRESULT; } // what you do keeps the keyboard
    if crate::P.is_null() { return DefWindowProcW(h, m, wp, lp); }
    let p = &mut *crate::P;
    let (x, y) = ((lp & 0xffff) as i16 as f32, (lp >> 16 & 0xffff) as i16 as f32);
    match m {
        WM_TIMER if wp == 1 => p.notch_move(),
        WM_TIMER if wp == 3 => p.notch_note_end(),
        WM_TIMER if wp == 4 => p.notch_waves(),
        WM_TIMER if wp == 5 => p.notch_song_now(),
        WM_TIMER if wp == 6 => p.notch_voices(),
        WM_TIMER => p.notch_poll(),
        WM_MOUSEMOVE => p.notch_mouse(x, y, wp & 1 != 0),
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => p.notch_left(),
        WM_LBUTTONDOWN => p.notch_press(x, y),
        WM_LBUTTONUP => p.notch_release(x, y),
        WM_RBUTTONUP => p.notch_right(x, y),
        WM_DROPFILES => { let l = crate::shell::dropped(wp as _); p.notch_files(l) } // a test drops like this
        PICS => p.notch_again(),
        HEARD => p.notch_heard(),
        POWER => p.notch_power(),
        JOY => p.notch_joy(wp),
        media::TOLD => p.notch_told(wp),
        crate::call::TOLD => p.notch_call(),
        CLIPBOARD => if p.s.on("notch_copy") { pocket::copied() },
        PAPER => if let Some(d) = crate::tune::test() { pocket::clip_add(std::fs::read_to_string(d.join("clip.txt")).unwrap_or_default()) },
        WM_HOTKEY => p.arrow_key(wp),
        WM_KEYDOWN => p.notch_typed(wp as u32),
        WM_MOUSEWHEEL => p.notch_wheel((wp >> 16) as i16 as f32 / 120.0),
        WM_CAPTURECHANGED => {}
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

fn shape_of(s: &Store) -> usize { SHAPES.iter().position(|x| x.0 == s.text("notch_shape")).unwrap_or(0) }
fn mins(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
fn clock(s: &Store) -> (String, String) {
    let mut d: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut d) };
    let time = if s.on("w_24h") { format!("{:02}:{:02}", d.wHour, d.wMinute) } else { format!("{}:{:02}", (d.wHour + 11) % 12 + 1, d.wMinute) };
    (time, format!("{} {} {}", DAYS[d.wDayOfWeek as usize % 7], d.wDay, MONTHS[(d.wMonth as usize + 11) % 12]))
}
/// Quick at first, soft at the end
fn ease(p: f32) -> f32 { 1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(3) }
/// Soft at both ends
fn soft(p: f32) -> f32 { let p = p.clamp(0.0, 1.0); p * p * (3.0 - 2.0 * p) }
pub fn mix(a: Color, b: Color, q: f32) -> Color { Color(a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q, a.2 + (b.2 - a.2) * q, a.3 + (b.3 - a.3) * q) }
/// A spring: time = how long one swing would take, damp 1 = no swing past the end. True = it has arrived
fn spring(v: &mut f32, speed: &mut f32, to: f32, time: f32, damp: f32, dt: f32) -> bool {
    let (w, n) = (std::f32::consts::TAU / time, (dt / 0.002).ceil().max(1.0));
    for _ in 0..n as usize { *speed += ((to - *v) * w * w - *speed * 2.0 * damp * w) * dt / n; *v += *speed * dt / n }
    let there = (to - *v).abs() < 0.12 && speed.abs() < 5.0;
    if there { (*v, *speed) = (to, 0.0) }
    there
}

unsafe fn info(m: HMONITOR) -> RECT { let mut i: MONITORINFO = zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(m, &mut i); i.rcMonitor }
/// The window you see at this point, ours and those that let the mouse through left out
unsafe fn under(pt: POINT, screen: &RECT) -> Under {
    let mut h = GetTopWindow(null_mut());
    while !h.is_null() {
        let mut r: RECT = zeroed();
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if IsWindowVisible(h) != 0 && IsIconic(h) == 0 && ex & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW) == 0 && GetWindowRect(h, &mut r) != 0 && PtInRect(&r, pt) != 0 && !game::hides(h) {
            if let Some(f) = game::about(h) {
                let all = r.left <= screen.left && r.top <= screen.top && r.right >= screen.right && r.bottom >= screen.bottom;
                let bare = GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION;
                return if f.full || all && bare { Under::Full } else if IsZoomed(h) != 0 || r.top <= screen.top + 4 && r.right - r.left > (screen.right - screen.left) / 3 { Under::Big } else { Under::Free };
            }
            let mut p = 0;
            GetWindowThreadProcessId(h, &mut p);
            if p != std::process::id() { return Under::Free; } // the desktop
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
    Under::Free
}

impl Notch {
    pub unsafe fn new(g: &Gfx, s: &Store, test: bool) -> Notch {
        readings::start();
        loads::start(&s.dir);
        media::start(test.then(|| s.dir.clone()));
        let cls = wide(if test { "DuskaydeNotchTest" } else { "DuskaydeNotch" });
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(proc);
        (wc.hInstance, wc.lpszClassName, wc.hCursor) = (inst, cls.as_ptr(), LoadCursorW(null_mut(), IDC_ARROW));
        RegisterClassW(&wc);
        let seen = wide(if test { "DuskaydeNotchViewTest" } else { "DuskaydeNotchView" });
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.lpszClassName = seen.as_ptr();
        RegisterClassW(&wc);
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, cls.as_ptr(), wide("Duskayde Notch").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
        let view = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, seen.as_ptr(), wide("Duskayde Notch View").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
        SetLayeredWindowAttributes(view, 0, 255, LWA_ALPHA);
        let v = || g.visual();
        let (mut root, shape, shell, mark, head, wave) = (v(), v(), v(), v(), v(), v());
        g.fade(&mut root);
        let (mut shut, mut old, mut inner, mut body, mut back) = (v(), v(), v(), v(), v());
        for x in [&mut shut, &mut old, &mut inner, &mut body, &mut back] { g.fade(x) }
        shut.add(&wave);
        root.add(&shape);
        let ear = (v(), v());
        root.add(&ear.0);
        root.add(&ear.1);
        for x in [&mark, &back, &body, &head] { inner.add(x) }
        for x in [&shell, &inner, &old, &shut] { shape.add(x) }
        let _target = g.attach(view, &root);
        pocket::load(&s.dir);
        let thanks = s.dir.join("licences.txt"); // whose ideas are in it
        if !thanks.exists() { let _ = std::fs::write(thanks, include_str!("../licences.txt")); }
        if !test { pocket::takes(h, true, false); windows_sys::Win32::System::DataExchange::AddClipboardFormatListener(h); }
        ears::start(h, HEARD);
        crate::power::start(h, POWER);
        crate::joy::start(h as isize, JOY);
        media::TELL.store(h as isize, Relaxed);
        let now = Instant::now();
        Notch { h, view, _target, _root: root, shape, shell, shut, old, inner, mark, head, body, back, k: 1.0, screen: zeroed(), closed: 230.0, size: (230.0, 0.0), speed: (0.0, 0.0), moving: false, leaving: false, last: now,
            turn: 1.0, dir: 1.0, seat: Glide::new(0.0), calm: false, bare: false, drew: usize::MAX, swap: 1.0, was_wide: 230.0, who: String::new(), tab: Glide::new(0.0), marked: String::new(), level: Glide::new(0.0), heat: vec![], pace: (0, None, 0.0, 0.0), gaps: vec![], slow: (0, 0, 0.0), open: false, pin: false, inside: None, away: None, hot: Hot::None, page: 0,
            under: Under::Free, shown: false, forced: false, edge: None, polls: 0, moves: false, key: String::new(), keyo: String::new(), art: None, games: vec![], vol: None, down: None,
            next: None, off: 0, files: vec![], clips: vec![], mix: vec![], asked: now, pics: Default::default(), grab: None, said: None, dragged: false,
            wave, bars: [0.0; 5], waves: false, high: HIGH, note: None, ears: None, keyed: None, born: now, ends: vec![], played: (0.0, 0.0), counted: None, side: extra::Side::new(),
            kind: isle::built(s).0, dusk: isle::built(s).1, lev: 0.3, names: vec![], voices: vec![], hush: None, faces: Default::default(), tint: None, wash: None, ear, eared: String::new(), went: (0.0, 0.0), vol_page: Mixer::new(), bats: vec![], told: vec![], song: None, turns: 0.0, lasts: String::new(), own: isle::Own::of(s), extra: false, pitch: 80.0, first: 16.0, signs: false, months: 0, strip: false, game: null_mut(), known: game::Known::new(), heard: vec![] }
    }
    pub unsafe fn close(&mut self) {
        self.vol_end();
        readings::NOTCH.store(false, Relaxed);
        loads::NOTCH.store(false, Relaxed);
        media::WANT.store(false, Relaxed);
        ears::stop();
        crate::power::stop();
        crate::call::want(false, std::path::Path::new(""), 0);
        crate::joy::stop();
        if crate::tune::test().is_none() { pocket::takes(self.h, false, false); windows_sys::Win32::System::DataExchange::RemoveClipboardFormatListener(self.h); }
        DestroyWindow(self.h);
        DestroyWindow(self.view);
    }
    /// The shapes of AFTERGLOW for all that is drawn in it
    fn form(&self, g: &Gfx) { g.form.set(if self.dusk { Form { look: crate::pixel::DUSK, dark: false } } else { Form::NONE }) }
    fn goal(&self) -> (f32, f32) { if self.leaving { (self.closed, 0.0) } else if self.open { (self.wide(), self.tall()) } else { (self.closed, self.high) } }
    /// Something in it moves: the main loop gives it one step per refresh of the screen
    pub fn busy(&self) -> bool { (self.shown || self.leaving) && (self.moving || self.leaving || self.turn < 1.0 || self.swap < 1.0 || self.open && !(self.tab.still() && self.warm() && (self.page != 8 || self.side.still()) && (self.page != CALL || self.seat.still())) || self.note.is_some() && !self.level.still()) }
    /// The shape or what is written in it is on its way right now: nothing else may take long
    pub fn runs(&self) -> bool { (self.shown || self.leaving) && (self.moving || self.leaving || self.turn < 1.0 || self.swap < 1.0) }
    /// What the main loop did between two pictures
    pub fn took(&mut self, m: u32, wp: usize, ms: f32) { if self.pace.0 > 0 && ms > self.slow.2 { self.slow = (m, wp, ms) } }
    fn warm(&self) -> bool { self.heat.iter().all(|x| x.1 == (x.0 == self.hot) as u8 as f32) && (self.hot == Hot::None || self.heat.iter().any(|x| x.0 == self.hot)) }
    unsafe fn timer(&mut self, ms: u32) { if self.polls != ms { self.polls = ms; if ms == 0 { KillTimer(self.h, 2); } else { SetTimer(self.h, 2, ms, None); } } }

    /// Width and height of the window you see, in dots of the screen
    fn sheet(&self) -> (i32, i32) { ((((OW.max(self.closed) + ROOM * 2.0) * self.k / 2.0).ceil() * 2.0) as i32, ((290.0 + PILL + ROOM) * self.k).ceil() as i32) }
    /// Both windows in their places. The one for the mouse has its new size at once
    unsafe fn window(&self, s: &Store) {
        let ((w, h), (vw, vh)) = (self.goal(), self.sheet());
        let (pw, ph) = ((w * self.k).ceil() as i32, (h * self.k).ceil() as i32);
        let top = if shape_of(s) == 1 { (PILL * self.k) as i32 } else { 0 };
        let (mid, flags) = (self.screen.left + self.screen.right, SWP_NOACTIVATE | SWP_NOREDRAW);
        let seen = |on: bool| if on { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
        SetWindowPos(self.view, HWND_TOPMOST, (mid - vw) / 2, self.screen.top, vw, vh, flags | seen(self.shown || self.leaving));
        SetWindowPos(self.h, HWND_TOPMOST, (mid - pw) / 2, self.screen.top + top, pw, ph, flags | seen(self.shown && (self.open || !self.strip && !self.calm))); // over a game the mouse goes through it
    }
    /// Shape, light and the pictures in it, at this moment
    unsafe fn place(&self, g: &Gfx, s: &Store, t: Theme) {
        let (k, kind, w) = (self.k, shape_of(s), self.size.0);
        let (t, base) = (self.dye(t), self.base());
        self._root.opacity(if self.strip && !self.open { s.num("notch_callseen", 90.0) / 100.0 } else { 1.0 });
        let h = self.size.1.max(base); // smaller than that: it goes up out of the screen
        let vw = self.sheet().0 as f32;
        let part = self.part();
        let rad = self.round(s, part);
        let up = if kind == 1 { 0.0 } else { rad }; // the upper corners of a notch lie above the screen
        let bare = if self.bare && self.note.is_none() { soft(part * 3.0) } else { 1.0 }; // over a game without its background, open it has one
        for v in [&self.shell, &self.ear.0, &self.ear.1] { v.opacity(bare) }
        let hang = if kind == 1 { ((PILL * k) as i32) as f32 } else { 0.0 };
        let gone = (base - self.size.1).max(0.0) / base * (base * k + hang);
        let left = if self.moving { (vw - w * k) / 2.0 } else { ((vw - w * k) / 2.0).round() };
        self.shape.at(left, hang - up * k - gone);
        g.round_clip(&self.shape, w * k, (h + up) * k, rad * k);
        let dark = s.num("notch_dark", 100.0) / 100.0;
        if self.kind == 1 && kind == 0 { // the corners that lead into it grow with it
            let z = self.ear_part();
            self.ear.0.at(left - isle::EAR * k + 0.5, -gone);
            self.ear.0.turn(z, 0.0, isle::EAR * k, 0.0);
            self.ear.1.at(left + (w - isle::OVER) * k - 0.5, -gone);
            self.ear.1.turn(z, 0.0, isle::OVER * k, 0.0);
        } else { for e in [&self.ear.0, &self.ear.1] { e.at(-9000.0, 0.0) } }
        g.paint(&self.shell, w, h + up, k, |p| self.paint_shell(p, w, h + up, up, part, dark, rad, t, self.kind == 1 && kind == 0));
        // what is written stands still on the screen while the shape around it grows
        let mid = |wide: f32| ((vw - wide * k) / 2.0).round() - left;
        let (seen, e) = (1.0 - soft(part * 3.2), ease(self.swap));
        self.shut.at(mid(self.closed), (up + (1.0 - e) * 9.0) * k);
        self.shut.opacity(seen * soft(self.swap * 1.35 - 0.35));
        if self.swap < 1.0 { self.old.at(mid(self.was_wide), (up - e * 9.0) * k); self.old.opacity(seen * (1.0 - soft(self.swap * 2.2))) } else { self.old.at(-9000.0, 0.0) }
        let z = 0.93 + 0.07 * ease(part);
        self.inner.at(mid(OW), up * k);
        self.inner.turn(z, 0.0, OW * k / 2.0, 0.0);
        self.inner.opacity(if self.open { soft((part - 0.22) / 0.62) } else { soft((part - 0.30) / 0.60) });
        // the pages: the old one leaves to one side, the new one comes from the other
        let e = ease(self.turn);
        let way = |x: f32| if self.vol_page.up && self.page == VOL { (0.0, x.round()) } else { (x.round(), 0.0) }; // sideways, or up and down
        let far = if self.dusk { 26.0 } else { 34.0 };
        let to = way((1.0 - e) * far * self.dir * k * (self.turn < 1.0) as u8 as f32);
        self.body.at(to.0, to.1);
        self.body.opacity(soft(self.turn * 1.4 - 0.2 * (1.0 - self.turn)));
        if self.turn < 1.0 { let to = way(-e * far * self.dir * k); self.back.at(to.0, to.1); self.back.opacity(1.0 - soft(self.turn * 2.4)) } else { self.back.at(-9000.0, 0.0) }
        self.mark.at((self.first + self.tab.v * self.pitch) * k, if self.tab.to < 0.0 || self.grows() { -9000.0 } else { 9.0 * k });
    }
    /// The shape sets out for its new size, with the speed it already has
    unsafe fn begin(&mut self, g: &Gfx, s: &Store, t: Theme) {
        if !self.busy() { self.last = Instant::now(); }
        self.moving = s.on("motion") && (self.shown || self.leaving);
        if self.moving { SetTimer(self.h, 1, 30, None); } else { (self.size, self.speed) = (self.goal(), (0.0, 0.0)) }
        self.went = self.goal();
        if !self.moving && !self.open && self.page == VOL { self.page = 0 }
        if self.kind == 1 { self.isle_ears(g, s.num("notch_dark", 100.0) / 100.0, t) }
        self.window(s);
        self.place(g, s, t);
        g.commit();
    }
    /// One picture further
    pub unsafe fn frame(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let (now, dt) = (Instant::now(), self.last.elapsed().as_secs_f32().min(0.034));
        self.last = now;
        if let Some(l) = self.pace.1.filter(|_| self.pace.0 > 0) { self.pace.2 = self.pace.2.max((now - l).as_secs_f32() * 1000.0) }
        if let Some(l) = self.pace.1.filter(|_| self.gaps.len() < 200) { self.gaps.push((now - l).as_secs_f32() * 1000.0) }
        (self.pace.0, self.pace.1) = (self.pace.0 + 1, Some(now));
        if self.moving {
            let ((w, h), (time, damp)) = (self.goal(), match (self.open, self.dusk) { (true, false) => (0.40, 0.80), (true, true) => (0.42, 0.80), (_, true) => (0.38, 0.92), _ => (0.34, 1.0) });
            let a = spring(&mut self.size.0, &mut self.speed.0, w, time, damp, dt);
            let b = spring(&mut self.size.1, &mut self.speed.1, h, time * 1.06, (damp + 0.05).min(1.0), dt);
            self.moving = !(a && b);
            if !self.moving && !self.open && self.page == VOL { self.page = 0 } // it is closed: what is said there is measured like always
        }
        self.turn = (self.turn + dt / 0.28).min(1.0);
        self.swap = (self.swap + dt / 0.26).min(1.0);
        let glides = self.grows() && !self.tab.still();
        self.tab.step(dt, if self.dusk { 13.0 } else { 20.0 });
        if glides && self.open && self.warm() { self.draw_open(g, s, t); }
        let goes = self.open && (self.page == 8 && !self.side.still() || self.page == CALL && !self.seat.still());
        if goes { if self.page == 8 { self.side.step(dt) } else { self.seat.step(dt, 11.0) } }
        if self.open && self.warm() && goes { self.draw_open(g, s, t); }
        if self.open && !self.warm() {
            if self.hot != Hot::None && !self.heat.iter().any(|x| x.0 == self.hot) { self.heat.push((self.hot, 0.0)) }
            let hot = self.hot;
            for x in &mut self.heat { let to = (x.0 == hot) as u8 as f32; x.1 += (to - x.1) * (1.0 - (-dt * if to > 0.0 { 26.0 } else { 15.0 }).exp()); if (to - x.1).abs() < 0.02 { x.1 = to } }
            self.heat.retain(|x| x.1 > 0.0 || x.0 == hot);
            self.draw_open(g, s, t);
        }
        if self.note.is_some() && !self.level.still() { self.level.step(dt, 18.0); if !self.open { self.draw_shut(g, s, t); } }
        if self.leaving && !self.moving { self.leaving = false; ShowWindow(self.view, SW_HIDE); }
        if self.kind == 1 { self.isle_ears(g, s.num("notch_dark", 100.0) / 100.0, t) }
        self.place(g, s, t);
        g.commit();
        self.pace.3 += now.elapsed().as_secs_f32() * 1000.0;
        if !self.busy() {
            let (n, _, worst, work) = std::mem::replace(&mut self.pace, (0, None, 0.0, 0.0));
            let gaps = std::mem::take(&mut self.gaps);
            if n > 12 && crate::tune::test().is_some() { crate::start::wrote(&s.dir, &format!("notch gaps: {:?}", gaps.iter().map(|x| x.round() as i32).collect::<Vec<_>>())) }
            if n > 12 && self.page != 8 { crate::start::wrote(&s.dir, &format!("notch: {n} pictures in {:.0} ms, longest {worst:.1} ms, {} over 9 ms (the first at {:?}), {:.2} ms of work each; longest message {:#x} {} {:.1} ms", gaps.iter().sum::<f32>(), gaps.iter().filter(|x| **x > 9.0).count(), gaps.iter().position(|x| *x > 9.0), work / n as f32, self.slow.0, self.slow.1, self.slow.2)) }
            self.slow = (0, 0, 0.0);
        }
    }
    /// What the closed notch says is something else now: the old goes up, the new comes from below
    unsafe fn change(&mut self, s: &Store, who: String) {
        if self.who == who { return; }
        self.who = who;
        if self.open || !self.shown || self.key.is_empty() || !s.on("motion") { return; }
        if !self.busy() { self.last = Instant::now(); }
        self.shut.remove(&self.wave);
        std::mem::swap(&mut self.shut, &mut self.old);
        self.shut.add(&self.wave);
        (self.was_wide, self.swap) = (self.closed, 0.0);
    }
    unsafe fn cover(&mut self, g: &Gfx, m: &Option<Song>) {
        let want = m.as_ref().and_then(|m| m.art.clone().map(|a| (a, m.turn)));
        if self.art.as_ref().map(|a| (&a.0, a.1)) == want.as_ref().map(|a| (&a.0, a.1)) { return; }
        (self.wash, self.tint) = (None, None);
        let kind = self.kind;
        let mut look = None;
        self.art = want.map(|(p, n)| { let b = pixels(&p, 160, 160).and_then(|x| { // the middle of it, square
            let q = x.w.min(x.h);
            let (l, u) = ((x.w - q) / 2, (x.h - q) / 2);
            look = Some(isle::wash(&x));
            let mut d: Vec<u8> = (0..q).flat_map(|y| { let i = (((y + u) * x.w + l) * 4) as usize; x.d[i..i + (q * 4) as usize].iter().copied() }).collect();
            if kind > 0 { // round corners
                let r = q as f32 * 0.185;
                for i in 0..(q * q) as usize {
                    let far = |v: usize| (r - (v as f32 + 0.5)).max(v as f32 + 0.5 - (q as f32 - r)).max(0.0);
                    let (a, b) = (far(i % q as usize), far(i / q as usize));
                    let c = (r + 0.5 - (a * a + b * b).sqrt()).clamp(0.0, 1.0);
                    if c < 1.0 { for v in &mut d[i * 4..i * 4 + 4] { *v = (*v as f32 * c) as u8 } }
                }
            }
            g.bitmap(&Pix { w: q, h: q, d })
        }); (p, n, b) });
        if let Some((w, c)) = look { (self.wash, self.tint) = (g.bitmap(&w), Some(c)) }
    }
    unsafe fn draw_art(&self, p: &Pen, r: Rect, rad: f32, t: Theme) {
        match self.art.as_ref().and_then(|a| a.2.as_ref()) {
            Some(b) => { p.image(b, r, 1.0); if self.kind > 0 { return; } p.stroke(r, rad * 0.4, t.red.a(0.7), 1.0) }
            None => { p.fill(r, rad, t.red.a(0.28)); p.icon('\u{E767}', r, (r.b - r.t) * 0.46, WHITE) }
        }
    }

    // ---------------------------------------------------------------- closed
    /// News in it: a sign, a line, and how far or what kind below
    unsafe fn draw_note(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        let n = self.note.as_ref().unwrap();
        let who = format!("note{:?}{}", n.part.is_some(), if n.part.is_some() { "" } else { &n.text });
        if let Some(a) = n.part { if self.who != who || !s.on("motion") { self.level = Glide::new(a) } else if self.level.to != a { if !self.busy() { self.last = Instant::now(); } self.level.to = a } } // the bar runs to its new place
        let key = format!("note{}{}{}{:?}{:.3}{}{:?}", n.icon, n.text, n.small, n.part, self.level.v, self.k, t.red);
        if self.key == key { return false; }
        self.change(s, who);
        let n = self.note.as_ref().unwrap();
        let w = if shape_of(s) == 2 { (self.screen.right - self.screen.left) as f32 / self.k * 0.96 } else if n.part.is_some() { 300.0 } else { ((58.0 + g.width(&n.text, 14.0, true).max(g.width(&n.small, 11.0, true)).clamp(120.0, 300.0) + 26.0 + if n.dev.is_some() && self.kind > 0 { 80.0 } else { 0.0 }) / 8.0).ceil() * 8.0 };
        g.paint(&self.shut, w, NOTE, self.k, |p| {
            let l = if shape_of(s) == 2 { w / 2.0 - 150.0 } else { 0.0 };
            if self.kind > 0 { return self.isle_note(p, n, l, if l > 0.0 { l + 300.0 } else { w }); }
            let q = rect(l + 16.0, 8.0, 32.0, 32.0);
            p.fill(q, 16.0, t.red.a(if n.bad { 0.55 } else { 0.22 }));
            if n.icon == '\u{E720}' { draw_mic(p, q, 15.0, n.bad, WHITE, WHITE) } else { p.icon(n.icon, q, 15.0, WHITE) }
            let r = if l > 0.0 { l + 300.0 } else { w };
            if n.part.is_some() {
                let a = self.level.v;
                let w = r - l - 58.0 - 72.0;
                p.fill(rect(l + 58.0, 21.5, w, 5.0), 2.5, WHITE.a(0.16));
                if a > 0.0 { p.gradient(rect(l + 58.0, 21.5, (w * a).max(5.0), 5.0), 2.5, (l + 58.0, 0.0), (l + 58.0 + w, 0.0), &[(0.0, t.steel.a(if n.bad { 0.3 } else { 1.0 })), (1.0, t.red.a(if n.bad { 0.3 } else { 1.0 }))]) }
                p.text(&n.text, rect(r - 70.0, 14.0, 52.0, 20.0), 14.0, true, WHITE, Al::R);
            } else {
                p.text(&n.text, rect(l + 58.0, 6.0, r - l - 58.0 - 16.0, 20.0), 14.0, true, WHITE, Al::L);
                p.text(&n.small, rect(l + 58.0, 25.0, r - l - 58.0 - 16.0, 16.0), 11.0, true, if n.bad { t.red } else { t.text.a(0.7) }, Al::L);
            }
        });
        self.wave.at(0.0, -200.0 * self.k);
        let moved = w != self.closed || self.high != NOTE;
        (self.key, self.closed, self.high) = (key, w, NOTE);
        if moved && !self.open { self.begin(g, s, t) }
        true
    }
    /// The other looks have another font
    unsafe fn draw_shut(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        if self.counted.is_none_or(|t| t.elapsed().as_secs() > 30) { (self.counted, self.played) = (Some(Instant::now()), s.played()) }
        let t = self.dye(t);
        g.face.set(self.font());
        self.form(g);
        g.shade.set((self.bare && self.note.is_none()) as u8 as f32);
        let r = self.draw_shut_in(g, s, t);
        g.shade.set(0.0);
        g.form.set(Form::NONE);
        g.face.set(""); r }
    unsafe fn draw_open(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        g.face.set(self.font());
        self.form(g);
        let r = self.draw_open_in(g, s, t);
        g.form.set(Form::NONE);
        g.face.set("");
        if self.open && self.shown && self.went != self.goal() { self.begin(g, s, t) } // a page of another height
        else if r && self.kind == 2 && !self.moving { self.place(g, s, t) }
        r
    }
    fn font(&self) -> &'static str { if self.kind == 0 { "" } else { isle::font() } }
    unsafe fn draw_shut_in(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        if self.note.as_ref().is_some_and(|n| Instant::now() < n.till && (self.under != Under::Full || n.force || s.on("notch_notegame"))) && !self.open { return self.draw_note(g, s, t); }
        self.note = None;
        if self.strip { return self.strip_draw(g, s, t); }
        if self.kind > 0 { return self.isle_shut(g, s, t); }
        let bat = crate::power::lowest(&self.bats).filter(|_| s.on("notch_batring")).cloned();
        let song = media::now().filter(|m| media::on(s) && m.plays);
        let n = readings::now();
        let load = loads::now().into_iter().find(|l| !l.done).filter(|_| s.on("notch_down"));
        let (time, date) = clock(s);
        let num = |v: Option<f32>, e: &str| v.map_or("--".to_string(), |v| format!("{v:.0}{e}"));
        let use_ = if s.on("notch_use") { vec![("CPU", num(n.cpu, "%")), ("GPU", num(n.gpu_temp, "\u{b0}"))] } else { vec![] };
        let down = load.map(|l| l.part.map_or_else(|| bytes(l.got), |p| format!("{:.0}%", p * 100.0)));
        let tm = pocket::timer();
        let rings = tm.rings() && s.on("notch_timer");
        let count = (s.on("notch_timer") && tm.begun()).then(|| face(tm.left())).filter(|_| !rings);
        let song = song.filter(|_| !rings);
        let off = s.on("notch_mic") && self.ears.as_ref().is_some_and(|e| e.mic == Some(true));
        let rest = song.as_ref().filter(|m| m.long > 0.0 && s.on("notch_rest")).map(|m| format!("-{}", mins(m.long - m.at)));
        let waves = song.is_some() && s.on("notch_waves");
        let today = (song.is_none() && !rings && s.on("notch_played") && s.on("playtime") && self.played.0 >= 1.0).then(|| hours(self.played.0));
        let song_key = song.as_ref().map(|m| (m.title.clone(), m.turn));
        let bar = shape_of(s) == 2;
        let eyes = if song.is_none() && !rings && !off && down.is_none() && count.is_none() && use_.is_empty() { isle::tired(s) } else { 0 };
        let sides = self.both(g, s, rings);
        let (sl, sr) = (sides[0].1, sides[1].1);
        let call = if talk::live(s) && !rings { self.call_key() } else { String::new() };
        let key = format!("{call}{eyes}{sides:?}{song_key:?}{use_:?}{down:?}{count:?}{rings}{off}{rest:?}{waves}{today:?}{bat:?}{time}{date}{}{:?}{}{:?}", self.k, t.red, shape_of(s), self.screen.right - self.screen.left);
        if self.key == key { return false; }
        self.change(s, format!("{:?}{rings}{eyes}", song_key.as_ref().map(|x| &x.0)));
        self.key = key;
        self.cover(g, &song);
        // ---- how wide each piece is: a number that changes does not move the others
        let date = if rings { pocket::rang().to_uppercase() } else { date };
        let name = song.map(|m| m.title);
        let left = name.as_ref().map_or_else(|| g.width(&date, 12.5, true) + 4.0, |x| 30.0 + (g.width(x, 13.0, true) + 4.0).min(if bar { 420.0 } else { 150.0 }));
        let cell = 66.0;
        let long = rest.as_ref().map_or(0.0, |r| g.width(&r.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>(), 13.0, true) + 14.0);
        let day = today.as_ref().map_or(0.0, |d| g.width(d, 13.0, true) + 36.0);
        let mid = if waves { 34.0 } else { 0.0 } + long + day + use_.len() as f32 * cell + if down.is_some() { 66.0 } else { 0.0 } + if count.is_some() { 76.0 } else { 0.0 };
        let right = g.width(if time.len() > 4 { "00:00" } else { "0:00" }, 14.5, true) + 4.0;
        let sign = if off { 26.0 } else { 0.0 } + if bat.is_some() { 26.0 } else { 0.0 };
        let need = 18.0 + left + 16.0 + mid + if mid > 0.0 { 8.0 } else { 0.0 } + sign + right + 18.0;
        let w = if bar { (self.screen.right - self.screen.left) as f32 / self.k * 0.96 - sl - sr } else { (need / 8.0).ceil() * 8.0 };
        let all = w + sl + sr;
        let (moved, grew) = (all != self.closed, self.high != HIGH);
        (self.closed, self.high) = (all, HIGH);
        let start = if bar { (w - mid) / 2.0 } else { 18.0 + left + 16.0 };
        self.waves = waves;
        self.wave.at(((sl + start) * self.k).round(), if waves { (8.0 * self.k).round() } else { -200.0 * self.k });
        g.paint(&self.shut, all, HIGH, self.k, |p| { self.draw_sides(p, s, &sides, all, HIGH, t); p.shift(sl, || {
            if eyes > 0 { return isle::draw_eyes(p, w / 2.0, 16.5, eyes == 2); }
            match &name {
                Some(x) => { self.draw_art(p, rect(16.0, 6.0, 21.0, 21.0), 6.0, t); p.text(&crate::ar::raw(x), rect(46.0, 7.0, left - 30.0, 20.0), 13.0, true, WHITE, Al::L) }
                None if rings => { p.fill(rect(0.0, 0.0, w, HIGH), 0.0, t.red.a(0.35)); p.text(&date, rect(18.0, 7.0, left, 20.0), 12.5, true, WHITE, Al::L) }
                None => p.text(&date, rect(18.0, 7.0, left, 20.0), 12.5, true, t.red, Al::L),
            }
            let mut x = start + if waves { 34.0 } else { 0.0 };
            if let Some(r) = &rest { p.text(r, rect(x, 7.0, long - 8.0, 20.0), 13.0, true, t.text, Al::L); x += long }
            if let Some(d) = &today { p.icon('\u{E7FC}', rect(x, 8.0, 18.0, 18.0), 14.0, t.red); p.text(d, rect(x + 23.0, 7.0, day - 25.0, 20.0), 13.0, true, WHITE, Al::L); x += day }
            if let Some(d) = &bat { isle::ring(p, w - 18.0 - right - sign + 11.0, 17.0, 8.5, d, None) }
            if off { draw_mic(p, rect(w - 18.0 - right - 24.0, 8.0, 18.0, 18.0), 13.0, true, WHITE, t.red) }
            for (a, b) in &use_ {
                p.text(a, rect(x, 8.0, 30.0, 18.0), 10.5, true, t.text.a(0.62), Al::L);
                p.text(b, rect(x + 27.0, 7.0, 36.0, 20.0), 13.0, true, WHITE, Al::L);
                x += cell;
            }
            if let Some(d) = &down { p.icon('\u{E896}', rect(x, 8.0, 16.0, 18.0), 12.0, t.red); p.text(d, rect(x + 19.0, 7.0, 46.0, 20.0), 13.0, true, WHITE, Al::L); x += 66.0 }
            if let Some(d) = &count { p.icon('\u{E916}', rect(x, 8.0, 16.0, 18.0), 12.0, t.red); p.text(d, rect(x + 19.0, 7.0, 56.0, 20.0), 13.0, true, WHITE, Al::L) }
            p.text(&time, rect(w - 18.0 - right, 6.0, right, 21.0), 14.5, true, WHITE, Al::R);
        }) });
        if (moved || grew) && !self.open { self.begin(g, s, t) }
        true
    }

    // ---------------------------------------------------------------- open
    fn pages(s: &Store) -> Vec<usize> { [0, CALL, 10, 1, 3, 2, 4, 5, 6, 7, 8, 9].into_iter().filter(|i| PAGES[*i].0.is_empty() || s.on(PAGES[*i].0)).filter(|i| *i != CALL || talk::shown(s)).filter(|i| *i < 4 || *i == 7 || *i >= 9 || *i == 8 && media::on(s) || *i < 7 && s.on("notch_tools")).collect() }
    fn tools(s: &Store) -> Vec<(Tool, char, &'static str)> {
        TOOLS.iter().copied().filter(|t| match t.0 { Tool::Translate => s.on("tr"), Tool::Sound => s.on("notch_sound"), Tool::Copied => s.on("notch_copy"), Tool::Timer => s.on("notch_timer"), Tool::Panel => s.on("panel") || s.on("pages"), Tool::Downloads => s.on("dl"), Tool::Convert => s.on("conv"), _ => true }).collect()
    }
    /// The buttons of the song: play and pause exactly in the middle of the notch, the ways to play at the right edge. The first one is the one furthest left
    fn keys(s: &Store, m: &Song, y: f32) -> Vec<(Hot, Rect)> {
        let modes = s.on("notch_modes");
        let mut l = vec![];
        let at = |h, c: f32, w: f32| (h, rect(c - w / 2.0, y + (36.0 - w) / 2.0, w, w));
        if isle::long(s, m) { l.extend([at(Hot::Ago, OW / 2.0 - 78.0, 32.0), at(Hot::Ahead, OW / 2.0 + 78.0, 32.0)]) }
        l.extend([at(Hot::Back, OW / 2.0 - 39.0, 34.0), at(Hot::Toggle, OW / 2.0, 34.0), at(Hot::Next, OW / 2.0 + 39.0, 34.0)]);
        let more = [(modes && m.again.is_some()).then_some(Hot::Again), (modes && m.mixed.is_some()).then_some(Hot::Mixed), s.on(PAGES[8].0).then_some(Hot::Side)];
        l.extend(more.into_iter().flatten().enumerate().map(|(i, h)| at(h, OW - 32.0 - i as f32 * 35.0, 32.0)));
        l
    }
    /// Everything you can press and where, in points of the open notch
    fn spots(&self, s: &Store, m: &Option<Song>) -> Vec<(Hot, Rect)> {
        if self.page == VOL { return self.vol_spots(); }
        let mut v = vec![];
        let (tabs, signs, x, q) = isle::nav(s);
        let grown = if self.grows() { self.grown(tabs.len()) } else { vec![] };
        for (n, i) in tabs.iter().enumerate() { v.push((Hot::Page(*i), if self.grows() { let a = grown[n]; rect(a.0, 5.0, a.1, 34.0) } else if signs { rect(x + n as f32 * q, 5.0, q, 34.0) } else { rect(x + n as f32 * q, 9.0, q - 6.0, 26.0) })) }
        if let Some(a) = grown.last() { v.push((Hot::Gear, rect(a.0, 5.0, a.1, 34.0))) } else if signs { v.push((Hot::Gear, rect(x + tabs.len() as f32 * q + 14.0, 5.0, q, 34.0))) }
        v.push((Hot::Pin, rect(if signs { 14.0 } else { OW - 42.0 }, 9.0, 28.0, 26.0)));
        if s.on("notch_power") && !signs { v.push((Hot::Bat, rect(342.0, 9.0, 34.0, 26.0))) }
        if self.page == CALL { v.extend(self.call_spots()); return v; }
        if self.kind > 0 && self.page == 0 { v.extend(self.isle_spots(s, m)); return v; }
        match self.page {
            0 => {
                if m.is_some() && media::on(s) {
                    v.extend(Self::keys(s, m.as_ref().unwrap(), 66.0));
                    if s.on("notch_player") { v.push((Hot::Cover, rect(18.0, 48.0, 64.0, 64.0))) }
                    if m.as_ref().is_some_and(|m| m.long > 0.0) { v.push((Hot::Seek, rect(96.0, 101.0, OW - 114.0, 14.0))) }
                }
                v.extend(self.boxes(s, false));
                if self.vol.is_some() { v.push((Hot::Mute, rect(14.0, 185.0, 26.0, 24.0))); v.push((Hot::Loud, rect(46.0, 188.0, if self.song.is_some() { 172.0 } else { OW - 110.0 }, 18.0))) }
                if self.song.is_some() { v.extend([(Hot::SongMute, rect(282.0, 185.0, 30.0, 24.0)), (Hot::SongLoud, rect(320.0, 188.0, 176.0, 18.0))]) }
            }
            8 => if let Some(m) = m { v.extend(Self::keys(s, m, 173.0)); if m.long > 0.0 { v.push((Hot::Seek, rect(18.0, 154.0, OW - 36.0, 14.0))) } },
            7 => if let Some(e) = &self.ears { for i in self.off..e.outs.len().min(self.off + 5) { v.push((Hot::Dev(i), rect(14.0, 45.0 + (i - self.off) as f32 * 32.0, OW - 28.0, 29.0))) } },
            1 => for i in 0..self.games.len() { let w = (OW - 28.0) / 5.0; v.push((Hot::Game(i), rect(14.0 + i as f32 * w, 48.0, w - 6.0, 156.0))) },
            3 => {
                let w = (OW - 28.0) / 5.0;
                for (n, i) in (self.off..self.files.len()).take(5).enumerate() { let x = 14.0 + n as f32 * w; v.push((Hot::File(i), rect(x, 46.0, w - 6.0, 116.0))); v.push((Hot::FileX(i), rect(x + w - 28.0, 48.0, 20.0, 20.0))) }
                if !self.files.is_empty() {
                    v.push((Hot::All, rect(14.0, 171.0, 170.0, 32.0)));
                    if s.on("conv") { v.push((Hot::Convert, rect(192.0, 171.0, 116.0, 32.0))) }
                    v.push((Hot::Empty, rect(if s.on("conv") { 316.0 } else { 192.0 }, 171.0, 92.0, 32.0)));
                }
            }
            4 => for (n, i) in (self.off..self.mix.len()).take(5).enumerate() { let y = 45.0 + n as f32 * 32.0; v.push((Hot::Prog(i), rect(196.0, y + 2.0, 28.0, 26.0))); v.push((Hot::ProgLoud(i), rect(234.0, y, OW - 234.0 - 72.0, 30.0))) },
            5 => {
                for (n, i) in (self.off..self.clips.len()).take(4).enumerate() { let y = 45.0 + n as f32 * 31.0; v.push((Hot::Clip(i), rect(14.0, y, OW - 28.0, 28.0))); v.push((Hot::ClipX(i), rect(OW - 40.0, y + 3.0, 22.0, 22.0))) }
                if !self.clips.is_empty() { v.push((Hot::Forget, rect(14.0, 175.0, 92.0, 30.0))) }
            }
            6 => {
                v.push((Hot::Start, rect(256.0, 56.0, 130.0, 40.0)));
                for (i, h) in [Hot::Reset, Hot::Less, Hot::More].into_iter().enumerate() { v.push((h, rect(394.0 + i as f32 * 51.0, 56.0, 46.0, 40.0))) }
                let two = if s.on("notch_focus") { 2 } else { 0 };
                let w = (OW - 28.0) / (6 + two) as f32;
                for (i, h) in [Hot::Focus, Hot::Break].into_iter().take(two).enumerate() { v.push((h, rect(14.0 + i as f32 * w, 152.0, w - 6.0, 46.0))) }
                for (i, m) in MINUTES.into_iter().enumerate() { let i = i + two; v.push((Hot::Min(m), rect(14.0 + i as f32 * w, 152.0, w - 6.0, 46.0))) }
            }
            9 => {}
            10 => v.extend(self.board_spots(s, &m.clone().filter(|_| media::on(s)))),
            _ => for (i, t) in Self::tools(s).into_iter().enumerate() { let w = (OW - 28.0) / 3.0; v.push((Hot::Tool(t.0), rect(14.0 + (i % 3) as f32 * w, 46.0 + (i / 3) as f32 * 54.0, w - 8.0, 48.0))) },
        }
        v
    }
    unsafe fn draw_open_in(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        if self.page != VOL && !Self::pages(s).contains(&self.page) { self.page = 0 }
        let (tabs, signs, first, pitch) = isle::nav(s);
        if signs != self.signs { self.drew = usize::MAX } // the point jumps to its new place
        (self.signs, self.first, self.pitch) = (signs, first, pitch);
        if self.grows() { let w: Vec<f32> = tabs.iter().map(|i| g.width(PAGES[*i].1, 12.5, true) + 8.0).collect(); self.names = w }
        self.extra = self.kind > 0 && s.on("notch_under") && media::on(s) && media::now().is_some();
        if self.has(s, "files") { let l = pocket::files(); if l != self.files { pocket::make_pics(self.h, PICS, l.clone()); self.files = l } }
        if self.has(s, "copy") { self.clips = pocket::clips() }
        self.vol_page.call = self.page == VOL && s.on("notch_callvol") && talk::live(s);
        if self.page == VOL || self.page == CALL { self.mates_from() }
        match self.page {
            3 => { let l = pocket::files(); if l != self.files { pocket::make_pics(self.h, PICS, l.clone()); self.files = l } }
            4 | VOL => {
                if self.asked.elapsed().as_millis() > 900 && self.down.is_none() { self.asked = Instant::now(); media::mix_ask(None) }
                let l = media::mix();
                if l != self.mix { pocket::make_pics(self.h, PICS, l.iter().map(|p| p.exe.clone()).filter(|p| p.exists()).collect()); self.mix = l }
            }
            5 => self.clips = pocket::clips(),
            0 | 10 => if s.on("notch_songvol") && media::on(s) { // the knob of the program that plays
                if !matches!(self.down, Some(Hot::SongLoud)) && self.asked.elapsed().as_millis() > 900 { self.asked = Instant::now(); media::mix_ask(None) }
                if !matches!(self.down, Some(Hot::SongLoud)) {
                    let new = media::now().and_then(|m| media::whose(&m.app, &media::mix()));
                    if new.as_ref().map(|x| &x.exe) != self.song.as_ref().map(|x| &x.exe) { if let Some(x) = new.iter().find(|x| x.exe.exists()) { pocket::make_pics(self.h, PICS, vec![x.exe.clone()]) } }
                    self.song = new;
                }
            } else { self.song = None },
            _ => {}
        }
        let (many, room) = match self.page { 3 => (self.files.len(), 5), 4 | VOL => (self.mix.len(), 5), 5 => (self.clips.len(), 4), 7 => (self.ears.as_ref().map_or(0, |e| e.outs.len()), 5), _ => (0, 1) };
        self.off = self.off.min(many.saturating_sub(room));
        for p in if self.page == 3 { self.files.clone() } else if self.page == 4 || self.page == VOL { self.mix.iter().map(|p| p.exe.clone()).collect() } else if self.page == 0 { self.song.iter().map(|p| p.exe.clone()).collect() } else if self.has(s, "files") { self.files.iter().take(4).cloned().collect() } else { vec![] } {
            if !self.pics.contains_key(&p) { if let Some(b) = Some(pocket::pic_of(&p)).filter(|f| f.is_file()).and_then(|f| g.load(&f.to_string_lossy())) { self.pics.insert(p, b); } }
        }
        let tm = pocket::timer();
        let said = self.said.is_some_and(|t| t.elapsed().as_millis() < 1300);
        let folded: Vec<String> = self.clips.iter().skip(self.off).take(4).map(|c| pocket::short(c)).collect();
        let song = media::now().filter(|_| media::on(s));
        self.cover(g, &song);
        let t = self.dye(t);
        let still = !self.busy();
        self.side.look(s, song.as_ref(), self.page == 8);
        if still && !self.side.still() { self.last = Instant::now() }
        let (time, date) = clock(s);
        let n = readings::now();
        let load = loads::now().into_iter().find(|l| !l.done).filter(|_| s.on("notch_down"));
        let num = |v: Option<f32>, e: &str| v.map_or("--".to_string(), |v| format!("{v:.0}{e}"));
        let two = |a: Option<f32>, b: Option<f32>| b.map_or_else(|| num(a, "%"), |b| format!("{}  {b:.0}\u{b0}", num(a, "%")));
        let mut cards = if !s.on("notch_use") { vec![] } else { vec![("PROCESSOR", two(n.cpu, n.cpu_temp), n.cpu), ("GRAPHICS", two(n.gpu, n.gpu_temp), n.gpu), ("RAM", num(n.ram, "%"), n.ram)] };
        let line = load.as_ref().map(|l| (l.name.clone(), l.part, l.part.map_or_else(|| bytes(l.got), |p| format!("{:.0}%", p * 100.0))));
        let last = self.row(s, line.is_some(), song.is_some()).last().copied().unwrap_or(rect(18.0, 122.0, 120.0, 54.0));
        if line.is_none() && s.on("notch_use") { let x = n.net.unwrap_or((0.0, 0.0)); cards.push(("INTERNET", format!("{}/s", bytes(x.0)), None)) }
        let on = |x: Tool| match x { Tool::Translate => Some(crate::tr::on()), Tool::Overlay => Some(s.on("ov")), _ => None };
        let states: Vec<_> = TOOLS.iter().map(|x| on(x.0)).collect();
        let heard = song.as_ref().map(|m| (m.title.clone(), m.by.clone(), m.plays, mins(m.at), m.turn, m.long as i64, m.again, m.mixed));
        let small: Vec<_> = if self.page == 0 { self.quick(s, line.is_some()).into_iter().filter_map(|h| match h { Hot::Small(i) => Some(self.says(i)), _ => None }).collect() } else { vec![] };
        let key = match self.page { VOL => self.vol_key(), CALL => format!("{}{:.3}", self.call_key(), self.seat.v), 10 => format!("{heard:?}{}{}", self.board_key(s), self.dragged), 8 => format!("{heard:?}{}", self.side.key()), 7 => format!("{:?}", self.ears), 0 => format!("{small:?}{}{heard:?}{cards:?}{line:?}{:?}{:?}{:?}{}{:?}", self.extra, self.song, self.ears, self.played, self.pics.len(), self.vol.map(|v| ((v.0 * 100.0).round() as i32, v.1))), 1 => format!("{:?}", self.games.iter().map(|x| &x.0.file).collect::<Vec<_>>()), 3 => format!("{:?}{}{}", self.files, self.pics.len(), self.dragged), 4 => format!("{:?}{}", self.mix, self.pics.len()), 5 => format!("{folded:?}{}{said}", self.clips.len()),
            6 => format!("{}{}{}{:?}", face(tm.left()), tm.runs(), tm.total, pocket::round()), _ => format!("{states:?}") };
        if !s.on("motion") { self.heat = if self.hot == Hot::None { vec![] } else { vec![(self.hot, 1.0)] } }
        let warmth: Vec<_> = self.heat.iter().map(|x| (x.0, (x.1 * 50.0) as i32)).collect();
        let key = format!("{}{tabs:?}{signs}{}{:?}{}{}{time}{date}{warmth:?}{}{}{:?}{key}", if self.grows() { (self.tab.v * 200.0) as i32 } else { 0 }, self.kind, self.bats, self.page, self.off, self.pin, self.k, t.red);
        if self.keyo == key { return false; }
        self.keyo = key;
        // ---- another page: the one before leaves
        let of = |page: usize| match page { 0..=7 | 9.. if signs => page, 4..=6 => 2, 7 | 8 => 0, i => i };
        let place = |page: usize| tabs.iter().position(|i| *i == of(page)).map_or(-1.0, |i| i as f32);
        let (from, to) = (self.drew, self.page);
        self.tab.to = place(to);
        if from == usize::MAX || !s.on("motion") || self.tab.v < 0.0 || self.tab.to < 0.0 { self.tab.v = self.tab.to }
        if from != to {
            if from != usize::MAX && s.on("motion") {
                if !self.busy() { self.last = Instant::now(); }
                std::mem::swap(&mut self.body, &mut self.back);
                (self.turn, self.dir) = (0.0, if (place(to), to) >= (place(from), from) { 1.0 } else { -1.0 });
            } else { self.turn = 1.0 }
            self.drew = to;
            self.vol_page.up = false;
            if to == VOL { self.vol_turn(); }
        } else if to == VOL { if let Some(dir) = self.vol_turn().filter(|_| s.on("motion")) {
            if !self.busy() { self.last = Instant::now(); }
            std::mem::swap(&mut self.body, &mut self.back);
            (self.turn, self.dir, self.vol_page.up) = (0.0, dir, true);
        } }
        let look = format!("{}{}{signs}{:?}", self.k, self.pitch, t.red);
        if self.marked != look && signs { let w = self.pitch; g.paint(&self.mark, w, 30.0, self.k, |p| p.fill(rect(w / 2.0 - 2.2, 24.8, 4.4, 4.4), 2.2, if self.kind == 2 { WHITE } else { t.red })); self.marked = look }
        else if self.marked != look { let w = self.pitch - 6.0; g.paint(&self.mark, w, 26.0, self.k, |p| { let r = rect(0.0, 0.0, w, 26.0); p.fill(r, 9.0, t.red.a(0.20)); p.stroke(r, 9.0, t.red.a(0.85), 1.0) }); self.marked = look }
        let spots = self.spots(s, &song);
        let paint = |p: &Pen, head: bool| {
            let q = |h: Hot| self.heat.iter().find(|x| x.0 == h).map_or(0.0, |x| x.1); // how warm: 0 - 1
            let button = |r: &Rect, on: f32, t1: &str| { p.fill(*r, 10.0, mix(WHITE.a(0.06), t.red.a(0.30), on)); if on > 0.0 { p.stroke(*r, 10.0, t.red.a(0.85 * on), 1.0) } p.text(t1, rect(r.l, (r.t + r.b) / 2.0 - 10.0, r.r - r.l, 20.0), 12.5, true, WHITE, Al::C) };
            if self.page == VOL { if !head { self.vol_draw(p, s, t) } return; }
            if head && self.grows() { // the light glides under the page you are on
                let l = self.grown(tabs.len());
                let v = self.tab.v.clamp(0.0, (tabs.len() - 1) as f32);
                let (i, f) = (v as usize, v.fract());
                let (a, b) = (l[i], l[(i + 1).min(tabs.len() - 1)]);
                let o = Rect { l: a.0 + (b.0 - a.0) * f, t: 6.0, r: a.0 + a.1 + (b.0 + b.1 - a.0 - a.1) * f, b: 38.0 };
                if self.tab.to >= 0.0 { let c = [crate::dusk::card(o, 11.0, 4.0)]; p.inside(&c, || { p.fill(o, 0.0, WHITE.a(0.11)); p.fill(Rect { t: o.b - 2.0, ..o }, 0.0, t.red) }) }
            }
            if !head && self.page == CALL { self.call_page(p, s, t) }
            if !head && self.page == 10 { self.board(p, g, s, t, &song, &time, &date) }
            for (h, r) in &spots {
                if matches!(h, Hot::Page(_) | Hot::Pin | Hot::Bat | Hot::Gear) != head { continue; }
                if self.page == 10 && !head && self.board_hot(p, t, *h, r, q(*h)) { continue; }
                if matches!(h, Hot::CallGo | Hot::CallMic | Hot::CallEar | Hot::CallEnd | Hot::CallSide(_)) { self.call_button(p, *h, r, q(*h), t); continue; }
                if matches!(h, Hot::Vol(_) | Hot::VolBar(_)) { continue; } // drawn with the faces
                if let Hot::Small(i) = h { self.draw_small(p, *i, r, q(*h), t); continue; }
                if !head && (self.kind > 0 && self.page == 0 || matches!(h, Hot::Ago | Hot::Ahead | Hot::Cover)) && self.isle_hot(p, s, t, *h, r, q(*h), &song) { continue; }
                match *h {
                    Hot::Page(i) if self.grows() => {
                        let n = tabs.iter().position(|x| *x == i).unwrap_or(0);
                        let (x, w, on) = self.grown(tabs.len())[n];
                        let q = w - self.names.get(n).copied().unwrap_or(0.0) * on;
                        let c = WHITE.a((0.55 + 0.3 * q_of(&self.heat, *h)).max(0.55 + 0.45 * on));
                        p.icon(isle::sign_of(i), rect(x, 12.0, q, 20.0), 16.0, c);
                        if on > 0.02 { p.clip(rect(x, 5.0, w - 4.0, 34.0), || p.text(PAGES[i].1, rect(x + q - 3.0, 12.0, w - q + 20.0, 20.0), 12.5, true, WHITE.a(on), Al::L)) }
                    }
                    Hot::Page(i) if signs => { let now = i == self.page || i == 0 && self.page == 8; p.icon(isle::sign_of(i), rect(r.l, 11.0, r.r - r.l, 20.0), 17.0, WHITE.a(if now { 1.0 } else { 0.62 + 0.3 * q(*h) })) }
                    Hot::Gear => { p.fill(rect(r.l - 7.0, 14.0, 1.0, 15.0), 0.0, WHITE.a(0.25)); p.icon('\u{E713}', rect(r.l, 11.0, r.r - r.l, 20.0), 17.0, WHITE.a(0.62 + 0.3 * q(*h))) }
                    Hot::Page(i) => {
                        let now = i == self.page || i == 2 && (4..7).contains(&self.page) || i == 0 && matches!(self.page, 7 | 8);
                        if !now && q(*h) > 0.0 { p.fill(*r, 9.0, WHITE.a(0.08 * q(*h))) }
                        p.text(PAGES[i].1, rect(r.l, r.t + 4.0, r.r - r.l, 18.0), 12.0, true, if now { WHITE } else { t.text.a(0.75) }, Al::C);
                    }
                    Hot::Pin => { if q(*h) > 0.0 { p.fill(*r, 9.0, WHITE.a(0.08 * q(*h))) } p.icon(if self.pin { '\u{E77A}' } else { '\u{E718}' }, *r, 13.0, if self.pin { t.red } else { t.text.a(0.8) }) }
                    Hot::Back | Hot::Next | Hot::Toggle => {
                        let big = *h == Hot::Toggle;
                        p.fill(*r, (r.r - r.l) / 2.0, if big { t.red.a(0.6 + (0.85 - 0.6) * q(*h)) } else { WHITE.a(0.06 + (0.16 - 0.06) * q(*h)) });
                        p.icon(match h { Hot::Back => '\u{E892}', Hot::Next => '\u{E893}', _ => if song.as_ref().is_some_and(|m| m.plays) { '\u{E769}' } else { '\u{E768}' } }, *r, 15.0, WHITE);
                    }
                    Hot::Again | Hot::Mixed | Hot::Side => {
                        let (sign, on) = match h { Hot::Mixed => ('\u{E8B1}', song.as_ref().is_some_and(|m| m.mixed == Some(true))), Hot::Side => (' ', self.page == 8), _ => match song.as_ref().and_then(|m| m.again) { Some(1) => ('\u{E8ED}', true), a => ('\u{E8EE}', a == Some(2)) } };
                        p.fill(*r, 16.0, if on { t.red.a(0.26 + 0.14 * q(*h)) } else { WHITE.a(0.10 * q(*h)) });
                        if on { p.stroke(*r, 16.0, t.red.a(0.9), 1.0) }
                        let c = if on { WHITE } else { mix(t.text.a(0.6), WHITE, q(*h)) };
                        if *h == Hot::Side { for (y, w, a) in [(10.0, 11.0, 0.55), (15.0, 16.0, 1.0), (20.0, 9.0, 0.55)] { p.fill(rect(r.l + 16.0 - w / 2.0, r.t + y - 0.25, w, 2.5), 1.2, c.a(c.3 * a)) } }
                        else { p.icon(sign, *r, 14.0, c) }
                    }
                    Hot::Seek => if let Some(m) = &song {
                        let (w, part) = (r.r - r.l, (m.at / m.long).clamp(0.0, 1.0) as f32);
                        p.fill(rect(r.l, r.t + 5.0, w, 4.0), 2.0, WHITE.a(0.16));
                        p.gradient(rect(r.l, r.t + 5.0, (w * part).max(4.0), 4.0), 2.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
                        let o = 5.0 * q(*h);
                        if o > 0.0 { p.fill(rect(r.l + w * part - o, r.t + 7.0 - o, o * 2.0, o * 2.0), o, WHITE) }
                    },
                    Hot::Mute => { let v = self.vol.unwrap_or((0.0, false)); if q(*h) > 0.0 { p.fill(*r, 8.0, WHITE.a(0.08 * q(*h))) } p.icon(if v.1 { '\u{E74F}' } else { '\u{E767}' }, *r, 14.0, if v.1 { t.red } else { t.text }) }
                    Hot::Loud => {
                        let (v, w) = (self.vol.unwrap_or((0.0, false)), r.r - r.l);
                        p.fill(rect(r.l, r.t + 7.0, w, 4.0), 2.0, WHITE.a(0.16));
                        if v.0 > 0.0 { p.gradient(rect(r.l, r.t + 7.0, (w * v.0).max(4.0), 4.0), 2.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel.a(if v.1 { 0.3 } else { 1.0 })), (1.0, t.red.a(if v.1 { 0.3 } else { 1.0 }))]) }
                        p.fill(rect(r.l + w * v.0 - 5.0, r.t + 4.0, 10.0, 10.0), 5.0, WHITE);
                        p.text(&format!("{:.0}%", v.0 * 100.0), rect(r.r + 8.0, r.t, 44.0, 18.0), 12.0, true, t.text, Al::R);
                    }
                    Hot::Game(i) => {
                        let (a, b) = &self.games[i];
                        p.fill(*r, 12.0, mix(WHITE.a(0.05), t.red.a(0.20), q(*h)));
                        if q(*h) > 0.0 { p.stroke(*r, 12.0, t.red.a(0.9 * q(*h)), 1.0) }
                        let (m, z) = ((r.l + r.r) / 2.0, 68.0 + 6.0 * q(*h));
                        match b { Some(b) => p.image(b, rect(m - z / 2.0, r.t + 52.0 - z / 2.0, z, z), 1.0), None => p.icon('\u{E7FC}', rect(m - z / 2.0, r.t + 52.0 - z / 2.0, z, z), 38.0, t.red) }
                        p.text(&crate::ar::raw(&a.name), rect(r.l + 6.0, r.t + 100.0, r.r - r.l - 12.0, 20.0), 12.5, true, WHITE, Al::C);
                        if q(*h) > 0.0 { p.text("PLAY", rect(r.l + 6.0, r.t + 122.0, r.r - r.l - 12.0, 18.0), 11.0, true, t.red.a(q(*h)), Al::C) }
                    }
                    Hot::Tool(x) => {
                        let (_, sign, name) = TOOLS.iter().find(|y| y.0 == x).unwrap();
                        let st = on(x);
                        p.fill(*r, 12.0, if st == Some(true) { t.red.a(0.22 + (0.34 - 0.22) * q(*h)) } else { WHITE.a(0.05 + (0.12 - 0.05) * q(*h)) });
                        let o = if st == Some(true) { 1.0 } else { q(*h) };
                        if o > 0.0 { p.stroke(*r, 12.0, t.red.a(0.85 * o), 1.0) }
                        p.icon(*sign, rect(r.l + 8.0, r.t + 4.0, 40.0, 40.0), 20.0, if st == Some(true) { WHITE } else { t.red });
                        p.text(name, rect(r.l + 54.0, r.t + if st.is_some() { 6.0 } else { 14.0 }, r.r - r.l - 60.0, 20.0), 13.0, true, WHITE, Al::L);
                        if let Some(o) = st { p.text(if o { "ON" } else { "OFF" }, rect(r.l + 54.0, r.t + 24.0, 80.0, 18.0), 11.5, true, if o { t.red } else { t.dim }, Al::L) }
                    }
                    Hot::File(i) => {
                        let f = &self.files[i];
                        let over = q(*h).max(q(Hot::FileX(i)));
                        p.fill(*r, 12.0, mix(WHITE.a(0.05), t.red.a(0.18), over));
                        if over > 0.0 { p.stroke(*r, 12.0, t.red.a(0.85 * over), 1.0) }
                        let m = (r.l + r.r) / 2.0;
                        match self.pics.get(f) { Some(b) => p.image(b, rect(m - 32.0, r.t + 14.0, 64.0, 64.0), 1.0), None => p.icon(if f.is_dir() { '\u{E8B7}' } else { glyph(&f.to_string_lossy()) }, rect(m - 32.0, r.t + 14.0, 64.0, 64.0), 32.0, t.red) }
                        p.text(&crate::ar::raw(&f.file_name().map_or_else(|| f.to_string_lossy(), |n| n.to_string_lossy())), rect(r.l + 6.0, r.t + 88.0, r.r - r.l - 12.0, 18.0), 11.5, true, WHITE, Al::C);
                    }
                    Hot::FileX(i) => { let o = q(*h).max(q(Hot::File(i))); if o > 0.0 { p.fill(*r, 10.0, mix(Color(0.05, 0.05, 0.06, 0.9 * o), t.red, q(*h))); p.icon('\u{E711}', *r, 9.0, WHITE.a(o)) } }
                    Hot::All => button(r, q(*h), &if self.files.len() == 1 { "DRAG IT OUT".into() } else { format!("DRAG ALL {} OUT", self.files.len()) }),
                    Hot::Convert => button(r, q(*h), "CONVERT"),
                    Hot::Empty | Hot::Forget => button(r, q(*h), "CLEAR"),
                    Hot::Clip(i) => {
                        let over = q(*h).max(q(Hot::ClipX(i)));
                        p.fill(*r, 8.0, mix(WHITE.a(0.05), t.red.a(0.18), over));
                        if over > 0.0 { p.stroke(*r, 8.0, t.red.a(0.8 * over), 1.0) }
                        p.text(&crate::ar::raw(folded.get(i - self.off).map_or("", |x| x)), rect(r.l + 12.0, r.t + 4.0, r.r - r.l - 100.0, 20.0), 12.5, false, WHITE, Al::L);
                        if said && i == 0 { p.text("COPIED", rect(r.r - 104.0, r.t + 5.0, 70.0, 18.0), 11.0, true, t.red, Al::R) }
                    }
                    Hot::ClipX(i) => { let o = q(*h).max(q(Hot::Clip(i))); if o > 0.0 { p.icon('\u{E711}', *r, 9.5, mix(t.text.a(o), t.red, q(*h))) } }
                    Hot::Prog(i) => {
                        let m = &self.mix[i];
                        match self.pics.get(&m.exe) { Some(b) => p.image(b, rect(18.0, r.t + 1.0, 24.0, 24.0), 1.0), None => p.icon('\u{E767}', rect(18.0, r.t + 1.0, 24.0, 24.0), 15.0, t.red) }
                        p.text(&m.name, rect(50.0, r.t + 3.0, 142.0, 20.0), 13.0, true, if m.mute { t.dim } else { WHITE }, Al::L);
                        if q(*h) > 0.0 { p.fill(*r, 8.0, WHITE.a(0.08 * q(*h))) }
                        p.icon(if m.mute { '\u{E74F}' } else { '\u{E767}' }, *r, 14.0, if m.mute { t.red } else { t.text });
                    }
                    Hot::ProgLoud(i) => {
                        let (m, w) = (&self.mix[i], r.r - r.l);
                        let a = if m.mute { 0.3 } else { 1.0 };
                        p.fill(rect(r.l, r.t + 13.0, w, 4.0), 2.0, WHITE.a(0.16));
                        if m.vol > 0.0 { p.gradient(rect(r.l, r.t + 13.0, (w * m.vol).max(4.0), 4.0), 2.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel.a(a)), (1.0, t.red.a(a))]) }
                        p.fill(rect(r.l + w * m.vol - 5.0, r.t + 10.0, 10.0, 10.0), 5.0, WHITE);
                        p.text(&format!("{:.0}%", m.vol * 100.0), rect(r.r + 8.0, r.t + 6.0, 46.0, 18.0), 12.0, true, t.text, Al::R);
                    }
                    Hot::Min(m) => { let on = tm.total as u32 == m * 60; p.fill(*r, 10.0, mix(WHITE.a(0.06), t.red.a(0.22), if on { 1.0 } else { q(*h) })); if on { p.stroke(*r, 10.0, t.red.a(0.85), 1.0) }
                        p.text(&m.to_string(), rect(r.l, r.t + 5.0, r.r - r.l, 22.0), 17.0, true, WHITE, Al::C); p.text("MIN", rect(r.l, r.t + 26.0, r.r - r.l, 14.0), 9.5, true, t.text.a(0.6), Al::C) }
                    Hot::Start => { p.fill(*r, 12.0, t.red.a(0.6 + (0.85 - 0.6) * q(*h))); p.text(if tm.runs() { "PAUSE" } else if tm.begun() { "GO ON" } else { "START" }, rect(r.l, r.t + 10.0, r.r - r.l, 20.0), 14.0, true, WHITE, Al::C) }
                    Hot::Reset => { button(r, q(*h), ""); p.icon('\u{E72C}', *r, 15.0, WHITE) }
                    Hot::Less => button(r, q(*h), "\u{2212} 1"),
                    Hot::More => button(r, q(*h), "+ 1"),
                    Hot::Mic | Hot::Out | Hot::Last => {
                        let e = self.ears.clone().unwrap_or_default();
                        let off = *h == Hot::Mic && e.mic == Some(true);
                        p.fill(*r, 11.0, if off { t.red.a(0.30 + (0.42 - 0.30) * q(*h)) } else { mix(WHITE.a(0.055), t.red.a(0.18), q(*h)) });
                        let o = if off { 1.0 } else { q(*h) };
                        if o > 0.0 { p.stroke(*r, 11.0, t.red.a(0.85 * o), 1.0) }
                        let (q, now) = (rect(r.l + 8.0, r.t + 11.0, 32.0, 32.0), e.outs.iter().find(|o| o.id == e.out));
                        let (a, b) = match h {
                            Hot::Mic => { draw_mic(p, q, 18.0, off, t.red, WHITE); ("MIC", if off { "OFF".into() } else { "ON".into() }) }
                            Hot::Out => { p.icon(worn(now), q, 18.0, t.red); ("OUTPUT", now.map_or("None".into(), dev)) }
                            _ => { match &self.games[0].1 { Some(b) => p.image(b, q, 1.0), None => p.icon('\u{E768}', q, 18.0, t.red) } ("CONTINUE", self.games[0].0.name.clone()) }
                        };
                        let x = if *h == Hot::Out { 28.0 } else { 6.0 };
                        p.text(a, rect(r.l + 46.0, r.t + 9.0, r.r - r.l - 46.0 - x, 15.0), 10.0, true, t.text.a(0.62), Al::L);
                        p.text(&b, rect(r.l + 46.0, r.t + 25.0, r.r - r.l - 46.0 - x, 20.0), 13.5, true, WHITE, Al::L);
                    }
                    Hot::OutList => p.icon('\u{E76C}', *r, 10.0, mix(t.text.a(0.55), WHITE, q(*h))),
                    Hot::Dev(i) => if let Some((o, on)) = self.ears.as_ref().and_then(|e| e.outs.get(i).map(|o| (o, o.id == e.out))) {
                        p.fill(*r, 9.0, mix(WHITE.a(0.05), t.red.a(0.20), if on { 1.0 } else { q(*h) }));
                        if on { p.stroke(*r, 9.0, t.red.a(0.85), 1.0) }
                        p.icon(worn(Some(o)), rect(r.l + 8.0, r.t + 3.0, 24.0, 23.0), 14.0, if on { WHITE } else { t.red });
                        p.text(&dev(o), rect(r.l + 42.0, r.t + 4.0, 280.0, 20.0), 13.0, true, WHITE, Al::L);
                        p.text(if on { "IN USE" } else { &o.kind }, rect(r.r - 190.0, r.t + 6.0, 176.0, 18.0), 11.5, true, if on { t.red } else { t.text.a(0.6) }, Al::R);
                    },
                    Hot::Bat => { let c = if self.page == 9 { t.red.a(0.20) } else { WHITE.a(0.08 * q(*h)) }; if c.3 > 0.0 { p.fill(*r, 9.0, c) } match crate::power::lowest(&self.bats) { Some(d) => isle::ring(p, 359.0, 22.0, 9.0, d, None), None => p.icon('\u{E83F}', *r, 15.0, t.text.a(0.75)) } }
                    Hot::SongMute | Hot::SongLoud => if let Some(x) = &self.song {
                        if *h == Hot::SongMute {
                            if q(*h) > 0.0 { p.fill(*r, 8.0, WHITE.a(0.08 * q(*h))) }
                            let i = rect(r.l + 6.0, r.t + 3.0, 18.0, 18.0);
                            match self.pics.get(&x.exe) { Some(b) => p.image(b, i, if x.mute { 0.35 } else { 1.0 }), None => p.icon('\u{E767}', i, 14.0, if x.mute { t.dim } else { t.red }) }
                            if x.mute { p.line(&[[i.l, i.t], [i.r, i.b]], 1.8, t.red) }
                        } else {
                            let (w, a) = (r.r - r.l, if x.mute { 0.3 } else { 1.0 });
                            p.fill(rect(r.l, r.t + 7.0, w, 4.0), 2.0, WHITE.a(0.16));
                            if x.vol > 0.0 { p.gradient(rect(r.l, r.t + 7.0, (w * x.vol).max(4.0), 4.0), 2.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel.a(a)), (1.0, t.red.a(a))]) }
                            p.fill(rect(r.l + w * x.vol - 5.0, r.t + 4.0, 10.0, 10.0), 5.0, WHITE);
                            p.text(&format!("{:.0}%", x.vol * 100.0), rect(r.r + 8.0, r.t, 44.0, 18.0), 12.0, true, t.text, Al::R);
                        }
                    },
                    Hot::Focus | Hot::Break => { // the length under it
                        let (what, on) = (*h == Hot::Focus, matches!((pocket::round().0, h), (1, Hot::Focus) | (2, Hot::Break)));
                        p.fill(*r, 10.0, mix(WHITE.a(0.06), t.red.a(0.22), if on { 1.0 } else { q(*h) }));
                        if on { p.stroke(*r, 10.0, t.red.a(0.85), 1.0) }
                        p.text(if what { "FOCUS" } else { "BREAK" }, rect(r.l, r.t + 8.0, r.r - r.l, 18.0), 13.0, true, WHITE, Al::C);
                        p.text(&if on && what { format!("{} OF 4", pocket::round().1) } else if what { format!("{:.0} MIN", s.num("notch_fmin", 25.0)) } else { format!("{:.0} MIN", s.num("notch_bmin", 5.0)) }, rect(r.l, r.t + 26.0, r.r - r.l, 14.0), 9.5, true, t.text.a(0.6), Al::C)
                    }
                    _ => {}
                }
            }
            if !head && self.kind > 0 && self.page == 0 { self.isle_home(p, s, t, &song, &time, &date); if song.is_some() && !self.extra { return; } }
            if head && signs { p.text(&time, rect(OW - 82.0, 11.0, 64.0, 20.0), 13.0, true, WHITE, Al::R); return; }
            if head { p.text(&format!("{date}   {time}"), rect(OW - 210.0, 12.0, 160.0, 20.0), 13.0, true, WHITE, Al::R); return; }
            match self.page {
                0 => {
                    let up = self.low(song.is_some()) - 122.0;
                    match &song {
                        _ if self.kind > 0 => {}
                        Some(m) => {
                            self.draw_art(p, rect(18.0, 48.0, 64.0, 64.0), 12.0, t);
                            let w = Self::keys(s, m, 66.0)[0].1.l - 96.0 - 10.0;
                            let time = if m.long > 0.0 { format!("{} / {}", mins(m.at), mins(m.long)) } else { String::new() };
                            let need = if time.is_empty() { 0.0 } else { g.width(&time, 12.0, false) + 6.0 };
                            p.text(&crate::ar::raw(&m.title), rect(96.0, 41.0, OW - 112.0 - need - 8.0, 24.0), 16.5, true, WHITE, Al::L);
                            p.text(&time, rect(OW - 18.0 - need, 44.0, need, 18.0), 12.0, false, t.text.a(0.75), Al::R);
                            p.text(&crate::ar::raw(&m.by), rect(96.0, 75.0, w, 18.0), 12.5, false, t.text.a(0.75), Al::L);
                        }
                        None => {
                            p.text(&time, rect(18.0, 42.0, 200.0, 60.0), 50.0, true, WHITE, Al::L);
                            p.text(if media::on(s) { "Nothing plays right now" } else { "" }, rect(OW - 260.0, 66.0, 242.0, 20.0), 12.5, false, t.dim, Al::R);
                        }
                    }
                    let w = (OW - 36.0 + 8.0) / 4.0;
                    for (i, (name, v, part)) in cards.iter().enumerate() {
                        let r = rect(18.0 + i as f32 * w, 124.0 + up, w - 8.0, 52.0);
                        p.fill(r, 10.0, WHITE.a(0.055));
                        p.text(name, rect(r.l + 10.0, r.t + 6.0, w - 24.0, 15.0), 10.0, true, t.text.a(0.62), Al::L);
                        p.text(v, rect(r.l + 10.0, r.t + 20.0, w - 24.0, 20.0), 14.5, true, WHITE, Al::L);
                        if let Some(q) = part { p.fill(rect(r.l + 10.0, r.b - 8.0, w - 28.0, 2.5), 1.2, WHITE.a(0.14)); p.gradient(rect(r.l + 10.0, r.b - 8.0, ((w - 28.0) * q / 100.0).clamp(2.5, w - 28.0), 2.5), 1.2, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel), (1.0, t.red)]) }
                    }
                    if let Some((name, part, v)) = &line { // what comes in, in the place of the internet
                        let r = if s.on("notch_use") { rect(18.0 + 3.0 * w, 124.0 + up, w - 8.0, 52.0) } else { last };
                        let w = r.r - r.l + 8.0;
                        p.fill(r, 10.0, t.red.a(0.14));
                        p.icon(glyph(name), rect(r.l + 6.0, r.t + 5.0, 18.0, 17.0), 12.0, t.red);
                        p.text(name, rect(r.l + 27.0, r.t + 5.0, w - 42.0, 16.0), 11.0, true, t.text, Al::L);
                        p.text(v, rect(r.l + 10.0, r.t + 20.0, w - 24.0, 20.0), 14.5, true, WHITE, Al::L);
                        p.fill(rect(r.l + 10.0, r.b - 8.0, w - 28.0, 2.5), 1.2, WHITE.a(0.14));
                        if let Some(q) = part { p.fill(rect(r.l + 10.0, r.b - 8.0, ((w - 28.0) * q).clamp(2.5, w - 28.0), 2.5), 1.2, t.red) }
                    }
                }
                7 => {}
                9 => self.devices(p, WHITE, t.text.a(0.65)),
                8 => {
                    self.side.draw(p, g, t);
                    if let Some(m) = &song {
                        let w = Self::keys(s, m, 173.0)[0].1.l - 28.0;
                        p.text(&crate::ar::raw(&m.title), rect(18.0, 172.0, w, 20.0), 13.5, true, WHITE, Al::L);
                        by_line(p, g, m, rect(18.0, 191.0, w, 18.0), t);
                    }
                }
                3 => {
                    if self.files.is_empty() {
                        p.fill(rect(14.0, 48.0, OW - 28.0, 154.0), 14.0, t.red.a(if self.dragged { 0.22 } else { 0.07 }));
                        p.stroke(rect(14.0, 48.0, OW - 28.0, 154.0), 14.0, t.red.a(if self.dragged { 1.0 } else { 0.45 }), 1.0);
                        p.icon('\u{E8B7}', rect(OW / 2.0 - 30.0, 74.0, 60.0, 44.0), 32.0, t.red);
                        p.text("Drop files here", rect(20.0, 124.0, OW - 40.0, 22.0), 15.0, true, WHITE, Al::C);
                        p.text("They wait until you drag them out somewhere else", rect(20.0, 148.0, OW - 40.0, 20.0), 12.0, false, t.text.a(0.7), Al::C);
                    } else {
                        if self.dragged { p.stroke(rect(8.0, 41.0, OW - 16.0, 168.0), 14.0, t.red, 1.5) }
                        if self.files.len() > 5 { p.text(&format!("{} - {} of {}", self.off + 1, (self.off + 5).min(self.files.len()), self.files.len()), rect(OW - 130.0, 178.0, 112.0, 18.0), 11.5, true, t.text.a(0.7), Al::R) }
                    }
                }
                4 if self.mix.is_empty() => p.text("No program has sound open right now", rect(20.0, 110.0, OW - 40.0, 20.0), 13.0, false, t.dim, Al::C),
                5 => p.text(if self.clips.is_empty() { "Copy a text anywhere and it waits here" } else { "One click copies it again  \u{b7}  gone when Duskayde closes" }, if self.clips.is_empty() { rect(20.0, 110.0, OW - 40.0, 20.0) } else { rect(120.0, 181.0, OW - 138.0, 18.0) }, 12.0, false, t.text.a(0.65), if self.clips.is_empty() { Al::C } else { Al::R }),
                6 => {
                    p.text(&face(tm.left()), rect(18.0, 42.0, 230.0, 68.0), if tm.left() >= 3600.0 { 46.0 } else { 58.0 }, true, WHITE, Al::L);
                    let part = (tm.left() / tm.total).clamp(0.0, 1.0) as f32;
                    p.fill(rect(18.0, 124.0, OW - 36.0, 5.0), 2.5, WHITE.a(0.14));
                    p.gradient(rect(18.0, 124.0, ((OW - 36.0) * part).max(5.0), 5.0), 2.5, (18.0, 0.0), (OW - 18.0, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
                }
                1 if self.games.is_empty() => p.text("The games you start with Duskayde come here, the last one first", rect(20.0, 110.0, OW - 40.0, 20.0), 13.0, false, t.dim, Al::C),
                _ => {}
            }
        };
        g.paint(&self.head, OW, 40.0, self.k, |p| paint(p, true));
        g.paint(&self.body, OW, OH.max(self.tall()), self.k, |p| paint(p, false));
        true
    }
    fn at(&self, s: &Store, x: f32, y: f32) -> Hot {
        let (x, y) = (x / self.k + self.beside(), y / self.k);
        self.spots(s, &media::now()).into_iter().rev().find(|(_, r)| x >= r.l && x < r.r && y >= r.t && y < r.b).map_or(Hot::None, |x| x.0)
    }
    unsafe fn cursor_in(&self) -> bool {
        let (mut p, mut r): (POINT, RECT) = (zeroed(), zeroed());
        GetCursorPos(&mut p);
        GetWindowRect(self.h, &mut r);
        r.top = self.screen.top; // the gap above a pill belongs to it
        self.shown && PtInRect(&r, p) != 0
    }
}

impl Panel {
    /// There or not, as the settings say
    pub unsafe fn notch_colours(&mut self) { self.with(|_, n| { n.key.clear(); n.keyo.clear(); n.marked.clear() }); self.notch_step(None) }
    pub unsafe fn notch_there(&mut self) {
        match (self.s.on("notch"), &mut self.notch) {
            (true, None) => self.notch = Some(Notch::new(&self.g, &self.s, self.testing)),
            (false, Some(n)) => { n.close(); self.notch = None }
            _ => {}
        }
    }
    /// Lends the notch out: moving its window calls back into here
    unsafe fn with(&mut self, f: impl FnOnce(&mut Panel, &mut Notch)) { if let Some(mut n) = self.notch.take() { f(self, &mut n); self.notch = Some(n) } }

    /// Twice a second: may it be there, on which screen, anything new in it
    pub unsafe fn notch_step(&mut self, f: Option<&Front>) {
        self.notch_there();
        crate::joy::follow(&mut self.s);
        self.with(|p, n| {
            let s = &p.s;
            if let Some(t) = crate::steam::news() { n.say(s, '\u{E7FC}', "HOME IS DUSKAYDE'S".into(), t.into(), None, false, false) }
            let mut pt: POINT = zeroed();
            if s.on("notch_follow") && !p.testing { GetCursorPos(&mut pt); }
            if !n.open { n.screen = info(MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY)) }
            let q = n.screen;
            let k = ((q.right - q.left) as f32 / 2560.0).min((q.bottom - q.top) as f32 / 1440.0).clamp(0.7, 4.0) * s.num("notch_size", 100.0) / 100.0;
            let (kind, dusk) = isle::built(s);
            if n.kind != kind || n.dusk != dusk { (n.kind, n.dusk, n.drew, n.lev) = (kind, dusk, usize::MAX, 0.3); n.marked.clear(); (n.art, n.wash, n.tint) = (None, None, None); n.key.clear(); n.keyo.clear(); n.eared.clear(); n.who.clear() }
            let own = isle::Own::of(s);
            if n.own != own { n.own = own; n.key.clear(); n.keyo.clear() }
            let power = s.on("notch_power");
            crate::call::want(s.on("notch_call"), &s.dir, n.h as isize);
            n.call_faces(&p.g, s);
            n.voices_from(s);
            crate::power::WANT.store(power, Relaxed);
            crate::power::LONG.store(s.on("notch_pad"), Relaxed);
            if !power { n.bats.clear() } else if n.bats.is_empty() { n.bats = crate::power::now() }
            let fresh = k != n.k;
            n.k = k;
            n.under = if let Some(f) = f.filter(|f| f.full && p.testing) { let _ = f; Under::Full } else { under(POINT { x: (q.left + q.right) / 2, y: q.top + 6 }, &q) };
            // your call over the game you play; it stays while you look at the other screen
            let (calls, stay) = (talk::live(s) && s.on("notch_callgame"), s.on("notch_stay"));
            if n.under != Under::Full || !calls && !stay { n.game = null_mut() }
            else if let Some(f) = f.filter(|f| f.full && f.screen.left == q.left && f.screen.top == q.top) { n.game = if n.known.game(s, f) { f.hwnd } else { null_mut() } }
            let game = !n.game.is_null() && IsWindow(n.game) != 0;
            let strip = game && calls && !(stay && n.strip_who(s).is_empty()); // the call goes before the notch itself
            let (calm, bare) = (game && stay && !strip, game && s.on("notch_bare"));
            if bare != n.bare { for v in [&mut n.shell, &mut n.ear.0, &mut n.ear.1] { if bare { p.g.fade(v) } else { v.solid() } } } // only then it costs the graphics card anything
            if (strip, bare) != (n.strip, n.bare) { (n.strip, n.bare) = (strip, bare); n.key.clear() }
            let fresh = std::mem::replace(&mut n.calm, calm) != calm || fresh;
            let rung = pocket::TIMER.lock().unwrap().check();
            if rung && s.on("notch_focus") { pocket::round_next(s.num("notch_fmin", 25.0) as f64, s.num("notch_bmin", 5.0) as f64) }
            if s.on("notch_songnote") && media::on(s) { // another song
                if let Some(m) = media::now().filter(|m| m.plays && !m.title.is_empty()) { let id = format!("{}|{}", m.title, m.by); if n.lasts != id { let first = n.lasts.is_empty(); n.lasts = id; if !first && !n.open && n.shown { n.cover(&p.g, &Some(m.clone())); n.say(s, '\u{E768}', m.title, m.by, None, false, false) } } }
            }
            let rings = s.on("notch_timer") && pocket::timer().rings();
            if rings && s.on("notch_beep") && !p.testing && (rung || p_beep(&mut n.asked)) { n.asked = Instant::now(); crate::sound::play("glass", Ev::Open, (s.num("snd_vol", 60.0) / 100.0).max(0.5), s.dir.join("click.wav")) }
            let l = loads::now();
            n.ends.retain(|e| l.iter().any(|x| x.done && x.name == *e));
            for x in l.iter().filter(|x| x.done) { if !n.ends.contains(&x.name) { n.ends.push(x.name.clone()); if s.on("notch_down") { n.say(s, '\u{E896}', x.name.clone(), "DOWNLOADED".into(), None, false, false) } } }
            let show = n.note.as_ref().is_some_and(|x| Instant::now() < x.till && (x.force || n.under != Under::Full || s.on("notch_notegame"))) || n.forced || n.open || rings && s.on("notch_ring") || match n.under { Under::Free => true, Under::Big => s.on("notch_big"), Under::Full => n.calm || n.strip && !n.strip_who(s).is_empty() };
            let slim = !show && n.under == Under::Big;
            let was = std::mem::replace(&mut n.shown, show);
            if show && !was { if !n.leaving { (n.size, n.speed) = ((n.closed, 0.0), (0.0, 0.0)) } n.leaving = false } // comes down from the edge
            readings::NOTCH.store(show && (s.on("notch_use") || n.open || ["notch_cl", "notch_cr"].iter().any(|k| matches!(s.text(k), "cpu" | "gpu" | "ram" | "net"))), Relaxed);
            loads::NOTCH.store(show && s.on("notch_down"), Relaxed);
            media::want(s, show && (n.open || !n.strip));
            crate::ytm::ON.store(s.on("notch_modes"), Relaxed);
            if n.open && n.vol.is_some() && !matches!(n.down, Some(Hot::Loud | Hot::VolBar(0))) { n.vol = media::volume() }
            if show || n.key.is_empty() {
                let mut new = n.draw_shut(&p.g, s, p.tt[NOTCH]);
                let look = format!("{bare}{} {kind} {} {:?}{:?}{:?} {} {} {:?}{:?}", n.note.is_some(), if dusk { n.dye(p.tt[NOTCH]); crate::dusk::mark() } else { String::new() }, n.own, n.tint, p.tt[NOTCH].bg, shape_of(s), s.num("notch_dark", 100.0), p.tt[NOTCH].red, p.tt[NOTCH].steel);
                if n.open { new |= n.draw_open(&p.g, s, p.tt[NOTCH]) }
                if show && !was { n.begin(&p.g, s, p.tt[NOTCH]) } else if fresh || p.notch_look != look { if !n.moving { n.size = n.goal() } if n.kind == 1 { n.isle_ears(&p.g, s.num("notch_dark", 100.0) / 100.0, p.tt[NOTCH]) } n.window(s); n.place(&p.g, s, p.tt[NOTCH]); new = true }
                p.notch_look = look;
                if new { p.g.commit() }
            } else if was {
                (n.high, n.leaving) = (n.base(), s.on("motion") && n.under != Under::Full); // up and away; from a game it is gone at once
                (n.turn, n.swap) = (1.0, 1.0);
                n.key.clear();
                n.begin(&p.g, s, p.tt[NOTCH]);
            }
            n.tick(s);
            if n.open { n.timer(60) } else if n.inside.is_some() { n.timer(15) } else if slim && !p.testing { n.timer(90) } else { n.timer(0) }
        });
    }
    unsafe fn notch_open(&mut self, on: bool) {
        self.with(|p, n| {
            if n.open == on { return; }
            n.open = on;
            if on && n.note.take().is_some() { n.key.clear(); n.draw_shut(&p.g, &p.s, p.tt[NOTCH]); }
            (n.inside, n.away, n.hot, n.edge) = (None, None, Hot::None, None);
            if on {
                if !n.shown { if !n.leaving { (n.size, n.speed) = ((n.closed, 0.0), (0.0, 0.0)) } (n.shown, n.leaving) = (true, false) }
                (n.drew, n.turn, n.swap) = (usize::MAX, 1.0, 1.0);
                n.heat.clear();
                n.page = n.next.take().unwrap_or(if talk::live(&p.s) && p.s.on("notch_callfirst") { CALL } else { (p.s.num("notch_page", 0.0) as usize).min(CALL) });
                (n.months, n.seat) = (0, Glide::new(0.0));
                if n.page == 9 { crate::power::hurry() }
                if n.page == 8 && !n.pin && media::now().is_none() { n.page = 0 }
                if n.page != VOL && pocket::timer().rings() { n.page = 6; pocket::TIMER.lock().unwrap().hush() }
                (n.off, n.said) = (0, None);
                n.asked = Instant::now();
                media::mix_ask(None);
                n.vol = media::volume();
                let mut had = std::mem::take(&mut n.games); // their pictures are read once, not each time it opens
                n.games = p.s.recent(&["Games"], 5).into_iter().map(|a| { let b = had.iter_mut().find(|x| x.0.file == a.file).and_then(|x| x.1.take()).or_else(|| p.g.load(&p.s.icon(&a).to_string_lossy())); (a, b) }).collect();
                for f in [&readings::NOTCH, &loads::NOTCH] { f.store(true, Relaxed) }
                media::want(&p.s, true);
                n.keyo.clear();
                n.draw_open(&p.g, &p.s, p.tt[NOTCH]);
            } else { (n.pin, n.forced, n.dragged) = (false, false, false); n.vol_end() }
            n.begin(&p.g, &p.s, p.tt[NOTCH]);
            n.timer(if on { 60 } else { 0 });
        });
        if on { self.play(Ev::Hover) }
        if !on { self.notch_step(None) } // it may have to go at once
    }
    /// The hotkey: opens it and it stays, also over a game; the same keys put it away
    pub unsafe fn notch_key(&mut self, page: Option<usize>) {
        let (open, at) = self.notch.as_ref().map_or((false, 0), |n| (n.open, n.page));
        if let Some(i) = page {
            if open && at != i { self.with(|p, n| { (n.page, n.off, n.pin) = (i, 0, true); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } }); return; }
            self.with(|_, n| n.next = Some(i));
        }
        self.with(|_, n| if !open { (n.pin, n.forced) = (true, true) });
        self.notch_open(!open);
    }
    /// While something else holds up the main loop (a menu, a file you drag out) it still arrives
    unsafe fn notch_move(&mut self) { self.with(|p, n| if !n.busy() { KillTimer(n.h, 1); } else if n.last.elapsed().as_millis() > 40 { n.frame(&p.g, &p.s, p.tt[NOTCH]) }) }
    /// One step per refresh of the screen
    pub unsafe fn notch_frame(&mut self) { self.with(|p, n| if n.busy() { n.frame(&p.g, &p.s, p.tt[NOTCH]) }) }
    /// Is the mouse still there? Opens after a moment, closes after a moment
    unsafe fn notch_poll(&mut self) {
        let test = self.testing;
        let mut to = None;
        self.with(|p, n| {
            if !n.shown { // hidden by a big window: rest the mouse at the very top and it comes
                let mut c: POINT = zeroed();
                GetCursorPos(&mut c);
                let half = ((n.closed.min(300.0)) * n.k / 2.0) as i32;
                let there = c.y <= n.screen.top + 1 && c.y >= n.screen.top && (c.x - (n.screen.left + n.screen.right) / 2).abs() < half && (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) >= 0 || p.s.on("notch_shelf") && IsWindowVisible(FindWindowW(wide("SysDragImage").as_ptr(), null())) != 0); // a file on its way to the shelf, or no button at all
                if !there { n.edge = None } else if n.edge.get_or_insert_with(Instant::now).elapsed().as_millis() > 350 { to = Some(true) }
                return;
            }
            let inside = if test { n.moves } else { n.cursor_in() };
            if !n.open {
                if !inside { n.inside = None; n.timer(0) }
                else if n.inside.get_or_insert_with(Instant::now).elapsed().as_millis() as f32 >= p.s.num("notch_wait", 120.0) { to = Some(true) }
            } else if n.page == VOL { if n.vol_over(&p.s, inside) { to = Some(false) } }
            else if inside || n.pin || n.down.is_some() || n.dragged { n.away = None }
            else if n.away.get_or_insert_with(Instant::now).elapsed().as_millis() > 380 { to = Some(false) }
            if n.page != VOL { n.vol_end() } // you went to another page of it
            if n.open && n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } // the time of the song runs
        });
        if let Some(x) = to { self.notch_open(x) }
    }
    unsafe fn notch_mouse(&mut self, x: f32, y: f32, held: bool) {
        let mut out = vec![];
        self.with(|p, n| {
            n.moves = true;
            if !n.open { if n.inside.is_none() { n.inside = Some(Instant::now()); n.timer(15) } return; }
            if let (true, Some(g)) = (held, n.grab) {
                if (g.0 - x).abs() + (g.1 - y).abs() < 6.0 * n.k { return; }
                out = match n.down { Some(Hot::File(i)) => n.files.get(i).cloned().into_iter().collect(), Some(Hot::All) => n.files.clone(), _ => vec![] };
                (n.grab, n.down) = (None, None);
                return;
            }
            if let (true, Some(Hot::ProgLoud(i))) = (held, n.down) { n.prog_loud(i, x) } else if let (true, Some(Hot::VolBar(i))) = (held, n.down) { n.vol_drag(i, x) } else if held && matches!(n.down, Some(Hot::Loud | Hot::SongLoud)) { n.loud(&p.s, x) } else { let h = n.at(&p.s, x, y); if h != n.hot { if !n.busy() { n.last = Instant::now() } n.hot = h } }
            if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() }
        });
        if let (false, Some(h)) = (out.is_empty(), self.notch.as_ref().map(|n| n.h)) { pocket::drag(h, &out) } // comes back when you let go
    }
    unsafe fn notch_left(&mut self) { self.with(|_, n| { if !n.busy() { n.last = Instant::now() } (n.moves, n.hot) = (false, Hot::None) }) }
    unsafe fn notch_press(&mut self, x: f32, y: f32) {
        self.with(|p, n| {
            if !n.open { return; }
            let h = n.at(&p.s, x, y);
            (n.hot, n.down) = (h, Some(h));
            n.grab = matches!(h, Hot::File(_) | Hot::All).then_some((x, y));
            if let Hot::VolBar(i) = h { SetCapture(n.h); n.vol_drag(i, x); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } }
            if let Hot::ProgLoud(i) = h { SetCapture(n.h); n.prog_loud(i, x); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } }
            if matches!(h, Hot::Loud | Hot::SongLoud) { SetCapture(n.h); n.loud(&p.s, x); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } }
        });
    }
    unsafe fn notch_release(&mut self, x: f32, y: f32) {
        let mut hit = Hot::None;
        let open = self.notch.as_ref().is_some_and(|n| n.open);
        if !open { return self.notch_open(true); }
        self.with(|p, n| { if matches!(n.down, Some(Hot::Loud | Hot::SongLoud | Hot::ProgLoud(_) | Hot::VolBar(_))) { windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture(); } else if n.down == Some(n.at(&p.s, x, y)) { hit = n.at(&p.s, x, y) } (n.down, n.grab) = (None, None); });
        let dir = self.s.dir.clone();
        match hit {
            Hot::None | Hot::Loud | Hot::SongLoud | Hot::ProgLoud(_) | Hot::All => return,
            Hot::Vol(_) | Hot::VolName(_) | Hot::VolBar(_) | Hot::VolMore => { if hit == Hot::VolMore { self.play(Ev::Tab) } self.with(|_, n| { n.vol_click(hit); }) }
            Hot::CallSide(on) => { self.play(Ev::Tab); self.with(|p, n| { n.seat_go(on, p.s.on("motion")); n.last = Instant::now() }) }
            Hot::CallGo | Hot::CallMic | Hot::CallEar | Hot::CallEnd => {
                use crate::call::{ask, now, Do};
                let n = now();
                self.play(match hit { Hot::CallMic if !n.mute => Ev::Off, Hot::CallEar if !n.deaf => Ev::Off, Hot::CallEnd => Ev::Off, _ => Ev::On });
                ask(match hit { Hot::CallGo => Do::Connect, Hot::CallMic => Do::Mute, Hot::CallEar => Do::Deaf, _ => Do::Leave });
            }
            Hot::SongMute => self.with(|_, n| { let v = n.knob(); n.turn_song(v.0, !v.1) }),
            Hot::Ago | Hot::Ahead => if let Some(m) = media::now() { media::ask(Do::Seek((m.at + if hit == Hot::Ago { -10.0 } else { 10.0 }).clamp(0.0, m.long))) },
            Hot::Cover => { let e = self.notch.as_ref().and_then(|n| n.song.clone()).or_else(|| media::now().and_then(|m| media::whose(&m.app, &media::mix()))); if let Some(e) = e { if isle::bring(&e.exe) { self.play(Ev::Open); return self.notch_open(false); } } }
            Hot::Bat => { self.play(Ev::Tab); crate::power::hurry(); self.s.put("notch_page", "9".into()); self.with(|_, n| (n.page, n.off) = (9, 0)) }
            Hot::Cal => return,
            Hot::Gear => { self.settings(17); return self.notch_open(false); }
            Hot::CalBack | Hot::CalOn | Hot::CalNow => { self.play(Ev::Tab); self.with(|_, n| n.months = match hit { Hot::CalBack => n.months - 1, Hot::CalOn => n.months + 1, _ => 0 }) }
            Hot::Small(i) => { // to where there is more of it
                let l = Notch::pages(&self.s);
                let Some(i) = match SMALL[i as usize].0 { "cal" => Some(10), "timer" => Some(6), "bats" => Some(9), _ => None }.filter(|i| l.contains(i)) else { return };
                self.play(Ev::Tab);
                self.s.put("notch_page", i.to_string());
                self.with(|_, n| (n.page, n.off, n.months) = (i, 0, 0));
            }
            Hot::Focus | Hot::Break => { self.play(Ev::Tab); let (k, w) = if hit == Hot::Focus { (1, self.s.num("notch_fmin", 25.0)) } else { (2, self.s.num("notch_bmin", 5.0)) }; pocket::round_go(k, w as f64) }
            Hot::Page(i) => { self.play(Ev::Tab); self.s.put("notch_page", i.to_string()); self.with(|_, n| (n.page, n.off) = (i, 0)) }
            Hot::Pin => { self.play(Ev::Tab); self.with(|_, n| n.pin = !n.pin) }
            Hot::Back => media::ask(Do::Back),
            Hot::Toggle => media::ask(Do::Toggle),
            Hot::Next => media::ask(Do::Next),
            Hot::Again => media::ask(Do::Again),
            Hot::Mixed => media::ask(Do::Mixed),
            Hot::Side => { self.play(Ev::Tab); let i = if self.notch.as_ref().is_some_and(|n| n.page == 8) { 0 } else { 8 }; self.s.put("notch_page", i.to_string()); self.with(|_, n| (n.page, n.off) = (i, 0)) }
            Hot::Seek => if let (Some(m), Some(n)) = (media::now(), &self.notch) { if let Some((_, r)) = n.spots(&self.s, &Some(m.clone())).into_iter().find(|x| x.0 == Hot::Seek) { media::ask(Do::Seek(((x / n.k - r.l) / (r.r - r.l)).clamp(0.0, 1.0) as f64 * m.long)) } },
            Hot::Mute => self.with(|_, n| if let Some(v) = &mut n.vol { v.1 = !v.1; media::set_volume(v.0, v.1) }),
            Hot::Game(i) => { let a = self.notch.as_ref().and_then(|n| n.games.get(i)).map(|x| x.0.clone()); self.notch_open(false); if let Some(a) = a { self.launch_app(&a) } return; }
            Hot::File(i) => { let f = self.notch.as_ref().and_then(|n| n.files.get(i).cloned()); if let Some(f) = f { self.play(Ev::Open); crate::shell::run(&f.to_string_lossy()) } }
            Hot::FileX(i) => { let f = self.notch.as_ref().and_then(|n| n.files.get(i).cloned()); if let Some(f) = f { self.play(Ev::Off); pocket::remove(&dir, &f) } }
            Hot::Empty => { self.play(Ev::Off); pocket::clear(&dir) }
            Hot::Convert => { let l = pocket::files(); self.notch_open(false); crate::convert::pick(l); return self.go_page(Some(crate::panel::CONV)); }
            Hot::Clip(i) => {
                let t = self.notch.as_ref().and_then(|n| n.clips.get(i).cloned().map(|c| (n.h, c, n.forced)));
                if let Some((h, t, keyed)) = t { if pocket::copy(h, &t) { self.play(Ev::On); pocket::clip_add(t); self.with(|_, n| (n.said, n.off) = (Some(Instant::now()), 0)); if keyed { return self.notch_open(false); } } }
            }
            Hot::ClipX(i) => { self.play(Ev::Off); pocket::clip_remove(i) }
            Hot::Forget => { self.play(Ev::Off); pocket::clip_clear() }
            Hot::Prog(i) => self.with(|_, n| if let Some(m) = n.mix.get_mut(i) { m.mute = !m.mute; media::mix_ask(Some(m.clone())); n.keyo.clear() }),
            Hot::Min(m) => { self.play(Ev::Tab); pocket::plain(); let mut t = pocket::TIMER.lock().unwrap(); t.set(m as f64); t.toggle() }
            Hot::Start => { self.play(Ev::Tab); pocket::TIMER.lock().unwrap().toggle() }
            Hot::Reset => { self.play(Ev::Tab); pocket::TIMER.lock().unwrap().back() }
            Hot::More => pocket::TIMER.lock().unwrap().more(1.0),
            Hot::Less => pocket::TIMER.lock().unwrap().more(-1.0),
            Hot::Mic => { self.play(Ev::Tab); ears::ask(ears::Do::Mic) }
            Hot::Out => return self.notch_out(false),
            Hot::OutList => { self.play(Ev::Tab); self.with(|_, n| (n.page, n.off) = (7, 0)) }
            Hot::Dev(i) => { self.play(Ev::On); if let Some(o) = self.notch.as_ref().and_then(|n| n.ears.as_ref()?.outs.get(i).cloned()) { ears::ask(ears::Do::Out(o.id)) } }
            Hot::Last => { let a = self.notch.as_ref().and_then(|n| n.games.first()).map(|x| x.0.clone()); self.notch_open(false); if let Some(a) = a { self.launch_app(&a) } return; }
            Hot::Tool(t) => match t {
                Tool::Sound | Tool::Copied | Tool::Timer => { self.play(Ev::Tab); let i = match t { Tool::Sound => 4, Tool::Copied => 5, _ => 6 }; self.s.put("notch_page", i.to_string()); self.with(|_, n| (n.page, n.off) = (i, 0)) }
                Tool::Translate => { self.play(Ev::Tab); self.tr_key(0) }
                Tool::Overlay => { self.s.flip("ov"); self.play(if self.s.on("ov") { Ev::On } else { Ev::Off }); self.overlay(); self.keep_keys(); self.set_layout() }
                Tool::Panel => { self.notch_open(false); return self.go_page(None); }
                Tool::Downloads => { self.notch_open(false); return self.go_page(Some(crate::panel::DL)); }
                Tool::Convert => { self.notch_open(false); return self.go_page(Some(crate::panel::CONV)); }
                Tool::Settings => { self.notch_open(false); return self.settings(0); }
            },
        }
        self.with(|p, n| if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() });
    }
    unsafe fn notch_wheel(&mut self, by: f32) {
        self.with(|p, n| {
            if n.open && matches!(n.hot, Hot::Cal | Hot::CalBack | Hot::CalOn | Hot::CalNow) { n.months += if by > 0.0 { -1 } else { 1 }; if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } return; }
            if n.open && n.page == VOL { n.vol_wheel(by); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } return; }
            if let (true, CALL, Hot::Vol(i) | Hot::VolBar(i)) = (n.open, n.page, n.hot) { n.more(i, by); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } return; }
            if n.open && matches!(n.page, 3..=7 | 9) { // here the wheel belongs to the page
                match (n.page, n.hot) {
                    (6, _) => pocket::TIMER.lock().unwrap().more(by.signum() as f64),
                    (4, Hot::Prog(i) | Hot::ProgLoud(i)) => if let Some(m) = n.mix.get_mut(i) { (m.vol, m.mute) = (((m.vol * 25.0).round() / 25.0 + by * 0.04).clamp(0.0, 1.0), m.mute && by < 0.0); media::mix_ask(Some(m.clone())); n.asked = Instant::now(); n.keyo.clear() },
                    _ => n.off = if by > 0.0 { n.off.saturating_sub(1) } else { n.off + 1 },
                }
                if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() }
                return;
            }
            if !p.s.on("notch_wheel") { return; }
            if n.open && matches!(n.hot, Hot::SongLoud | Hot::SongMute) { let v = n.knob(); n.turn_song((v.0 * 50.0).round() / 50.0 + by * 0.02, v.1 && by <= 0.0); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } return; }
            let Some(v) = media::volume() else { return };
            let to = ((v.0 * 50.0).round() / 50.0 + by * 0.02).clamp(0.0, 1.0);
            media::set_volume(to, v.1 && by <= 0.0);
            n.vol = Some((to, v.1 && by <= 0.0));
            if n.open && n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() }
        });
    }
}
impl Panel {
    /// A file is dragged over it: it opens with the shelf. False = the shelf is off
    pub unsafe fn notch_drag(&mut self, o: Over) -> bool {
        if !self.s.on("notch_shelf") { return false; }
        let open = self.notch.as_ref().is_some_and(|n| n.open);
        self.with(|p, n| {
            n.dragged = o == Over::Come;
            if o == Over::Come { if open { (n.page, n.off) = (3, 0) } else { n.next = Some(3) } }
            if open && n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() }
        });
        if o == Over::Come && !open { self.notch_open(true) }
        true
    }
    /// Files for the shelf
    pub unsafe fn notch_files(&mut self, l: Vec<PathBuf>) {
        if !self.s.on("notch_shelf") { return; }
        if pocket::add(&self.s.dir, l) > 0 { self.play(Ev::On) }
        self.with(|p, n| { n.dragged = false; if n.open { (n.page, n.off) = (3, 0); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } } });
    }
    unsafe fn notch_again(&mut self) { self.with(|p, n| if n.open { n.keyo.clear(); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } }) }
    /// On a file: its folder. Anywhere else: the settings of the notch
    unsafe fn notch_right(&mut self, x: f32, y: f32) {
        let f = self.notch.as_ref().filter(|n| n.open).and_then(|n| match n.at(&self.s, x, y) { Hot::File(i) => n.files.get(i).cloned(), _ => None });
        match f { Some(f) if !self.testing => crate::shell::show_in_folder(&f), Some(_) => {}, None if self.notch.as_ref().is_some_and(|n| n.open && (n.page == 10 || matches!(n.at(&self.s, x, y), Hot::Small(_) | Hot::Mic | Hot::Out | Hot::Last))) => self.notch_places(), None => self.settings(17) }
    }
}
impl Notch {
    pub unsafe fn say(&mut self, s: &Store, icon: char, text: String, small: String, part: Option<f32>, bad: bool, force: bool) {
        if !s.on("notch_note") && !force || self.open { return; }
        let ms = if part.is_some() { 1500 } else { 2800 };
        self.note = Some(Note { icon, text, small, part, bad, force, till: Instant::now() + std::time::Duration::from_millis(ms), dev: None });
        SetTimer(self.h, 3, ms as u32 + 30, None);
    }
    /// The waves move only while someone can see them
    unsafe fn tick(&mut self, s: &Store) {
        let on = self.shown && (!self.open || self.dusk) && self.waves && self.note.is_none() && s.on("notch_waves");
        if !on && self.voices.is_empty() && self.lev != 0.3 { self.lev = 0.3; self.keyo.clear() }
        if on { SetTimer(self.h, 4, 33, None); } else { KillTimer(self.h, 4); }
    }
}
impl Panel {
    unsafe fn notch_waves(&mut self) {
        self.with(|p, n| {
            if !n.shown || n.open && !n.dusk || !n.waves || n.note.is_some() { KillTimer(n.h, 4); return; }
            let (x, at) = (ears::peak(n.born).powf(0.6), n.born.elapsed().as_secs_f32());
            if n.dusk { // the light in its edge goes with the sound
                n.lev += (0.35 + 0.65 * x - n.lev) * if x > n.lev { 0.30 } else { 0.14 };
                if !n.busy() { n.place(&p.g, &p.s, p.tt[NOTCH]); if n.open { p.g.commit(); } }
                if n.open { return; }
            }
            for (i, b) in n.bars.iter_mut().enumerate() { let to = x * (0.45 + 0.55 * (at * [7.1, 9.7, 6.3, 11.3, 8.2][i] + i as f32 * 1.7).sin().abs()); *b += (to - *b) * 0.34 }
            let (t, bars) = (if n.own.quiet() && n.kind > 0 { Theme { red: WHITE, steel: WHITE, ..p.tt[NOTCH] } } else { n.dye(p.tt[NOTCH]) }, n.bars);
            p.g.paint(&n.wave, 26.0, 18.0, n.k, |q| for (i, b) in bars.iter().enumerate() {
                let h = 3.0 + 14.0 * b;
                q.gradient(rect(1.0 + i as f32 * 5.0, 9.0 - h / 2.0, 3.0, h), 1.5, (0.0, 1.0), (0.0, 17.0), &[(0.0, t.red), (1.0, t.steel)]);
            });
            p.g.commit();
        });
    }
    unsafe fn notch_note_end(&mut self) { self.with(|_, n| { KillTimer(n.h, 3); }); self.notch_step(None) }
    /// Loudness, microphone or devices are not what they were
    unsafe fn notch_heard(&mut self) {
        let Some(new) = ears::now() else { return };
        self.with(|p, n| {
            let keyed = n.keyed.take_if(|t| t.elapsed().as_millis() < 2500).is_some();
            let old = n.ears.replace(new.clone());
            if n.down != Some(Hot::Loud) { if let Some(v) = new.vol { if n.vol.is_some() { n.vol = Some((v.0 as f32 / 100.0, v.1)) } } }
            let Some(old) = old else { return };
            if old.out != new.out && !old.out.is_empty() { p.s.put("notch_was", old.out.clone()) }
            let name = new.outs.iter().find(|o| o.id == new.out);
            let come = new.outs.iter().find(|o| o.worn && !old.outs.iter().any(|x| x.id == o.id));
            let gone = old.outs.iter().find(|o| o.worn && !new.outs.iter().any(|x| x.id == o.id));
            let s = &p.s;
            if let Some(o) = come { n.say(s, '\u{E7F6}', dev(o), "CONNECTED".into(), None, false, false) }
            else if let Some(o) = gone { n.say(s, '\u{E7F6}', dev(o), "DISCONNECTED".into(), None, true, false) }
            else if old.out != new.out { n.say(s, worn(name), name.map_or("No sound".into(), dev), "SOUND COMES FROM HERE NOW".into(), None, false, keyed) }
            else if old.mic != new.mic && new.mic.is_some() && s.on("notch_mic") { let off = new.mic == Some(true); n.say(s, '\u{E720}', if off { "Microphone off" } else { "Microphone on" }.into(), if off { "NOBODY HEARS YOU" } else { "THEY HEAR YOU" }.into(), None, off, keyed) }
            else if old.vol != new.vol && s.on("notch_notevol") { if let Some((v, m)) = new.vol { n.say(s, if m { '\u{E74F}' } else { '\u{E767}' }, if m { "MUTED".into() } else { format!("{v}%") }, String::new(), Some(v as f32 / 100.0), m, false) } }
        });
        self.notch_step(None);
    }
    /// Repeat or shuffle by its keys: works also while the notch is away
    pub unsafe fn notch_mode(&mut self, d: Do) {
        self.play(Ev::Tab);
        self.with(|_, n| n.keyed = Some(Instant::now()));
        media::ask(d);
    }
    /// What became of it, said only when it came from the keys
    unsafe fn notch_told(&mut self, x: usize) {
        self.with(|p, n| {
            if n.keyed.take_if(|t| t.elapsed().as_millis() < 4000).is_none() { return; }
            let (i, a, b) = match x { 0 => ('\u{E8EE}', "Repeat off", "IT GOES ON TO THE NEXT"), 1 => ('\u{E8ED}', "Repeat this one", "AGAIN AND AGAIN"), 2 => ('\u{E8EE}', "Repeat all", "FROM THE START WHEN IT IS THROUGH"), 3 => ('\u{E8B1}', "Shuffle off", "ONE AFTER THE OTHER"), 4 => ('\u{E8B1}', "Shuffle on", "ALL MIXED UP"), 6 => ('\u{E8B1}', "Shuffled", "THE NEXT ONES ARE MIXED"), _ => ('\u{E767}', "Not possible here", "THIS PROGRAM HAS NO SUCH BUTTON") };
            n.say(&p.s, i, a.into(), b.into(), None, x == 5, true);
        });
        self.notch_step(None);
    }
    /// A battery changed: new numbers, and a word when one gets low
    unsafe fn notch_power(&mut self) {
        self.with(|p, n| {
            if !p.s.on("notch_power") { return; }
            n.bats = crate::power::now();
            let low = p.s.num("notch_low", 20.0) as u8;
            let mut news = None;
            for d in &n.bats {
                let Some(x) = d.part else { continue };
                if d.plug || x > low + 5 { n.told.retain(|i| *i != d.id) } else if x <= low && !d.rests && !n.told.contains(&d.id) { n.told.push(d.id.clone()); news = Some(d.clone()) }
            }
            if let Some(d) = news.filter(|_| p.s.on("notch_lowbat")) {
                let small = if n.kind > 0 { "Battery low".to_string() } else { format!("BATTERY LOW  \u{b7}  {}", isle::pct(&d)) };
                n.say(&p.s, d.kind.glyph(), d.name.clone(), small, None, true, false);
                if let Some(x) = &mut n.note { x.dev = Some(d) }
            }
        });
        self.notch_step(None);
    }
    /// Its keys: only the song louder or quieter. First a look at where its knob stands now
    pub unsafe fn notch_song(&mut self, by: f32) { self.with(|_, n| { n.turns += by; media::mix_ask(None); SetTimer(n.h, 5, 70, None); }) }
    unsafe fn notch_song_now(&mut self) {
        self.with(|p, n| {
            KillTimer(n.h, 5);
            let by = std::mem::take(&mut n.turns);
            let Some(x) = media::now().and_then(|m| media::whose(&m.app, &media::mix())) else { return n.say(&p.s, '\u{E767}', "Nothing to turn".into(), "NOTHING PLAYS, OR ITS PROGRAM IS NOT KNOWN".into(), None, true, true) };
            let v = ((x.vol * 20.0).round() / 20.0 + by * 0.05).clamp(0.0, 1.0);
            let mute = x.mute && by < 0.0;
            n.song = Some(x);
            n.turn_song(v, mute);
            n.say(&p.s, '\u{E767}', format!("{:.0}%", v * 100.0), String::new(), Some(v), mute, true);
            if n.open && n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() }
        });
        self.notch_step(None);
    }
    /// The microphone off or on again, in every program
    pub unsafe fn notch_mic(&mut self, key: bool) {
        self.play(Ev::Tab);
        self.with(|_, n| if key { n.keyed = Some(Instant::now()) });
        ears::ask(ears::Do::Mic);
    }
    /// The sound comes out of the one you used before; none known = pick one
    pub unsafe fn notch_out(&mut self, key: bool) {
        let e = self.notch.as_ref().and_then(|n| n.ears.clone()).unwrap_or_default();
        let was = self.s.text("notch_was").to_string();
        let to = e.outs.iter().find(|o| o.id == was && o.id != e.out).or_else(|| e.outs.iter().find(|o| e.outs.len() == 2 && o.id != e.out)).map(|o| o.id.clone());
        match to {
            Some(i) => { self.play(Ev::On); self.with(|_, n| if key { n.keyed = Some(Instant::now()) }); ears::ask(ears::Do::Out(i)) }
            None if key => self.notch_key(Some(7)),
            None => { self.play(Ev::Tab); self.with(|p, n| { (n.page, n.off) = (7, 0); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } }) }
        }
    }
}
/// Who sings it and how far it is; a long name gives way to the time
unsafe fn by_line(p: &Pen, g: &Gfx, m: &Song, r: Rect, t: Theme) {
    let c = t.text.a(0.75);
    if m.long <= 0.0 { return p.text(&crate::ar::raw(&m.by), r, 12.0, false, c, Al::L); }
    let time = format!("{} / {}", mins(m.at), mins(m.long));
    let need = g.width(&time, 12.0, false) + 4.0;
    let wide = if m.by.is_empty() { 0.0 } else { (g.width(&m.by, 12.0, false) + 4.0).min(r.r - r.l - need - 8.0) };
    p.text(&crate::ar::raw(&m.by), Rect { r: r.l + wide, ..r }, 12.0, false, c, Al::L);
    p.text(&time, Rect { l: r.l + if wide > 0.0 { wide + 8.0 } else { 0.0 }, ..r }, 12.0, false, c, Al::L);
}
/// The bell again after a while
fn p_beep(t: &mut Instant) -> bool { t.elapsed().as_millis() > 2400 }
impl Notch {
    unsafe fn prog_loud(&mut self, i: usize, x: f32) {
        let to = ((x / self.k - 234.0) / (OW - 234.0 - 72.0)).clamp(0.0, 1.0);
        if let Some(m) = self.mix.get_mut(i) { if (m.vol - to).abs() > 0.004 || m.mute { (m.vol, m.mute) = (to, false); media::mix_ask(Some(m.clone())); self.keyo.clear() } }
    }
    unsafe fn loud(&mut self, s: &Store, x: f32) {
        let what = self.down.unwrap_or(Hot::Loud);
        let Some((_, r)) = self.spots(s, &media::now()).into_iter().find(|y| y.0 == what) else { return };
        let to = ((x / self.k - r.l) / (r.r - r.l)).clamp(0.0, 1.0);
        if what == Hot::SongLoud { return self.turn_song(to, false); }
        if self.vol.is_none_or(|v| (v.0 - to).abs() > 0.004 || v.1) { media::set_volume(to, false); self.vol = Some((to, false)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_well() {
        assert_eq!((mins(0.0), mins(65.4), mins(3725.0), mins(-3.0)), ("0:00".into(), "1:05".into(), "1:02:05".into(), "0:00".into()));
        assert_eq!((ease(0.0), ease(1.0)), (0.0, 1.0));
        assert!(ease(0.5) > 0.8);
        assert_eq!((soft(-1.0), soft(0.5), soft(2.0)), (0.0, 0.5, 1.0));
    }
    /// The spring arrives, goes past its end only a little, and does not care how fast the screen is
    #[test]
    fn springs() {
        for fps in [30.0, 60.0, 170.0, 360.0] {
            let (mut v, mut speed, mut n, mut top) = (230.0, 0.0, 0, 0.0f32);
            while !spring(&mut v, &mut speed, 560.0, 0.40, 0.80, 1.0 / fps) { n += 1; top = top.max(v); assert!(n < 1000) }
            println!("{fps}: {:.2} s, {top:.1}", n as f32 / fps);
            assert!(v == 560.0 && top < 568.0 && (n as f32 / fps) < 0.75);
            let (mut v, mut speed) = (560.0, 0.0);
            while !spring(&mut v, &mut speed, 230.0, 0.34, 1.0, 1.0 / fps) { assert!(v > 228.5) }
        }
    }
    #[test]
    fn hours_read_well() {
        assert_eq!((hours(0.0), hours(59.9), hours(125.4)), ("0m".into(), "59m".into(), "2h 05m".into()));
    }
}
