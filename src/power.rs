//! Batteries of what is connected without a cable: mouse, keyboard, headset, controller, phone. Once a minute, on a thread of its own.
//! It only asks; nothing in a device is ever changed. How each brand is asked was learned from BatTray (MertBak) and Notchi (NiAlCa),
//! both MIT licence, see licences.txt.
use crate::gfx::wide;
use std::{collections::HashMap, mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{
    Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*, Properties::DEVPROPKEY},
    Foundation::*, Storage::FileSystem::*, System::{Threading::*, IO::*}, UI::{Input::XboxController::*, WindowsAndMessaging::PostMessageW},
}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Mouse, Keys, Pad, Ears, Phone, Other }
impl Kind { pub fn glyph(self) -> char { match self { Kind::Mouse => '\u{E962}', Kind::Keys => '\u{E92E}', Kind::Pad => '\u{E7FC}', Kind::Ears => '\u{E7F6}', Kind::Phone => '\u{E8EA}', Kind::Other => '\u{E83F}' } } }
/// part = how full, 0 - 100; plug = it is charged right now; rests = it sleeps, the number is from before
#[derive(Clone, PartialEq, Debug)]
pub struct Dev { pub id: String, pub name: String, pub kind: Kind, pub part: Option<u8>, pub plug: bool, pub rests: bool }
static NOW: Mutex<Vec<Dev>> = Mutex::new(vec![]);
/// Someone wants to know. Off = nothing is asked
pub static WANT: AtomicBool = AtomicBool::new(false);
/// A Sony controller over Bluetooth tells its battery only after it was asked for its long reports, and keeps sending those until it is connected anew
pub static LONG: AtomicBool = AtomicBool::new(false);
static HURRY: AtomicBool = AtomicBool::new(false);
static TELL: AtomicIsize = AtomicIsize::new(0);
pub fn now() -> Vec<Dev> { NOW.lock().unwrap().clone() }
/// Look again soon: someone opens the page
pub fn hurry() { HURRY.store(true, Relaxed) }
/// The emptiest one that is not being charged
pub fn lowest(l: &[Dev]) -> Option<&Dev> { l.iter().filter(|d| d.part.is_some()).min_by_key(|d| (d.plug, d.part)) }

/// m: what the window h hears when something is new
pub fn start(h: HWND, m: u32) {
    TELL.store(h as isize, Relaxed);
    static RUNS: AtomicBool = AtomicBool::new(false);
    if RUNS.swap(true, Relaxed) { hurry(); return; }
    std::thread::spawn(move || {
        let (mut seen, mut last): (Seen, Option<Instant>) = (Seen::default(), None);
        loop {
            let wait = if HURRY.load(Relaxed) { 12 } else { 60 };
            if WANT.load(Relaxed) && last.is_none_or(|t| t.elapsed().as_secs() >= wait) {
                HURRY.store(false, Relaxed);
                let l = match crate::tune::test() { Some(d) => paper(&std::fs::read_to_string(d.join("power.txt")).unwrap_or_default()), None => unsafe { read(&mut seen) } };
                last = if crate::tune::test().is_some() { None } else { Some(Instant::now()) };
                let new = { let mut n = NOW.lock().unwrap(); let new = *n != l; *n = l; new };
                let h = TELL.load(Relaxed);
                if new && h != 0 { unsafe { PostMessageW(h as _, m, 0, 0); } }
            }
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}
pub fn stop() { TELL.store(0, Relaxed); WANT.store(false, Relaxed) }
/// Read right here, for who has a thread of its own already
pub fn once() -> Vec<Dev> {
    let l = now();
    if !l.is_empty() || WANT.load(Relaxed) { return l; }
    if let Some(d) = crate::tune::test() { return paper(&std::fs::read_to_string(d.join("power.txt")).unwrap_or_default()); }
    unsafe { read(&mut Seen::default()) }
}
/// A test writes its devices down: name|kind|part|plugged
fn paper(t: &str) -> Vec<Dev> {
    t.lines().filter_map(|l| {
        let p: Vec<&str> = l.split('|').collect();
        Some(Dev { id: p.first()?.to_string(), name: p[0].into(), kind: kind_of(p.get(1)?), part: p.get(2)?.parse().ok(), plug: *p.get(3)? == "1", rests: p.get(4) == Some(&"1") })
    }).collect()
}

/// What stays known between two rounds
#[derive(Default)]
struct Seen { logi: HashMap<String, Vec<(u8, Way, String, Kind)>>, parts: HashMap<String, u8> }
type Said = (Option<u8>, bool); // how full, and is it charged

// ---------------------------------------------------------------- talking to a device
pub struct Hid { path: Vec<u16>, pub low: String, pub vid: u16, pub pid: u16, pub page: u16, pub usage: u16, pub input: usize, output: usize, feature: usize, name: String }
struct File(HANDLE);
impl Drop for File { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
unsafe fn open(p: &[u16], access: u32, flags: u32) -> Option<File> {
    let h = CreateFileW(p.as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, flags, null_mut());
    (h != INVALID_HANDLE_VALUE).then_some(File(h))
}
unsafe fn all() -> Vec<Hid> { some(|_| true) }
/// Only those whose path (small letters) f likes; the others are not even opened
pub unsafe fn some(f: impl Fn(&str) -> bool) -> Vec<Hid> {
    let (mut g, mut v): (GUID, Vec<Hid>) = (zeroed(), vec![]);
    HidD_GetHidGuid(&mut g);
    let s = SetupDiGetClassDevsW(&g, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
    if s == -1 { return v; }
    for i in 0.. {
        let mut d: SP_DEVICE_INTERFACE_DATA = zeroed();
        d.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
        if SetupDiEnumDeviceInterfaces(s, null(), &g, i, &mut d) == 0 { break; }
        let mut n = 0;
        SetupDiGetDeviceInterfaceDetailW(s, &d, null_mut(), 0, &mut n, null_mut());
        if n < 8 { continue; }
        let mut b = vec![0u64; n as usize / 8 + 1];
        let q = b.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        (*q).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        if SetupDiGetDeviceInterfaceDetailW(s, &d, q, n, null_mut(), null_mut()) == 0 { continue; }
        let t = std::slice::from_raw_parts((b.as_ptr() as *const u8).add(4) as *const u16, (n as usize - 4) / 2);
        let path: Vec<u16> = t.iter().copied().take_while(|c| *c != 0).chain([0]).collect();
        let low = String::from_utf16_lossy(&path[..path.len() - 1]).to_lowercase();
        if !f(&low) { continue; }
        let Some(f) = open(&path, 0, 0) else { continue };
        let mut a: HIDD_ATTRIBUTES = zeroed();
        a.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
        let (mut pre, mut c): (isize, HIDP_CAPS) = (0, zeroed());
        if HidD_GetAttributes(f.0, &mut a) == 0 || HidD_GetPreparsedData(f.0, &mut pre) == 0 { continue; }
        HidP_GetCaps(pre, &mut c);
        HidD_FreePreparsedData(pre);
        let mut w = [0u16; 126];
        HidD_GetProductString(f.0, w.as_mut_ptr() as *mut _, 252);
        v.push(Hid { low, path, vid: a.VendorID, pid: a.ProductID, page: c.UsagePage, usage: c.Usage, input: c.InputReportByteLength as usize, output: c.OutputReportByteLength as usize,
            feature: c.FeatureReportByteLength as usize, name: String::from_utf16_lossy(&w).trim_matches(|c: char| c == '\0' || c.is_whitespace()).split('\0').next().unwrap_or("").to_string() });
    }
    SetupDiDestroyDeviceInfoList(s);
    v
}
pub struct Line { f: File, ev: File }
impl Line {
    pub unsafe fn new(d: &Hid, write: bool) -> Option<Line> {
        let f = open(&d.path, GENERIC_READ | if write { GENERIC_WRITE } else { 0 }, FILE_FLAG_OVERLAPPED)?;
        let ev = CreateEventW(null(), 1, 0, null());
        (!ev.is_null()).then(|| Line { f, ev: File(ev) })
    }
    unsafe fn go(&self, ms: u32, f: impl FnOnce(&mut OVERLAPPED) -> i32) -> Option<usize> {
        let (mut o, mut n): (OVERLAPPED, u32) = (zeroed(), 0);
        o.hEvent = self.ev.0;
        ResetEvent(self.ev.0);
        if f(&mut o) == 0 {
            if GetLastError() != ERROR_IO_PENDING { return None; }
            if WaitForSingleObject(self.ev.0, ms) != 0 { CancelIoEx(self.f.0, &o); GetOverlappedResult(self.f.0, &o, &mut n, 1); return None; } // it must be over before the buffer goes
        }
        (GetOverlappedResult(self.f.0, &o, &mut n, 1) != 0).then_some(n as usize)
    }
    pub unsafe fn read(&self, b: &mut [u8], ms: u32) -> Option<usize> { let h = self.f.0; self.go(ms, |o| ReadFile(h, b.as_mut_ptr(), b.len() as u32, null_mut(), o)) }
    unsafe fn write(&self, b: &[u8]) -> bool { let h = self.f.0; self.go(300, |o| WriteFile(h, b.as_ptr(), b.len() as u32, null_mut(), o)).is_some() }
}
/// Sends q, filled up to the length the device wants, and reads until f understands an answer
unsafe fn ask<T>(d: &Hid, q: &[u8], ms: u64, f: impl FnMut(&[u8]) -> Option<T>) -> Option<T> {
    if d.output < q.len() || d.input < 2 { return None; }
    let l = Line::new(d, true)?;
    HidD_FlushQueue(l.f.0);
    talk(&l, d, q, ms, f)
}
unsafe fn talk<T>(l: &Line, d: &Hid, q: &[u8], ms: u64, mut f: impl FnMut(&[u8]) -> Option<T>) -> Option<T> {
    let (mut o, mut b, from) = (q.to_vec(), vec![0u8; d.input], Instant::now());
    o.resize(d.output, 0);
    if !l.write(&o) { return None; }
    while let Some(left) = ms.checked_sub(from.elapsed().as_millis() as u64).filter(|x| *x > 0) {
        let n = l.read(&mut b, left as u32)?;
        if let Some(x) = f(&b[..n]) { return Some(x); }
    }
    None
}
/// The same with reports that are fetched: send, wait, fetch
unsafe fn fetch(d: &Hid, q: &[u8], len: usize, ms: u64) -> Option<Vec<u8>> {
    let h = open(&d.path, GENERIC_READ | GENERIC_WRITE, 0).or_else(|| open(&d.path, 0, 0))?;
    let mut b = q.to_vec();
    b.resize(len, 0);
    if HidD_SetFeature(h.0, b.as_ptr() as *const _, len as u32) == 0 { return None; }
    std::thread::sleep(Duration::from_millis(ms));
    let mut r = vec![0u8; len];
    r[0] = q[0];
    (HidD_GetFeature(h.0, r.as_mut_ptr() as *mut _, len as u32) != 0).then_some(r)
}
fn full(p: u8, plug: bool) -> Said { (Some(p.min(100)), plug) }
const ASLEEP: Said = (None, false);

// ---------------------------------------------------------------- Logitech
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way { Unified(u8), Status(u8), Volts(u8), Old }
const ID: u8 = 0x0A;
struct Logi<'a> { line: Line, long: Option<Line>, d: &'a Hid }
fn answers(q: &[u8], r: &[u8]) -> bool {
    if r.len() < 5 || !matches!(r[0], 0x10 | 0x11) || r[1] != q[1] { return false; }
    match r[2] { 0x8F | 0xFF => r[3] == q[2] && r[4] == q[3], 0x81 => q[2] == 0x81 && r[3] == q[3], i => i == q[2] && r[3] == q[3] }
}
impl Logi<'_> {
    unsafe fn say(&self, dev: u8, a: u8, b: u8, more: &[u8]) -> Option<Vec<u8>> {
        let mut q = vec![0x10, dev, a, b, 0, 0, 0];
        q[4..4 + more.len()].copy_from_slice(more);
        if self.d.output != 7 { q[0] = 0x11 } // only long ones here
        q.resize(self.d.output, 0);
        if !self.line.write(&q) { return None; }
        let (from, mut b) = (Instant::now(), [0u8; 64]);
        while from.elapsed().as_millis() < 320 {
            for l in std::iter::once(&self.line).chain(&self.long) { if let Some(n) = l.read(&mut b, 25) { if answers(&q, &b[..n]) { return Some(b[..n].to_vec()); } } }
        }
        None
    }
    /// Its number for a feature. Err(true) = an old one that has no features, Err(false) = nobody there or not known
    unsafe fn find(&self, dev: u8, f: u16) -> Result<Option<u8>, bool> {
        let Some(r) = self.say(dev, 0, ID, &f.to_be_bytes()) else { return Err(false) };
        match r[2] { 0x8F => Err(r.get(5) == Some(&1)), 0xFF => Ok(None), _ => Ok(Some(r[4]).filter(|x| *x != 0)) }
    }
    unsafe fn call(&self, dev: u8, i: u8, f: u8, more: &[u8]) -> Option<Vec<u8>> { let r = self.say(dev, i, f << 4 | ID, more)?; (!matches!(r[2], 0x8F | 0xFF)).then(|| r[4..].to_vec()) }
    unsafe fn way(&self, dev: u8) -> Option<Way> {
        match self.find(dev, 0x1004) { Ok(Some(i)) => return Some(Way::Unified(i)), Err(true) => return Some(Way::Old), Err(false) => return None, _ => {} }
        if let Ok(Some(i)) = self.find(dev, 0x1000) { return Some(Way::Status(i)); }
        if let Ok(Some(i)) = self.find(dev, 0x1001) { return Some(Way::Volts(i)); }
        None
    }
    unsafe fn battery(&self, dev: u8, w: Way) -> Option<Said> {
        match w {
            Way::Unified(i) => { let r = self.call(dev, i, 1, &[])?; Some(full(r[0], matches!(r[2], 1 | 2))) }
            Way::Status(i) => { let r = self.call(dev, i, 0, &[])?; Some(full(r[0], matches!(r[2], 1 | 2 | 4))) }
            Way::Volts(i) => { let r = self.call(dev, i, 0, &[])?; Some(full(volts(u16::from_be_bytes([r[0], r[1]]))?, r[2] & 0x80 != 0)) }
            Way::Old => { // two registers of the first ones
                if let Some(r) = self.call_old(dev, 0x0D) { if (1..=100).contains(&r) { return Some(full(r, false)); } }
                self.call_old(dev, 0x07).filter(|r| (1..=7).contains(r)).map(|r| full((r as u16 * 100 / 7) as u8, false))
            }
        }
    }
    unsafe fn call_old(&self, dev: u8, reg: u8) -> Option<u8> { self.say(dev, 0x81, reg, &[]).filter(|r| r[2] == 0x81).map(|r| r[4]) }
    unsafe fn name(&self, dev: u8) -> (String, Kind) {
        let Ok(Some(i)) = self.find(dev, 0x0005) else { return (String::new(), Kind::Mouse) };
        let kind = self.call(dev, i, 2, &[]).map_or(Kind::Mouse, |r| match r[0] { 0 | 2 => Kind::Keys, 3..=5 => Kind::Mouse, 8 => Kind::Ears, _ => Kind::Other });
        let (len, mut b) = (self.call(dev, i, 0, &[]).map_or(0, |r| r[0] as usize).min(64), vec![]);
        while b.len() < len { let Some(r) = self.call(dev, i, 1, &[b.len() as u8]) else { break }; let n = r.len().min(len - b.len()); if n == 0 { break; } b.extend(&r[..n]) }
        (String::from_utf8_lossy(&b).trim().to_string(), kind)
    }
}
fn volts(mv: u16) -> Option<u8> {
    const L: [(u16, u16); 11] = [(4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50), (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3500, 0)];
    if mv < 3000 { return None; }
    if mv >= L[0].0 { return Some(100); }
    Some(L.windows(2).find(|w| mv >= w[1].0).map_or(0, |w| (w[1].1 + (mv - w[1].0) * 10 / (w[0].0 - w[1].0)) as u8))
}
fn piece(low: &str) -> &str { low.split("&col").next().unwrap_or(low) } // the interface a collection belongs to
unsafe fn logitech(l: &[Hid], seen: &mut Seen, out: &mut Vec<Dev>) {
    seen.logi.retain(|k, _| l.iter().any(|d| d.low == *k));
    for d in l.iter().filter(|d| d.vid == 0x046D && (d.page == 0xFF00 && d.usage == 1 && d.output == 7 || d.page == 0xFF43 && d.output == 20)) {
        let long = l.iter().find(|x| x.vid == d.vid && x.page == 0xFF00 && x.usage == 2 && d.page == 0xFF00 && piece(&x.low) == piece(&d.low));
        let Some(line) = Line::new(d, true) else { continue };
        let q = Logi { line, long: long.and_then(|x| Line::new(x, true)), d };
        let known = seen.logi.entry(d.low.clone()).or_default();
        let slots: Vec<u8> = if known.iter().any(|x| x.0 == 0xFF) { vec![0xFF] } else if !known.is_empty() || q.find(0xFF, 0x1004) == Err(true) { (1..=6).collect() } else { vec![0xFF] };
        for s in slots {
            if !known.iter().any(|x| x.0 == s) {
                let Some(w) = q.way(s) else { continue };
                if s == 0xFF && w == Way::Old { continue; } // the receiver itself
                let (n, k) = q.name(s);
                known.push((s, w, n, k));
            }
            let (_, w, n, k) = known.iter().find(|x| x.0 == s).unwrap();
            let b = q.battery(s, *w).unwrap_or(ASLEEP);
            out.push(Dev { id: format!("logi{:04x}{s}{n}", d.pid), name: if !n.is_empty() { n.clone() } else if d.name.is_empty() { "Logitech".into() } else { d.name.clone() }, kind: *k, part: b.0, plug: b.1, rests: false });
        }
    }
}

// ---------------------------------------------------------------- controllers
fn sony_said(b: u8) -> Said { let p = ((b & 15).min(10) * 10 + 5).min(100); match b >> 4 { 1 => full(p, true), 2 => full(100, true), _ => full(p, false) } }
fn four_said(b: u8) -> Said { let l = b & 15; if b & 16 != 0 { full(l * 10, true) } else { full(l.min(10) * 10 + 5, false) } }
unsafe fn sony(d: &Hid) -> Option<Said> {
    let (bt, new) = (d.low.contains("00001124") || d.low.contains("bth"), matches!(d.pid, 0x0CE6 | 0x0DF2));
    let l = Line::new(d, false)?;
    let mut b = vec![0u8; d.input.max(if bt { 78 } else { 64 })];
    let live = |b: &mut Vec<u8>| -> Option<Said> {
        HidD_FlushQueue(l.f.0);
        for _ in 0..5 {
            let n = l.read(b, 200)?;
            match (new, bt, b[0]) {
                (true, true, 0x31) if n > 54 => return Some(sony_said(b[54])), (true, false, 1) if n > 53 => return Some(sony_said(b[53])),
                (false, true, 0x11) if n > 32 => return Some(four_said(b[32])), (false, false, 1) if n > 30 => return Some(four_said(b[30])),
                (_, true, 1) => return None, // only the short ones
                _ => {}
            }
        }
        None
    };
    if let Some(x) = live(&mut b) { return Some(x); }
    if !bt || !LONG.load(Relaxed) { return Some(ASLEEP); }
    if let Some(h) = open(&d.path, 0, 0) { let mut f = vec![0u8; d.feature.max(41)]; f[0] = if new { 5 } else { 2 }; let n = f.len() as u32; HidD_GetFeature(h.0, f.as_mut_ptr() as *mut _, n); }
    Some(live(&mut b).unwrap_or(ASLEEP))
}
fn flydigi_said(r: &[u8], pid: u16) -> Option<Said> {
    let r = if r.first().is_some_and(|x| matches!(x, 0 | 4)) { &r[1..] } else { r };
    if r.len() < 12 || r[..3] != [0x5A, 0xA5, 1] { return None; }
    let max = match (pid, r[5]) { (0x2401, 130) | (0x2501, 128 | 129 | 133..=135) => 5, (0x2502, 149 | 150 | 152) => 10, _ => return None };
    let l = r[11] & 15;
    if l > max { return None; }
    match r[11] >> 4 { 0 => Some(full(l * (100 / max), false)), 1 => Some(full(l * (100 / max), true)), 2 => Some(full(100, true)), _ => None }
}
unsafe fn pad(d: &Hid) -> Option<Said> {
    match (d.vid, d.pid) {
        (0x054C, 0x0CE6 | 0x0DF2 | 0x05C4 | 0x09CC) if (d.page, d.usage) == (1, 5) => sony(d),
        (0x37D7, 0x2401 | 0x2501 | 0x2502) if (d.page, d.usage) == (0xFFA0, 1) => ask(d, &[if d.pid == 0x2501 { 3 } else { 0 }, 0x5A, 0xA5, 1, 2, 0], 650, |r| flydigi_said(r, d.pid)),
        (0x3537, 0x100B | 0x1035 | 0x10B7 | 0x10B9 | 0x10C5..=0x10CE | 0x10FD | 0x10FE) if (d.page, d.usage) == (0xFFF0, 0x40) => ask(d, &[0x0F, if d.pid == 0x100B { 0xF2 } else { 0x0B }], 400, |r| (r.len() == 64 && r[0] == 0x12 && r[36] <= 100 && r[1..5].iter().any(|x| *x != 0)).then(|| full(r[36], r[35] != 0))),
        (0x2DC8, 0x310B | 0x6012 | 0x6013 | 0x202E | 0x202F | 0x301A | 0x301B | 0x310A | 0x3012 | 0x3013 | 0x3109 | 0x6007 | 0x6009 | 0x6003 | 0x6006 | 0x6001 | 0x6101 | 0x6000 | 0x6100 | 0x3106) if (d.page, d.usage) == (1, 5) => {
            let least = if d.pid == 0x6012 { 34 } else { 15 };
            if !(least..=128).contains(&d.input) { return None; }
            let (l, mut b) = (Line::new(d, false)?, vec![0u8; d.input]);
            for _ in 0..4 { let n = l.read(&mut b, 120)?; if n >= least && matches!(b[0], 1 | 4) && b[14] & 0x7F <= 100 { return Some(full(b[14] & 0x7F, b[14] & 0x80 != 0)); } }
            None
        }
        _ => None,
    }
}
fn pad_name(d: &Hid) -> &'static str { match (d.vid, d.pid) { (0x054C, 0x0CE6) => "DualSense", (0x054C, 0x0DF2) => "DualSense Edge", (0x054C, _) => "DualShock 4", (0x37D7, _) => "Flydigi", (0x3537, _) => "GameSir", _ => "8BitDo" } }

// ---------------------------------------------------------------- other brands
const RAZER_3F: &[u16] = &[0x7A, 0x7B, 0x86, 0x88, 0x7C, 0x7D];
const RAZER_1F: &[u16] = &[0xCC, 0xCD, 0xC4, 0xC5, 0xC0, 0xC1, 0xB8, 0xA5, 0xA6, 0xB6, 0xB7, 0xC2, 0xC3, 0xB3, 0xAA, 0xAB, 0xAF, 0xB0, 0xAC, 0xAD, 0xA7, 0xA8, 0xB4, 0x83, 0x94, 0x77, 0x9A, 0xB9, 0x9C];
const RAZER_KEYS: &[u16] = &[0x25A, 0x25C, 0x258, 0x271, 0x292, 0x290, 0x296];
const RAZER_EARS: &[u16] = &[0x51A, 0x51C, 0x51E, 0x528, 0x534, 0x53A, 0x541, 0x546, 0x555, 0x558];
unsafe fn razer(d: &Hid) -> Option<(Said, Kind)> {
    if matches!(d.pid, 0x57C | 0x57D) { // it talks another way
        if (d.page, d.usage, d.feature) != (0xFF82, 1, 64) { return None; }
        let one = |tx: u8, cmd: u8| -> Option<u8> { for _ in 0..3 { let mut q = [0u8; 64]; (q[0], q[2], q[6], q[7], q[8]) = (7, tx, 2, 7, cmd); q[62] = q[3..=60].iter().fold(0, |a, b| a ^ b); let r = fetch(d, &q, 64, 165)?; if r[1] == 2 && r[2] == tx && r[7..9] == [7, cmd] { return Some(r[10]); } } None };
        return Some((full(one(0, 0x80)?, one(1, 0x84) == Some(1)), Kind::Ears));
    }
    let (tx, kind) = if RAZER_3F.contains(&d.pid) { (0x3F, Kind::Mouse) } else if RAZER_1F.contains(&d.pid) { (0x1F, Kind::Mouse) } else if RAZER_KEYS.contains(&d.pid) { (0x1F, Kind::Keys) } else if RAZER_EARS.contains(&d.pid) { (0xFF, Kind::Ears) } else { return None };
    if d.feature < 91 { return None; }
    let one = |cmd: u8| -> Option<Option<u8>> { let mut q = [0u8; 91]; (q[2], q[6], q[7], q[8]) = (tx, 2, 7, cmd); q[89] = q[3..89].iter().fold(0, |a, b| a ^ b); let r = fetch(d, &q, 91, 165)?; if r[1] == 2 && r[7..9] == [7, cmd] { Some(Some(r[10])) } else { matches!(r[1], 1 | 4 | 5).then_some(None) } };
    let Some(b) = one(0x80)? else { return Some((ASLEEP, kind)) };
    let plug = one(0x84).flatten() == Some(1);
    Some((if b == 0 && !plug { ASLEEP } else { full(((b as u32 * 100 + 127) / 255) as u8, plug) }, kind))
}
unsafe fn steel(d: &Hid) -> Option<(Said, Kind)> {
    let ears = |x: Option<Said>| x.map(|x| (x, Kind::Ears));
    let nova = |parts: bool| ask(d, &[0, 0xB0], 700, |r| (r.len() >= 5 && r[1] == 0xB0).then(|| if r[4] == 0 { ASLEEP } else { full(if parts { r[3].min(4) * 25 } else { r[3] }, matches!(r[4], 1 | 2)) }));
    match d.pid {
        _ if matches!(d.page, 1 | 0x0C) => None,
        0x227E | 0x22A1 | 0x2258 | 0x229E | 0x22AD | 0x22A9 | 0x22A5 | 0x22A7 | 0x22AB | 0x22A3 => ears(nova(false)),
        0x2202 | 0x2206 | 0x220A | 0x223A | 0x227A | 0x22A4 | 0x12D7 | 0x220E => ears(nova(true)),
        0x226D | 0x2232 | 0x2253 => ears(ask(d, &[0, 0xB0], 700, |r| { let r = r.strip_prefix(&[0]).unwrap_or(r); (r.len() >= 16 && r[0] == 0xB0).then(|| if r[1] == 2 || r[3] > 100 { ASLEEP } else { full(r[3], r[4] == 1) }) })),
        0x12E0 | 0x12E5 | 0x225D => ears(ask(d, &[6, 0xB0], 500, |r| (r.len() >= 16 && r[..2] == [6, 0xB0] && r[6] <= 8).then(|| if r[15] == 1 { ASLEEP } else { full((r[6] as u16 * 100 / 8) as u8, r[15] == 2) }))),
        0x2290 => ears(ask(d, &[1, 0xB0], 700, |r| { let r = r.strip_prefix(&[0]).unwrap_or(r); (r.len() >= 16 && r[..2] == [1, 0xB0]).then(|| if r[14] != 8 || r[15] == 1 || r[6] > 100 { ASLEEP } else { full(r[6], r[15] == 2) }) })),
        0x1260 | 0x12AD | 0x12B3 | 0x12C2 => ears(ask(d, &[6, 0x18], 400, |r| (r.len() >= 4).then(|| if r[3] == 0 { ASLEEP } else { full(r[3], false) }))),
        0x1838 | 0x1878 | 0x1852 | 0x185C | 0x1860 | 0x1858 | 0x1874 | 0x1840 | 0x1848 | 0x183A | 0x187A | 0x1854 | 0x185E | 0x1862 | 0x185A | 0x1876 | 0x1842 | 0x184A if d.low.contains("mi_03") => {
            let c = if matches!(d.pid, 0x183A | 0x187A | 0x1854 | 0x185E | 0x1862 | 0x185A | 0x1876 | 0x1842 | 0x184A) { 0x92 } else { 0xD2 };
            ask(d, &[0, c], 600, |r| { let b = if r.len() >= 3 && r[..2] == [0, c] { r[2] } else if r.len() >= 2 && r[0] == c { r[1] } else { return None }; let s = b & 0x7F; if s == 0 { Some(ASLEEP) } else { (s <= 21).then(|| full((s - 1) * 5, b & 0x80 != 0)) } }).map(|x| (x, Kind::Mouse))
        }
        0x1830 | 0x1872 if d.low.contains("mi_03") => rival(d), 0x1726 | 0x172B if d.low.contains("mi_00") => rival(d),
        _ => None,
    }
}
unsafe fn rival(d: &Hid) -> Option<(Said, Kind)> { ask(d, &[0, 0xAA, 1], 600, |r| { let (a, b) = if r.len() >= 4 && r[0] == 0 { (r[1], r[3]) } else if r.len() >= 3 { (r[0], r[2]) } else { return None }; if a > 100 { None } else if a == 0 && b == 0 { Some(ASLEEP) } else { Some(full(a, b != 0)) } }).map(|x| (x, Kind::Mouse)) }
unsafe fn corsair(d: &Hid) -> Option<(Said, Kind)> {
    if matches!(d.pid, 0x0A14 | 0x0A16 | 0x0A17 | 0x0A1A | 0x0A1D | 0x0A2B | 0x0A38 | 0x0A4F | 0x0A51 | 0x0A52 | 0x0A55 | 0x0A56 | 0x0A75 | 0x1B23 | 0x1B27 | 0x1B29 | 0x1B2A) {
        if (d.page, d.usage) != (0xFFC5, 1) { return None; }
        return ask(d, &[0xC9, 0x64], 700, |r| (r.len() >= 5 && r[0] == 0x64).then(|| match r[4] { 1 | 2 => full(r[2] & 0x7F, false), 4 | 5 => full(r[2] & 0x7F, true), _ => ASLEEP })).map(|x| (x, Kind::Ears));
    }
    let far = matches!(d.pid, 0x1BA6 | 0x1B81 | 0x1B7F | 0x1B66 | 0x1B65);
    if !far && !matches!(d.pid, 0x1B80 | 0x1B7E | 0x1B4C | 0x1B5E | 0x1B96 | 0x1B99 | 0x1BB5 | 0x1BD4 | 0x1BDB | 0x1BE3 | 0x1BF0 | 0x1BF4) || d.page != 0xFF42 || d.output < 64 || d.input < 64 { return None; }
    let l = Line::new(d, true)?;
    let get = |who: u8, what: u8| -> Option<u32> {
        let q: &[u8] = if d.output >= 65 { &[0, who, 2, what] } else { &[who, 2, what] };
        talk(&l, d, q, 300, |r| { let r = if r.len() >= 7 && r[0] == 0 && r[2] == 2 { &r[1..] } else if r.len() >= 6 && r[1] == 2 { r } else { return None }; (r[2] == 0).then(|| u32::from_le_bytes([r[3], r[4], r[5], 0])) })
    };
    let who: Vec<u8> = if far { let m = get(8, 0x36).unwrap_or(2); (1..=6).filter(|i| m >> i & 1 != 0).map(|i| 8 | i).collect() } else { vec![8] };
    for w in who { if let Some(b) = get(w, 0x0F).filter(|b| *b <= 1000) { return Some((full(((b + 5) / 10) as u8, matches!(get(w, 0x10), Some(1 | 3))), Kind::Mouse)); } }
    far.then_some((ASLEEP, Kind::Mouse))
}
unsafe fn hyperx(d: &Hid) -> Option<(Said, Kind)> {
    let pct = |q: &'static [u8], at: usize, n: usize| ask(d, q, 400, |r| (r.starts_with(&q[..n]) && r.get(at).is_some_and(|x| *x <= 100)).then(|| r[at]));
    let yes = |q: &'static [u8], at: usize| ask(d, q, 400, |r| (r.starts_with(q) && r.len() > at).then(|| r[at] == 1)).unwrap_or(false);
    if d.page < 0xFF00 { return None; }
    let x = match d.pid {
        0x05B7 | 0x0C9D if d.output == 62 => full(pct(&[0x66, 0x89], 4, 2)?, yes(&[0x66, 0x8A], 2)),
        0x06BE | 0x02CC => full(pct(&[0x0C, 2, 3, 1, 0, 6], 6, 2)?, false),
        0x0696 | 0x018B if (d.page, d.usage) == (0xFF90, 0x303) => full(pct(&[6, 0xFF, 0xBB, 2], 7, 4)?, yes(&[6, 0xFF, 0xBB, 3], 4)),
        0x098D => full(pct(&[0x21, 0xBB, 0x0B], 3, 3)?, false),
        0x08BE | 0x0AB5 | 0x0D97 | 0x0F98 if (d.page, d.usage) == (0xFF13, 0xFF00) => ask(d, &[0x50, 2], 400, |r| (r.len() > 3 && r[..2] == [0x51, 2] && r[2] <= 100).then(|| full(r[2], r[3] == 1)))?,
        _ => return None,
    };
    Some((x, Kind::Ears))
}
unsafe fn asus(d: &Hid) -> Option<(Said, Kind)> {
    let (end, id, by25) = match d.pid {
        0x1ACE | 0x1AD0 if d.low.contains("mi_02&col03") => ("mi_02", 3, 0),
        0x1A94 | 0x1A92 | 0x1B67 | 0x1B63 | 0x1C69 | 0x1B16 | 0x1C0C | 0x1D4C | 0x1A68 | 0x1A66 | 0x1A72 | 0x1A70 | 0x1B0C | 0x1B0A | 0x197F | 0x197D | 0x1A1A | 0x1A18 | 0x1979 | 0x1977 | 0x19F4 | 0x1A8D | 0x1AF5 | 0x1AF3 | 0x1C57 | 0x1C56 => ("mi_00", 0, 0),
        0x1960 | 0x195E | 0x1A59 | 0x1A57 | 0x18E5 | 0x18E3 | 0x1908 | 0x1906 | 0x1949 | 0x1947 => ("mi_00", 0, 1), 0x18A0 => ("mi_02", 0, 1), 0x18B4 => ("mi_01", 0, 2), 0x1CD3 | 0x1CD5 => ("mi_03", 0, 0),
        _ => ("", 0, 0),
    };
    if !end.is_empty() {
        if !d.low.contains(end) || d.page < 0xFF00 { return None; }
        return ask(d, &[id, 0x12, 7], 600, |r| (r.len() >= 11 && r[1..3] == [0x12, 7]).then(|| { let p = match by25 { 0 => r[5], 1 => r[5].saturating_mul(25), _ => r[7].saturating_mul(25) }; if p == 0 && r[10] == 0 { ASLEEP } else { full(p, r[10] > 0) } })).map(|x| (x, Kind::Mouse));
    }
    let (at, id, end) = match d.pid { 0x1ACE => (6, 2, "mi_02&col02"), 0x1A85 | 0x1A83 | 0x1B3F | 0x1CEF | 0x1C25 | 0x1C24 | 0x1AAE | 0x1B78 | 0x1A07 | 0x1A05 | 0x196B => (6, 0, "mi_01"), 0x193E | 0x193C | 0x1B04 => (11, 0, "mi_01"), _ => return None };
    if !d.low.contains(end) || d.page < 0xFF00 || d.output < 12 { return None; }
    ask(d, &[id, 0x12, 1], 600, |r| (r.len() >= 12 && r[1..3] == [0x12, 1]).then(|| if r[at] == 0 && r[9] != 1 { ASLEEP } else { full(r[at], r[9] == 1) })).map(|x| (x, Kind::Keys))
}
/// The maker behind Lamzu, Pulsar, ATK, VXE, Attack Shark and more
fn compx_said(r: &[u8]) -> Option<Said> {
    if r.len() < 16 || r[..2] != [8, 4] || r[2..5] != [0; 3] || r[6] > 100 || r[7] > 3 { return None; }
    if r.len() >= 17 && r[16] != 0x55u8.wrapping_sub(r[..16].iter().fold(0u8, |a, b| a.wrapping_add(*b))) { return None; }
    Some(if r[6] == 0 && r[7] == 0 { ASLEEP } else { full(r[6], matches!(r[7], 1 | 2)) })
}
fn aurora_said(r: &[u8]) -> Option<Said> {
    let (p, s) = if r.len() >= 9 && matches!(r[1], 0xA1 | 0xA2) && r[4] == 2 && r[6] == 0x83 { (r[8], r[7]) } else if r.len() >= 8 && matches!(r[0], 0xA1 | 0xA2) && r[3] == 2 && r[5] == 0x83 { (r[7], r[6]) } else { return None };
    if p > 100 || s > 3 { return None; }
    Some(if p == 0 && s == 0 { ASLEEP } else { full(p, matches!(s, 1 | 2)) })
}
unsafe fn compx(d: &Hid) -> Option<(Said, Kind)> {
    let n = d.name.to_lowercase();
    if ["headset", "audio", "microphone", "gamepad", "controller"].iter().any(|x| n.contains(x)) { return None; }
    let kind = if ["keyboard", "aula", "ajazz ak", "f75", "f87", "f99"].iter().any(|x| n.contains(x)) { Kind::Keys } else { Kind::Mouse };
    if d.vid == 0x258A { // Glorious
        if d.feature < 65 || !matches!(d.pid, 0x2022..=0x2025 | 0x2011..=0x2014) { return None; }
        let r = fetch(d, &[0, 0, 0, 2, 2, 0, 0x83], d.feature, 45)?;
        return if r[1] == 0xA4 { Some((ASLEEP, kind)) } else { (r[1] == 0xA1 && r[6] == 0x83).then(|| (full(r[8].max(1), d.pid < 0x2020), kind)) };
    }
    if d.page == 0xFF02 && d.output >= 17 { return ask(d, &[8, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x49], 450, compx_said).map(|x| (x, kind)); }
    if d.page == 0xFFFF && matches!(d.vid, 0x3554 | 0x36A7 | 0x373E | 0x37B0) && d.feature >= 65 { return fetch(d, &[0, 0, 0, 2, 2, 0, 0x83], d.feature, 60).and_then(|r| aurora_said(&r)).map(|x| (x, kind)); }
    None
}
/// A device that says it the way the standard has it
unsafe fn standard(d: &Hid) -> Option<(Said, Kind)> {
    if d.name.is_empty() || matches!(d.page, 0x0D | 0x84 | 0x85) || d.feature < 2 { return None; }
    let h = open(&d.path, 0, 0)?;
    let mut pre = 0isize;
    if HidD_GetPreparsedData(h.0, &mut pre) == 0 { return None; }
    let mut c: HIDP_CAPS = zeroed();
    HidP_GetCaps(pre, &mut c);
    let mut found = None;
    for (page, usage) in [(6u16, 0x20u16), (0x85, 0x64)] {
        let mut n = c.NumberFeatureValueCaps;
        if n == 0 || found.is_some() { continue; }
        let mut v = vec![zeroed::<HIDP_VALUE_CAPS>(); n as usize];
        if HidP_GetSpecificValueCaps(HidP_Feature, page, 0, usage, v.as_mut_ptr(), &mut n, pre) != HIDP_STATUS_SUCCESS || n == 0 { continue; }
        let mut r = vec![0u8; d.feature];
        r[0] = v[0].ReportID;
        let mut x = 0u32;
        if v[0].LogicalMax > 0 && HidD_GetFeature(h.0, r.as_mut_ptr() as *mut _, r.len() as u32) != 0 && HidP_GetUsageValue(HidP_Feature, page, v[0].LinkCollection, usage, &mut x, pre, r.as_ptr(), r.len() as u32) == HIDP_STATUS_SUCCESS && x <= v[0].LogicalMax as u32 { found = Some((x * 100 / v[0].LogicalMax as u32) as u8) }
    }
    HidD_FreePreparsedData(pre);
    found.map(|p| (full(p, false), match (d.page, d.usage) { (1, 2) => Kind::Mouse, (1, 6) => Kind::Keys, (1, 4 | 5) => Kind::Pad, (0x0B, _) => Kind::Ears, _ => kind_of(&d.name) }))
}

// ---------------------------------------------------------------- Bluetooth and Xbox
fn kind_of(n: &str) -> Kind {
    let n = n.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|x| n.contains(x));
    if has(&["mouse", "mx master", "mx anywhere"]) { Kind::Mouse } else if has(&["keyboard", "keys"]) { Kind::Keys } else if has(&["controller", "gamepad", "pad", "dualsense", "dualshock", "xbox"]) { Kind::Pad }
    else if has(&["phone", "galaxy s", "pixel 1", "pixel 9"]) && !has(&["headphone", "earphone"]) { Kind::Phone } else if has(&["ears", "head", "ear", "buds", "pods", "wh-", "wf-", "airpods"]) { Kind::Ears } else { Kind::Other }
}
const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
const JOINED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };
const CLASS: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x2bd67d8b_8beb_48d5_87e0_6cda3428040a), pid: 10 };
const CALLED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
unsafe fn prop(i: u32, k: &DEVPROPKEY) -> Vec<u8> {
    let (mut t, mut b, mut n) = (0u32, vec![0u8; 512], 512u32);
    if CM_Get_DevNode_PropertyW(i, k, &mut t, b.as_mut_ptr(), &mut n, 0) != 0 { return vec![]; }
    b.truncate(n as usize);
    b
}
/// The address in the name of a Bluetooth device: twelve digits
fn address(id: &str) -> Option<&str> { let b = id.as_bytes(); (0..b.len().saturating_sub(11)).find(|i| b[*i..i + 12].iter().all(u8::is_ascii_hexdigit) && (*i == 0 || matches!(b[i - 1], b'_' | b'&')) && b.get(i + 12).is_none_or(|c| matches!(c, b'_' | b'\\' | b'&'))).map(|i| &id[i..i + 12]) }
unsafe fn bluetooth(out: &mut Vec<Dev>) {
    let mut n = 0;
    if CM_Get_Device_ID_List_SizeW(&mut n, null(), CM_GETIDLIST_FILTER_PRESENT) != 0 { return; }
    let mut b = vec![0u16; n as usize + 64];
    if CM_Get_Device_ID_ListW(null(), b.as_mut_ptr(), b.len() as u32, CM_GETIDLIST_FILTER_PRESENT) != 0 { return; }
    let l: Vec<String> = String::from_utf16_lossy(&b).split('\0').filter(|x| x.len() > 4 && x[..3].eq_ignore_ascii_case("BTH")).map(|x| x.to_uppercase()).collect();
    let node = |id: &str| { let mut i = 0; (CM_Locate_DevNodeW(&mut i, wide(id).as_ptr(), 0) == 0).then_some(i) };
    let mut had: Vec<&str> = vec![];
    for id in &l {
        let Some(a) = address(id).filter(|a| !had.contains(a)) else { continue };
        let Some(p) = node(id).and_then(|i| prop(i, &BATTERY).first().copied()).filter(|p| *p <= 100) else { continue };
        let Some(top) = l.iter().find(|x| x.contains(&format!("DEV_{a}"))).and_then(|x| node(x)) else { continue };
        if prop(top, &JOINED).first() == Some(&0) { continue; } // from another day
        had.push(a);
        let t = prop(top, &CALLED);
        let name = String::from_utf16_lossy(&t.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>());
        let class = prop(top, &CLASS).try_into().map_or(0, u32::from_le_bytes);
        let kind = match (class >> 8 & 31, class >> 6 & 3, class >> 2 & 15) { (2, ..) => Kind::Phone, (4, ..) => Kind::Ears, (5, _, 1 | 2) => Kind::Pad, (5, 1, _) => Kind::Keys, (5, 2, _) => Kind::Mouse, _ => kind_of(&name) };
        if out.iter().any(|d| d.kind == kind && kind == Kind::Pad) { continue; } // it told us itself
        out.push(Dev { id: format!("bt{a}"), name: if name.is_empty() { "Bluetooth".into() } else { name }, kind, part: Some(p), plug: false, rests: false });
    }
}
unsafe fn xbox(out: &mut Vec<Dev>) {
    for i in 0..4 {
        let mut b: XINPUT_BATTERY_INFORMATION = zeroed();
        if XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) != 0 || !matches!(b.BatteryType, BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH) { continue; }
        out.push(Dev { id: format!("xbox{i}"), name: if i == 0 { "Controller".into() } else { format!("Controller {}", i + 1) }, kind: Kind::Pad, part: Some([5, 30, 65, 100][b.BatteryLevel.min(3) as usize]), plug: false, rests: false });
    }
}

unsafe fn read(seen: &mut Seen) -> Vec<Dev> {
    let (l, mut out, mut done): (_, Vec<Dev>, Vec<(u16, u16)>) = (all(), vec![], vec![]);
    logitech(&l, seen, &mut out);
    for d in &l {
        let at = (d.vid, d.pid);
        if done.contains(&at) || d.vid == 0x046D { continue; }
        let x = match d.vid {
            0x054C | 0x37D7 | 0x3537 | 0x2DC8 => pad(d).map(|x| (x, Kind::Pad)), 0x1532 => razer(d), 0x1038 => steel(d), 0x1B1C => corsair(d), 0x03F0 => hyperx(d), 0x0B05 => asus(d),
            0x3554 | 0x373B | 0x373E | 0x37B0 | 0x3710 | 0x36A7 | 0x248A | 0x352D | 0x25A7 | 0x3555 | 0x258A => compx(d),
            _ => standard(d),
        };
        let Some(((part, plug), kind)) = x else { continue };
        done.push(at);
        let plain = d.name.is_empty() || d.name.eq_ignore_ascii_case("wireless controller") || d.name.to_lowercase().contains("receiver") || d.name.to_lowercase().contains("dongle");
        let name = if kind == Kind::Pad && matches!(d.vid, 0x054C | 0x37D7 | 0x3537 | 0x2DC8) && (plain || d.vid == 0x054C) { pad_name(d).to_string() } else if !plain { d.name.clone() } else { match kind { Kind::Keys => "Keyboard", Kind::Ears => "Headset", _ => "Mouse" }.into() };
        out.push(Dev { id: format!("{:04x}{:04x}", d.vid, d.pid), name, kind, part, plug, rests: false });
    }
    xbox(&mut out);
    bluetooth(&mut out);
    for d in &mut out { match d.part { Some(p) => { seen.parts.insert(d.id.clone(), p); } None => (d.part, d.rests) = (seen.parts.get(&d.id).copied(), true) } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        assert_eq!((sony_said(0x08), sony_said(0x15), sony_said(0x2A)), (full(85, false), full(55, true), full(100, true)));
        assert_eq!((four_said(0x05), four_said(0x1B)), (full(55, false), full(110, true)));
        assert_eq!((volts(4200), volts(3811), volts(3400), volts(100), volts(3835)), (Some(100), Some(50), Some(0), None, Some(55)));
        let mut r = vec![8u8, 4, 0, 0, 0, 0, 77, 1, 0x0F, 0xA0, 0, 0, 0, 0, 0, 0];
        r.push(0x55u8.wrapping_sub(r.iter().fold(0u8, |a, b| a.wrapping_add(*b))));
        assert_eq!(compx_said(&r), Some(full(77, true)));
        r[16] ^= 1;
        assert_eq!(compx_said(&r), None);
        assert_eq!(aurora_said(&[0, 0xA1, 0, 2, 2, 0, 0x83, 0, 64]), Some(full(64, false)));
        let mut f = [0u8; 32]; f[..4].copy_from_slice(&[0, 0x5A, 0xA5, 1]); (f[6], f[12]) = (130, 0x13);
        assert_eq!(flydigi_said(&f, 0x2401), Some(full(60, true)));
        assert!(answers(&[0x10, 1, 6, 0x1A], &[0x11, 1, 6, 0x1A, 88]) && !answers(&[0x10, 1, 6, 0x1A], &[0x11, 2, 6, 0x1A, 88]) && answers(&[0x10, 1, 0, 0x0A], &[0x10, 1, 0x8F, 0, 0x0A, 1, 0]));
    }
    #[test]
    fn names() {
        assert_eq!(address("BTHENUM\\DEV_AABBCCDDEEFF\\8&1"), Some("AABBCCDDEEFF"));
        assert_eq!(address("BTHENUM\\{0000111E-0000-1000-8000-00805F9B34FB}_VID&00010000_PID&0000\\8&1F&0&AABBCCDDEE01_C00000000"), Some("AABBCCDDEE01"));
        assert_eq!((kind_of("My Headphones"), kind_of("iPhone"), kind_of("DualSense"), kind_of("MX Master 3"), kind_of("Galaxy Buds")), (Kind::Ears, Kind::Phone, Kind::Pad, Kind::Mouse, Kind::Ears));
        let l = paper("Mouse|mouse|40|0\nPad|pad|20|1\nKeys|keyboard||0|1");
        assert_eq!((l.len(), lowest(&l).unwrap().name.as_str(), l[2].part, l[2].rests), (3, "Mouse", None, true));
    }
    #[test]
    #[ignore]
    fn logi_raw() { unsafe {
        let l = all();
        for d in l.iter().filter(|d| d.vid == 0x046D && d.page == 0xFF00 && d.usage == 1) {
            let long = l.iter().find(|x| x.vid == d.vid && x.page == 0xFF00 && x.usage == 2);
            println!("RAW long {} same piece {:?}", long.is_some(), long.map(|x| piece(&x.low) == piece(&d.low)));
            let Some(line) = Line::new(d, true) else { println!("RAW no line {}", GetLastError()); continue };
            let q = Logi { line, long: long.and_then(|x| Line::new(x, true)), d };
            for s in [0xFFu8, 1, 2] { println!("RAW {s} write {} ", q.line.write(&[0x10, s, 0, ID, 0x10, 4, 0])); let mut b = [0u8; 64]; for _ in 0..12 { for x in std::iter::once(&q.line).chain(&q.long) { if let Some(n) = x.read(&mut b, 30) { println!("RAW   {:02x?}", &b[..n]) } } } }
        }
    } }
    /// By hand: what is connected here. It only asks
    #[test]
    #[ignore]
    fn real() {
        let mut s = Seen::default();
        LONG.store(std::env::var("DK_LONG").is_ok(), Relaxed);
        for i in 0..2 { let t = Instant::now(); let l = unsafe { read(&mut s) }; println!("ROUND {i} {} ms", t.elapsed().as_millis()); for d in l { println!("  {:?} {} {:?} plug {} rests {}", d.kind, d.name, d.part, d.plug, d.rests) } }
        for d in unsafe { all() } { if matches!(d.vid, 0x046D | 0x37D7 | 0x054C) { println!("  {:04x}:{:04x} {:04x}/{:x} in {} out {} feat {} {}", d.vid, d.pid, d.page, d.usage, d.input, d.output, d.feature, d.name) } }
    }
}
