//! DUSKAYDE SOUND on a device, and off again. Every value is written down before it changes, and only what is still ours goes back:
//! afterwards Windows is as it was. The first time is a trial: who does not say that it sounds right gets the old sound back.
use crate::{deep, mic::*};
use std::{fs, path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::System::Registry::*;

use crate::extra::{CLASS, SOUND_AT as HOLE, SOUND_DLL as WHOLE};
// The trained numbers of the noise remover stand in mic.dll byte for byte too. The program carries them once: here only what is before and after them
const REST: usize = HOLE + 1_312_636;
static BEFORE: [u8; HOLE] = unsafe { *(WHOLE.as_ptr() as *const [u8; HOLE]) };
static AFTER: [u8; WHOLE.len() - REST] = unsafe { *(WHOLE.as_ptr().add(REST) as *const [u8; WHOLE.len() - REST]) };
/// The file as it was built
fn dll() -> Vec<u8> { [&BEFORE[..], crate::mic::noise(), &AFTER[..]].concat() }
#[test]
fn put_together_again() { assert!(dll() == WHOLE) }
const HOME: &str = concat!(r"SOFTWARE\", sys!(), r" Sound");
const AUDIO: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Audio";
const PROTECT: &str = "DisableProtectedAudioDG";
pub const DEVICES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio";
pub const TRIAL: u64 = 180; // seconds
fn ours(slot: u32) -> String { format!("{{{CLASS}{slot:02X}}}") }
fn is_ours(t: &str) -> bool { t.to_uppercase().contains(&format!("{{{CLASS}")) }
fn is_guid(s: &str) -> bool { s.len() == 38 && s.starts_with('{') && s.ends_with('}') && s[1..37].chars().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() }) }
/// Where the texts are: Duskayde writes them, the sound of Windows only reads them
pub fn folder() -> PathBuf { crate::tune::test().map_or_else(|| PathBuf::from(std::env::var("ProgramData").unwrap_or(r"C:\ProgramData".into())), |d| d.join(r"fake\ProgramData")).join(concat!(sys!(), " Sound")) }
fn programs() -> PathBuf { crate::tune::test().map_or_else(|| PathBuf::from(std::env::var("ProgramFiles").unwrap_or(r"C:\Program Files".into())), |d| d.join(r"fake\ProgramFiles")).join(concat!(sys!(), " Sound")) }
pub fn write(id: &str, t: &str) -> bool {
    if !is_guid(id) { return false; }
    let (d, id) = (folder(), id.to_lowercase());
    // whole or not at all: it is read while you play
    fs::create_dir_all(&d).is_ok() && fs::write(d.join(format!("{id}.new")), t).is_ok() && fs::rename(d.join(format!("{id}.new")), d.join(format!("{id}.txt"))).is_ok()
}
/// Only our own texts, one for each device; the folder when nothing else is in it
pub fn texts_gone() {
    for f in fs::read_dir(folder()).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().to_string();
        if n == "yes.txt" || n.split_once('.').is_some_and(|(id, end)| is_guid(id) && ["txt", "off", "new"].contains(&end)) { let _ = fs::remove_file(f.path()); }
    }
    let _ = fs::remove_dir(folder());
}
// ---------------------------------------------------------------- what the pages use
fn file(id: &str, end: &str) -> PathBuf { folder().join(format!("{}.{end}", id.to_lowercase())) }
/// The filter of a device, also when it is switched off for now
pub fn mine(id: &str) -> Option<String> { if !is_guid(id) { return None; } fs::read_to_string(file(id, "off")).or_else(|_| fs::read_to_string(file(id, "txt"))).ok() }
/// Off = the text stays beside it, and the sound goes through as it is
pub fn playing(id: &str) -> bool { is_guid(id) && file(id, "txt").is_file() && !file(id, "off").is_file() }
pub fn give(id: &str, t: &str, on: bool) -> bool {
    if !is_guid(id) { return false; }
    let off = file(id, "off");
    if on { return write(id, t) && (!off.exists() || fs::remove_file(off).is_ok()); }
    fs::create_dir_all(folder()).is_ok() && fs::write(off, t).is_ok() && write(id, "# off\r\n")
}
pub fn play(id: &str, on: bool) -> bool { mine(id).is_some_and(|t| give(id, &t, on)) }
pub fn is_mic(id: &str) -> bool { is_guid(id) && there(&format!(r"{DEVICES}\Capture\{id}")) }
/// Duskayde Sound belongs on it, also when Windows forgot that
pub fn has(id: &str) -> bool { is_guid(id) && there(&format!(r"{HOME}\{id}")) }
pub fn has_eq(id: &str) -> bool { device(id).is_some_and(|(f, _)| [1, 2, 5, 6, 7, 13, 14, 15].iter().any(|i| many(&f, &format!("{EFFECT},{i}")).iter().any(|x| is_eq(x)))) }
/// Is the protection of Windows open already?
pub fn open() -> bool { number(AUDIO, PROTECT) == Some(1) }
/// Windows still works with the one of an older Duskayde
pub fn stale() -> bool { if !devices().is_empty() && !open() || devices().iter().any(|i| shallow(i)) { return true; } let t = text(&format!(r"{}\InprocServer32", class(5)[0]), ""); !t.is_empty() && !t.ends_with(&dll_name()) }
fn dll_name() -> String {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    format!(concat!(sys_low!(), "_sound_{:016x}.dll"), N.get_or_init(|| dll().iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))))
}
/// Another program or a new driver sits in our place now: what it wrote is what is called before us from now on
fn adopt(id: &str, f: &str, n: &str, s: u32, now: &Value) -> bool {
    let (k, l) = (format!(r"{HOME}\{id}"), split(now));
    if l.iter().any(|x| is_eq(x)) { return false; } // you put Equalizer APO there yourself: no fight
    let new = if *n == format!("{EFFECT},{s}") {
        let b = l.first().filter(|x| is_guid(x) && *x != EMPTY).cloned().unwrap_or_default();
        let w = format!("before {s}");
        if !(if b.is_empty() { bytes(&k, &w).is_none() || unput(&k, &w) } else { put(&k, &w, REG_SZ, &words(&b)) }) { return false; }
        sz(&ours(s))
    } else if *n == format!("{EFFECT},{}", s + 8) { multi(&l.into_iter().filter(|x| !is_ours(x)).chain([ours(s)]).collect::<Vec<_>>()) }
        else if l.iter().any(|x| x.eq_ignore_ascii_case(NORMAL)) || n == NO_EFFECTS { return true; } else { multi(&[l, vec![NORMAL.into()]].concat()) };
    change(id, f, n, new)
}
/// The notes about our devices may be written by who sits at this PC, like Windows allows it for the effects of a device themselves:
/// then a filter that was lost comes back without the question of Windows. The program file and its names stay for administrators only
fn share(k: &str, rights: &str) -> bool {
    if crate::tune::test().is_some() { return true; }
    let (r, k) = place(k);
    allow(r, &k, rights)
}
fn allow(r: HKEY, k: &[u16], rights: &str) -> bool {
    use windows_sys::Win32::Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, DACL_SECURITY_INFORMATION};
    unsafe {
        let (mut h, mut d) = (std::ptr::null_mut(), std::ptr::null_mut());
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(crate::gfx::wide(rights).as_ptr(), 1, &mut d, std::ptr::null_mut()) == 0 { return false; }
        let ok = RegOpenKeyExW(r, k.as_ptr(), 0, 0x0004_0000, &mut h) == 0 && RegSetKeySecurity(h, DACL_SECURITY_INFORMATION, d) == 0; // the right to change rights
        if !h.is_null() { RegCloseKey(h); }
        windows_sys::Win32::Foundation::LocalFree(d);
        ok
    }
}
/// The first place itself (where the texts are, what Windows had before) stays closed: only a new device may be added below it
const TOP: &str = "D:PAI(A;CI;KA;;;SY)(A;CI;KA;;;BA)(A;CI;KR;;;BU)(A;CI;KR;;;LS)(A;CI;KR;;;AC)(A;;0x2001d;;;IU)(A;CIIO;0x3001f;;;IU)";
const SHARED: &str = "D:PAI(A;CI;KA;;;SY)(A;CI;KA;;;BA)(A;CI;KR;;;BU)(A;CI;KR;;;LS)(A;CI;KR;;;AC)(A;CI;0x3001f;;;IU)";
pub static AUTO: AtomicBool = AtomicBool::new(false); // AUTO FIX: microphones too
/// Somebody else may take it away again and again: brought back three times, then no more for a while.
/// What did not work does not count: while the PC starts a device is not ready yet
static FIXED: Mutex<Vec<(String, Instant)>> = Mutex::new(vec![]);
fn calm(id: &str) -> bool {
    let mut l = FIXED.lock().unwrap();
    l.retain(|x| x.1.elapsed() < Duration::from_secs(900));
    l.iter().filter(|x| x.0 == id).count() < 3
}
fn fixed(id: &str) { FIXED.lock().unwrap().push((id.into(), Instant::now())) }
fn side(id: &str) -> &'static str { if is_mic(id) { "Capture" } else { "Render" } }
fn plugged(d: &str, id: &str) -> bool { number(&format!(r"{DEVICES}\{d}\{id}"), "DeviceState") == Some(1) }
/// The same device, whatever number Windows gives it
fn same_name(d: &str, id: &str) -> (String, String) {
    let p = format!(r"{DEVICES}\{d}\{id}\Properties");
    (text(&p, "{a45c254e-df1c-4efd-8020-67d146a850e0},2"), plain(&text(&p, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6")).to_string())
}
/// In another USB plug, or after a new driver, Windows takes it for a new device: the filter goes with it
fn follow() -> bool {
    let mut new = false;
    for old in devices() {
        let d = side(&old);
        if number(&format!(r"{HOME}\{old}"), TRIED) == Some(1) || plugged(d, &old) || d == "Capture" && !AUTO.load(Relaxed) || !open() { continue; }
        let n = same_name(d, &old);
        if n.0.is_empty() || n.1.is_empty() { continue; }
        for id in below(&format!(r"{DEVICES}\{d}")) {
            if has(&id) || !is_guid(&id) || !plugged(d, &id) || same_name(d, &id) != n || device(&id).is_some_and(|(f, _)| names().iter().any(|x| many(&f, x).iter().any(|x| is_eq(x)))) { continue; }
            let Some(t) = mine(&old) else { continue };
            if !calm(&id) || !make(&format!(r"{HOME}\{id}")) { continue; } // the second needs what `share` gives
            fixed(&id);
            if give(&id, &t, playing(&old)) && put_on(&id) { new = true } else { back(&id); }
        }
    }
    new
}
/// The same device under its older numbers
fn twins(id: &str) -> Vec<String> {
    let (d, n) = (side(id), same_name(side(id), id));
    if n.0.is_empty() || n.1.is_empty() { return vec![]; }
    devices().into_iter().filter(|x| x != id && side(x) == d && !plugged(d, x) && same_name(d, x) == n).collect()
}
/// Windows forgot it, like after an update: it comes back without any question, also when something new is in its place
pub fn mend(id: &str) -> bool {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (Some((f, s)), true) = (seat(id), has(id)) else { return false };
    let k = format!(r"{HOME}\{id}");
    for n in [format!("{EFFECT},{s}"), format!("{EFFECT},{}", s + 8), format!("{MODES},{s}"), NO_EFFECTS.to_string()] {
        let get = |w: &str| number(&k, &format!("{w}? {n}")).map(|x| if x == 1 { bytes(&k, &format!("{w} {n}")) } else { None });
        let (Some(had), Some(put)) = (get("had"), get("put")) else { continue };
        let now = bytes(&f, &n);
        // also when the uninstaller of Equalizer APO put back what was there before it
        let rest = |v: &Value| split(v).into_iter().filter(|x| !is_eq(x) && !is_ours(x)).collect::<Vec<_>>();
        let was = text(&k, &format!("before {}", n.rsplit(',').next().unwrap_or("")));
        let mine = now == had || now.is_none() || split(&put).iter().any(|x| is_ours(x)) && (rest(&now) == rest(&put) || !was.is_empty() && split(&now) == [was]);
        if now != put && !(if mine { set(&f, &n, &put) } else { adopt(id, &f, &n, s, &now) }) { return false; }
    }
    on(id)
}
static SHUT: AtomicBool = AtomicBool::new(false);
/// Windows does not let Duskayde Sound in any more: told once
pub fn shut() -> bool { SHUT.swap(false, Relaxed) }
/// Looks now and then if every device still has it; a microphone only with AUTO FIX
pub fn watch() {
    std::thread::spawn(|| {
        let mut told = false;
        unanswered();
        loop {
            if !busy() {
                let mut new = false;
                let wait = waits();
                for i in devices() { if !wait.contains(&i) && (!is_mic(&i) || AUTO.load(Relaxed)) && !on(&i) && calm(&i) && mend(&i) { fixed(&i); new = true } }
                new |= follow();
                let bad = !devices().is_empty() && !open();
                if bad && !told { SHUT.store(true, Relaxed); new = true }
                told = bad;
                if new { crate::updates::tell(NEWS) }
            }
            std::thread::sleep(Duration::from_secs(if crate::tune::test().is_some() { 1 } else { 30 }));
        }
    });
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Now { Rest, Ask, Try(u64) } // Ask: Windows asks you, or its sound starts again; Try: seconds you have left
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Done { On, Off, No, Bad }
pub const NEWS: usize = 19;
static JOB: Mutex<Option<(String, Option<Instant>)>> = Mutex::new(None);
static SAID: Mutex<Option<(String, Done)>> = Mutex::new(None);
const TRIED: &str = "Trial"; // written when the sound is back and you can listen
fn trial() -> Duration { Duration::from_secs(if crate::tune::test().is_some() { 8 } else { TRIAL }) }
/// Still on trial: written at each device too, where whoever sits at this PC may take it away again
fn waits() -> Vec<String> { devices().into_iter().filter(|i| number(&format!(r"{HOME}\{i}"), TRIED) == Some(1)).collect() }
/// It is on trial no more; also when you switch it on by hand later
pub fn stays(id: &str) { for i in id.split('+') { unput(&format!(r"{HOME}\{i}"), TRIED); } }
static LEFT: AtomicBool = AtomicBool::new(false);
/// The PC was started again in the middle of a trial: told once
pub fn left() -> bool { LEFT.swap(false, Relaxed) }
/// Nobody said yes before the PC (or Duskayde) was started again: the question comes back, with its time. Without an answer our filter does nothing
/// more; taking it off needs the question of Windows, so that waits for your "no"
fn unanswered() {
    let l = waits();
    if l.is_empty() { return; }
    let id = l.join("+");
    { let mut j = JOB.lock().unwrap(); if j.is_some() { return; } *j = Some((id.clone(), Some(Instant::now()))); }
    let _ = fs::remove_file(yes());
    for i in &l { play(i, true); } // you can only judge what you hear
    LEFT.store(true, Relaxed);
    let t = Instant::now();
    let mut off = "";
    let end = loop {
        crate::updates::tell(NEWS);
        std::thread::sleep(Duration::from_millis(500));
        let now = waits();
        if now.is_empty() { break Some(if l.iter().all(|i| has(i)) { Done::On } else { Done::Off }); } // the part with rights was still there and did it
        match fs::read_to_string(yes()).unwrap_or_default().as_str() {
            "yes" => { stays(&id); if waits().is_empty() { break Some(Done::On) } off = "put"; break None; }
            "no" => { // the part with rights takes the answer away when it is still there, and then needs its time
                std::thread::sleep(Duration::from_millis(1500));
                for _ in 0..if yes().exists() { 0 } else { 40 } { if waits().is_empty() { break } std::thread::sleep(Duration::from_millis(500)) }
                if waits().is_empty() { break Some(Done::Off) }
                off = "off";
                break None;
            }
            _ if t.elapsed() >= trial() => { for i in &now { play(i, false); } break None; }
            _ => {}
        }
    };
    *JOB.lock().unwrap() = None;
    if let Some(d) = end { *SAID.lock().unwrap() = Some((id.clone(), d)); }
    crate::updates::tell(NEWS);
    if !off.is_empty() { go(off, &id) } // with rights
}
pub fn busy() -> bool { JOB.lock().unwrap().is_some() }
pub fn now(id: &str) -> Now { state(&|i| i.split('+').any(|x| x == id)) }
/// The same while everything moves here from Equalizer APO
pub fn moving() -> Now { if MOVES.load(Relaxed) { state(&|_| true) } else { Now::Rest } }
pub static MOVES: AtomicBool = AtomicBool::new(false);
fn state(me: &dyn Fn(&str) -> bool) -> Now { match &*JOB.lock().unwrap() { Some((i, t)) if me(i) => t.map_or(Now::Ask, |t| Now::Try(trial().saturating_sub(t.elapsed()).as_secs())), _ => Now::Rest } }
pub fn said() -> Option<(String, Done)> { SAID.lock().unwrap().take() }
/// "put", "try" or "off", with the question of Windows. It tells the panel when something changed
pub fn go(a: &'static str, id: &str) {
    { let mut j = JOB.lock().unwrap(); if j.is_some() || !are(id) { return; } *j = Some((id.into(), None)); }
    let me = id.to_string();
    let mut old = number(HOME, TRIED) == Some(1); // left over from a trial that was cut off: only a new one counts
    std::thread::spawn(move || {
        while busy() {
            std::thread::sleep(Duration::from_millis(200));
            let now = number(HOME, TRIED) == Some(1);
            old &= now;
            let tried = now && !old;
            let mut j = JOB.lock().unwrap();
            let Some(x) = &mut *j else { break };
            if tried && x.1.is_none() { x.1 = Some(Instant::now()) }
            let go = x.1.is_some();
            drop(j);
            if go { crate::updates::tell(NEWS) }
        }
    });
    std::thread::spawn(move || {
        let r = deep::ask(&format!("{a}:{me}"));
        let r = if crate::tune::test().is_some() { Some(match obey(a, &me, trial()) { 1 => deep::OKAY, x => x + 2 }) } else { r };
        let d = match r { None => Done::No, Some(x) if x >= deep::OKAY => if a == "off" { Done::Off } else { Done::On }, Some(4) => Done::Off, _ => Done::Bad };
        *JOB.lock().unwrap() = None;
        MOVES.store(false, Relaxed);
        *SAID.lock().unwrap() = Some((me, d));
        crate::updates::tell(NEWS)
    });
    crate::updates::tell(NEWS)
}
/// Off every microphone; the sound has to be started again after it
pub fn off_mics() -> bool { let mut ok = true; for i in devices().into_iter().filter(|i| is_mic(i)) { ok &= back(&i) } all_gone() && ok }

/// Which effects of a device. A microphone: the last place, the device itself. Up to 3.18 it was the place of each app (5), and a program
/// that asks Windows for the raw sound, as the voice chat of some games does, went past it. A headphone: once for all apps
fn device(id: &str) -> Option<(String, u32)> { [("Capture", 7), ("Render", 6)].into_iter().map(|(d, s)| (format!(r"{DEVICES}\{d}\{id}\FxProperties"), s)).find(|x| is_guid(id) && there(&x.0)) }
fn names() -> Vec<String> { [1, 2, 5, 6, 7, 13, 14, 15].iter().map(|i| format!("{EFFECT},{i}")).chain([5, 6, 7].iter().map(|i| format!("{MODES},{i}"))).chain([NO_EFFECTS.to_string()]).collect() }
/// Where it was put: a microphone of an older Duskayde still has it at the place of each app
fn seat(id: &str) -> Option<(String, u32)> {
    let k = format!(r"{HOME}\{id}");
    device(id).map(|(f, s)| { let old = s == 7 && [5, 13].iter().any(|i| is_ours(&many(&k, &format!("put {EFFECT},{i}")).join(" "))); (f, if old { 5 } else { s }) })
}
/// A microphone whose filter some games go past
pub fn shallow(id: &str) -> bool { is_mic(id) && seat(id).is_some_and(|x| x.1 == 5) }
/// Nobody gets past it: who wants the bare voice has to make it silent first
pub fn deepest(id: &str) -> bool { is_mic(id) && has(id) && !shallow(id) }
pub fn on(id: &str) -> bool { seat(id).is_some_and(|(f, s)| [s, s + 8].iter().any(|s| is_ours(&many(&f, &format!("{EFFECT},{s}")).join(" ")))) }
pub fn devices() -> Vec<String> { below(HOME).into_iter().filter(|i| is_guid(i)).collect() }

type Value = Option<(u32, Vec<u8>)>;
fn set(k: &str, n: &str, v: &Value) -> bool { match v { Some((kind, d)) => put(k, n, *kind, d), None => bytes(k, n).is_none() || unput(k, n) } }
/// Changes one value, and writes down both what was there and what is there now
fn change(id: &str, f: &str, n: &str, new: Value) -> bool {
    let (k, old) = (format!(r"{HOME}\{id}"), bytes(f, n));
    if old == new { return true; }
    let note = |w: &str, v: &Value| set(&k, &format!("{w} {n}"), v) && put(&k, &format!("{w}? {n}"), REG_DWORD, &(v.is_some() as u32).to_le_bytes());
    note("had", &old) && note("put", &new) && set(f, n, &new)
}
fn back(id: &str) -> bool {
    let k = format!(r"{HOME}\{id}");
    let mut ok = true;
    let gone = !there(&format!(r"SOFTWARE\Classes\CLSID\{APO}\InprocServer32")); // Equalizer APO is not on this PC any more
    if let Some((f, _)) = device(id) {
        for n in names() {
            let get = |w: &str| number(&k, &format!("{w}? {n}")).map(|x| if x == 1 { bytes(&k, &format!("{w} {n}")) } else { None });
            let (Some(had), Some(put)) = (get("had"), get("put")) else { continue };
            let had = if gone { rid(id, &n, had, &put) } else { had };
            if bytes(&f, &n) == put { ok &= set(&f, &n, &had) } // somebody else changed it since: it stays theirs
        }
        // whatever happened, we are not in it any more
        for n in names() {
            let l = many(&f, &n);
            if !l.iter().any(|x| is_ours(x)) { continue; }
            let l: Vec<String> = l.into_iter().filter(|x| !is_ours(x)).collect();
            ok &= set(&f, &n, &if l.is_empty() { None } else { multi(&l) });
        }
    }
    ok && remove_tree(&k)
}
fn split(v: &Value) -> Vec<String> { v.as_ref().map_or(vec![], |b| String::from_utf16_lossy(&b.1.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).split('\0').filter(|s| !s.is_empty()).map(str::to_string).collect()) }
/// What was there, without an Equalizer APO that is gone: nothing may point to it
fn rid(id: &str, n: &str, had: Value, put: &Value) -> Value {
    let l = split(&had);
    if !l.iter().any(|x| is_eq(x)) { return had; }
    if had.as_ref().is_some_and(|h| h.0 == REG_MULTI_SZ) { let l: Vec<String> = l.into_iter().filter(|x| !is_eq(x)).collect(); return if l.is_empty() { None } else { multi(&l) }; }
    if !split(put).iter().any(|x| is_ours(x)) { return put.clone(); }
    let b = text(&format!(r"{HOME}\{id}"), &format!("before {}", n.rsplit(',').next().unwrap_or("")));
    if b.is_empty() { None } else { sz(&b) }
}
fn sz(s: &str) -> Value { Some((REG_SZ, words(s))) }
fn multi(l: &[String]) -> Value { Some((REG_MULTI_SZ, l.iter().flat_map(|s| words(s)).chain([0, 0]).collect())) }
fn many(f: &str, n: &str) -> Vec<String> { split(&bytes(f, n)) }
fn is_eq(t: &str) -> bool { let t = t.to_uppercase(); t.contains(APO) || t.contains(APO2) }
/// What the maker of the device had there, also when Equalizer APO sits in its place
fn before(id: &str, f: &str, n: &str) -> String {
    let t = text(f, n);
    let t = if is_eq(&t) { text(&format!(r"SOFTWARE\EqualizerAPO\Child APOs\{id}"), n) } else { t };
    if is_guid(&t) && t != EMPTY && !is_eq(&t) && !is_ours(&t) { t } else { String::new() }
}
fn put_on(id: &str) -> bool {
    let Some((f, s)) = device(id) else { return false };
    let k = format!(r"{HOME}\{id}");
    if there(&k) && !back(id) || !make(&k) { return false; }
    let at = |i: u32| format!("{EFFECT},{i}");
    // Equalizer APO steps aside: two of them would do everything twice
    for i in [1, 2, 5, 6, 7] { if i != s && is_eq(&text(&f, &at(i))) { let b = before(id, &f, &at(i)); if !change(id, &f, &at(i), if b.is_empty() { None } else { sz(&b) }) { return false; } } }
    // newer drivers have lists: then Windows does not look at the single ones
    let list = [13, 14, 15].iter().any(|i| !many(&f, &at(*i)).is_empty());
    let ok = if list {
        let l: Vec<String> = many(&f, &at(s + 8)).into_iter().filter(|x| !is_eq(x)).chain([ours(s)]).collect();
        change(id, &f, &at(s + 8), multi(&l))
    } else {
        let b = before(id, &f, &at(s));
        (b.is_empty() || put(&k, &format!("before {s}"), REG_SZ, &words(&b))) && change(id, &f, &at(s), sz(&ours(s)))
    };
    let modes = format!("{MODES},{s}");
    let m = many(&f, &modes);
    ok && (m.iter().any(|x| x.eq_ignore_ascii_case(NORMAL)) || change(id, &f, &modes, multi(&[m, vec![NORMAL.into()]].concat())))
        && (number(&f, NO_EFFECTS).unwrap_or(0) == 0 || change(id, &f, NO_EFFECTS, Some((REG_DWORD, vec![0; 4]))))
}
fn class(s: u32) -> [String; 2] { [format!(r"SOFTWARE\Classes\CLSID\{}", ours(s)), format!(r"SOFTWARE\Classes\AudioEngine\AudioProcessingObjects\{}", ours(s))] }
/// The file and its names in the registry. A new version has another name: the old one may still be in use
fn known() -> bool {
    let f = programs().join(dll_name());
    if fs::create_dir_all(programs()).is_err() || { let d = dll(); fs::read(&f).map_or(true, |b| b != d) && fs::write(&f, d).is_err() } || !make(HOME) { return false; }
    let str = |k: &str, n: &str, v: &str| put(k, n, REG_SZ, &words(v));
    let num = |k: &str, n: &str, v: u32| put(k, n, REG_DWORD, &v.to_le_bytes());
    let _ = share(HOME, TOP); // without it everything works too, only FIX IT is needed now and then
    for i in devices() { let _ = share(&format!(r"{HOME}\{i}"), SHARED); }
    str(HOME, "Folder", &folder().to_string_lossy()) && [5, 6, 7].into_iter().all(|s| {
        let [c, a] = class(s);
        let d = format!(r"{c}\InprocServer32");
        make(&c) && make(&d) && make(&a) && str(&c, "", concat!(sys!(), " Sound")) && str(&d, "", &f.to_string_lossy()) && str(&d, "ThreadingModel", "Both")
            && str(&a, "FriendlyName", concat!(sys!(), " Sound")) && str(&a, "Copyright", sys!()) && str(&a, "APOInterface0", "{FD7F2B29-24D0-4B5C-B177-592C39F9CA10}")
            && [("MajorVersion", 1), ("MinorVersion", 0), ("Flags", 15), ("MinInputConnections", 1), ("MaxInputConnections", 1), ("MinOutputConnections", 1), ("MaxOutputConnections", 1), ("MaxInstances", u32::MAX), ("NumAPOInterfaces", 1)].iter().all(|x| num(&a, x.0, x.1))
    })
}
fn open_door() -> bool {
    if number(AUDIO, PROTECT) == Some(1) { return true; }
    let old = number(AUDIO, PROTECT).map_or(2, |x| x.min(1)); // 2 = it was not there
    put(HOME, "Protected", REG_DWORD, &old.to_le_bytes()) && put(AUDIO, PROTECT, REG_DWORD, &1u32.to_le_bytes())
}
/// The last device is off: nothing of us stays, and the protection of Windows is as it was
fn all_gone() -> bool {
    if !devices().is_empty() { return true; }
    let mut ok = true;
    // Equalizer APO needs it open as well
    if !there(r"SOFTWARE\EqualizerAPO") { ok &= match number(HOME, "Protected") { Some(2) => set(AUDIO, PROTECT, &None), Some(x) => put(AUDIO, PROTECT, REG_DWORD, &x.to_le_bytes()), None => true } }
    for s in [5, 6, 7] { for k in class(s) { ok &= !there(&k) || remove_tree(&k) } }
    ok & (!there(HOME) || remove_tree(HOME))
}
fn sweep() { // only files with our own name; one that is in use stays until next time
    let used = text(&format!(r"{}\InprocServer32", class(5)[0]), "");
    for f in fs::read_dir(programs()).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().to_string(); if n.starts_with(concat!(sys_low!(), "_sound_")) && n.ends_with(".dll") && f.path().to_string_lossy() != used.as_str() { let _ = fs::remove_file(f.path()); } }
    let _ = fs::remove_dir(programs()); // only when empty
}

/// "put:{device}", "try:{device}", "off:{device}" -> what and which; everything else is refused
pub fn order(x: &str) -> Option<(&str, &str)> { x.split_once(':').filter(|(a, i)| ["put", "try", "off"].contains(a) && are(i)) }
/// One device, or a few with a + between them
fn are(x: &str) -> bool { x.split('+').count() <= 12 && x.split('+').all(is_guid) }
fn yes() -> PathBuf { folder().join("yes.txt") }
/// It sounds right, or not: the trial is over
pub fn keep(ok: bool) -> bool { fs::write(yes(), if ok { "yes" } else { "no" }).is_ok() }
/// The part with rights. 0 = went wrong and all is as before, 1 = done, 2 = nobody said yes, so it is off again
pub fn obey(a: &str, id: &str, wait: Duration) -> u32 {
    let take_off = || { let mut ok = true; for id in id.split('+').flat_map(|i| [vec![i.to_string()], twins(i)].concat()) { ok &= !there(&format!(r"{HOME}\{id}")) || back(&id) } all_gone() && ok };
    deep::silence();
    if a == "off" { let ok = take_off(); deep::sound_again(); sweep(); return ok as u32; }
    let _ = fs::remove_file(yes());
    unput(HOME, TRIED); // one of a trial that was cut off must not start this one
    // nothing was touched on any device yet: what worked goes on working
    if !known() || !open_door() { all_gone(); deep::sound_again(); return 0; }
    let had: Vec<&str> = id.split('+').filter(|i| on(i)).collect();
    let bad: Vec<&str> = id.split('+').filter(|i| !put_on(i)).collect();
    let ok = bad.is_empty();
    if !ok { for i in id.split('+').filter(|i| bad.contains(i) || !had.contains(i)).flat_map(|i| [vec![i.to_string()], twins(i)].concat()) { if there(&format!(r"{HOME}\{i}")) { back(&i); } } all_gone(); }
    else { for i in id.split('+') { let k = format!(r"{HOME}\{i}"); if a == "try" { put(&k, TRIED, REG_DWORD, &1u32.to_le_bytes()); } else { unput(&k, TRIED); } } }
    deep::sound_again();
    if !ok { sweep(); return 0; }
    if a == "put" { sweep(); return 1; }
    let t = Instant::now();
    put(HOME, TRIED, REG_DWORD, &1u32.to_le_bytes());
    while t.elapsed() < wait {
        match fs::read_to_string(yes()).unwrap_or_default().as_str() { "yes" => { unput(HOME, TRIED); stays(id); let _ = fs::remove_file(yes()); sweep(); return 1; } "no" => break, _ => std::thread::sleep(Duration::from_millis(200)) }
    }
    let _ = fs::remove_file(yes());
    unput(HOME, TRIED);
    deep::silence();
    take_off();
    deep::sound_again();
    sweep();
    2
}

#[cfg(test)]
mod t {
    use super::*;
    const M: &str = "{08c42dcd-ff3e-47ba-85b5-a52f84fe8eea}";
    const H: &str = "{4b76898e-8f66-4200-8c25-b2d817e9bd1f}";
    const L: &str = "{d54d527d-bbde-444f-9081-5e8c86ddf458}";
    const UNITE: &str = "{27384E53-9860-0AC3-9519-C60EBCAA2C71}";
    const WM: &str = "{C9453E73-8C5C-4463-9984-AF8BAB2F5447}";
    fn fx(id: &str) -> String { ["Capture", "Render"].iter().map(|d| format!(r"{DEVICES}\{d}\{id}\FxProperties")).find(|f| there(f)).unwrap() }
    fn all() -> Vec<(String, String, Value)> { [M, H, L].iter().flat_map(|i| { let f = fx(i); names().into_iter().map(move |n| (i.to_string(), n.clone(), bytes(&f, &n))) }).chain([(String::new(), PROTECT.into(), bytes(AUDIO, PROTECT))]).collect() }
    fn e(i: u32) -> String { format!("{EFFECT},{i}") }
    /// As below: the first step fails, or the PC was started again in the middle of a trial
    #[test]
    #[ignore]
    fn cut_off() {
        assert!(crate::tune::test().unwrap().to_string_lossy().contains("own-test"));
        remove_tree("SOFTWARE");
        for (d, i) in [("Capture", M), ("Render", H)] { make(&format!(r"{DEVICES}\{d}\{i}\FxProperties")); }
        make(AUDIO);
        assert!(give(M, "a", true) && give(H, "b", true));
        assert_eq!(obey("put", M, Duration::ZERO), 1);
        // our file can not be written any more: the filter that works stays, the other one is not begun
        let f = programs().join(dll_name());
        fs::remove_file(&f).unwrap();
        fs::create_dir(&f).unwrap();
        assert_eq!((obey("put", M, Duration::ZERO), on(M), obey("try", H, Duration::ZERO), on(H), has(H)), (0, true, 0, false, false));
        fs::remove_dir(&f).unwrap();
        assert_eq!((obey("put", M, Duration::ZERO), on(M), waits().len()), (1, true, 0));
        // started again in the middle: it asks, and a yes is enough
        let cut = || { assert_eq!(obey("put", H, Duration::ZERO), 1); put(&format!(r"{HOME}\{H}"), TRIED, REG_DWORD, &1u32.to_le_bytes()); put(HOME, TRIED, REG_DWORD, &1u32.to_le_bytes()); };
        let say = |x: Option<bool>| { let t = std::thread::spawn(unanswered); std::thread::sleep(Duration::from_millis(900)); assert!(matches!(now(H), Now::Try(_)) && left() && now(M) == Now::Rest); if let Some(x) = x { keep(x); } t.join().unwrap(); while busy() { std::thread::sleep(Duration::from_millis(50)) } };
        cut(); say(Some(true));
        assert_eq!((on(H), playing(H), waits().len(), said()), (true, true, 0, Some((H.to_string(), Done::On))));
        // nobody answers: ours does nothing more, and next time it asks again
        cut(); say(None);
        assert_eq!((on(H), playing(H), waits().len(), said()), (true, false, 1, None));
        // no: off
        say(Some(false));
        assert_eq!((on(H), has(H), on(M), waits().len(), said()), (false, false, true, 0, Some((H.to_string(), Done::Off))));
        assert_eq!((obey("off", M, Duration::ZERO), there(HOME)), (1, false));
    }
    /// DUSKAYDE_DATA=a new folder: then it works in a registry of its own
    #[test]
    #[ignore]
    fn on_and_off_again() {
        assert!(crate::tune::test().is_some() && crate::tune::test().unwrap().to_string_lossy().contains("own-test"));
        let fresh = |eq: bool| {
            remove_tree("SOFTWARE");
            for (d, i) in [("Capture", M), ("Render", H), ("Render", L)] { make(&format!(r"{DEVICES}\{d}\{i}\FxProperties")); }
            make(AUDIO);
            let s = |i: &str, n: String, v: &str| assert!(put(&fx(i), &n, REG_SZ, &words(v)));
            s(M, e(7), UNITE);
            if eq {
                make(&format!(r"SOFTWARE\EqualizerAPO\Child APOs\{M}")); make(&format!(r"SOFTWARE\EqualizerAPO\Child APOs\{H}"));
                put(&format!(r"SOFTWARE\EqualizerAPO\Child APOs\{M}"), &e(5), REG_SZ, &words("!VALUE"));
                put(&format!(r"SOFTWARE\EqualizerAPO\Child APOs\{H}"), &e(6), REG_SZ, &words(WM));
                s(M, e(5), APO); s(H, e(5), APO); s(H, e(6), APO2);
                let c = format!(r"SOFTWARE\Classes\CLSID\{APO}\InprocServer32");
                make(&c);
                put(AUDIO, PROTECT, REG_DWORD, &1u32.to_le_bytes());
            } else { s(H, e(6), WM) }
            assert!(set(&fx(L), &e(14), &multi(&[WM.into()])));
            put(&fx(H), NO_EFFECTS, REG_DWORD, &1u32.to_le_bytes());
        };
        for eq in [false, true] {
            fresh(eq);
            let was = all();
            for i in [M, H, L] { assert_eq!(obey("put", i, Duration::ZERO), 1); assert!(on(i)); }
            let get = |i, n| text(&fx(i), &e(n));
            assert_eq!((get(M, 5), get(M, 7), get(H, 6), get(H, 5)), (String::new(), ours(7), ours(6), String::new()));
            assert!(deepest(M) && !shallow(M) && !deepest(H) && !shallow(H));
            assert_eq!((many(&fx(L), &e(14)), many(&fx(M), &format!("{MODES},7"))), (vec![WM.to_string(), ours(6)], vec![NORMAL.to_string()]));
            assert_eq!((text(&format!(r"{HOME}\{H}"), "before 6"), text(&format!(r"{HOME}\{M}"), "before 7")), (WM.to_string(), UNITE.to_string()));
            assert_eq!((number(AUDIO, PROTECT), number(&fx(H), NO_EFFECTS)), (Some(1), Some(0)));
            let dll = PathBuf::from(text(&format!(r"{}\InprocServer32", class(6)[0]), ""));
            assert!(fs::read(&dll).unwrap() == super::dll() && text(HOME, "Folder").ends_with(concat!(sys!(), " Sound")));
            // once more is no other thing
            assert_eq!(obey("put", H, Duration::ZERO), 1);
            assert_eq!(text(&format!(r"{HOME}\{H}"), "before 6"), WM);
            for i in [H, M, L] { assert_eq!(obey("off", i, Duration::ZERO), 1); assert!(!on(i)); }
            assert!(all() == was && !there(HOME) && !dll.exists() && [5, 6, 7].iter().all(|s| class(*s).iter().all(|k| !there(k))));
            assert_eq!(obey("off", M, Duration::ZERO), 1); // nothing there: nothing happens
            assert!(all() == was);
            // a trial nobody answers, and one with a yes
            assert_eq!(obey("try", M, Duration::from_millis(300)), 2);
            assert!(all() == was && !there(HOME));
            let h = std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(700)); fs::create_dir_all(folder()).unwrap(); keep(true) });
            assert_eq!(obey("try", M, Duration::from_secs(5)), 1);
            assert!(h.join().unwrap() && on(M));
            // Windows forgets it: it comes back; not where something new is
            let (m5, was5) = (e(7), text(&fx(M), &e(7)));
            unput(&fx(M), &m5);
            assert!(!on(M) && mend(M) && on(M) && text(&fx(M), &m5) == was5);
            put(&fx(M), &m5, REG_SZ, &words(WM));
            // a driver wrote its own there: that one is called first now, and taken off it is what stays
            assert!(!on(M) && mend(M) && on(M) && get(M, 7) == ours(7) && text(&format!(r"{HOME}\{M}"), "before 7") == WM);
            assert_eq!((obey("off", M, Duration::ZERO), get(M, 7)), (1, WM.to_string()));
            put(&fx(M), &e(7), REG_SZ, &words(UNITE));
            assert_eq!(obey("put", M, Duration::ZERO), 1);
            put(&fx(L), &e(14), REG_MULTI_SZ, &multi(&[UNITE.into(), WM.into()]).unwrap().1); // a list
            if !has(L) { put(&fx(L), &e(14), REG_MULTI_SZ, &multi(&[WM.into()]).unwrap().1); }
            put(&fx(M), &m5, REG_SZ, &words(&was5));
            assert_eq!(number(HOME, TRIED), None);
            if eq { remove_tree(&format!(r"SOFTWARE\Classes\CLSID\{APO}")); }
            if eq { // Equalizer APO is taken off this PC: its uninstaller puts the old one back, ours comes again; and taken off, nothing points to it
                assert_eq!(obey("put", H, Duration::ZERO), 1);
                put(&fx(H), &e(6), REG_SZ, &words(WM));
                assert!(!on(H) && mend(H) && on(H));
                assert_eq!((obey("off", H, Duration::ZERO), get(H, 6), get(H, 5)), (1, WM.to_string(), String::new()));
                // two at once
                assert_eq!(obey("put", &format!("{H}+{L}"), Duration::ZERO), 1);
                assert!(on(H) && on(L));
                assert_eq!(obey("off", &format!("{H}+{L}"), Duration::ZERO), 1);
                assert!(!on(H) && !on(L));
            }
            // a new driver came in between: what it wrote stays
            put(&fx(M), &e(7), REG_SZ, &words(WM));
            assert_eq!((obey("off", M, Duration::ZERO), get(M, 7)), (1, WM.to_string()));
            // a microphone as Duskayde 3.18 left it: it still counts as on, it is asked for, and it moves without being there twice
            fresh(eq);
            let was = all();
            assert!(known() && open_door() && make(&format!(r"{HOME}\{M}")) && change(M, &fx(M), &e(5), sz(&ours(5))) && change(M, &fx(M), &format!("{MODES},5"), multi(&[NORMAL.into()])));
            assert!(on(M) && has(M) && shallow(M) && !deepest(M) && stale());
            unput(&fx(M), &e(5));
            assert!(!on(M) && mend(M) && on(M) && get(M, 5) == ours(5) && get(M, 7) == UNITE); // Windows forgot it before you said yes
            assert_eq!(obey("put", M, Duration::ZERO), 1);
            assert!(on(M) && !shallow(M) && deepest(M) && !stale() && get(M, 7) == ours(7) && text(&format!(r"{HOME}\{M}"), "before 7") == UNITE);
            assert!(!is_ours(&get(M, 5)) && !names().iter().filter(|n| !n.ends_with(",7")).any(|n| is_ours(&many(&fx(M), n).join(" "))));
            // another USB plug: Windows gives it a new number, the filter goes with it; taken off, both are free
            const N: &str = "{08c42dcd-ff3e-47ba-85b5-a52f84fe0002}";
            let (cap, name) = (|i: &str| format!(r"{DEVICES}\Capture\{i}"), |i: &str, d: &str| { let p = format!(r"{DEVICES}\Capture\{i}\Properties"); make(&p); put(&p, "{a45c254e-df1c-4efd-8020-67d146a850e0},2", REG_SZ, &words("Microphone")); put(&p, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6", REG_SZ, &words(d)); });
            name(M, "Fifine"); name(N, "2- Fifine"); make(&format!(r"{}\FxProperties", cap(N)));
            let state = |i: &str, v: u32| put(&cap(i), "DeviceState", REG_DWORD, &v.to_le_bytes());
            assert!(give(M, "Voice: 1", true) && state(M, 1) && state(N, 1));
            AUTO.store(true, Relaxed);
            assert!(!follow()); // both are plugged in: two microphones
            state(M, 4);
            AUTO.store(false, Relaxed);
            assert!(!follow() && !has(N));
            AUTO.store(true, Relaxed);
            assert!(follow() && on(N) && playing(N) && mine(N).unwrap() == "Voice: 1" && has(M) && !follow());
            assert!(obey("off", N, Duration::ZERO) == 1 && !on(N) && !has(M) && !on(M) && !follow());
            AUTO.store(false, Relaxed);
            remove_tree(&cap(N));
            assert!(all() == was && !there(HOME));
        }
        assert!(write(M, "Preamp: 1 dB") && write(M, "Preamp: 2 dB") && !write(r"..\x", "") && fs::read_to_string(folder().join(format!("{M}.txt"))).unwrap() == "Preamp: 2 dB");
        assert!(playing(M) && play(M, false) && !playing(M) && mine(M).unwrap() == "Preamp: 2 dB" && fs::read_to_string(folder().join(format!("{M}.txt"))).unwrap().starts_with('#'));
        assert!(give(M, "Preamp: 3 dB", false) && !playing(M) && play(M, true) && playing(M) && mine(M).unwrap() == "Preamp: 3 dB");
        remove_tree("SOFTWARE");
    }
    /// With the real rights of Windows: below, everything a repair needs; the first place itself stays closed
    #[test]
    fn the_notes_are_shared() {
        unsafe {
            let (w, r) = (crate::gfx::wide, HKEY_CURRENT_USER);
            let top = format!(r"Software\DuskaydeTest\rights{}", std::process::id());
            let make = |k: &str| { let mut h = std::ptr::null_mut(); let ok = RegCreateKeyExW(r, w(k).as_ptr(), 0, std::ptr::null(), 0, KEY_READ, std::ptr::null(), &mut h, std::ptr::null_mut()) == 0; if ok { RegCloseKey(h); } ok };
            let may = |k: &str, x: u32| { let mut h = std::ptr::null_mut(); let ok = RegOpenKeyExW(r, w(k).as_ptr(), 0, x, &mut h) == 0; if ok { RegCloseKey(h); } ok };
            let (old, new) = (format!(r"{top}\old"), format!(r"{top}\new"));
            assert!(make(&top) && make(&old) && allow(r, &w(&old), SHARED) && allow(r, &w(&top), TOP));
            let seen = (may(&top, KEY_READ), may(&top, KEY_SET_VALUE), may(&old, KEY_SET_VALUE), make(&new), may(&new, KEY_SET_VALUE), RegDeleteTreeW(r, w(&new).as_ptr()), RegDeleteTreeW(r, w(&old).as_ptr()));
            assert!(allow(r, &w(&top), SHARED) && RegDeleteTreeW(r, w(&top).as_ptr()) == 0);
            assert_eq!(seen, (true, false, true, true, true, 0, 0));
        }
    }
    #[test]
    fn only_these_orders() {
        assert!(order(&format!("try:{M}")).is_some() && order(&format!("off:{L}")).is_some() && order(&format!("try:{M}+{L}")).is_some() && order(&format!("try:{M}+")).is_none());
        for x in ["try:0", "put:..\\x", "try:{08c42dcd-ff3e-47ba-85b5-a52f84fe8ee}", "do:{08c42dcd-ff3e-47ba-85b5-a52f84fe8eea}", "off:2", "put:{08c42dcd\\ff3e-47ba-85b5-a52f84fe8eeaa}"] { assert!(order(x).is_none(), "{x}") }
    }
}
