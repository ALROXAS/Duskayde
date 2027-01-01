//! NO ECHO WHEN YOU SHARE: with a sound mixer (SteelSeries Sonar, Wave Link) your friends hear themselves in your screen sharing. The mixer plays
//! Discord once more on its own microphone device, and Discord records that along with the game. Discord is kept silent on that one device, as one would
//! do by hand in Windows' volume mixer, and on no other: 3.10 also silenced it on the games channel and the headphones, and the sharing lost all its sound.
//! Windows says when a program opens a sound, so sharing is silenced the moment it begins; and all is looked at again every second, by the
//! kind of device and not by its number: a new start of Discord, Windows or the mixer, or an update, changes nothing.
use crate::{gfx::Com, ears, media, store::Store, vc};
use std::{collections::BTreeSet, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Condvar, Mutex}, time::{Duration, Instant}};
use windows_sys::core::GUID;

#[derive(Clone, PartialEq, Debug)]
struct Spot { id: String, name: String, live: bool, there: bool, silent: bool } // Discord there: does it play or record, has it anything open, is all of it silent

#[derive(Clone, PartialEq, Debug, Default)]
pub struct State { pub mixer: &'static str, pub discord: bool, pub silent: bool }
static NOW: Mutex<State> = Mutex::new(State { mixer: "", discord: false, silent: false });
static ON: AtomicBool = AtomicBool::new(false);
static NEW: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool { ON.load(Relaxed) }
/// Something else to say since the last time
pub fn news() -> bool { NEW.swap(false, Relaxed) }
/// What the page says, and is it a problem
pub fn says() -> (String, bool) {
    let s = NOW.lock().unwrap().clone();
    if !on() { return ("For SteelSeries Sonar and Wave Link: friends no longer hear themselves in your screen sharing".into(), false); }
    if s.mixer.is_empty() { return ("No SteelSeries Sonar or Wave Link here now. It waits".into(), false); }
    if !s.discord { return (format!("{} is here. It waits for Discord", s.mixer), false); }
    (if s.silent { format!("It works: Discord is silent on the microphone device of {}, and only there", s.mixer) } else { format!("{} is here, nothing had to be silenced yet", s.mixer) }, false)
}

/// The mixer a device belongs to
fn mixer(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("sonar") { "Sonar" } else if ["wave link", "wavelink", "elgato virtual"].iter().any(|x| n.contains(x)) { "Wave Link" } else { "" }
}
/// The mixer's microphone device: the only one where Discord is silenced
fn back(name: &str) -> bool { let n = name.to_lowercase(); !mixer(name).is_empty() && ["mic", "mikro"].iter().any(|x| n.contains(x)) }
/// What we silenced
#[derive(Default)]
struct Mind { ours: BTreeSet<String> }
impl Mind {
    /// Which devices change, and to what
    fn round(&mut self, l: &[Spot]) -> Vec<(String, bool)> {
        let mut out = vec![];
        for s in l.iter().filter(|s| s.there) {
            if back(&s.name) { if !s.silent { self.ours.insert(s.id.clone()); out.push((s.id.clone(), true)) } }
            else if self.ours.remove(&s.id) { out.push((s.id.clone(), false)) } // silenced by 3.10
        }
        out
    }
    /// Discord as it was. Windows remembers a silent program: where Discord is not open now, it stays on the list until it is
    fn free(&mut self, l: &[Spot]) -> Vec<(String, bool)> {
        let out: Vec<_> = l.iter().filter(|s| s.there && self.ours.contains(&s.id)).map(|s| (s.id.clone(), false)).collect();
        self.ours.retain(|i| !out.iter().any(|o| o.0 == *i));
        out
    }
    fn state(l: &[Spot]) -> State {
        State { mixer: l.iter().map(|s| mixer(&s.name)).find(|m| !m.is_empty()).unwrap_or(""), discord: l.iter().any(|s| s.there), silent: l.iter().any(|s| s.there && s.silent && back(&s.name)) }
    }
    /// The first line is empty; until 3.11 it was the device where you hear Discord
    fn read(f: &Path) -> Mind { Mind { ours: std::fs::read_to_string(f).unwrap_or_default().lines().skip(1).filter(|x| !x.is_empty()).map(String::from).collect() } }
    fn text(&self) -> String { self.ours.iter().map(|x| format!("\n{x}")).collect() }
}
fn is_discord(exe: &str) -> bool { matches!(Path::new(exe).file_stem().map(|n| n.to_string_lossy().to_lowercase()).as_deref(), Some("discord" | "discordptb" | "discordcanary" | "discorddevelopment")) }

// ---------------------------------------------------------------- the devices
/// A test writes them down: id|name|live|silent, an empty third part = Discord is not on it
fn paper() -> Option<PathBuf> { crate::tune::test().map(|d| d.join("echo-test.txt")) }
unsafe fn look() -> Vec<Spot> {
    if let Some(f) = paper() {
        return std::fs::read_to_string(f).unwrap_or_default().lines().filter_map(|l| { let p: Vec<&str> = l.split('|').collect(); Some(Spot { id: p.first()?.to_string(), name: p.get(1)?.to_string(), live: *p.get(2)? == "1", there: !p[2].is_empty(), silent: *p.get(3)? == "1" }) }).collect();
    }
    ears::outs().into_iter().map(|(id, name, m)| {
        let l: Vec<(bool, bool)> = m.map_or(vec![], |m| media::sessions(&m, is_discord)).iter().map(|(k, live)| (*live, media::muted(k))).collect();
        Spot { id, name, live: l.iter().any(|x| x.0), there: !l.is_empty(), silent: !l.is_empty() && l.iter().all(|x| x.1) }
    }).collect()
}
unsafe fn turn(l: &[(String, bool)]) {
    if l.is_empty() { return; }
    if let Some(f) = paper() {
        let t = std::fs::read_to_string(&f).unwrap_or_default();
        let _ = std::fs::write(f, t.lines().map(|x| match l.iter().find(|c| x.split('|').next() == Some(&c.0)) { Some(c) => format!("{}|{}", x.rsplit_once('|').map_or(x, |y| y.0), c.1 as u8), None => x.into() }).collect::<Vec<_>>().join("\n"));
        return;
    }
    for (id, _, m) in ears::outs() {
        let (Some(c), Some(m)) = (l.iter().find(|c| c.0 == id), m) else { continue };
        for (k, _) in media::sessions(&m, is_discord) { media::mute(&k, c.1) }
    }
}

// ---------------------------------------------------------------- when it still echoes: what to send
static LOG: Mutex<Vec<(Instant, String)>> = Mutex::new(vec![]);
fn note(t: String) { if let Ok(mut l) = LOG.lock() { if l.len() >= 40 { l.remove(0); } l.push((Instant::now(), t)) } }
fn short(l: &[Spot]) -> String {
    let v: Vec<String> = l.iter().filter(|s| s.there).map(|s| format!("{} {}{}", s.name, if s.live { "plays" } else { "open" }, if s.silent { ", silent" } else { "" })).collect();
    if v.is_empty() { "Discord is nowhere".into() } else { v.join(" | ") }
}
fn is_mixer(exe: &str) -> bool { let n = exe.rsplit('\\').next().unwrap_or("").to_lowercase(); ["sonar", "steelseries", "wavelink", "wave link", "elgato"].iter().any(|x| n.contains(x)) }
/// Only the names of sound devices, and what Discord and the mixer do on them. Copied when you ask for it, never sent
pub unsafe fn report() -> String {
    let mut t = format!("Duskayde {}.{}, NO ECHO: {}\r\n{}\r\n", crate::selfup::VERSION / 100, crate::selfup::VERSION % 100, if on() { "on" } else { "off" }, says().0);
    if paper().is_some() { for s in look() { t += &format!("{}{}\r\n", s.name, if back(&s.name) { " [silenced here]" } else { "" }) } } else {
        let main = ears::made(&ears::MMENUM, &ears::IENUM).and_then(|e| ears::first(&e, 0)).map(|d| ears::id(&d));
        for (id, name, m) in ears::outs() {
            let Some(m) = m else { continue };
            let say = |who: fn(&str) -> bool| { let v: Vec<String> = media::sessions(&m, who).iter().map(|(k, live)| format!("{}{}", if *live { "plays" } else { "open" }, if media::muted(k) { " silent" } else { "" })).collect(); if v.is_empty() { "-".into() } else { v.join(", ") } };
            t += &format!("{}{name}{}  Discord: {}  mixer: {}\r\n", if Some(&id) == main.as_ref() { "(Windows' own) " } else { "" }, if back(&name) { " [silenced here]" } else { "" }, say(is_discord), say(is_mixer));
        }
    }
    if let Ok(l) = LOG.lock() { for (at, x) in l.iter() { t += &format!("-{:.1} s  {x}\r\n", at.elapsed().as_secs_f32()) } }
    t
}

// ---------------------------------------------------------------- the moment something opens a sound
type Ptr = *mut std::ffi::c_void;
#[repr(C)] struct Vt { qi: unsafe extern "system" fn(Ptr, *const GUID, *mut Ptr) -> i32, add: unsafe extern "system" fn(Ptr) -> u32, rel: unsafe extern "system" fn(Ptr) -> u32, came: unsafe extern "system" fn(Ptr, Ptr) -> i32 }
#[repr(C)] struct Bell { vt: &'static Vt }
static VT: Vt = Vt { qi, add: one, rel: one, came };
static BELL: Bell = Bell { vt: &VT }; // it is always there, so nobody has to count who uses it
static RANG: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
unsafe extern "system" fn one(_: Ptr) -> u32 { 1 }
unsafe extern "system" fn qi(me: Ptr, i: *const GUID, out: *mut Ptr) -> i32 {
    let i = &*i;
    if [0x641dd20b_4d41_49cc_aba3_174b9477bb08, 0xc000_000000000046].iter().any(|x| { let g = GUID::from_u128(*x); (g.data1, g.data2, g.data3, g.data4) == (i.data1, i.data2, i.data3, i.data4) }) { *out = me; 0 } else { *out = std::ptr::null_mut(); 0x80004002u32 as i32 }
}
unsafe extern "system" fn came(_: Ptr, _: Ptr) -> i32 { if let Ok(mut r) = RANG.0.lock() { *r = true } RANG.1.notify_all(); 0 }
/// True = something opened a sound
fn wait(ms: u64) -> bool {
    let Ok(g) = RANG.0.lock() else { std::thread::sleep(Duration::from_millis(ms)); return false };
    RANG.1.wait_timeout_while(g, Duration::from_millis(ms), |r| !*r).is_ok_and(|(mut g, _)| std::mem::replace(&mut *g, false))
}
/// The devices that ring. It only rings as long as we hold them
struct Ring(Vec<(String, Com)>);
impl Ring {
    unsafe fn hang(&mut self) {
        let l = ears::outs();
        self.0.retain(|h| { let there = l.iter().any(|x| x.0 == h.0); if !there { off(&h.1) } there });
        for (id, _, m) in l {
            let Some(m) = m.filter(|_| !self.0.iter().any(|h| h.0 == id)) else { continue };
            media::sessions(&m, |_| false); // Windows rings only for one who has asked for the list before
            if vc!(m.0, 6, (Ptr) -> i32; &BELL as *const Bell as Ptr) >= 0 { self.0.push((id, m)) }
        }
    }
}
unsafe fn off(m: &Com) { vc!(m.0, 7, (Ptr) -> i32; &BELL as *const Bell as Ptr); }
impl Drop for Ring { fn drop(&mut self) { for h in &self.0 { unsafe { off(&h.1) } } } }

/// As the settings say. The first time a thread begins; it rests while this is off
pub fn follow(s: &Store) {
    let on = s.on("mic") && s.on("mic_echo");
    if ON.swap(on, Relaxed) != on { NEW.store(true, Relaxed) }
    static RUNS: AtomicBool = AtomicBool::new(false);
    let f = s.dir.join("echo.txt");
    if !on && !f.exists() || RUNS.swap(true, Relaxed) { return; }
    std::thread::spawn(move || unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0);
        let (mut mind, mut far, mut ring, mut n, mut told) = (Mind::read(&f), 0u32, Ring(vec![]), 0u32, String::new());
        let (mut last, mut busy) = (Instant::now(), Instant::now());
        loop {
            // right after something opened it is looked at closely: sharing opens one device after the other
            let rang = wait(if busy > Instant::now() { 60 } else { 1000 });
            if rang { busy = Instant::now() + Duration::from_millis(2500) }
            let second = last.elapsed().as_millis() >= 990;
            if second { last = Instant::now() }
            if !on_or_free(&f, &mut mind) { ring.0.drain(..).for_each(|h| off(&h.1)); continue; }
            if far > 0 { busy = last; far -= second as u32; continue; }
            if second && paper().is_none() { n += 1; if n % 300 == 0 { ring = Ring(vec![]) } ring.hang() } // anew now and then: Windows' sound may have been restarted
            let l = look();
            let some = l.iter().any(|s| !mixer(&s.name).is_empty());
            if !some && mind.ours.is_empty() { far = 5; ring = Ring(vec![]) } // no mixer on this PC: hardly ever
            let was = mind.text();
            let text = short(&l);
            if text != told { note(text.clone()); told = text }
            turn(&if some { mind.round(&l) } else { mind.free(&l) }); // the mixer is gone: Discord is heard everywhere again
            if mind.text() != was { let _ = std::fs::write(&f, mind.text()); }
            let now = Mind::state(&l);
            let mut n = NOW.lock().unwrap();
            if *n != now { *n = now; NEW.store(true, Relaxed) }
        }
    });
}
unsafe fn on_or_free(f: &Path, m: &mut Mind) -> bool {
    if on() { return true; }
    if !m.ours.is_empty() { let l = m.free(&look()); if !l.is_empty() { turn(&l); let _ = std::fs::write(f, m.text()); } }
    if m.ours.is_empty() && f.exists() { let _ = std::fs::remove_file(f); }
    false
}
/// Duskayde leaves this PC
pub unsafe fn away(dir: &Path) { let f = dir.join("echo.txt"); ON.store(false, Relaxed); if f.exists() { let mut m = Mind::read(&f); on_or_free(&f, &mut m); } }

#[cfg(test)]
mod tests {
    use super::*;
    fn s(id: &str, name: &str, live: bool, there: bool, silent: bool) -> Spot { Spot { id: id.into(), name: name.into(), live, there, silent } }
    fn sonar() -> Vec<Spot> { vec![
        s("game", "SteelSeries Sonar - Gaming (SteelSeries Sonar Virtual Audio Device)", false, false, false), s("chat", "SteelSeries Sonar - Chat (SteelSeries Sonar Virtual Audio Device)", true, true, false),
        s("mic", "SteelSeries Sonar - Microphone (SteelSeries Sonar Virtual Audio Device)", false, false, false), s("ears", "Headphones (Arctis Nova Pro Wireless)", false, false, false)] }
    #[test]
    fn only_the_microphone_device() {
        for (n, b) in [("SteelSeries Sonar - Microphone", true), ("SteelSeries Sonar - Mikrofon", true), ("Wave Link MicrophoneFX", true), ("SteelSeries Sonar - Gaming", false), ("SteelSeries Sonar - Chat", false), ("SteelSeries Sonar - Media", false),
            ("SteelSeries Sonar - Stream", false), ("Wave Link Stream", false), ("Headphones (Arctis)", false), ("Microphone (Realtek)", false)] { assert_eq!(back(n), b, "{n}") }
        for (k, b) in [("SteelSeries Sonar - Microphone", true), ("SteelSeries Sonar - Gaming", false)] { assert_eq!(back(&ears::full(k, "SteelSeries Sonar Virtual Audio Device")), b) }
        assert!(is_discord(r"C:\x\Discord.exe") && is_discord("DiscordPTB.exe") && !is_discord("DiscordSystemHelper.exe") && !is_discord("chrome.exe") && !is_discord(""));
    }
    #[test]
    fn sharing_with_a_mixer() {
        let (mut m, mut l) = (Mind::default(), sonar());
        assert!(m.round(&l).is_empty()); // a call
        for x in &mut l { (x.live, x.there) = (true, true) } // you share: everything else must keep its sound, or the sharing has none
        assert_eq!(m.round(&l), [("mic".into(), true)]);
        l[2].silent = true;
        assert!(m.round(&l).is_empty());
        assert_eq!(Mind::state(&l), State { mixer: "Sonar", discord: true, silent: true });
        l[2].silent = false; // Discord started anew
        assert_eq!(m.round(&l), [("mic".into(), true)]);
        // written down and read again
        let f = std::env::temp_dir().join(format!("nd-echo-{}.txt", std::process::id()));
        std::fs::write(&f, m.text()).unwrap();
        assert_eq!(Mind::read(&f).ours, m.ours);
        // what 3.10 silenced speaks again, the headphones as soon as Discord opens them. What you silenced yourself stays
        std::fs::write(&f, "chat\nears\ngame\nmic").unwrap();
        let mut m = Mind::read(&f);
        let _ = std::fs::remove_file(f);
        for x in &mut l { x.silent = true }
        l[3].there = false;
        assert_eq!(m.round(&l), [("game".into(), false)]);
        l[3].there = true;
        assert_eq!(m.round(&l), [("ears".into(), false)]);
        // switched off while Discord is closed there: that one waits
        l[2].there = false;
        assert!(m.free(&l).is_empty() && m.ours.contains("mic"));
        l[2].there = true;
        assert_eq!(m.free(&l), [("mic".into(), false)]);
        assert!(m.ours.is_empty());
    }
    /// By hand: a sound is opened, never played. Does it ring, and how soon?
    #[test]
    #[ignore]
    fn rings() { unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0);
        let mut r = Ring(vec![]);
        r.hang();
        while wait(50) {}
        let e = ears::made(&ears::MMENUM, &ears::IENUM).unwrap();
        let c = ears::part(&ears::first(&e, 0).unwrap(), &GUID::from_u128(0x1cb9ad4c_dbfa_4c32_b178_c2f568a703b2)).unwrap();
        let mut w: *mut u8 = std::ptr::null_mut();
        assert!(vc!(c.0, 8, (*mut *mut u8) -> i32; &mut w) >= 0);
        let t = Instant::now();
        let id = GUID::from_u128(0x5d1f7c55_9a0e_4d6b_8f0a_000000000000 + std::process::id() as u128);
        assert!(vc!(c.0, 3, (i32, u32, i64, i64, *mut u8, *const GUID) -> i32; 0, 0, 1_000_000, 0, w, &id) >= 0);
        let rang = wait(3000);
        println!("RINGS {rang} after {:.1} ms on {} devices", t.elapsed().as_secs_f32() * 1000.0, r.0.len());
        assert!(rang);
    } }
    /// By hand, only reads: is Discord found on the real devices? No names
    #[test]
    #[ignore]
    fn real() { unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0);
        let t = std::time::Instant::now();
        let l = look();
        println!("{:?}\n{}", l.iter().map(|s| &s.name).collect::<Vec<_>>(), report());
        println!("ECHO {} devices in {:.1} ms: {:?}", l.len(), t.elapsed().as_secs_f32() * 1000.0, l.iter().map(|s| (back(&s.name), s.live, s.there, s.silent)).collect::<Vec<_>>());
    } }
}
