//! What the notch keeps for you: files on its shelf, the last texts you copied, a timer.
//! The shelf remembers only where a file is: dragging out makes a copy, the file itself never moves. Copied texts live in memory only.
use crate::{gfx::{wide, Com, Ptr}, vc};
use std::{path::{Path, PathBuf}, ptr::null_mut, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{Foundation::{HWND, POINT}, System::{DataExchange::*, Memory::*}, UI::Shell::{DragQueryFileW, ILCreateFromPathW, ILFree, SHCreateShellItemArrayFromIDLists}}};

// ---------------------------------------------------------------- shelf
static FILES: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
const MOST: usize = 40;
fn home(dir: &Path) -> PathBuf { dir.join("shelf.txt") }
fn save(dir: &Path, l: &[PathBuf]) { let _ = std::fs::write(home(dir), l.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n")); }
pub fn load(dir: &Path) { *FILES.lock().unwrap() = std::fs::read_to_string(home(dir)).unwrap_or_default().lines().filter(|x| !x.is_empty()).map(PathBuf::from).collect(); look() }
/// Those that are still there. A drive that sleeps keeps its files on the list
pub fn files() -> Vec<PathBuf> {
    look();
    let there = THERE.lock().unwrap();
    FILES.lock().unwrap().iter().filter(|p| there.contains(p)).cloned().collect()
}
static THERE: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
/// Is each of them there? A PC or a drive that is off answers only after seconds: asked elsewhere, one round at a time, and those of other PCs last
fn look() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    if LAST.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(2)) || BUSY.swap(true, Relaxed) { return; }
    std::thread::spawn(|| {
        let mut l = FILES.lock().unwrap().clone();
        l.sort_by_key(|p| p.to_string_lossy().starts_with(r"\\"));
        for p in l {
            let is = p.exists();
            let mut t = THERE.lock().unwrap();
            if !is { t.retain(|x| *x != p) } else if !t.contains(&p) { t.push(p) }
        }
        *LAST.lock().unwrap() = Some(Instant::now());
        BUSY.store(false, Relaxed)
    });
}
/// How many of them are new
pub fn add(dir: &Path, l: Vec<PathBuf>) -> usize {
    let l: Vec<PathBuf> = l.into_iter().filter(|p| p.exists()).collect();
    { let mut t = THERE.lock().unwrap(); for p in &l { if !t.contains(p) { t.push(p.clone()) } } }
    let mut f = FILES.lock().unwrap();
    let mut n = 0;
    for p in l { if !f.contains(&p) { f.insert(0, p); n += 1 } }
    f.truncate(MOST);
    save(dir, &f);
    n
}
pub fn remove(dir: &Path, p: &Path) { let mut f = FILES.lock().unwrap(); f.retain(|x| x != p); save(dir, &f) }
pub fn clear(dir: &Path) { let mut f = FILES.lock().unwrap(); f.clear(); save(dir, &f) }

// ---------------------------------------------------------------- pictures of files and programs
fn pics() -> PathBuf { crate::tune::test().unwrap_or_else(std::env::temp_dir).join("Duskayde-pictures") }
/// Where the picture of a file waits; another one when the file has changed
pub fn pic_of(p: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (p, std::fs::metadata(p).and_then(|m| m.modified()).ok()).hash(&mut h);
    pics().join(format!("{:016x}.png", h.finish()))
}
/// Makes the ones that are missing, on a thread of its own; then the window hears message m
pub fn make_pics(h: HWND, m: u32, l: Vec<PathBuf>) {
    let h = h as isize;
    std::thread::spawn(move || unsafe {
        let l: Vec<PathBuf> = l.into_iter().filter(|p| !pic_of(p).exists()).collect();
        if l.is_empty() { return; }
        crate::gfx::co_start();
        let _ = std::fs::create_dir_all(pics());
        for p in l { crate::shell::save_thumb(&p, &pic_of(&p)); }
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(h as HWND, m, 0, 0);
    });
}

// ---------------------------------------------------------------- dragging
#[repr(C)] struct Format { cf: u16, dev: Ptr, aspect: u32, index: i32, med: u32 }
#[repr(C)] struct Medium { med: u32, data: Ptr, owner: Ptr }
const HDROP: Format = Format { cf: 15, dev: null_mut(), aspect: 1, index: -1, med: 1 };
#[link(name = "windows.0.52.0")]
extern "system" {
    fn OleInitialize(r: Ptr) -> i32;
    fn RegisterDragDrop(h: HWND, t: *const Target) -> i32;
    fn RevokeDragDrop(h: HWND) -> i32;
    fn ReleaseStgMedium(m: *mut Medium);
    fn SHDoDragDrop(h: HWND, data: Ptr, source: Ptr, allowed: u32, did: *mut u32) -> i32;
}
const DATAOBJECT: GUID = GUID::from_u128(0x0000010e_0000_0000_c000_000000000046);
const BHID_DATA: GUID = GUID::from_u128(0xb8c0bd9f_ed24_455c_83e6_d5390c4fe8c4);
/// Files as Explorer hands them over
unsafe fn data_of(l: &[PathBuf]) -> Option<Com> {
    let ids: Vec<_> = l.iter().map(|p| ILCreateFromPathW(wide(&p.to_string_lossy()).as_ptr())).filter(|x| !x.is_null()).collect();
    let mut a: Ptr = null_mut();
    if !ids.is_empty() { SHCreateShellItemArrayFromIDLists(ids.len() as u32, ids.as_ptr() as *const *const _, &mut a as *mut Ptr as *mut _); }
    for i in ids { ILFree(i) }
    if a.is_null() { return None; }
    let (a, mut d) = (Com(a), null_mut());
    (vc!(a.0, 3, (Ptr, *const GUID, *const GUID, *mut Ptr) -> i32; null_mut(), &BHID_DATA, &DATAOBJECT, &mut d) >= 0 && !d.is_null()).then(|| Com(d))
}
/// The files in what is being dragged
unsafe fn files_in(d: Ptr) -> Vec<PathBuf> {
    let mut m = Medium { med: 0, data: null_mut(), owner: null_mut() };
    if vc!(d, 3, (*const Format, *mut Medium) -> i32; &HDROP, &mut m) < 0 { return vec![]; }
    let h = m.data as _;
    let v = (0..DragQueryFileW(h, u32::MAX, null_mut(), 0)).map(|i| {
        let mut b = vec![0u16; DragQueryFileW(h, i, null_mut(), 0) as usize + 1];
        let n = DragQueryFileW(h, i, b.as_mut_ptr(), b.len() as u32) as usize;
        String::from_utf16_lossy(&b[..n]).into()
    }).collect();
    ReleaseStgMedium(&mut m);
    v
}
/// Until you let go. Only a copy or a link: the file stays where it is
pub unsafe fn drag(h: HWND, l: &[PathBuf]) {
    if let Some(d) = crate::tune::test() { let _ = std::fs::write(d.join("drag.txt"), l.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n")); return; }
    if let Some(d) = data_of(l) { let mut did = 0; SHDoDragDrop(h, d.0, null_mut(), 1 | 4, &mut did); }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Over { Come, Go }
#[repr(C)] struct Vt {
    qi: unsafe extern "system" fn(Ptr, *const GUID, *mut Ptr) -> i32, add: unsafe extern "system" fn(Ptr) -> u32, rel: unsafe extern "system" fn(Ptr) -> u32,
    enter: unsafe extern "system" fn(Ptr, Ptr, u32, POINT, *mut u32) -> i32, over: unsafe extern "system" fn(Ptr, u32, POINT, *mut u32) -> i32,
    leave: unsafe extern "system" fn(Ptr) -> i32, drop: unsafe extern "system" fn(Ptr, Ptr, u32, POINT, *mut u32) -> i32,
}
/// menu = the start menu, otherwise the notch
#[repr(C)] struct Target { vt: &'static Vt, menu: bool }
static VT: Vt = Vt { qi, add: one, rel: one, enter, over, leave, drop: dropped };
static TARGET: Target = Target { vt: &VT, menu: false };
static MENU: Target = Target { vt: &VT, menu: true };
unsafe fn dragged(t: Ptr, o: Over) -> bool { !crate::P.is_null() && if (*(t as *const Target)).menu { (*crate::P).start_drag(o) } else { (*crate::P).notch_drag(o) } }
static TAKES: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn qi(t: Ptr, i: *const GUID, o: *mut Ptr) -> i32 {
    let i = (*i).data1;
    if i == 0 || i == 0x122 { *o = t; 0 } else { *o = null_mut(); 0x80004002u32 as i32 }
}
unsafe extern "system" fn one(_: Ptr) -> u32 { 1 }
unsafe fn effect(e: *mut u32) { *e = if TAKES.load(Relaxed) { if *e & 1 != 0 { 1 } else { *e & 4 } } else { 0 } }
unsafe extern "system" fn enter(t: Ptr, d: Ptr, _: u32, _: POINT, e: *mut u32) -> i32 {
    let ok = vc!(d, 5, (*const Format) -> i32; &HDROP) == 0 && dragged(t, Over::Come);
    TAKES.store(ok, Relaxed);
    effect(e);
    0
}
unsafe extern "system" fn over(_: Ptr, _: u32, _: POINT, e: *mut u32) -> i32 { effect(e); 0 }
unsafe extern "system" fn leave(t: Ptr) -> i32 { dragged(t, Over::Go); 0 }
unsafe extern "system" fn dropped(t: Ptr, d: Ptr, _: u32, _: POINT, e: *mut u32) -> i32 {
    effect(e);
    if TAKES.load(Relaxed) && !crate::P.is_null() { let l = files_in(d); if (*(t as *const Target)).menu { (*crate::P).start_files(l) } else { (*crate::P).notch_files(l) } }
    0
}
pub unsafe fn takes(h: HWND, on: bool, menu: bool) { if on { OleInitialize(null_mut()); RegisterDragDrop(h, if menu { &MENU } else { &TARGET }); } else { RevokeDragDrop(h); } }

// ---------------------------------------------------------------- copied
static CLIPS: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn clips() -> Vec<String> { CLIPS.lock().unwrap().clone() }
pub fn clip_add(t: String) {
    if t.trim().is_empty() || t.len() > 400_000 { return; }
    let mut c = CLIPS.lock().unwrap();
    c.retain(|x| *x != t);
    c.insert(0, t);
    c.truncate(MOST);
}
pub fn clip_remove(i: usize) { let mut c = CLIPS.lock().unwrap(); if i < c.len() { c.remove(i); } }
pub fn clip_clear() { CLIPS.lock().unwrap().clear() }
unsafe fn format(n: &str) -> u32 { RegisterClipboardFormatW(wide(n).as_ptr()) }
/// The text in Windows' clipboard. What a password program marks as private is left alone
unsafe fn read_clip() -> Option<String> {
    if IsClipboardFormatAvailable(13) == 0 { return None; }
    for n in ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"] { if IsClipboardFormatAvailable(format(n)) != 0 { return None; } }
    if !(0..10).any(|_| OpenClipboard(null_mut()) != 0 || { std::thread::sleep(Duration::from_millis(25)); false }) { return None; }
    let get = |f: u32| -> Option<Vec<u8>> {
        let m = GetClipboardData(f);
        if m.is_null() { return None; }
        let p = GlobalLock(m) as *const u8;
        if p.is_null() { return None; }
        let v = std::slice::from_raw_parts(p, GlobalSize(m).min(1_000_000)).to_vec();
        GlobalUnlock(m);
        Some(v)
    };
    let may = format("CanIncludeInClipboardHistory");
    let no = IsClipboardFormatAvailable(may) != 0 && get(may).is_some_and(|v| v.len() >= 4 && v[..4] == [0; 4]);
    let t = if no { None } else { get(13) };
    CloseClipboard();
    let u: Vec<u16> = t?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&u))
}
/// Something was copied: read a moment later, away from the window, so nobody waits for the program that copied
pub fn copied() { std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(80)); if let Some(t) = unsafe { read_clip() } { clip_add(t) } }); }
/// Back into the clipboard
pub unsafe fn copy(h: HWND, t: &str) -> bool {
    if let Some(d) = crate::tune::test() { return std::fs::write(d.join("clip-out.txt"), t).is_ok(); }
    (0..6).any(|_| crate::shell::copy(h, t) || { std::thread::sleep(Duration::from_millis(15)); false })
}
/// One line of it
pub fn short(t: &str) -> String { t.split_whitespace().take(60).collect::<Vec<_>>().join(" ").chars().take(160).collect() }

// ---------------------------------------------------------------- timer
#[derive(Clone, Copy)]
pub struct Timer { pub total: f64, left: f64, end: Option<Instant>, rang: Option<Instant> } // seconds; end: it runs
pub static TIMER: Mutex<Timer> = Mutex::new(Timer { total: 600.0, left: 600.0, end: None, rang: None });
pub const RINGS: f64 = 12.0; // seconds
impl Timer {
    pub fn left(&self) -> f64 { self.end.map_or(self.left, |e| e.saturating_duration_since(Instant::now()).as_secs_f64()) }
    pub fn runs(&self) -> bool { self.end.is_some() }
    pub fn begun(&self) -> bool { self.runs() || self.left < self.total }
    pub fn rings(&self) -> bool { self.rang.is_some_and(|t| t.elapsed().as_secs_f64() < RINGS) }
    pub fn set(&mut self, min: f64) { let t = min.clamp(1.0, 600.0) * 60.0; *self = Timer { total: t, left: t, end: None, rang: None } }
    pub fn toggle(&mut self) {
        self.rang = None;
        if self.runs() { (self.left, self.end) = (self.left(), None) } else { self.end = Some(Instant::now() + Duration::from_secs_f64(self.left)) }
    }
    pub fn back(&mut self) { (self.left, self.end, self.rang) = (self.total, None, None) }
    pub fn hush(&mut self) { self.rang = None }
    /// A minute more or less, also while it runs
    pub fn more(&mut self, min: f64) {
        if !self.begun() { return self.set(self.total / 60.0 + min); }
        let l = (self.left() + min * 60.0).clamp(1.0, 36000.0);
        self.total = self.total.max(l);
        self.left = l;
        if self.runs() { self.end = Some(Instant::now() + Duration::from_secs_f64(l)) }
    }
    /// The time has just run out
    pub fn check(&mut self) -> bool {
        if !self.end.is_some_and(|e| Instant::now() >= e) { return false; }
        (self.left, self.end, self.rang) = (self.total, None, Some(Instant::now()));
        true
    }
}
/// Rounds of work and rest: 0 = only a timer, 1 = work, 2 = rest; and which of the four
static ROUND: Mutex<(u8, u32)> = Mutex::new((0, 1));
pub fn round() -> (u8, u32) { *ROUND.lock().unwrap() }
pub fn plain() { *ROUND.lock().unwrap() = (0, 1) }
/// Begins one now
pub fn round_go(what: u8, min: f64) { let mut r = ROUND.lock().unwrap(); if r.0 == 0 { r.1 = 1 } r.0 = what; let mut t = TIMER.lock().unwrap(); t.set(min); t.toggle() }
/// One is over: the next begins by itself. After the fourth a long rest, then it stops
pub fn round_next(work: f64, rest: f64) {
    let mut r = ROUND.lock().unwrap();
    let (next, min, go) = match *r { (0, _) => return, (1, 4) => ((2, 4), rest.max(15.0), true), (1, n) => ((2, n), rest, true), (_, 4) => ((1, 1), work, false), (_, n) => ((1, n + 1), work, true) };
    *r = next;
    let mut t = TIMER.lock().unwrap();
    t.set(min);
    if go { t.toggle() }
    t.rang = Some(Instant::now());
}
/// What the bell means
pub fn rang() -> &'static str { match (round().0, timer().runs()) { (2, _) => "Take a break", (1, true) => "Back to work", _ => "Time is up" } }
pub fn timer() -> Timer { *TIMER.lock().unwrap() }
/// Full seconds, the last one as 0:01
pub fn face(s: f64) -> String { let s = s.max(0.0).ceil() as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drags_and_keeps() {
        let d = std::env::temp_dir().join(format!("nd-pocket-{}", std::process::id()));
        std::fs::create_dir_all(d.join("b")).unwrap();
        let l = vec![d.join("one.txt"), d.join("b").join("اثنين.txt")];
        for p in &l { std::fs::write(p, "x").unwrap() }
        unsafe { OleInitialize(null_mut()); let o = data_of(&l).expect("data"); assert_eq!(vc!(o.0, 5, (*const Format) -> i32; &HDROP), 0); let mut g = files_in(o.0); g.sort(); let mut w = l.clone(); w.sort(); assert_eq!(g.len(), 2); assert_eq!(g, w); }
        assert_eq!((add(&d, l.clone()), add(&d, l.clone()), files().len()), (2, 0, 2));
        std::fs::remove_file(&l[0]).unwrap();
        load(&d);
        for _ in 0..40 { if files().len() == 1 { break } std::thread::sleep(Duration::from_millis(100)) } // seen from elsewhere, every two seconds
        assert_eq!(files(), [l[1].clone()]);
        remove(&d, &l[1]);
        assert!(files().is_empty() && l[1].exists()); // only off the shelf
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn copied_once() {
        for t in ["a", "b", "  ", "a"] { clip_add(t.into()) }
        assert_eq!(clips(), ["a", "b"]);
        assert_eq!(short(" x\r\n  y\t z "), "x y z");
    }
    #[test]
    fn rounds() {
        round_go(1, 25.0);
        let mut l = vec![];
        for _ in 0..8 { round_next(25.0, 5.0); let t = timer(); l.push((round(), (t.total / 60.0) as i32, t.runs(), t.rings())) }
        assert_eq!((l[0], l[1], l[6], l[7]), (((2, 1), 5, true, true), ((1, 2), 25, true, true), ((2, 4), 15, true, true), ((1, 1), 25, false, true)));
        plain();
        round_next(25.0, 5.0);
        assert_eq!(round(), (0, 1));
    }
    #[test]
    fn counts_down() {
        let mut t = Timer { total: 60.0, left: 60.0, end: None, rang: None };
        t.set(5.0); t.more(1.0);
        assert_eq!((t.total, t.begun(), face(t.left())), (360.0, false, "6:00".into()));
        t.toggle();
        assert!(t.runs() && t.begun() && !t.check());
        t.end = Some(Instant::now());
        assert!(t.check() && t.rings() && !t.runs() && !t.check() && t.left() == 360.0);
        t.hush();
        assert!(!t.rings());
        assert_eq!((face(3661.0), face(0.2)), ("1:01:01".into(), "0:01".into()));
    }
}
