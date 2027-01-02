//! A button of the controller opens VOLUME over your game: HOME, arrows up and down = program, sides = louder and quieter, a stick = over to your friends and back, cross / A = silent.
//! It only listens (XInput, and what a Sony controller sends by itself); nothing in a controller or a game is changed.
use crate::{gfx::wide, power, shell, store::Store};
use std::{mem::{transmute, zeroed}, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{System::LibraryLoader::{GetProcAddress, LoadLibraryW}, UI::{Input::XboxController::*, WindowsAndMessaging::PostMessageW}};

pub const BUTTONS: [(&str, &str); 3] = [("", "HOME"), ("sticks", "BOTH STICKS PRESSED"), ("view", "SHARE / VIEW")];
/// What the notch hears: 1 up, 2 down, 3 left, 4 right, 5 the button itself, 6 silent, 7 and 8 the shoulder buttons: your friends, the sound; 9 and 10 a stick to the left and right, 11 what HOME had opened is closed again (shut.rs)
pub const PRESS: usize = 5;
pub const MUTE: usize = 6;
pub const BACK: usize = 11;

const HOME: u16 = 1;
const UP: u16 = 2;
const DOWN: u16 = 4;
const LEFT: u16 = 8;
const RIGHT: u16 = 16;
const CROSS: u16 = 32;
const L3: u16 = 64;
const R3: u16 = 128;
const VIEW: u16 = 256;
const L1: u16 = 512;
const R1: u16 = 1024;
// a stick leans that way
const SUP: u16 = 2048;
const SDOWN: u16 = 4096;
const SLEFT: u16 = 8192;
const SRIGHT: u16 = 16384;

static WANT: AtomicU8 = AtomicU8::new(0); // 0 = nobody listens, else which button, from 1
static OPEN: AtomicBool = AtomicBool::new(false); // VOLUME is open: only then the other buttons say something
static TELL: AtomicIsize = AtomicIsize::new(0);
static SAID: AtomicU8 = AtomicU8::new(0); // message number, from the window's side
static SEEN: AtomicBool = AtomicBool::new(false);
static SLOTS: AtomicU8 = AtomicU8::new(0); // the Xbox controllers that are there
static LAST: Mutex<Option<(usize, Instant)>> = Mutex::new(None);
static GATE: Mutex<Gate> = Mutex::new(Gate { pad: None, key: None });

/// h hears message m
pub fn start(h: isize, m: u32) {
    SAID.store((m - windows_sys::Win32::UI::WindowsAndMessaging::WM_APP) as u8, Relaxed);
    TELL.store(h, Relaxed);
    static RUNS: AtomicBool = AtomicBool::new(false);
    if crate::tune::test().is_some() || RUNS.swap(true, Relaxed) { return; } // a test sends the messages itself
    std::thread::spawn(|| unsafe { listen() });
}
pub fn stop() { TELL.store(0, Relaxed); WANT.store(0, Relaxed); OPEN.store(false, Relaxed) }
pub fn open(on: bool) { OPEN.store(on, Relaxed) }
/// As the settings say
pub unsafe fn follow(s: &mut Store) {
    let on = s.on("notch") && s.on("notch_joy");
    WANT.store(if on { 1 + BUTTONS.iter().position(|b| b.0 == s.text("notch_joybtn")).unwrap_or(0) as u8 } else { 0 }, Relaxed);
    let alone = on && s.on("notch_joyonly") && s.text("notch_joybtn").is_empty();
    alone_with(s, alone);
    crate::steam::follow(s, alone);
}

// ---------------------------------------------------------------- HOME only for us
/// Windows' own switches: the Xbox button opens Game Bar; held, it shows all windows
const BAR: [&str; 2] = ["UseNexusForGameBarEnabled", "TaskSwitcherNexusInjectionEnabled"];
/// Off while HOME is ours; as you had them afterwards
pub unsafe fn alone_with(s: &mut Store, on: bool) {
    let k = if crate::tune::test().is_some() { r"Software\DuskaydeTest\GameBar" } else { r"Software\Microsoft\GameBar" };
    for v in BAR {
        let was = format!("joy_{v}");
        if on == !s.text(&was).is_empty() { // done already; Windows or an update may have switched it on again
            if on && shell::reg_num(k, v) != Some(0) { shell::reg_put(k, v, Some(0)); }
            continue;
        }
        if on {
            let old = shell::reg_num(k, v).map_or("none".into(), |x| x.to_string());
            s.put(&was, old);
            shell::reg_put(k, v, Some(0));
        } else if let Some(old) = s.set.remove(&was) { shell::reg_put(k, v, old.parse().ok()); s.save() }
    }
}

// ---------------------------------------------------------------- what the buttons mean
/// One controller: what was held a moment ago, and an arrow that is held for long
#[derive(Default)]
struct Held { was: u16, arrow: Option<(usize, Instant, Instant)> }
impl Held {
    fn step(&mut self, now: u16, want: u8, open: bool, t: Instant) -> Vec<usize> {
        let was = std::mem::replace(&mut self.was, now);
        let key = match want { 1 => HOME, 2 => L3 | R3, 3 => VIEW, _ => return vec![] };
        let mut out = vec![];
        if now & key == key && was & key != key { out.push(PRESS) }
        if !open { self.arrow = None; return out; }
        for (i, b) in [(1, UP | SUP), (2, DOWN | SDOWN), (3, LEFT), (4, RIGHT)] {
            if now & b != 0 && was & b == 0 { out.push(i); self.arrow = Some((i, t, t)) }
            if let Some((j, since, last)) = &mut self.arrow { if *j == i {
                if now & b == 0 { self.arrow = None }
                else if t.duration_since(*since).as_millis() >= 380 && t.duration_since(*last).as_millis() >= if i > 2 { 70 } else { 140 } { *last = t; out.push(i) }
            } }
        }
        for (b, e) in [(CROSS, MUTE), (L1, 7), (R1, 8), (SLEFT, 9), (SRIGHT, 10)] { if now & b != 0 && was & b == 0 { out.push(e) } }
        out
    }
}
/// Which way a stick leans, -1 to 1, right and up are more. Far out it counts, and until it is nearly back; the stick that is further out is the one meant
fn lean(was: u16, l: [f32; 4]) -> u16 {
    let far = |x: f32, y: f32| x.abs().max(y.abs());
    let (x, y) = if far(l[0], l[1]) >= far(l[2], l[3]) { (l[0], l[1]) } else { (l[2], l[3]) };
    let (b, v) = if x.abs() > y.abs() { (if x < 0.0 { SLEFT } else { SRIGHT }, x.abs()) } else { (if y < 0.0 { SDOWN } else { SUP }, y.abs()) };
    if v > if was & b != 0 { 0.4 } else { 0.65 } { b } else { 0 }
}
/// One controller can be there twice (a helper program makes an Xbox one out of it): while one of them speaks, the other one only says the same again, a little later
fn twice(last: &mut Option<(usize, Instant)>, who: usize, t: Instant) -> bool {
    if last.is_some_and(|(w, at)| w != who && t.duration_since(at).as_millis() < 400) { return true; }
    *last = Some((who, t));
    false
}
/// Steam and other helpers make arrow keys out of the controller's arrows: then one press comes as a button and as a key
struct Gate { pad: Option<Instant>, key: Option<(usize, Instant)> }
impl Gate {
    fn lets(&mut self, pad: bool, a: usize, t: Instant) -> bool {
        let near = |x: Instant, ms| t.duration_since(x).as_millis() < ms;
        if !pad { if self.pad.is_some_and(|x| near(x, 1500)) { return false; } self.key = Some((a, t)); return true; }
        self.pad = Some(t);
        !self.key.take().is_some_and(|(k, x)| k == a && near(x, 250)) // the key was faster
    }
}
/// Does this arrow count? pad: from the controller, else a key
pub fn counts(pad: bool, a: usize) -> bool { GATE.lock().unwrap().lets(pad, a, Instant::now()) }
unsafe fn tell(held: &mut Held, now: u16, who: usize) {
    let t = Instant::now();
    for e in held.step(now, WANT.load(Relaxed), OPEN.load(Relaxed), t) {
        let h = TELL.load(Relaxed);
        if h != 0 && !twice(&mut LAST.lock().unwrap(), who, t) { PostMessageW(h as _, windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + SAID.load(Relaxed) as u32, e, 0); }
    }
}

// ---------------------------------------------------------------- Xbox controllers, and all that pretend to be one
/// A and X both: "X" is another button on every controller
fn xbox(b: u16) -> u16 { [(0x0400, HOME), (1, UP), (2, DOWN), (4, LEFT), (8, RIGHT), (0x1000, CROSS), (0x4000, CROSS), (0x40, L3), (0x80, R3), (0x20, VIEW), (0x100, L1), (0x200, R1)].iter().filter(|x| b & x.0 != 0).fold(0, |a, x| a | x.1) }
type Get = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
/// Asking for one that is not there can take so long that a short press of another one is missed: a thread of its own does that
unsafe fn search(get: Get) {
    let mut turn = 0;
    loop {
        std::thread::sleep(Duration::from_millis(700));
        if WANT.load(Relaxed) == 0 { continue; }
        turn = (turn + 1) % 4;
        if turn == 0 { sony_new() }
        let mut s: XINPUT_STATE = zeroed();
        if SLOTS.load(Relaxed) & 1 << turn == 0 && get(turn, &mut s) == 0 { SLOTS.fetch_or(1 << turn, Relaxed); SEEN.store(true, Relaxed) }
    }
}
unsafe fn listen() {
    let m = LoadLibraryW(wide("xinput1_4.dll").as_ptr());
    // number 100 is the same question as XInputGetState, only its answer has the HOME button too
    let get: Get = if m.is_null() { XInputGetState } else { GetProcAddress(m, 100 as _).map_or(XInputGetState as Get, |f| transmute::<_, Get>(f)) };
    std::thread::spawn(move || search(get));
    let mut held: [Option<Held>; 4] = [const { None }; 4];
    let mut lost: [Option<Instant>; 4] = [None; 4];
    loop {
        if WANT.load(Relaxed) == 0 { held = [const { None }; 4]; std::thread::sleep(Duration::from_millis(700)); continue; }
        for i in 0..4 {
            if SLOTS.load(Relaxed) & 1 << i == 0 { continue; }
            let mut s: XINPUT_STATE = zeroed();
            if get(i as u32, &mut s) != 0 { // gone, or only for a blink: what is pressed right after that still counts
                if lost[i].get_or_insert_with(Instant::now).elapsed().as_millis() > 1200 { (held[i], lost[i]) = (None, None); SLOTS.fetch_and(!(1 << i), Relaxed); }
                continue;
            }
            lost[i] = None;
            let g = s.Gamepad;
            let b = xbox(g.wButtons as u16) | lean(held[i].as_ref().map_or(0, |h| h.was), [g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY].map(|v| v as f32 / 32767.0));
            tell(held[i].get_or_insert_with(|| Held { was: b, arrow: None }), b, i);
        }
        let some = held.iter().any(|x| x.is_some());
        std::thread::sleep(Duration::from_millis(if OPEN.load(Relaxed) && some { 10 } else if some { 25 } else { 200 }));
    }
}

// ---------------------------------------------------------------- Sony controllers
static THERE: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Is or was a controller there since Duskayde runs? A test says yes
pub fn seen() -> bool { SEEN.load(Relaxed) || crate::tune::test().is_some() }
/// Where the buttons are in what it sends: depends on the controller, the cable, and how much it was asked to send
fn sony(r: &[u8], new: bool, bt: bool, was: u16) -> Option<u16> {
    let (at, st) = match (new, bt, *r.first()?) { (true, true, 0x31) => (9, 2), (true, false, 1) => (8, 1), (false, true, 0x11) => (7, 3), (false, false, 1) | (_, true, 1) => (5, 1), _ => return None };
    let b = r.get(at..at + 3)?;
    let s = r.get(st..st + 4)?;
    let v = |i: usize| (s[i] as f32 - 127.5) / 127.5; // down is more here
    let way = lean(was, [v(0), -v(1), v(2), -v(3)]) | [UP, UP | RIGHT, RIGHT, RIGHT | DOWN, DOWN, DOWN | LEFT, LEFT, LEFT | UP].get((b[0] & 15) as usize).copied().unwrap_or(0);
    Some([(b[0] & 0x20, CROSS), (b[1] & 1, L1), (b[1] & 2, R1), (b[1] & 0x10, VIEW), (b[1] & 0x40, L3), (b[1] & 0x80, R3), (b[2] & 1, HOME)].iter().filter(|x| x.0 != 0).fold(way, |a, x| a | x.1))
}
unsafe fn sony_new() {
    for d in power::some(|p| p.contains("054c")) {
        if d.vid != 0x054C || !matches!(d.pid, 0x0CE6 | 0x0DF2 | 0x05C4 | 0x09CC) || (d.page, d.usage) != (1, 5) { continue; }
        let mut l = THERE.lock().unwrap();
        if l.contains(&d.low) { continue; }
        l.push(d.low.clone());
        SEEN.store(true, Relaxed);
        drop(l);
        std::thread::spawn(move || { hear(&d); THERE.lock().unwrap().retain(|x| *x != d.low) });
    }
}
unsafe fn hear(d: &power::Hid) {
    let (new, bt) = (matches!(d.pid, 0x0CE6 | 0x0DF2), d.low.contains("00001124") || d.low.contains("bth"));
    let Some(l) = power::Line::new(d, false) else { return };
    let who = 10 + d.low.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 100_000;
    let one = d.input.max(1);
    let (mut b, mut held, mut quick) = (vec![0u8; one * 32], None::<Held>, 0); // all that waits, in one go
    while WANT.load(Relaxed) != 0 {
        let t = Instant::now();
        match l.read(&mut b, 400) {
            Some(n) => {
                quick = 0;
                for r in b[..n].chunks_exact(one) { if let Some(x) = sony(r, new, bt, held.as_ref().map_or(0, |h| h.was)) { tell(held.get_or_insert_with(|| Held { was: x, arrow: None }), x, who) } }
            }
            None if t.elapsed().as_millis() < 100 => { quick += 1; if quick > 4 { return; } } // it is gone
            None => {}
        }
        // one that only speaks when something changes: an arrow held down goes on by itself
        if let Some(h) = &mut held { let x = h.was; tell(h, x, who) }
        std::thread::sleep(Duration::from_millis(if OPEN.load(Relaxed) { 8 } else { 20 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presses() {
        let (t, ms) = (Instant::now(), |t: Instant, m| t + Duration::from_millis(m));
        let mut h = Held::default();
        assert_eq!(h.step(HOME, 1, false, t), [PRESS]);
        assert!(h.step(HOME, 1, true, ms(t, 20)).is_empty()); // held is one press
        assert_eq!(h.step(HOME | UP, 1, true, ms(t, 40)), [1]);
        h.step(0, 1, true, ms(t, 60));
        assert_eq!(h.step(CROSS, 1, true, ms(t, 80)), [MUTE]);
        assert!(h.step(0, 1, true, ms(t, 90)).is_empty());
        assert_eq!((h.step(L1, 1, true, ms(t, 92)), h.step(R1, 1, true, ms(t, 94))), (vec![7], vec![8]));
        h.step(0, 1, true, ms(t, 96));
        assert!(h.step(CROSS | LEFT, 1, false, ms(t, 100)).is_empty()); // it is closed: the game alone hears it
        // held for long it goes on
        let mut h = Held::default();
        let n: usize = (0..100).map(|i| h.step(RIGHT, 1, true, ms(t, i * 10)).len()).sum();
        assert!((8..=11).contains(&n), "{n}");
        // other buttons
        let mut h = Held::default();
        assert!(h.step(L3, 2, false, t).is_empty());
        assert_eq!(h.step(L3 | R3, 2, false, t), [PRESS]);
        assert!(h.step(HOME | L3 | R3, 2, false, t).is_empty());
        assert_eq!(Held::default().step(VIEW, 3, false, t), [PRESS]);
        assert!(Held::default().step(0x1FF, 0, true, t).is_empty());
    }
    #[test]
    fn a_stick_leans() {
        assert_eq!((lean(0, [-1.0, 0.3, 0.0, 0.0]), lean(0, [0.1, 0.0, 0.9, 0.2]), lean(0, [0.2, 0.8, 0.0, 0.0]), lean(0, [0.0, 0.0, 0.1, -0.8])), (SLEFT, SRIGHT, SUP, SDOWN));
        assert_eq!((lean(0, [0.5, 0.0, 0.0, 0.0]), lean(SRIGHT, [0.5, 0.0, 0.0, 0.0]), lean(SRIGHT, [0.3, 0.0, 0.0, 0.0])), (0, SRIGHT, 0)); // a worn stick does not tremble
        let (t, mut h) = (Instant::now(), Held::default());
        assert!(h.step(SLEFT, 1, false, t).is_empty() && h.step(SLEFT, 1, true, t).is_empty()); // it leaned already while you played
        h.step(0, 1, true, t);
        let all: Vec<usize> = (0..100).flat_map(|i| h.step(SLEFT, 1, true, t + Duration::from_millis(i * 10))).collect();
        assert_eq!(all, [9]); // over once, however long it is held
        h.step(0, 1, true, t);
        assert!((0..100).map(|i| h.step(SDOWN, 1, true, t + Duration::from_millis(i * 10)).len()).sum::<usize>() > 3); // down the list it goes on
    }
    #[test]
    fn the_same_controller_twice() {
        let (mut l, t) = (None, Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert!(!twice(&mut l, 0, t));
        assert!(twice(&mut l, 77, at(30)) && twice(&mut l, 77, at(150))); // late, and still the same press
        assert!(!twice(&mut l, 0, at(200))); // the same one, really pressed again
        assert!(!twice(&mut l, 77, at(900)));
    }
    #[test]
    fn a_button_that_is_also_a_key() {
        let (t, new) = (Instant::now(), || Gate { pad: None, key: None });
        let at = |ms| t + Duration::from_millis(ms);
        let mut g = new();
        assert_eq!([g.lets(true, 2, t), g.lets(false, 2, at(40)), g.lets(true, 2, at(300)), g.lets(false, 2, at(330))], [true, false, true, false]);
        let mut g = new(); // the key first, pressed fast
        assert_eq!([g.lets(false, 2, t), g.lets(true, 2, at(20)), g.lets(false, 2, at(180)), g.lets(true, 2, at(200))], [true, false, false, true]);
        let mut g = new(); // only a keyboard
        assert!((0..5).all(|i| g.lets(false, 1, at(i * 30))));
    }
    #[test]
    fn what_controllers_send() {
        assert_eq!(xbox(0x0400 | 1 | 0x4000), HOME | UP | CROSS);
        let r = |id: u8, at: usize, b: [u8; 3]| { let mut r = vec![128u8; 78]; r[0] = id; r[at..at + 3].copy_from_slice(&b); r };
        for (id, at, new, bt) in [(1, 8, true, false), (0x31, 9, true, true), (1, 5, true, true), (1, 5, false, false), (0x11, 7, false, true), (1, 5, false, true)] {
            assert_eq!(sony(&r(id, at, [8, 0, 1]), new, bt, 0), Some(HOME));
            assert_eq!(sony(&r(id, at, [0x20 | 5, 0xC0, 0]), new, bt, 0), Some(CROSS | DOWN | LEFT | L3 | R3));
            assert_eq!(sony(&r(id, at, [8, 0x10, 0]), new, bt, 0), Some(VIEW));
            let mut a = r(id, at, [8, 0, 0]);
            let st = match id { 0x31 => 2, 0x11 => 3, _ => 1 };
            a[st] = 0;
            assert_eq!(sony(&a, new, bt, 0), Some(SLEFT));
            (a[st], a[st + 3]) = (128, 255);
            assert_eq!(sony(&a, new, bt, 0), Some(SDOWN));
        }
        assert_eq!(sony(&[2; 64], true, false, 0), None);
        assert_eq!(sony(&[], true, false, 0), None);
    }
    /// What is connected here, only looking
    #[test]
    #[ignore]
    fn here() { unsafe {
        let m = LoadLibraryW(wide("xinput1_4.dll").as_ptr());
        println!("number 100: {}", GetProcAddress(m, 100 as _).is_some());
        let t = Instant::now();
        let l = power::some(|p| p.contains("054c"));
        println!("sony {} in {:.1} ms", l.len(), t.elapsed().as_secs_f32() * 1000.0);
        for i in 0..4 { let mut s: XINPUT_STATE = zeroed(); println!("xbox {i}: {}", XInputGetState(i, &mut s) == 0) }
    } }
}
