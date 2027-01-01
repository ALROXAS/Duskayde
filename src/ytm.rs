//! Repeat and shuffle of YouTube Music. A browser tells Windows nothing about these two, so the notch presses the page's own
//! buttons, the way a screen reader does (UI Automation). Only looked for while something without such buttons plays and a window
//! with YouTube Music in its name is open. Once found they are held, and work with the page behind others or the browser minimised.
use crate::{bar::{CLSID_UIA, IID_UIA}, gfx::{wide, Com, Ptr}, media::Do, vc};
use std::{ptr::null_mut, sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{channel, Sender}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{Foundation::{BOOL, SysAllocString, SysFreeString, SysStringLen, HWND, LPARAM}, UI::WindowsAndMessaging::*}};

const INVOKE: GUID = GUID::from_u128(0xfb377fbe_8ea6_46d5_9c73_6499642d3059);
const SCROLL: GUID = GUID::from_u128(0xb488300f_d015_4f19_9c29_bb595e3645ef);
const EXPAND: GUID = GUID::from_u128(0x619be086_1f4e_4ee4_bafa_210128738730);
const TOGGLE: GUID = GUID::from_u128(0x94cf8058_9b8d_4ab9_8bfd_4cd0a33c8c70);
/// REPEAT + SHUFFLE in the settings. Off = no browser is asked anything
pub static ON: AtomicBool = AtomicBool::new(false);
enum Job { See(String), Press(String, Do) }
static LINE: Mutex<Option<Sender<Job>>> = Mutex::new(None);
/// The song on the page, its repeat and shuffle, as in media::Song
static HAS: Mutex<Option<(String, i32, bool)>> = Mutex::new(None);
/// When it was last the same song: the page takes a moment for the name of the next one, the buttons stay that long
static FIT: Mutex<Option<Instant>> = Mutex::new(None);

fn send(j: Job) {
    let mut l = LINE.lock().unwrap();
    let tx = l.get_or_insert_with(|| { let (tx, rx) = channel(); std::thread::spawn(move || unsafe { run(rx) }); tx });
    let _ = tx.send(j);
}
/// Does the page of YouTube Music play this song? Then its repeat and shuffle. The answer is the one of the last look, a new one begins
pub fn has(title: &str) -> Option<(i32, bool)> {
    if !ON.load(Relaxed) { return None; }
    send(Job::See(title.into()));
    let l = HAS.lock().unwrap();
    let (x, mut fit) = (l.as_ref()?, FIT.lock().unwrap());
    if same(&x.0, title) { *fit = Some(Instant::now()) }
    fit.is_some_and(|t| t.elapsed().as_millis() < 3500).then_some((x.1, x.2))
}
/// Is it the song on the page of YouTube Music, by its name? Exact, without the moment of patience above
pub fn plays(title: &str) -> bool {
    if !ON.load(Relaxed) { return false; }
    send(Job::See(title.into()));
    HAS.lock().unwrap().as_ref().is_some_and(|x| same(&x.0, title))
}
/// false: it is not that page that plays. What became of it comes with media::tell
pub fn press(title: &str, d: Do) -> bool {
    let ok = ON.load(Relaxed) && HAS.lock().unwrap().is_some();
    if ok { send(Job::Press(title.into(), d)) }
    ok
}
/// Letters and numbers only: pages put marks for the direction and other blanks into names
fn bare(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect() }
fn same(a: &str, b: &str) -> bool { let (x, y) = (bare(a), bare(b)); if x.is_empty() || y.is_empty() { return a.trim() == b.trim() && !a.trim().is_empty(); } x == y }

/// Its name says which kind is on. In a language we do not know: a page begins with off, and every press goes on to the next
fn kind(name: &str, known: &mut Vec<String>) -> i32 {
    let n = name.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|x| n.contains(x));
    if has(&["repeat off", "repeat disabled", "إيقاف التكرار", "تكرار الفيديو غير مفع"]) { return 0; }
    if has(&["repeat all", "تكرار الكل"]) { return 2; }
    if has(&["repeat one", "أغنية واحدة"]) { return 1; }
    let i = known.iter().position(|x| *x == n).unwrap_or_else(|| { if known.len() > 2 { known.clear() } known.push(n); known.len() - 1 });
    [0, 2, 1][i]
}

/// Google shows one of two players, some people get this one, some that. The boxes around the parts are held: what is inside changes with every song
/// more: in a narrow window the old player puts both behind this button; then the boxes are there only while it is open
struct Page { new: bool, again: Option<Com>, mixed: Option<Com>, title: Com, more: Option<Com>, all: Option<Com>, win: HWND }
const OLD: [&str; 2] = ["repeat style-scope ytmusic-player-bar", "shuffle style-scope ytmusic-player-bar"];
impl Page {
    unsafe fn song(&self, uia: &Com) -> String { if self.new { part(uia, &self.title, Is(50020)).map_or(String::new(), |t| name(&t)) } else { name(&self.title) } }
    /// Repeat (true) or shuffle. The new player: one box with five buttons, shuffle first and repeat last
    unsafe fn button(&self, uia: &Com, again: bool) -> Option<Com> {
        if !self.new { return part(uia, if again { &self.again } else { &self.mixed }.as_ref()?, Is(50000)); }
        let (l, mut n) = (parts(uia, self.again.as_ref()?, Is(50000))?, 0);
        vc!(l.0, 3, (*mut i32) -> i32; &mut n);
        let mut e = null_mut();
        (n >= 4 && vc!(l.0, 4, (i32, *mut Ptr) -> i32; if again { n - 1 } else { 0 }, &mut e) >= 0 && !e.is_null()).then(|| Com(e))
    }
    /// Still on the page, whatever it says: between two songs and in an advert the name can be empty
    unsafe fn alive(&self) -> bool { let mut k = 0i32; vc!(self.title.0, 21, (*mut i32) -> i32; &mut k) >= 0 }
    /// The page may have built its bar anew, after an advert or in a window that is now wider or narrower
    unsafe fn again(&mut self, uia: &Com) {
        if self.new || self.button(uia, true).is_some() { return; }
        let Some(all) = &self.all else { return };
        let (a, m) = (part(uia, all, Has(OLD[0])), part(uia, all, Has(OLD[1])));
        if a.is_none() { if let Some(b) = part(uia, all, Has("expand-button")).and_then(|b| part(uia, &b, Is(50000))) { self.more = Some(b) } }
        (self.again, self.mixed) = (a, m);
    }
    /// They are behind the button for more
    unsafe fn hidden(&self, uia: &Com) -> bool { self.more.is_some() && self.button(uia, true).is_none() }
    /// Opens that button. It stays open: so both can be pressed also when the page is behind others
    unsafe fn unhide(&mut self, uia: &Com) -> bool {
        // a button that opens something: it is not pressed but unfolded
        if !self.more.as_ref().and_then(|m| pattern(m, 10005, &EXPAND)).is_some_and(|p| vc!(p.0, 3, () -> i32;) >= 0) { return false; }
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(80));
            let Some(all) = &self.all else { return false };
            (self.again, self.mixed) = (part(uia, all, Has(OLD[0])), part(uia, all, Has(OLD[1])));
            if self.button(uia, true).is_some() { return true; }
        }
        false
    }
    /// Repeat and shuffle now; None = they can not be pressed (an ad runs) or the page is gone
    unsafe fn now(&self, uia: &Com, known: &mut Vec<String>) -> Option<(i32, bool)> {
        let b = self.button(uia, true)?;
        let n = name(&b);
        (works(&b) && !n.is_empty()).then(|| (kind(&n, known), self.button(uia, false).and_then(|m| toggled(&m)).unwrap_or(false)))
    }
}
unsafe fn works(e: &Com) -> bool { let mut b = 0i32; vc!(e.0, 28, (*mut i32) -> i32; &mut b) >= 0 && b != 0 }
unsafe fn pattern(e: &Com, id: i32, iid: &GUID) -> Option<Com> { let mut p = null_mut(); (vc!(e.0, 14, (i32, *const GUID, *mut Ptr) -> i32; id, iid, &mut p) >= 0 && !p.is_null()).then(|| Com(p)) }
/// A page behind another tab tells what changed only with the next thing done to it: this one does nothing you could see (it brings the button into view, where it is anyway)
unsafe fn nudge(e: &Com) { if let Some(p) = pattern(e, 10017, &SCROLL) { vc!(p.0, 3, () -> i32;); } }
/// On or off, if it is a button that stays in
unsafe fn toggled(e: &Com) -> Option<bool> { let (p, mut v) = (pattern(e, 10015, &TOGGLE)?, 0i32); (vc!(p.0, 4, (*mut i32) -> i32; &mut v) >= 0).then_some(v == 1) }
unsafe fn name(e: &Com) -> String {
    let mut s: *mut u16 = null_mut();
    if vc!(e.0, 23, (*mut *mut u16) -> i32; &mut s) < 0 || s.is_null() { return String::new(); }
    let t = String::from_utf16_lossy(std::slice::from_raw_parts(s, SysStringLen(s) as usize));
    SysFreeString(s);
    t
}
unsafe fn invoke(e: &Com) -> bool {
    works(e) && pattern(e, 10000, &INVOKE).or_else(|| pattern(e, 10015, &TOGGLE)).is_some_and(|p| vc!(p.0, 3, () -> i32;) >= 0)
}
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    let (mut c, mut t) = ([0u16; 40], [0u16; 300]);
    let n = GetClassNameW(h, c.as_mut_ptr(), 40);
    if IsWindowVisible(h) != 0 && String::from_utf16_lossy(&c[..n.max(0) as usize]).starts_with("Chrome_WidgetWin") {
        let n = GetWindowTextW(h, t.as_mut_ptr(), 300);
        if String::from_utf16_lossy(&t[..n.max(0) as usize]).contains("YouTube Music") { (*(l as *mut Vec<HWND>)).push(h) }
    }
    1
}
/// Something on the page: its class has these words, or it is of this kind (50000 a button, 50020 a text)
enum What<'a> { Has(&'a str), Is(i32) }
use What::*;
unsafe fn part(uia: &Com, e: &Com, what: What) -> Option<Com> { search(uia, e, what, 5) }
unsafe fn parts(uia: &Com, e: &Com, what: What) -> Option<Com> { search(uia, e, what, 6) }
unsafe fn search(uia: &Com, e: &Com, what: What, how: usize) -> Option<Com> {
    #[repr(C)] struct Variant { kind: u64, v: usize, more: u64 }
    let (mut c, mut f) = (null_mut(), null_mut());
    let ok = match what { Has(w) => {
        let b = SysAllocString(wide(w).as_ptr());
        let v = Variant { kind: 8, v: b as usize, more: 0 };
        let r = vc!(uia.0, 24, (i32, *const Variant, i32, *mut Ptr) -> i32; 30012, &v, 2, &mut c);
        SysFreeString(b);
        r
    } Is(k) => {
        let v = Variant { kind: 3, v: k as usize, more: 0 };
        vc!(uia.0, 23, (i32, *const Variant, *mut Ptr) -> i32; 30003, &v, &mut c)
    } };
    if ok < 0 || c.is_null() { return None; }
    let c = Com(c);
    (vc!(e.0, how, (i32, Ptr, *mut Ptr) -> i32; 4, c.0, &mut f) >= 0 && !f.is_null()).then(|| Com(f))
}
/// What holds both this button and the part with that class: belongs to the page, so it is there also when the page is behind others
unsafe fn above(uia: &Com, b: &Com, class: &str) -> Option<Com> {
    let (mut w, mut e) = (null_mut(), null_mut());
    if vc!(uia.0, 14, (*mut Ptr) -> i32; &mut w) < 0 || w.is_null() { return None; }
    let w = Com(w);
    if vc!(w.0, 3, (Ptr, *mut Ptr) -> i32; b.0, &mut e) < 0 || e.is_null() { return None; }
    let mut e = Com(e);
    for _ in 0..12 {
        if part(uia, &e, Has(class)).is_some() { return Some(e); }
        let mut up = null_mut();
        if vc!(w.0, 3, (Ptr, *mut Ptr) -> i32; e.0, &mut up) < 0 || up.is_null() { return None; }
        e = Com(up);
    }
    None
}
unsafe fn find(uia: &Com, song: &str) -> Option<Page> {
    let mut l: Vec<HWND> = vec![];
    let mut any = None;
    EnumWindows(Some(each), &mut l as *mut _ as LPARAM);
    for h in l {
        let mut e = null_mut();
        if vc!(uia.0, 6, (HWND, *mut Ptr) -> i32; h, &mut e) < 0 || e.is_null() { continue; }
        let e = Com(e);
        let get = |w: &str| part(uia, &e, Has(w));
        for (new, t, a, m) in [(false, "title style-scope ytmusic-player-bar", OLD[0], OLD[1]), (true, "ytMusicMiniPlayerTrackInfo", "ytmusicPlayerControlsHost", "ytmusicPlayerControlsHost")] {
            let Some(title) = get(t) else { continue };
            let (again, mixed) = (get(a), get(m));
            let more = if new || again.is_some() && mixed.is_some() { None } else { get("expand-button").and_then(|b| part(uia, &b, Is(50000))) };
            if more.is_none() && (again.is_none() || mixed.is_none()) { continue; }
            let all = if new { None } else { more.as_ref().or(again.as_ref()).and_then(|b| above(uia, b, t)) };
            let p = Page { new, again, mixed, title, more, all, win: h };
            if same(&p.song(uia), song) { return Some(p); }
            any = any.or(Some(p));
        }
    }
    any // an advert runs, or another name for the same song: held already, you may go to another page before the song begins
}
/// Any such window at all? Costs next to nothing
unsafe fn open() -> bool { let mut l: Vec<HWND> = vec![]; EnumWindows(Some(each), &mut l as *mut _ as LPARAM); !l.is_empty() }

unsafe fn run(rx: std::sync::mpsc::Receiver<Job>) {
    windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0);
    let mut u = null_mut();
    if windows_sys::Win32::System::Com::CoCreateInstance(&CLSID_UIA, null_mut(), 1, &IID_UIA, &mut u) < 0 { return; }
    let uia = Com(u);
    let mut page: Option<Page> = None;
    let mut known: Vec<String> = vec![];
    let mut known_as = (0, false); // what they were the last time they could be seen
    let mut opened: Vec<HWND> = vec![]; // where the button for more was pressed: once by itself, you may close it again
    let (mut song, mut tries, mut last) = (String::new(), 0u32, Instant::now());
    while let Ok(mut j) = rx.recv() {
        // looks that piled up are one look, a press is never lost
        while matches!(j, Job::See(_)) { match rx.try_recv() { Ok(n) => j = n, Err(_) => break } }
        match j {
            Job::See(t) => {
                if t != song { (song, tries) = (t, 0) }
                if let Some(p) = &mut page {
                    p.again(&uia);
                    let mut on = p.song(&uia);
                    // behind others it still says what was before: another song, or locked as in an advert
                    if let Some(b) = p.button(&uia, true) { if !same(&on, &song) || !works(&b) { nudge(&b); std::thread::sleep(Duration::from_millis(60)); on = p.song(&uia) } }
                    if !p.alive() { page = None } // closed, or loaded anew
                    else if !on.is_empty() {
                        // only for the song that plays: not while a film runs and that page just waits
                        if same(&on, &song) && p.hidden(&uia) && !opened.contains(&p.win) { opened.push(p.win); p.unhide(&uia); }
                        let x = p.now(&uia, &mut known).or_else(|| p.hidden(&uia).then_some(known_as));
                        if let Some(x) = x { known_as = x }
                        *HAS.lock().unwrap() = x.map(|(a, m)| (on, a, m));
                    }
                }
                let here = HAS.lock().unwrap().as_ref().is_some_and(|x| page.is_some() && same(&x.0, &song));
                // the page needs a moment for the name of a new song; later only now and then
                if !here && (tries == 0 || last.elapsed().as_millis() > if tries < 6 { 1500 } else if page.is_none() { 4000 } else { 15000 }) && open() {
                    (tries, last) = (tries + 1, Instant::now());
                    if let Some(mut p) = find(&uia, &song) {
                        if same(&p.song(&uia), &song) && p.hidden(&uia) && !opened.contains(&p.win) { opened.push(p.win); p.unhide(&uia); }
                        *HAS.lock().unwrap() = p.now(&uia, &mut known).or_else(|| p.hidden(&uia).then_some(known_as)).map(|(a, m)| (p.song(&uia), a, m));
                        page = Some(p);
                    }
                }
                if page.is_none() { *HAS.lock().unwrap() = None }
            }
            Job::Press(t, d) => {
                let Some(p) = page.as_mut().filter(|p| same(&p.song(&uia), &t)) else { crate::media::tell(5); continue };
                p.again(&uia);
                if p.hidden(&uia) { p.unhide(&uia); }
                let Some(b) = p.button(&uia, d == Do::Again).filter(|b| works(b)) else { crate::media::tell(5); continue };
                if d == Do::Mixed {
                    let was = toggled(&b);
                    if !invoke(&b) { crate::media::tell(5); continue; }
                    let Some(was) = was else { crate::media::tell(6); continue }; // the old player mixes what comes next, each time anew
                    let from = Instant::now();
                    let mut on = was;
                    while on == was && from.elapsed().as_millis() < 1500 { std::thread::sleep(Duration::from_millis(120)); nudge(&b); std::thread::sleep(Duration::from_millis(40)); on = p.button(&uia, false).and_then(|m| toggled(&m)).unwrap_or(was) }
                    if on == was { crate::media::tell(5); continue; }
                    known_as.1 = on;
                    if let Some(x) = HAS.lock().unwrap().as_mut() { x.2 = on }
                    crate::media::page_is(None, Some(on));
                    crate::media::tell(3 + on as usize);
                    continue;
                }
                let was = name(&b);
                let mut now = was.clone();
                if invoke(&b) { // once only: a second press would go one too far
                    let from = Instant::now();
                    while now == was && from.elapsed().as_millis() < 1500 { std::thread::sleep(Duration::from_millis(120)); nudge(&b); std::thread::sleep(Duration::from_millis(40)); now = p.button(&uia, true).map_or(was.clone(), |b| name(&b)) }
                }
                if now == was || now.is_empty() { crate::media::tell(5); continue; }
                kind(&was, &mut known);
                let a = kind(&now, &mut known);
                known_as.0 = a;
                if let Some(x) = HAS.lock().unwrap().as_mut() { x.1 = a }
                crate::media::page_is(Some(a), None);
                crate::media::tell(a as usize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        let mut k = vec![];
        assert_eq!(["Repeat off", "Repeat all", "Repeat one", "إيقاف التكرار", "تكرار الكل", "تكرار أغنية واحدة"].map(|x| kind(x, &mut k)), [0, 2, 1, 0, 2, 1]);
        assert!(k.is_empty());
        assert_eq!(["Aus", "Alle", "Eins", "Aus", "Eins"].map(|x| kind(x, &mut k)), [0, 2, 1, 0, 1]);
        assert!(same("\u{202b}Made up  song\u{202c}", "made up song") && !same("one", "two") && !same("", "") && same("...", "..."));
    }
}
