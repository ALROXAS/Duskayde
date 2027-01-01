//! YOUR OWN CLICK: any sound or video file of yours, and you cut out the short piece that is played. Windows itself opens the file (ffmpeg, if CONVERT has
//! brought it, helps with what Windows does not know). Kept in data: click-all.raw = the whole sound, up to a minute; click-mine.wav = your piece of it.
use crate::{gfx::*, panel::{Hit, Panel, WHITE}, sound::{self, Ev}, store::Theme, vc};
use std::{fs, mem::transmute, path::Path, ptr::null_mut, sync::Mutex};
use windows_sys::{core::GUID, Win32::{Foundation::HWND, System::LibraryLoader::{GetProcAddress, LoadLibraryW}, UI::WindowsAndMessaging::PostMessageW}};

pub const RATE: usize = 44100;
/// A click is short: this is the most, and the least that can be heard
pub const MOST: usize = RATE; // one second
const LEAST: usize = RATE * 3 / 100;
const USUAL: usize = RATE / 4;
const WHOLE: usize = RATE * 60;
const VIEW: usize = RATE * 3 / 2; // the lower picture shows this much
pub const DONE: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 19;

/// What you cut at: the whole sound, the piece, what the lower picture shows, which end is held
pub struct Cut { pub name: String, all: Vec<i16>, from: usize, len: usize, view: usize, held: u8 }
static NEW: Mutex<Option<Result<Cut, &'static str>>> = Mutex::new(None);

/// Every sound file as one line of numbers, 44100 a second
unsafe fn windows_reads(f: &Path) -> Option<Vec<i16>> {
    const AUDIO: GUID = GUID::from_u128(0x73647561_0000_0010_8000_00aa00389b71);
    const PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
    const MAJOR: GUID = GUID::from_u128(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f);
    const FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
    const SUB: GUID = GUID::from_u128(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5);
    const BITS: GUID = GUID::from_u128(0xf2deb57f_40fa_4764_aa33_ed4f2d1ff669);
    const HZ: GUID = GUID::from_u128(0x5faeeae7_0290_4c31_9e8a_c534f68d9dba);
    const CH: GUID = GUID::from_u128(0x37e48bf5_645e_4c5b_89de_ada9e29b696a);
    let (plat, rw) = (LoadLibraryW(wide("mfplat.dll").as_ptr()), LoadLibraryW(wide("mfreadwrite.dll").as_ptr()));
    if plat.is_null() || rw.is_null() { return None; }
    let start: unsafe extern "system" fn(u32, u32) -> i32 = transmute(GetProcAddress(plat, c"MFStartup".as_ptr().cast())?);
    let kind: unsafe extern "system" fn(*mut Ptr) -> i32 = transmute(GetProcAddress(plat, c"MFCreateMediaType".as_ptr().cast())?);
    let open: unsafe extern "system" fn(*const u16, Ptr, *mut Ptr) -> i32 = transmute(GetProcAddress(rw, c"MFCreateSourceReaderFromURL".as_ptr().cast())?);
    if start(0x20070, 1) < 0 { return None; }
    let (mut r, mut t) = (null_mut(), null_mut());
    if open(wide(&f.to_string_lossy()).as_ptr(), null_mut(), &mut r) < 0 { return None; }
    let r = Com(r);
    const FIRST: u32 = 0xFFFF_FFFD; // the first sound in it; a video's pictures are left alone
    vc!(r.0, 4, (u32, i32) -> i32; 0xFFFF_FFFE, 0);
    if vc!(r.0, 4, (u32, i32) -> i32; FIRST, 1) < 0 { return None; }
    // Windows unpacks it, but leaves how many numbers a second and how fine they are as in the file: that is ours to do
    let float = [(&PCM, 16u32), (&PCM, 0), (&FLOAT, 0)].into_iter().find_map(|(sub, bits)| {
        if kind(&mut t) < 0 { return None; }
        let t = Com(t);
        vc!(t.0, 24, (*const GUID, *const GUID) -> i32; &MAJOR, &AUDIO);
        vc!(t.0, 24, (*const GUID, *const GUID) -> i32; &SUB, sub);
        if bits > 0 { vc!(t.0, 21, (*const GUID, u32) -> i32; &BITS, bits); }
        (vc!(r.0, 7, (u32, Ptr, Ptr) -> i32; FIRST, null_mut(), t.0) >= 0).then_some(sub.data1 == 3)
    })?;
    let mut now = null_mut();
    if vc!(r.0, 6, (u32, *mut Ptr) -> i32; FIRST, &mut now) < 0 { return None; }
    let now = Com(now);
    let ask = |k: &GUID| { let mut v = 0u32; vc!(now.0, 7, (*const GUID, *mut u32) -> i32; k, &mut v); v as usize };
    let (hz, ch, wide) = (ask(&HZ), ask(&CH), ask(&BITS) / 8);
    if hz < 4000 || ch == 0 || !matches!(wide, 1..=4) { return None; }
    let one = |b: &[u8]| -> f32 { match (float, wide) {
        (true, 4) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        (_, 4) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.0,
        (_, 3) => i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2147483648.0,
        (_, 2) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
        _ => (b[0] as f32 - 128.0) / 128.0,
    } };
    let mut out: Vec<f32> = vec![];
    for _ in 0..200_000 {
        let (mut s, mut flags, mut at, mut which) = (null_mut(), 0u32, 0i64, 0u32);
        if vc!(r.0, 9, (u32, u32, *mut u32, *mut u32, *mut i64, *mut Ptr) -> i32; FIRST, 0, &mut which, &mut flags, &mut at, &mut s) < 0 { break; }
        if !s.is_null() {
            let s = Com(s);
            let (mut b, mut p, mut n) = (null_mut(), null_mut::<u8>(), 0u32);
            if vc!(s.0, 41, (*mut Ptr) -> i32; &mut b) >= 0 {
                let b = Com(b);
                if vc!(b.0, 3, (*mut *mut u8, *mut u32, *mut u32) -> i32; &mut p, null_mut(), &mut n) >= 0 {
                    out.extend(std::slice::from_raw_parts(p, n as usize).chunks_exact(ch * wide).map(|c| c.chunks_exact(wide).map(one).sum::<f32>() / ch as f32));
                    vc!(b.0, 4, () -> i32;);
                }
            }
        }
        if flags & 2 != 0 || out.len() >= hz * 60 { break; }
    }
    if out.len() < 200 { return None; }
    let n = (out.len() * RATE / hz).min(WHOLE);
    Some((0..n).map(|i| {
        let at = i as f64 * hz as f64 / RATE as f64;
        let (a, f) = (at as usize, at.fract() as f32);
        let v = out[a.min(out.len() - 1)] * (1.0 - f) + out[(a + 1).min(out.len() - 1)] * f;
        (v.clamp(-1.0, 1.0) * 32767.0) as i16
    }).collect())
}
fn ffmpeg_reads(f: &Path) -> Option<Vec<i16>> {
    let o = crate::extras::hidden(&crate::convert::tool()?.to_string_lossy()).args(["-v", "error", "-nostdin", "-t", "60", "-i"]).arg(f).args(["-vn", "-ac", "1", "-ar", "44100", "-f", "s16le", "-"]).output().ok()?;
    let l: Vec<i16> = o.stdout.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    (l.len() > 200).then_some(l)
}
fn reads(f: &Path) -> Option<Vec<i16>> {
    let com = unsafe { co_start() };
    let l = unsafe { windows_reads(f) }.or_else(|| ffmpeg_reads(f));
    if com { unsafe { co_stop() } }
    l
}
/// Where the sound itself begins, and how much of it makes a good click: until it is nearly silent again, a quarter of a second at the most
fn guess(l: &[i16]) -> (usize, usize) {
    let top = l.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0).max(1) as f32;
    let first = l.iter().position(|x| x.unsigned_abs() as f32 > top * 0.12).unwrap_or(0).saturating_sub(RATE / 200);
    let step = RATE / 100;
    let mut n = LEAST;
    while n < USUAL && first + n < l.len() {
        let e = (first + n + step * 3).min(l.len());
        if l[first + n..e].iter().all(|x| (x.unsigned_abs() as f32) < top * 0.06) { break; }
        n += step;
    }
    fix(l.len(), first, n)
}
/// Never longer than allowed, never out of the sound
fn fix(all: usize, from: usize, len: usize) -> (usize, usize) {
    let len = len.clamp(LEAST, MOST).min(all);
    (from.min(all - len), len)
}
/// The piece as it is played: as loud as the others, soft at both ends
fn piece(l: &[i16], from: usize, len: usize) -> Vec<f32> {
    let (from, len) = fix(l.len(), from, len);
    let l = &l[from..from + len];
    let top = l.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0).max(1) as f32;
    l.iter().enumerate().map(|(i, x)| *x as f32 / top * (i as f32 / 60.0).min(1.0) * ((len - i) as f32 / 500.0).min(1.0)).collect()
}
impl Cut {
    fn new(name: String, all: Vec<i16>) -> Cut { let (from, len) = guess(&all); let mut c = Cut { name, all, from, len, view: 0, held: 0 }; c.mid(); c }
    pub fn load(dir: &Path, name: &str, cut: &str) -> Option<Cut> {
        let all: Vec<i16> = fs::read(dir.join("click-all.raw")).ok()?.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        if all.len() < 200 { return None; }
        let mut n = cut.split(' ').filter_map(|x| x.parse::<usize>().ok());
        let mut c = Cut::new(name.into(), all);
        if let (Some(a), Some(b)) = (n.next(), n.next()) { (c.from, c.len) = fix(c.all.len(), a, b); c.mid() }
        Some(c)
    }
    fn wide(&self) -> usize { VIEW.min(self.all.len()) }
    /// The piece in the middle of the lower picture
    fn mid(&mut self) { self.view = (self.from + self.len / 2).saturating_sub(self.wide() / 2).min(self.all.len() - self.wide()) }
    fn save(&self, dir: &Path) { let _ = fs::write(dir.join("click-mine.wav"), sound::wav(&piece(&self.all, self.from, self.len), 1.0)); }
    fn ms(&self) -> usize { self.len * 1000 / RATE }
    /// f = where across the picture you are, 0 to 1. all = the upper picture: the piece goes there. Else the nearer end moves, or all of it when you hold its middle
    fn drag(&mut self, all: bool, f: f32, first: bool) {
        if all { let at = (f.clamp(0.0, 1.0) * self.all.len() as f32) as usize; (self.from, self.len) = fix(self.all.len(), at.saturating_sub(self.len / 2), self.len); return self.mid(); }
        let at = (self.view as f32 + f * self.wide() as f32).max(0.0) as usize;
        let end = self.from + self.len;
        if first {
            let near = self.wide() / 28;
            let (a, b) = (at.abs_diff(self.from), at.abs_diff(end));
            self.held = if a.min(b) > near && at > self.from && at < end { 3 } else if a < b { 1 } else { 2 };
        }
        match self.held {
            1 => { let from = at.clamp(end.saturating_sub(MOST), end - LEAST.min(end)); (self.from, self.len) = fix(self.all.len(), from, end - from) }
            2 => { let to = at.clamp(self.from + LEAST, self.from + MOST).min(self.all.len()); (self.from, self.len) = fix(self.all.len(), self.from, to.saturating_sub(self.from)) }
            _ => (self.from, self.len) = fix(self.all.len(), at.saturating_sub(self.len / 2), self.len),
        }
    }
    /// Its waves: the loudest up and down for every two dots across
    unsafe fn waves(&self, p: &Pen, r: Rect, a: usize, b: usize, t: Theme) {
        let n = ((r.r - r.l) / 3.0) as usize;
        let top = self.all.iter().map(|x| x.unsigned_abs()).max().unwrap_or(1).max(1) as f32;
        let m = (r.t + r.b) / 2.0;
        for i in 0..n {
            let (x, y) = (a + (b - a) * i / n, a + (b - a) * (i + 1) / n);
            let part = &self.all[x..y.max(x + 1).min(self.all.len())];
            let v = part.iter().step_by((part.len() / 400).max(1)).map(|x| x.unsigned_abs()).max().unwrap_or(0) as f32 / top;
            let h = (v * (r.b - r.t - 12.0) / 2.0).max(0.8);
            let inside = x >= self.from && x < self.from + self.len;
            p.fill(rect(r.l + i as f32 * 3.0, m - h, 2.0, h * 2.0), 1.0, if inside { t.red } else { WHITE.a(0.22) });
        }
    }
    pub unsafe fn draw(&self, p: &Pen, r: Rect, all: bool, t: Theme) {
        p.fill(r, 8.0, Color(0.0, 0.0, 0.0, 0.30));
        let (a, b) = if all { (0, self.all.len()) } else { (self.view, self.view + self.wide()) };
        let x = |s: usize| r.l + (s as f32 - a as f32) / (b - a) as f32 * (r.r - r.l);
        let (l, e) = (x(self.from).clamp(r.l, r.r), x(self.from + self.len).clamp(r.l, r.r));
        p.fill(rect(l, r.t, (e - l).max(2.0), r.b - r.t), 3.0, t.red.a(0.16));
        self.waves(p, r, a, b, t);
        if all { return p.stroke(rect(l - 1.0, r.t + 1.0, (e - l).max(3.0) + 2.0, r.b - r.t - 2.0), 3.0, WHITE.a(0.8), 1.5); }
        for x in [l, e] { // the two ends you pull
            p.fill(rect(x - 1.5, r.t, 3.0, r.b - r.t), 1.5, WHITE);
            p.fill(rect(x - 6.0, (r.t + r.b) / 2.0 - 12.0, 12.0, 24.0), 6.0, WHITE);
            p.fill(rect(x - 1.0, (r.t + r.b) / 2.0 - 5.0, 2.0, 10.0), 1.0, t.red);
        }
        // from here on it is too long
        let far = x((self.from + MOST).min(b));
        if self.from + MOST < b { p.fill(rect(far, r.t, r.r - far, r.b - r.t), 0.0, Color(0.0, 0.0, 0.0, 0.45)) }
    }
    pub fn says(&self) -> String { format!("{}  \u{b7}  {} ms, 1000 at the most", self.name, self.ms()) }
}

impl Panel {
    /// Yours is chosen: the pictures of it are needed
    pub fn cut_ready(&mut self) { if self.cut.is_none() && self.s.text("snd") == "mine" { self.cut = Cut::load(&self.s.dir, self.s.text("snd_name"), self.s.text("snd_cut")) } }
    pub unsafe fn cut_pick(&mut self, owner: HWND) {
        let what = "Sounds and videos\0*.wav;*.mp3;*.m4a;*.aac;*.flac;*.ogg;*.opus;*.wma;*.mp4;*.mkv;*.mov;*.webm\0All files\0*.*\0";
        let Some(f) = crate::shell::pick_of(owner, what, "A sound for your clicks").into_iter().next() else { return };
        self.cut_note = "Reading it...";
        let (h, name) = (self.h as usize, f.file_stem().map_or(String::new(), |n| n.to_string_lossy().chars().take(40).collect()));
        std::thread::spawn(move || {
            let l = reads(&f).filter(|l| l.iter().any(|x| x.unsigned_abs() > 60));
            *NEW.lock().unwrap() = Some(l.map(|l| Cut::new(name, l)).ok_or("There is no sound in that file, or Windows cannot open it"));
            PostMessageW(h as HWND, DONE, 0, 0);
        });
        self.set_redraw();
    }
    pub unsafe fn cut_done(&mut self) {
        let Some(n) = NEW.lock().unwrap().take() else { return };
        match n {
            Ok(c) => {
                let b: Vec<u8> = c.all.iter().flat_map(|x| x.to_le_bytes()).collect();
                let _ = fs::write(self.s.dir.join("click-all.raw"), b);
                self.s.put("snd_name", c.name.clone());
                self.s.put("snd", "mine".into());
                (self.cut, self.cut_note) = (Some(c), "");
                self.cut_keep();
            }
            Err(e) => self.cut_note = e,
        }
        self.set_layout();
    }
    /// The piece is kept, and you hear it
    pub unsafe fn cut_keep(&mut self) {
        let Some(c) = &mut self.cut else { return };
        c.mid();
        c.save(&self.s.dir);
        let at = format!("{} {}", c.from, c.len);
        self.s.put("snd_cut", at);
        self.cut_hear();
        self.set_redraw();
    }
    pub fn cut_hear(&self) {
        if self.testing { let _ = fs::write(self.s.dir.join("played.txt"), self.s.text("snd_cut")); return; } // a test is silent
        sound::play("mine", Ev::Open, self.s.num("snd_vol", 60.0) / 100.0, self.s.dir.join("click-mine.wav"));
    }
    /// The mouse goes over one of the two pictures, pressed
    pub unsafe fn cut_drag(&mut self, hit: Hit, x: f32, first: bool) {
        let Some((_, r)) = self.controls().into_iter().find(|c| c.0 == hit) else { return };
        if let Some(c) = &mut self.cut { c.drag(hit == Hit::CutAll, (x - r.l) / (r.r - r.l), first) }
        self.set_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn beep(silent: usize, long: usize, all: usize) -> Vec<i16> { (0..all).map(|i| if i >= silent && i < silent + long { ((i as f32 * 0.09).sin() * 20000.0) as i16 } else { 0 }).collect() }
    #[test]
    fn the_piece_is_found_and_stays_short() {
        let l = beep(30000, 5000, 200_000);
        let (a, n) = guess(&l);
        assert!((29000..=30000).contains(&a) && (4500..=6200).contains(&n), "{a} {n}");
        let (_, n) = guess(&beep(10, 150_000, 200_000)); // a song: a quarter of a second
        assert!(n <= USUAL + RATE / 100);
        let p = piece(&l, a, n);
        assert!(p[0] == 0.0 && p[p.len() - 1].abs() < 0.01 && p.iter().any(|x| x.abs() > 0.9) && p.iter().all(|x| x.abs() <= 1.0));
        assert_eq!(fix(300, 200, 9999), (0, 300));
    }
    #[test]
    fn its_ends_can_be_pulled() {
        let mut c = Cut::new("x".into(), beep(30000, 5000, 200_000));
        let f = |c: &Cut, s: usize| (s as f32 - c.view as f32) / c.wide() as f32;
        let (a, b) = (c.from, c.from + c.len);
        let x = f(&c, b); c.drag(false, x, true); c.drag(false, 9.0, false);
        assert_eq!((c.from, c.len), (a, MOST)); // no longer than a second
        c.drag(false, -9.0, false);
        assert_eq!((c.from, c.len), (a, LEAST));
        c.mid();
        let x = f(&c, a); c.drag(false, x, true); c.drag(false, -9.0, false);
        assert!(c.from < a && c.from + c.len == a + LEAST);
        c.drag(true, 1.0, true);
        assert_eq!(c.from + c.len, 200_000);
        c.drag(true, 0.0, true);
        assert_eq!(c.from, 0);
    }
    #[test]
    fn windows_opens_a_sound() {
        let f = std::env::temp_dir().join("duskayde-click-test.wav");
        fs::write(&f, sound::wav(&beep(8000, 6000, 30000).iter().map(|x| *x as f32 / 32768.0).collect::<Vec<_>>(), 1.0)).unwrap();
        let l = reads(&f).expect("not read");
        let _ = fs::remove_file(&f);
        assert!((29000..=31000).contains(&l.len()), "{}", l.len());
        assert!(guess(&l).0.abs_diff(8000) < 600);
        assert!(reads(Path::new("C:/nothing-here.mp3")).is_none());
        for (hz, ch, bits, kind) in [(48000u32, 2u16, 16u16, 1u16), (22050, 1, 8, 1), (96000, 2, 24, 1), (48000, 1, 32, 3)] { // one second, the sound in its second half
            let mut d = vec![];
            for i in 0..hz { for _ in 0..ch {
                let v = if i > hz / 2 { (i as f32 * 500.0 * 6.283 / hz as f32).sin() * 0.7 } else { 0.0 };
                match bits { 8 => d.push((v * 127.0 + 128.0) as u8), 16 => d.extend(((v * 32767.0) as i16).to_le_bytes()), 24 => d.extend(&((v * 2147483000.0) as i32).to_le_bytes()[1..]), _ => d.extend(v.to_le_bytes()) }
            } }
            let mut o: Vec<u8> = b"RIFF".to_vec();
            o.extend((36 + d.len() as u32).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes()); o.extend(kind.to_le_bytes()); o.extend(ch.to_le_bytes());
            o.extend(hz.to_le_bytes()); o.extend((hz * (ch * bits / 8) as u32).to_le_bytes()); o.extend((ch * bits / 8).to_le_bytes()); o.extend(bits.to_le_bytes());
            o.extend(b"data"); o.extend((d.len() as u32).to_le_bytes()); o.extend(d);
            fs::write(&f, o).unwrap();
            let com = unsafe { co_start() };
            let l = unsafe { windows_reads(&f) };
            if com { unsafe { co_stop() } }
            let _ = fs::remove_file(&f);
            let l = l.unwrap_or_else(|| panic!("{hz} {ch} {bits}"));
            let top = l.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(l.len().abs_diff(RATE) < 900 && guess(&l).0.abs_diff(RATE / 2) < 700 && (21000..25000).contains(&top), "{hz} {bits}: {} {} {top}", l.len(), guess(&l).0);
        }
    }
}
#[cfg(test)]
mod by_hand {
    /// By hand: CLICK_FILES=a.mp3|b.m4a, what comes out of real files
    #[test]
    #[ignore]
    fn real_files() {
        for f in std::env::var("CLICK_FILES").unwrap_or_default().split('|') {
            let com = unsafe { super::co_start() };
            let l = unsafe { super::windows_reads(std::path::Path::new(f)) };
            if com { unsafe { super::co_stop() } }
            println!("FILE {f} {:?}", l.map(|l| (l.len(), super::guess(&l))));
        }
    }
}
