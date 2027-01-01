//! What plays right now, in any program Windows knows about (Spotify, a video in the browser ...), and its buttons.
//! Also the loudness of Windows. Nothing of it leaves this PC. A test reads and writes files instead, so nobody's music is touched.
use crate::{gfx::{Com, Ptr}, read::{factory, get, query, Hs, ASYNC}, vc};
use std::{path::PathBuf, ptr::null_mut, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, mpsc::{channel, Sender}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{System::Com::CoCreateInstance, UI::WindowsAndMessaging::{PostMessageW, WM_APP}}};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Song { pub title: String, pub by: String, pub plays: bool, pub at: f64, pub long: f64, pub art: Option<PathBuf>, pub turn: u32, pub again: Option<i32>, pub mixed: Option<bool>, pub app: String } // app: what Windows calls its program; turn: another picture; again: 0 no, 1 this song, 2 all of them; None = the program has no such button
/// The song and when it was read: from there the time runs on by itself
static NOW: Mutex<Option<(Song, Instant)>> = Mutex::new(None);
/// Someone looks. Off = nothing is asked
pub static WANT: AtomicBool = AtomicBool::new(false);
/// Which of the two you want to see. What is not wanted never leaves this file: no name, no picture, no buttons
static SONGS: AtomicBool = AtomicBool::new(true);
static VIDEOS: AtomicBool = AtomicBool::new(true);
/// Others than the notch who look: 1 = the strip in the taskbar, 2 = the record on the desktop
static ALSO: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn also(who: u8, on: bool) { if (ALSO.load(Relaxed) & who != 0) == on { return; } if on { start(crate::tune::test()); ALSO.fetch_or(who, Relaxed); } else { ALSO.fetch_and(!who, Relaxed); } }
fn looked() -> bool { WANT.load(Relaxed) || ALSO.load(Relaxed) != 0 }
/// Either of them, as the settings say
pub fn on(s: &crate::store::Store) -> bool { if ALSO.load(Relaxed) != 0 && NOW.lock().unwrap().is_some() { s.on(if SONG.load(Relaxed) { "notch_music" } else { "notch_video" }) } else { either(s) } }
fn either(s: &crate::store::Store) -> bool { s.on("notch_music") || s.on("notch_video") }
static SONG: AtomicBool = AtomicBool::new(true); // what plays now is a song, not a video
pub fn want(s: &crate::store::Store, looks: bool) {
    SONGS.store(s.on("notch_music"), Relaxed);
    VIDEOS.store(s.on("notch_video"), Relaxed);
    WANT.store(looks && either(s), Relaxed);
}
fn wanted(song: bool) -> bool { if song { SONGS.load(Relaxed) || ALSO.load(Relaxed) != 0 } else { VIDEOS.load(Relaxed) } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Toggle, Next, Back, Seek(f64), Again, Mixed }
/// The window that hears what became of Again and Mixed, and with which message: 0 - 2 as in Song, 3 not mixed, 4 mixed, 5 it can not, 6 mixed this once
pub static TELL: AtomicIsize = AtomicIsize::new(0);
/// The page of YouTube Music has another repeat or shuffle now
pub fn page_is(a: Option<i32>, m: Option<bool>) { if let Some((s, _)) = NOW.lock().unwrap().as_mut() { s.again = a.or(s.again); s.mixed = m.or(s.mixed) } }
pub const TOLD: u32 = WM_APP + 4;
pub unsafe fn tell(x: usize) { let h = TELL.load(Relaxed); if h != 0 { PostMessageW(h as _, TOLD, x, 0); } }
/// What comes after it: no, all, this one
fn after(a: i32) -> i32 { match a { 0 => 2, 2 => 1, _ => 0 } }
static LINE: Mutex<Option<Sender<Do>>> = Mutex::new(None);

pub fn now() -> Option<Song> {
    let l = NOW.lock().unwrap();
    let (s, t) = l.as_ref()?;
    let mut s = s.clone();
    if s.plays { s.at += t.elapsed().as_secs_f64() }
    if s.long > 0.0 { s.at = s.at.clamp(0.0, s.long) }
    Some(s)
}
pub fn ask(d: Do) { if let Some(t) = &*LINE.lock().unwrap() { let _ = t.send(d); } }

const STATICS: GUID = GUID::from_u128(0x2050c4ee_11a0_57de_aed7_c97c70338245);
#[link(name = "windows.0.52.0")]
extern "system" { fn CreateStreamOverRandomAccessStream(s: Ptr, iid: *const GUID, out: *mut Ptr) -> i32; }
#[link(name = "windows.0.52.0")]
extern "system" { fn RoInitialize(kind: i32) -> i32; }
const STREAM: GUID = GUID::from_u128(0x0000000c_0000_0000_c000_000000000046);

/// Waits for Windows' answer, at most this long
unsafe fn wait(op: &Com, ms: u64) -> bool {
    let Some(info) = query(op, &ASYNC) else { return false };
    let from = Instant::now();
    loop {
        let mut st = 0;
        vc!(info.0, 7, (*mut i32) -> i32; &mut st);
        if st != 0 { return st == 1; }
        if from.elapsed().as_millis() as u64 > ms { return false; }
        std::thread::sleep(Duration::from_millis(3));
    }
}
unsafe fn text(o: &Com, i: usize) -> String {
    let mut s = null_mut();
    if vc!(o.0, i, (*mut Ptr) -> i32; &mut s) < 0 { return String::new(); }
    Hs(s).text()
}
unsafe fn ticks(o: &Com, i: usize) -> i64 { let mut v = 0i64; vc!(o.0, i, (*mut i64) -> i32; &mut v); v }
/// Now, in Windows' own count
fn clock() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as i64 + 116_444_736_000_000_000) }

unsafe fn picture(props: &Com) -> Option<Vec<u8>> {
    let op = get(&get(props, 15)?, 6)?;
    if !wait(&op, 1500) { return None; }
    let (s, mut p) = (get(&op, 8)?, null_mut());
    if CreateStreamOverRandomAccessStream(s.0, &STREAM, &mut p) < 0 || p.is_null() { return None; }
    let (s, mut d) = (Com(p), vec![]);
    let mut b = [0u8; 16384];
    loop {
        let mut n = 0u32;
        let r = vc!(s.0, 3, (*mut u8, u32, *mut u32) -> i32; b.as_mut_ptr(), b.len() as u32, &mut n);
        if n > 0 { d.extend(&b[..n as usize]) }
        if r != 0 || n == 0 || d.len() > 12_000_000 { break; }
    }
    (d.len() > 100).then_some(d)
}

/// Its repeat and shuffle buttons, if it has them
unsafe fn modes(ses: &Com) -> (Option<i32>, Option<bool>) {
    let Some(i) = get(ses, 9) else { return (None, None) };
    let Some(c) = get(&i, 6) else { return (None, None) };
    let can = |n: usize| { let mut b = 0u8; vc!(c.0, n, (*mut u8) -> i32; &mut b) >= 0 && b != 0 };
    let again = can(18).then(|| { let mut v = 0i32; if let Some(r) = get(&i, 9) { vc!(r.0, 6, (*mut i32) -> i32; &mut v); } v.clamp(0, 2) });
    let mixed = can(17).then(|| { let mut v = 0u8; if let Some(r) = get(&i, 11) { vc!(r.0, 6, (*mut u8) -> i32; &mut v); } v != 0 });
    (again, mixed)
}
/// Did it do what we asked?
unsafe fn did(op: Option<Com>) -> bool { op.is_some_and(|op| { let mut b = 0u8; wait(&op, 1200) && vc!(op.0, 8, (*mut u8) -> i32; &mut b) >= 0 && b != 0 }) }
/// The next kind of repeat it takes, or shuffle the other way round
unsafe fn turn_mode(ses: &Com, x: Do, wish: &mut Wish) {
    let (mut again, mut mixed) = modes(ses);
    if again.is_none() && mixed.is_none() {
        let t = get(ses, 7).filter(|op| wait(op, 1200)).and_then(|op| get(&op, 8)).map_or(String::new(), |p| text(&p, 6));
        if !crate::ytm::press(&t, x) { tell(5) }
        return;
    }
    if let (Some(a), Some((w, t))) = (&mut again, wish.0) { if t.elapsed() < HOLD { *a = w } }
    if let (Some(a), Some((w, t))) = (&mut mixed, wish.1) { if t.elapsed() < HOLD { *a = w } }
    if x == Do::Again {
        let Some(a) = again else { return tell(5) };
        let mut to = after(a);
        while to != a {
            let mut p = null_mut();
            if did((vc!(ses.0, 21, (i32, *mut Ptr) -> i32; to, &mut p) >= 0 && !p.is_null()).then(|| Com(p))) { wish.0 = Some((to, Instant::now())); return tell(to as usize); }
            to = after(to);
        }
        tell(5)
    } else {
        let Some(on) = mixed.map(|m| !m) else { return tell(5) };
        let mut p = null_mut();
        if did((vc!(ses.0, 23, (u8, *mut Ptr) -> i32; on as u8, &mut p) >= 0 && !p.is_null()).then(|| Com(p))) { wish.1 = Some((on, Instant::now())); tell(3 + on as usize) } else { tell(5) }
    }
}
/// What it said yes to counts until it shows it itself
type Wish = (Option<(i32, Instant)>, Option<(bool, Instant)>);
const HOLD: Duration = Duration::from_millis(1500);

/// YouTube Music in a browser: Windows knows no such buttons of it, its page has them
fn page_modes(s: &mut Song) { if s.again.is_none() && s.mixed.is_none() { if let Some((a, m)) = crate::ytm::has(&s.title) { (s.again, s.mixed) = (Some(a), Some(m)) } } }

/// Programs that play nothing but music. The last two: YouTube Music as an app of its own
const MUSIC: [&str; 18] = ["spotify", "applemusic", "itunes", "tidal", "deezer", "amazonmusic", "foobar", "winamp", "aimp", "musicbee", "anghami", "soundcloud", "qobuz", "plexamp", "youtubemusic", "youtube music", "music.youtube", "cinhimbnkkaeohfgghhklpknlkffjgod"];
/// What Windows and the page tell about something that plays
#[derive(Default)]
struct Clue<'a> { app: &'a str, kind: i32, by: &'a str, album: &'a str, pic: Option<(u32, u32)>, page: bool }
/// A song or a video? Browsers call everything music, so it takes a sign of a song; without one it is a video, and stays hidden when you hide those
fn is_song(c: &Clue) -> bool {
    let (app, by) = (c.app.to_lowercase(), c.by.trim().to_lowercase());
    if MUSIC.iter().any(|m| app.contains(m)) { return true; }
    if c.kind > 1 { return false; } // 1 music, 2 video, 3 pictures
    if c.page || c.kind == 1 && app.contains("zunemusic") || by.ends_with(" - topic") { return true; }
    if by.is_empty() || by.contains('.') && !by.contains(' ') { return false; } // only the address of the page
    !c.album.trim().is_empty() || c.pic.is_some_and(|(w, h)| w >= 100 && w.abs_diff(h) * 25 <= w) // covers are square, the pictures of videos are wide
}
/// How big a picture is: PNG, JPEG, BMP
fn measure(b: &[u8]) -> Option<(u32, u32)> {
    let be = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap()));
    let le = |i: usize| b.get(i..i + 4).map(|x| i32::from_le_bytes(x.try_into().unwrap()).unsigned_abs());
    if b.starts_with(b"\x89PNG") { return Some((be(16)?, be(20)?)); }
    if b.starts_with(b"BM") { return Some((le(18)?, le(22)?)); }
    if !b.starts_with(&[0xff, 0xd8]) { return None; }
    let mut i = 2;
    loop {
        let h = b.get(i..i + 9)?;
        if h[0] != 0xff { return None; }
        let two = |n: usize| (h[n] as u32) << 8 | h[n + 1] as u32;
        match h[1] { 0xff => i += 1, 0xc0..=0xcf if !matches!(h[1], 0xc4 | 0xc8 | 0xcc) => return Some((two(7), two(5))), _ => i += 2 + two(2) as usize }
    }
}
/// What was found out about each. The picture comes a moment after the name, until then Windows still hands out the one of what played before:
/// a video right after a song had the square cover of the song. So the first second does not count, and the last look decides, not the first
struct Track { key: String, from: Instant, looks: usize, pic: Option<(u32, u32)>, mark: u64, sure: bool }
const LOOKS: [u128; 6] = [1000, 2200, 4000, 7000, 12000, 25000];
#[derive(Default)]
struct Known(Vec<Track>);
impl Known {
    fn at(&mut self, key: String) -> usize {
        self.0.iter().position(|x| x.key == key).unwrap_or_else(|| {
            if self.0.len() > 40 { self.0.remove(0); }
            self.0.push(Track { key, from: Instant::now(), looks: 0, pic: None, mark: 0, sure: false });
            self.0.len() - 1
        })
    }
    /// Its picture at this look. The same one as that of another from this program is most likely left over: only after some looks it is believed
    fn see(&mut self, at: usize, d: &[u8]) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        d.hash(&mut h);
        let mark = h.finish();
        let app = |k: &str| k.split('|').next().unwrap_or("").to_string();
        let mine = app(&self.0[at].key);
        let old = self.0.iter().enumerate().any(|(i, x)| i != at && x.mark == mark && app(&x.key) == mine);
        if old && self.0[at].looks < 4 { return; }
        if let Some(z) = measure(d) { (self.0[at].pic, self.0[at].mark) = (Some(z), mark) }
    }
}
/// None: nothing in it, or it has stopped
unsafe fn sort(ses: &Com, known: &mut Known) -> Option<(bool, bool)> { // a song, plays
    let i = get(ses, 9)?;
    let mut st = 0;
    vc!(i.0, 7, (*mut i32) -> i32; &mut st);
    if st < 3 { return None; }
    let op = get(ses, 7).filter(|op| wait(op, 1500))?;
    let props = get(&op, 8)?;
    let (app, title, by) = (text(ses, 6), text(&props, 6), text(&props, 9));
    if title.is_empty() { return None; }
    let key = format!("{app}|{title}|{by}");
    let at = known.at(key);
    if known.0[at].sure { return Some((true, st == 4)); }
    let album = text(&props, 10);
    let mut c = Clue { app: &app, by: &by, album: &album, page: crate::ytm::plays(&title), ..Default::default() };
    if let Some(r) = get(&i, 8) { vc!(r.0, 6, (*mut i32) -> i32; &mut c.kind); }
    known.0[at].sure = is_song(&c); // by more than a picture: that stays
    if !known.0[at].sure {
        let k = &mut known.0[at];
        if k.looks < LOOKS.len() && k.from.elapsed().as_millis() >= LOOKS[k.looks] { k.looks += 1; if let Some(d) = picture(&props) { known.see(at, &d) } }
        c.pic = known.0[at].pic;
    }
    Some((is_song(&c), st == 4))
}
/// The one that counts: what Windows has in front, or when you do not want to see that, another one that you do
unsafe fn pick(man: &Com, known: &mut Known) -> Option<Com> {
    let first = get(man, 6);
    let is = |x: bool| { SONG.store(x, Relaxed); wanted(x) };
    if wanted(true) && wanted(false) { if SONGS.load(Relaxed) != VIDEOS.load(Relaxed) { if let Some(x) = first.as_ref().and_then(|s| sort(s, known)) { is(x.0); } } return first; }
    if let Some(s) = first { if sort(&s, known).is_some_and(|x| is(x.0)) { return Some(s); } }
    let l = get(man, 7)?;
    let mut n = 0u32;
    vc!(l.0, 7, (*mut u32) -> i32; &mut n);
    let mut rest = None;
    for i in 0..n.min(12) {
        let mut p = null_mut();
        if vc!(l.0, 6, (u32, *mut Ptr) -> i32; i, &mut p) < 0 || p.is_null() { continue; }
        let s = Com(p);
        match sort(&s, known) { Some((song, plays)) if wanted(song) => { if plays { is(song); return Some(s); } rest = rest.or(Some(s)) } _ => {} }
    }
    rest
}

struct Seen { key: String, tries: u32, from: Instant, art: Option<PathBuf>, turn: u32, size: usize }
unsafe fn look(ses: &Com, file: &std::path::Path, seen: &mut Seen) -> Option<Song> {
    let op = get(ses, 7)?;
    if !wait(&op, 1500) { return None; }
    let props = get(&op, 8)?;
    let mut s = Song { title: text(&props, 6), by: text(&props, 9), app: text(ses, 6), ..Default::default() };
    if s.title.is_empty() { return None; }
    if let Some(i) = get(ses, 9) { let mut st = 0; vc!(i.0, 7, (*mut i32) -> i32; &mut st); s.plays = st == 4; if st < 3 { return None; } }
    if let Some(t) = get(ses, 8) {
        let (from, to, at, told) = (ticks(&t, 6), ticks(&t, 7), ticks(&t, 10), ticks(&t, 11));
        s.long = (to - from).max(0) as f64 / 1e7;
        s.at = (at - from).max(0) as f64 / 1e7;
        let ago = (clock() - told) as f64 / 1e7;
        if s.plays && told > 0 && (0.0..86400.0).contains(&ago) { s.at += ago }
        if s.long > 0.0 { s.at = s.at.min(s.long) }
    }
    let key = format!("{}|{}", s.title, s.by);
    if seen.key != key { (seen.key, seen.tries, seen.from, seen.art, seen.size) = (key, 0, Instant::now(), None, 0) }
    // the picture often comes a moment after the name
    if seen.tries < 3 && seen.from.elapsed().as_millis() >= [0, 1500, 4000][seen.tries as usize] {
        seen.tries += 1;
        if let Some(d) = picture(&props).filter(|d| d.len() != seen.size) { if std::fs::write(file, &d).is_ok() { (seen.size, seen.art) = (d.len(), Some(file.into())); seen.turn += 1 } }
    }
    (s.again, s.mixed) = modes(ses);
    page_modes(&mut s);
    (s.art, s.turn) = (seen.art.clone(), seen.turn);
    Some(s)
}

/// test = the folder of a test: its media.txt says what plays, media-cmd.txt keeps what was asked
pub fn start(test: Option<PathBuf>) {
    let mut l = LINE.lock().unwrap();
    if l.is_some() { return; }
    let (tx, rx) = channel::<Do>();
    *l = Some(tx);
    std::thread::spawn(move || unsafe {
        if let Some(d) = test {
            loop {
                if let Ok(x) = rx.recv_timeout(Duration::from_millis(200)) { let f = d.join("media-cmd.txt"); let old = std::fs::read_to_string(&f).unwrap_or_default(); let _ = std::fs::write(f, format!("{old}{x:?}\n"));
                    let t = std::fs::read_to_string(d.join("media.txt")).unwrap_or_default();
                    let mut p: Vec<String> = t.trim().split('|').map(|x| x.to_string()).collect();
                    if matches!(x, Do::Again | Do::Mixed) { // a program on paper
                        let i = if x == Do::Again { 6 } else { 7 };
                        match p.get(i).and_then(|v| v.parse::<i32>().ok()) {
                            Some(v) => { let to = if i == 6 { after(v) } else { 1 - v }; p[i] = to.to_string(); let _ = std::fs::write(d.join("media.txt"), p.join("|")); tell(if i == 6 { to } else { 3 + to } as usize) }
                            None => if !crate::ytm::press(p.first().map_or("", |t| t), x) { tell(5) },
                        }
                    }
                }
                let t = std::fs::read_to_string(d.join("media.txt")).unwrap_or_default();
                let p: Vec<&str> = t.trim().split('|').collect();
                let s = (matches!(p.len(), 6 | 8 | 9 | 10) && looked() && { SONG.store(p.get(9) != Some(&"video"), Relaxed); wanted(p.get(9) != Some(&"video")) }).then(|| Song { title: p[0].into(), by: p[1].into(), plays: p[2] == "1", at: p[3].parse().unwrap_or(0.0), long: p[4].parse().unwrap_or(0.0), art: Some(p[5].into()).filter(|p: &PathBuf| p.is_file()), turn: 1, again: p.get(6).and_then(|x| x.parse().ok()), mixed: p.get(7).and_then(|x| x.parse::<i32>().ok()).map(|x| x == 1), app: p.get(8).map_or(String::new(), |x| x.to_string()) });
                let s = s.map(|mut s| { page_modes(&mut s); s });
                *NOW.lock().unwrap() = s.map(|s| (s, Instant::now()));
            }
        }
        RoInitialize(1);
        let file = std::env::temp_dir().join("Duskayde-song.img");
        let mut wish: Wish = (None, None);
        let mut known = Known::default();
        let (mut man, mut seen): (Option<Com>, Seen) = (None, Seen { key: String::new(), tries: 0, from: Instant::now(), art: None, turn: 0, size: 0 });
        loop {
            let x = rx.recv_timeout(Duration::from_millis(1000));
            if matches!(x, Err(std::sync::mpsc::RecvTimeoutError::Disconnected)) { return; }
            if !looked() && x.is_err() { continue; }
            if man.is_none() {
                man = factory("Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager", &STATICS).and_then(|f| get(&f, 6)).filter(|op| wait(op, 3000)).and_then(|op| get(&op, 8));
                if man.is_none() { std::thread::sleep(Duration::from_secs(5)); continue; }
            }
            let m = man.as_ref().unwrap();
            if let (Ok(x), Some(ses)) = (x, pick(m, &mut known)) {
                if matches!(x, Do::Again | Do::Mixed) { turn_mode(&ses, x, &mut wish) }
                let op = match x { Do::Again | Do::Mixed => None, Do::Toggle => get(&ses, 20), Do::Next => get(&ses, 16), Do::Back => get(&ses, 17),
                    Do::Seek(s) => { let mut p = null_mut(); (vc!(ses.0, 24, (i64, *mut Ptr) -> i32; (s * 1e7) as i64, &mut p) >= 0 && !p.is_null()).then(|| Com(p)) } };
                if let Some(op) = op { wait(&op, 800); }
                std::thread::sleep(Duration::from_millis(120));
            }
            let mut s = pick(m, &mut known).and_then(|x| look(&x, &file, &mut seen));
            if let Some(s) = &mut s {
                if let (Some(a), Some((w, t))) = (&mut s.again, wish.0) { if t.elapsed() < HOLD { *a = w } }
                if let (Some(a), Some((w, t))) = (&mut s.mixed, wish.1) { if t.elapsed() < HOLD { *a = w } }
            }
            *NOW.lock().unwrap() = s.map(|s| (s, Instant::now()));
        }
    });
}

// ---------------------------------------------------------------- loudness
const ENUM: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
const IENUM: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const IVOL: GUID = GUID::from_u128(0x5cdf2c82_841e_4546_9722_0cf74078229a);
unsafe fn endpoint(iid: &GUID) -> Option<Com> {
    let mut e = null_mut();
    if CoCreateInstance(&ENUM, null_mut(), 23, &IENUM, &mut e) < 0 || e.is_null() { return None; }
    let (e, mut d) = (Com(e), null_mut());
    if vc!(e.0, 4, (i32, i32, *mut Ptr) -> i32; 0, 1, &mut d) < 0 || d.is_null() { return None; }
    let (d, mut v) = (Com(d), null_mut());
    (vc!(d.0, 3, (*const GUID, u32, Ptr, *mut Ptr) -> i32; iid, 23, null_mut(), &mut v) >= 0 && !v.is_null()).then(|| Com(v))
}
/// 0 to 1, and muted
pub unsafe fn volume() -> Option<(f32, bool)> {
    if let Some(d) = crate::tune::test() { let t = std::fs::read_to_string(d.join("volume.txt")).ok()?; let (a, b) = t.trim().split_once(' ')?; return Some((a.parse().ok()?, b == "1")); }
    let (v, mut x, mut m) = (endpoint(&IVOL)?, 0f32, 0i32);
    (vc!(v.0, 9, (*mut f32) -> i32; &mut x) >= 0 && vc!(v.0, 15, (*mut i32) -> i32; &mut m) >= 0).then_some((x, m != 0))
}
pub unsafe fn set_volume(x: f32, mute: bool) {
    let x = x.clamp(0.0, 1.0);
    if let Some(d) = crate::tune::test() { let _ = std::fs::write(d.join("volume.txt"), format!("{x:.2} {}", mute as u8)); return; }
    let Some(v) = endpoint(&IVOL) else { return };
    vc!(v.0, 7, (f32, *const GUID) -> i32; x, std::ptr::null());
    vc!(v.0, 14, (i32, *const GUID) -> i32; mute as i32, std::ptr::null());
}

// ---------------------------------------------------------------- loudness of each program
pub const MANAGER: GUID = GUID::from_u128(0x77aa99a0_1bd6_484f_8bc7_2c654c9a9b6f);
const CONTROL2: GUID = GUID::from_u128(0xbfb7ff88_7239_4fc9_8fa2_07c950be9c6d);
const SIMPLE: GUID = GUID::from_u128(0x87ce5498_68d6_44e5_9215_6da47ef883d8);
/// exe empty = the sounds of Windows
#[derive(Clone, PartialEq, Debug)]
pub struct Prog { pub name: String, pub exe: PathBuf, pub vol: f32, pub mute: bool }
static MIX: Mutex<Vec<Prog>> = Mutex::new(vec![]);
static MIXER: Mutex<Option<Sender<Option<Prog>>>> = Mutex::new(None);
pub fn mix() -> Vec<Prog> { MIX.lock().unwrap().clone() }
/// The knob of the program that plays the song. Nothing when it is not sure: nobody else's sound is touched
pub fn whose(app: &str, l: &[Prog]) -> Option<Prog> {
    let clean = |x: &str| x.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let app = match clean(app) { a if a == "308046b0af4a39cb" => "firefox".into(), a if a.contains("zunemusic") || a.contains("zunevideo") => "microsoftmediaplayer".to_string(), a => a };
    l.iter().filter_map(|p| { let e = clean(&p.exe.file_stem()?.to_string_lossy()); (e.len() > 2 && app.contains(&e)).then_some((e.len(), p)) }).max_by_key(|x| x.0).map(|x| x.1.clone())
}
/// Every sound a program has open: its file and its knob
unsafe fn knobs() -> Vec<(PathBuf, Com, bool)> { // true: heard right now
    let mut v = vec![];
    let Some(l) = endpoint(&MANAGER).and_then(|m| get(&m, 5)) else { return v };
    let mut n = 0i32;
    vc!(l.0, 3, (*mut i32) -> i32; &mut n);
    for i in 0..n {
        let mut c = null_mut();
        if vc!(l.0, 4, (i32, *mut Ptr) -> i32; i, &mut c) < 0 || c.is_null() { continue; }
        let (c, mut st) = (Com(c), 0i32);
        vc!(c.0, 3, (*mut i32) -> i32; &mut st);
        let (Some(c2), Some(k)) = (query(&c, &CONTROL2), query(&c, &SIMPLE)) else { continue };
        let system = vc!(c2.0, 15, () -> i32;) == 0;
        let mut pid = 0u32;
        vc!(c2.0, 14, (*mut u32) -> i32; &mut pid);
        if st == 2 || pid == std::process::id() { continue; } // it has ended, or it is us
        let exe = if system || pid == 0 { String::new() } else { crate::game::path_of(pid) };
        if exe.is_empty() && !system { continue; }
        v.push((exe.into(), k, st == 1));
    }
    v
}
/// The sounds of some programs on one device: the knob, and is it busy right now
pub unsafe fn sessions(m: &Com, who: fn(&str) -> bool) -> Vec<(Com, bool)> {
    let (Some(l), mut n) = (get(m, 5), 0i32) else { return vec![] };
    vc!(l.0, 3, (*mut i32) -> i32; &mut n);
    (0..n).filter_map(|i| {
        let mut c = null_mut();
        if vc!(l.0, 4, (i32, *mut Ptr) -> i32; i, &mut c) < 0 || c.is_null() { return None; }
        let (c, mut st, mut pid) = (Com(c), 0i32, 0u32);
        vc!(c.0, 3, (*mut i32) -> i32; &mut st);
        let c2 = query(&c, &CONTROL2)?;
        vc!(c2.0, 14, (*mut u32) -> i32; &mut pid);
        (st != 2 && pid != 0 && who(&crate::game::path_of(pid))).then(|| query(&c, &SIMPLE))?.map(|k| (k, st == 1))
    }).collect()
}
pub unsafe fn muted(k: &Com) -> bool { let mut m = 0i32; vc!(k.0, 6, (*mut i32) -> i32; &mut m); m != 0 }
pub unsafe fn mute(k: &Com, on: bool) { vc!(k.0, 5, (i32, *const GUID) -> i32; on as i32, std::ptr::null()); }
unsafe fn programs() -> Vec<Prog> {
    let (mut v, all): (Vec<Prog>, _) = (vec![], knobs());
    let loud: Vec<PathBuf> = all.iter().filter(|x| x.2).map(|x| x.0.clone()).collect();
    for (exe, k, _) in all {
        if v.iter().any(|p| p.exe == exe) { continue; }
        let (mut x, mut m) = (0f32, 0i32);
        vc!(k.0, 4, (*mut f32) -> i32; &mut x);
        vc!(k.0, 6, (*mut i32) -> i32; &mut m);
        let n = exe.file_stem().map_or("Windows sounds".into(), |n| n.to_string_lossy().into_owned());
        let name = n.chars().next().map_or(String::new(), |c| c.to_uppercase().chain(n.chars().skip(1)).collect());
        v.push(Prog { name, exe, vol: x, mute: m != 0 });
    }
    v.sort_by_key(|p| (!loud.contains(&p.exe), p.exe.as_os_str().is_empty(), p.name.to_lowercase()));
    v
}
unsafe fn turn(p: &Prog) {
    for (exe, k, _) in knobs() {
        if exe != p.exe { continue; }
        vc!(k.0, 3, (f32, *const GUID) -> i32; p.vol.clamp(0.0, 1.0), std::ptr::null());
        vc!(k.0, 5, (i32, *const GUID) -> i32; p.mute as i32, std::ptr::null());
    }
}
/// Looks again, on a thread of its own; Some = turns this one first
pub fn mix_ask(p: Option<Prog>) {
    if let Some(p) = &p { if let Some(q) = MIX.lock().unwrap().iter_mut().find(|q| q.exe == p.exe) { *q = p.clone() } }
    if let Some(d) = crate::tune::test() { // a list on paper
        let f = d.join("mix.txt");
        if p.is_some() { let _ = std::fs::write(&f, mix().iter().map(|p| format!("{}|{}|{:.2}|{}", p.name, p.exe.display(), p.vol, p.mute as u8)).collect::<Vec<_>>().join("\n")); return; }
        *MIX.lock().unwrap() = std::fs::read_to_string(f).unwrap_or_default().lines().filter_map(|l| { let p: Vec<&str> = l.split('|').collect(); Some(Prog { name: p.first()?.to_string(), exe: p.get(1)?.into(), vol: p.get(2)?.parse().ok()?, mute: *p.get(3)? == "1" }) }).collect();
        return;
    }
    let mut l = MIXER.lock().unwrap();
    let tx = l.get_or_insert_with(|| {
        let (tx, rx) = channel::<Option<Prog>>();
        std::thread::spawn(move || unsafe {
            crate::gfx::co_start();
            while let Ok(x) = rx.recv() {
                let mut l: Vec<Prog> = vec![];
                for p in std::iter::once(x).chain(rx.try_iter()).flatten() { l.retain(|q| q.exe != p.exe); l.push(p) } // the newest of each
                let set = !l.is_empty();
                for p in &l { turn(p) }
                if !set { let v = programs(); *MIX.lock().unwrap() = v }
            }
        });
        tx
    });
    let _ = tx.send(p);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whose_song() {
        let l: Vec<Prog> = ["Discord", "chrome", "Spotify", "firefox", "Microsoft.Media.Player", ""].iter().map(|e| Prog { name: e.to_string(), exe: if e.is_empty() { PathBuf::new() } else { format!(r"C:\x\{e}.exe").into() }, vol: 1.0, mute: false }).collect();
        let w = |a: &str| whose(a, &l).map(|p| p.name);
        assert_eq!((w("Chrome"), w("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), w("308046B0AF4A39CB"), w("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic")), (Some("chrome".into()), Some("Spotify".into()), Some("firefox".into()), Some("Microsoft.Media.Player".into())));
        assert_eq!((w("Brave"), w("")), (None, None));
    }
    #[test]
    fn songs_and_videos() {
        let c = |app, by, album, pic| is_song(&Clue { app, kind: 1, by, album, pic, page: false });
        assert!(c("Spotify.exe", "", "", None) && c("Chrome._crx_cinhimbnkkaeohfgghhklpknlkffjgod", "A", "", None));
        assert!(!c("Brave", "Some Channel", "", Some((480, 360))) && !c("Brave", "Some Channel", "", Some((1280, 720))) && !c("Chrome", "Some Channel", "", None)); // YouTube
        assert!(c("Brave", "Singer", "", Some((544, 544))) && c("Brave", "Singer", "Album", None) && c("Chrome", "Singer - Topic", "", Some((480, 360)))); // YouTube Music and the like
        assert!(!c("Brave", "www.twitch.tv", "", Some((256, 256))) && !c("MSEdge", "", "", Some((512, 512))));
        assert!(is_song(&Clue { app: "Chrome", by: "Singer", page: true, ..Default::default() }) && !is_song(&Clue { app: "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", kind: 2, by: "x", album: "y", ..Default::default() }));
    }
    #[test]
    fn a_video_after_a_song() {
        let png = |w: u32, h: u32, x: u8| { let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(); b.extend(w.to_be_bytes()); b.extend(h.to_be_bytes()); b.push(x); b };
        let song = |k: &Known, i: usize| is_song(&Clue { app: "Brave", kind: 1, by: "Somebody", pic: k.0[i].pic, ..Default::default() });
        let mut k = Known::default();
        let a = k.at("Brave|Song|Somebody".into());
        k.0[a].looks = 1; k.see(a, &png(150, 150, 1));
        assert!(song(&k, a));
        let b = k.at("Brave|Video|Somebody".into());
        k.0[b].looks = 1; k.see(b, &png(150, 150, 1)); // the cover of the song is still there
        assert!(!song(&k, b));
        k.0[b].looks = 2; k.see(b, &png(150, 83, 2));
        assert!(!song(&k, b) && song(&k, a));
        let c = k.at("Brave|Another video|Somebody".into());
        k.0[c].looks = 1; k.see(c, &png(256, 256, 3)); // some square sign first
        k.0[c].looks = 2; k.see(c, &png(150, 83, 4));
        assert!(!song(&k, c));
        let d = k.at("Brave|Next song, same cover|Somebody".into());
        for n in 1..=4 { k.0[d].looks = n; k.see(d, &png(150, 150, 1)) }
        assert!(song(&k, d));
    }
    #[test]
    fn sizes_of_pictures() {
        let mut p = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(); p.extend([0, 0, 2, 32, 0, 0, 2, 32]);
        assert_eq!(measure(&p), Some((544, 544)));
        assert_eq!(measure(&[0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 17, 8, 1, 0x68, 1, 0xe0, 3, 0]), Some((480, 360)));
        assert_eq!((measure(b"\x89PNG"), measure(&[0xff, 0xd8, 0xff]), measure(b"")), (None, None, None));
    }
    /// By hand: what is open now, and is it taken for a song? No names
    #[test]
    #[ignore]
    fn sorts() {
        unsafe {
            RoInitialize(1);
            let man = factory("Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager", &STATICS).and_then(|f| get(&f, 6)).filter(|op| wait(op, 3000)).and_then(|op| get(&op, 8)).unwrap();
            let l = get(&man, 7).unwrap();
            let mut n = 0u32;
            vc!(l.0, 7, (*mut u32) -> i32; &mut n);
            println!("SESSIONS {n}");
            for i in 0..n {
                let mut p = null_mut();
                vc!(l.0, 6, (u32, *mut Ptr) -> i32; i, &mut p);
                let s = Com(p);
                let Some(pr) = get(&s, 7).filter(|op| wait(op, 1500)).and_then(|op| get(&op, 8)) else { continue };
                let mut k = 0;
                if let Some(r) = get(&s, 9).and_then(|i| get(&i, 8)) { vc!(r.0, 6, (*mut i32) -> i32; &mut k); }
                println!("{} kind {k} by {} album {} picture {:?} -> song, plays {:?}", text(&s, 6), text(&pr, 9).len(), text(&pr, 10).len(), picture(&pr).and_then(|d| measure(&d)), sort(&s, &mut Known::default()));
            }
        }
    }
    /// By hand: does Windows answer? Only reads; says no names
    #[test]
    #[ignore]
    fn real() {
        WANT.store(true, Relaxed);
        start(None);
        std::thread::sleep(Duration::from_millis(4500));
        println!("MEDIA {:?}", now().map(|s| (s.title.len(), s.by.len(), s.plays, s.at as i64, s.long as i64, s.again, s.mixed, s.art.and_then(|a| std::fs::metadata(a).ok()).map(|m| m.len()))));
        unsafe { crate::gfx::co_start(); println!("LOUD {:?}", volume()); println!("MIX {:?}", programs().iter().map(|p| (p.exe.as_os_str().is_empty(), p.vol, p.mute)).collect::<Vec<_>>()); }
    }
}
