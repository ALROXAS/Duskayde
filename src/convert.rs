//! CONVERT: a picture, sound or video becomes another format. ffmpeg (tools\ffmpeg.exe) does the work, one file after
//! the other, quietly. The new file lies next to the old one, which is never touched.
use crate::{gfx::wide, updates::tell};
use std::{ffi::c_void, fs, io::{BufRead, BufReader, Read}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, ptr::{null, null_mut}, sync::Mutex};
use windows_sys::Win32::{Foundation::*, System::{DataExchange::COPYDATASTRUCT, JobObjects::*, Registry::*, Threading::*}, UI::WindowsAndMessaging::*};

/// name, what it reads, what it makes
pub struct Kind { pub name: &'static str, pub glyph: char, pub takes: &'static [&'static str], pub makes: &'static [&'static str] }
pub const KINDS: [Kind; 4] = [
    Kind { name: "PICTURES", glyph: '\u{EB9F}', takes: &["png", "jpg", "jpeg", "jfif", "webp", "bmp", "tif", "tiff", "ico", "avif", "tga", "psd", "dds", "jp2", "qoi", "exr", "hdr"], makes: &["png", "jpg", "ico", "webp", "avif", "gif", "bmp", "tiff", "tga", "jp2", "qoi"] },
    Kind { name: "GIF", glyph: '\u{F4A9}', takes: &["gif"], makes: &["mp4", "webm", "mov", "webp", "png", "jpg", "ico"] },
    Kind { name: "SOUND", glyph: '\u{E767}', takes: &["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "wma", "aif", "aiff", "ac3", "mp2", "m4b", "m4r", "amr", "ape", "wv", "dts", "mka"], makes: &["mp3", "wav", "m4a", "flac", "ogg", "opus", "aac", "wma", "aiff", "ac3", "m4r"] },
    Kind { name: "VIDEO", glyph: '\u{E714}', takes: &["mp4", "mkv", "webm", "avi", "mov", "wmv", "flv", "m4v", "mpg", "mpeg", "3gp", "m2ts", "mts", "vob", "ogv", "asf", "f4v"], makes: &["mp4", "mkv", "webm", "avi", "mov", "wmv", "mpg", "flv", "gif", "webp", "mp3", "wav", "m4a", "flac", "ogg"] },
];
const PICTURE: usize = 0;
const SOUND: usize = 2;

pub fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn kind(p: &Path) -> Option<usize> { let e = ext(p); KINDS.iter().position(|k| k.takes.contains(&e.as_str())) }
fn sound(to: &str) -> bool { KINDS[SOUND].makes.contains(&to) }
/// The same format under another name counts as the same
fn same(a: &str, b: &str) -> bool { let n = |x: &str| match x { "jpeg" | "jfif" => "jpg", "tif" => "tiff", "aif" => "aiff", "mpeg" => "mpg", x => x }.to_string(); n(a) == n(b) }

#[derive(Clone, PartialEq, Debug)]
pub enum State { Waits, Works, Done(PathBuf), Failed(String) }
#[derive(Clone, Debug)]
pub struct Job { pub id: usize, pub from: PathBuf, pub to: &'static str, pub state: State, pub part: f32, pub menu: bool, told: bool } // menu: came from the right click
struct All { picked: Vec<PathBuf>, jobs: Vec<Job>, next: usize, runs: bool, stop: bool, child: Option<Child> }
static ALL: Mutex<All> = Mutex::new(All { picked: vec![], jobs: vec![], next: 1, runs: false, stop: false, child: None });
pub const NEWS: usize = 13;

pub fn tool() -> Option<PathBuf> {
    let own = std::env::current_exe().ok()?.with_file_name("tools").join("ffmpeg.exe");
    std::env::var("DUSKAYDE_FFMPEG").ok().map(PathBuf::from).into_iter().chain([own]).find(|p| p.is_file())
}
/// The converter itself is too big for an update of Duskayde. Only when you press the button it comes, once, from the page of
/// those who build it, and only if it is byte for byte the file it should be.
const FROM: [&str; 2] = ["https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip", "https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip"];
const SIZE: u64 = 119_467_219;
const SHA: &str = "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd";
#[derive(Clone, PartialEq, Debug)]
pub enum Get { No, Comes(u8), Bad(&'static str) }
static GET: Mutex<Get> = Mutex::new(Get::No);
pub fn getting() -> Get { GET.lock().unwrap().clone() }
/// menu = put it on the right click afterwards
pub fn fetch(menu_too: bool) {
    { let mut g = GET.lock().unwrap(); if matches!(*g, Get::Comes(_)) { return; } *g = Get::Comes(0) }
    std::thread::spawn(move || {
        let r = bring();
        *GET.lock().unwrap() = match r { Ok(()) => Get::No, Err(e) => Get::Bad(e) };
        if r.is_ok() && menu_too { unsafe { menu(true) } }
        tell(NEWS);
    });
}
fn bring() -> Result<(), &'static str> {
    const NO: &str = "The folder of Duskayde can't be written";
    let d = std::env::current_exe().map_err(|_| NO)?.with_file_name("tools");
    let new = d.join("coming"); // ours alone
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new).map_err(|_| NO)?;
    let r = bring_to(&new).and_then(|()| {
        let from = new.join("ffmpeg-9.1-essentials_build");
        let _ = fs::copy(from.join("LICENSE"), d.join("ffmpeg LICENSE.txt"));
        fs::rename(from.join(r"bin\ffmpeg.exe"), d.join("ffmpeg.exe")).map_err(|_| "Windows did not let it stay. Look at Windows Security")
    });
    let _ = fs::remove_dir_all(&new);
    r
}
fn bring_to(d: &Path) -> Result<(), &'static str> {
    let zip = d.join("ffmpeg.zip");
    let own = std::env::var("DUSKAYDE_DATA").is_ok().then(|| std::env::var("DUSKAYDE_GET").unwrap_or_default()); // a test brings its own
    let links = own.map_or_else(|| FROM.iter().map(|x| x.to_string()).collect::<Vec<_>>(), |x| vec![x]);
    let mut wrong = false;
    for l in links {
        let Ok(mut c) = crate::extras::hidden("curl.exe").args(["-s", "-f", "-L", "--connect-timeout", "15", "--speed-limit", "1000", "--speed-time", "60", "--proto-redir", "=https", "-o"]).arg(&zip).arg("--").arg(&l)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { continue };
        unsafe { tie(&c) }
        let ok = loop {
            if let Ok(Some(s)) = c.try_wait() { break s.success(); }
            std::thread::sleep(std::time::Duration::from_millis(300));
            let p = (fs::metadata(&zip).map_or(0, |m| m.len()) * 100 / SIZE).min(99) as u8;
            let mut g = GET.lock().unwrap();
            if *g != Get::Comes(p) { *g = Get::Comes(p); drop(g); tell(NEWS) }
        };
        if !ok { continue; }
        let b = fs::read(&zip).unwrap_or_default();
        if crate::selfup::sha(&b).iter().map(|x| format!("{x:02x}")).collect::<String>() != SHA { wrong = true; continue; }
        drop(b);
        let ok = crate::extras::hidden("tar.exe").arg("-xf").arg(&zip).arg("-C").arg(d).args(["ffmpeg-9.1-essentials_build/bin/ffmpeg.exe", "ffmpeg-9.1-essentials_build/LICENSE"]).stdin(Stdio::null()).output().is_ok_and(|o| o.status.success());
        return if ok { Ok(()) } else { Err("It could not be unpacked. Is the drive full?") };
    }
    Err(if wrong { "The file was damaged, so it was not used. Try again" } else { "No connection, or it broke off. Try again" })
}
pub fn picked() -> Vec<PathBuf> { ALL.lock().unwrap().picked.clone() }
pub fn jobs() -> Vec<Job> { ALL.lock().unwrap().jobs.clone() }
/// Files for the page; how many of them nobody here can read
pub fn pick(l: Vec<PathBuf>) -> usize {
    let mut a = ALL.lock().unwrap();
    let mut bad = 0;
    for p in l {
        if !p.is_file() || kind(&p).is_none() { bad += 1 } else if !a.picked.contains(&p) { a.picked.push(p) }
    }
    bad
}
pub fn unpick(i: usize) { let mut a = ALL.lock().unwrap(); if i < a.picked.len() { a.picked.remove(i); } }
pub fn unpick_kind(k: usize) { ALL.lock().unwrap().picked.retain(|p| kind(p) != Some(k)) }
/// All picked ones of a kind become this
pub fn go(k: usize, to: &'static str) {
    let l: Vec<PathBuf> = { let mut a = ALL.lock().unwrap(); let (x, rest) = std::mem::take(&mut a.picked).into_iter().partition(|p| kind(p) == Some(k)); a.picked = rest; x };
    add(l, to, false);
}
pub fn add(l: Vec<PathBuf>, to: &'static str, menu: bool) {
    let mut a = ALL.lock().unwrap();
    for from in l { let id = a.next; a.next += 1; a.jobs.push(Job { id, from, to, state: State::Waits, part: 0.0, menu, told: false }) }
    if !a.runs && a.jobs.iter().any(|j| j.state == State::Waits) { a.runs = true; std::thread::spawn(work); }
    drop(a);
    tell(NEWS);
}
/// Stops it, or takes a waiting one off the list
pub fn stop(id: usize) {
    let mut a = ALL.lock().unwrap();
    match a.jobs.iter().find(|j| j.id == id).map(|j| j.state.clone()) {
        Some(State::Works) => { a.stop = true; if let Some(c) = &mut a.child { let _ = c.kill(); } }
        Some(State::Waits) => a.jobs.retain(|j| j.id != id),
        _ => {}
    }
}
/// Duskayde closes: nothing half done stays behind
pub fn end() {
    { let mut a = ALL.lock().unwrap(); a.jobs.retain(|j| j.state != State::Waits); if !a.runs { return; } a.stop = true; if let Some(c) = &mut a.child { let _ = c.kill(); } }
    for _ in 0..40 { if !ALL.lock().unwrap().runs { return; } std::thread::sleep(std::time::Duration::from_millis(25)) }
}
pub fn again(id: usize) {
    let j = { let mut a = ALL.lock().unwrap(); let i = a.jobs.iter().position(|j| j.id == id); i.map(|i| a.jobs.remove(i)) };
    if let Some(j) = j { add(vec![j.from], j.to, false) }
}
pub fn tidy() { ALL.lock().unwrap().jobs.retain(|j| matches!(j.state, State::Waits | State::Works)) }
/// What the right click has to say once all is done: title, text
pub fn news() -> Option<(String, String)> {
    let mut a = ALL.lock().unwrap();
    if a.runs { return None; }
    let l: Vec<&mut Job> = a.jobs.iter_mut().filter(|j| j.menu && !j.told).collect();
    if l.is_empty() { return None; }
    let (mut done, mut bad) = (vec![], vec![]);
    for j in l { j.told = true; match &j.state { State::Done(p) => done.push(name(p)), State::Failed(x) => bad.push(format!("{}: {x}", name(&j.from))), _ => {} } }
    Some(match (done.len(), bad.len()) {
        (1, 0) => ("Converted".into(), done.remove(0)),
        (n, 0) => (format!("{n} files converted"), "They lie next to the old ones".into()),
        (0, 1) => ("Could not convert".into(), bad.remove(0)),
        (n, m) => (format!("{n} converted, {m} not"), bad.remove(0)),
    })
}
pub fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into()).unwrap_or_default() }

fn work() {
    loop {
        let j = {
            let mut a = ALL.lock().unwrap();
            a.stop = false;
            match a.jobs.iter_mut().find(|j| j.state == State::Waits) { Some(j) => { j.state = State::Works; j.clone() } None => { a.runs = false; break } }
        };
        tell(NEWS);
        let r = run(&j.from, j.to, j.id);
        let mut a = ALL.lock().unwrap();
        let stopped = std::mem::take(&mut a.stop);
        if stopped && r.is_err() { a.jobs.retain(|x| x.id != j.id) }
        else if let Some(x) = a.jobs.iter_mut().find(|x| x.id == j.id) { x.state = match r { Ok(p) => State::Done(p), Err(e) => State::Failed(e) } }
        drop(a);
        tell(NEWS);
    }
    tell(NEWS);
}

/// What ffmpeg says about a file
#[derive(Default, Debug, PartialEq)]
struct About { secs: f32, h264: bool, sound: Option<String>, cover: bool, video: bool, icon: bool, side: u32 }
fn about(t: &str) -> About {
    let mut a = About::default();
    for l in t.lines().map(str::trim) {
        if let Some(d) = l.strip_prefix("Duration: ") {
            let n: Vec<f32> = d.split(',').next().unwrap_or("").split(':').filter_map(|x| x.parse().ok()).collect();
            if let [h, m, s] = n[..] { a.secs = h * 3600.0 + m * 60.0 + s }
        }
        if !l.starts_with("Stream #") { continue; }
        if let Some((_, v)) = l.split_once(": Video: ") {
            if l.contains("(attached pic)") { a.cover = true; continue; }
            if !a.video { a.h264 = v.starts_with("h264") && (v.contains("yuv420p(") || v.contains("yuv420p,")) }
            if a.side == 0 { // "..., 1920x1080 [SAR ...": the longer side
                let n = |x: &str| x.parse::<u32>().ok();
                a.side = v.split([' ', ',']).find_map(|x| { let (w, h) = x.split_once('x')?; Some(n(w)?.max(n(h)?)) }).unwrap_or(0);
            }
            a.video = true;
        }
        if let (None, Some((_, s))) = (&a.sound, l.split_once(": Audio: ")) { a.sound = Some(s.split([' ', ',']).next().unwrap_or("").into()) }
    }
    a
}

/// Everything between the input and the new file's name
fn how(k: usize, to: &str, a: &About) -> Vec<String> {
    let pal = |x: &str, clear: bool| format!("{x}split[a][b];[a]palettegen={}[p];[b][p]paletteuse", if clear { "reserve_transparent=1" } else { "stats_mode=diff" });
    let white = "format=rgba,split[b][f];[b]drawbox=c=white:t=fill:replace=1[w];[w][f]overlay=format=auto"; // see-through becomes white, not black
    let even = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    let mut v: Vec<String> = vec![];
    let mut p = |x: &str| v.extend(x.split(' ').map(String::from));
    let still = matches!(to, "png" | "jpg" | "bmp" | "tiff" | "ico" | "avif" | "tga" | "jp2" | "qoi") || (matches!(to, "gif" | "webp") && k == PICTURE);
    if to == "ico" && !a.icon { // every size Windows asks for, none bigger than the picture
        let mut l: Vec<u32> = [256, 128, 64, 48, 32, 24, 16].into_iter().filter(|s| *s <= a.side).collect();
        if l.is_empty() { l.push(16) }
        let n = l.len();
        let mut f = format!("[0:V:0]format=rgba,pad=max(iw\\,ih):max(iw\\,ih):(ow-iw)/2:(oh-ih)/2:color=black@0,split={n}");
        for i in 0..n { f += &format!("[a{i}]") }
        for (i, s) in l.iter().enumerate() { f += &format!(";[a{i}]scale={s}:{s}:flags=lanczos[b{i}]") }
        p(&format!("-an -filter_complex {f}"));
        for i in 0..n { p(&format!("-map [b{i}]")) }
        p("-frames:v 1 -c:v png");
        return v;
    }
    if still {
        p(if a.icon { "-an -frames:v 1 -vf" } else { "-map 0:v:0 -frames:v 1 -vf" }); // no -map: of an icon with many sizes the biggest
        match to {
            "jpg" => p(&format!("{white},format=yuvj444p -q:v 2")),
            "bmp" => p(&format!("{white},format=bgr24")),
            "webp" => p("format=bgra -c:v libwebp -quality 92"),
            "avif" => p(&format!("{white},format=yuv444p -c:v libaom-av1 -still-picture 1 -crf 18 -b:v 0 -cpu-used 6 -row-mt 1")),
            "tga" => p("format=bgra"),
            "jp2" => p("format=rgba -c:v libopenjpeg"),
            "qoi" => p("format=rgba"),
            "gif" => p(&pal("", true)),
            "ico" => p("scale=min(256\\,iw):min(256\\,ih):force_original_aspect_ratio=decrease,format=rgba,pad=max(iw\\,ih):max(iw\\,ih):(ow-iw)/2:(oh-ih)/2:color=black@0 -c:v png"),
            _ => p("null"),
        }
        if !matches!(to, "ico" | "gif" | "avif") { p("-update 1") }
        return v;
    }
    if to == "gif" { p("-filter_complex"); p(&format!("[0:V:0]{}", pal("fps=15,scale=min(640\\,iw):-2:flags=lanczos,", false))); return v; }
    if to == "webp" { p("-map 0:V:0 -an -vf fps=20,scale=min(640\\,iw):-2:flags=lanczos -c:v libwebp_anim -quality 80 -loop 0"); return v; } // it moves
    if sound(to) {
        p("-map 0:a:0");
        if k == SOUND && a.cover && matches!(to, "mp3" | "m4a" | "flac") { p("-map 0:v:0 -c:v copy -disposition:v:0 attached_pic") } else { p("-vn") }
        p(match to { "mp3" => "-c:a libmp3lame -q:a 0 -id3v2_version 3", "wav" => "-c:a pcm_s16le", "m4a" => "-c:a aac -b:a 256k", "flac" => "-c:a flac", "opus" => "-c:a libopus -b:a 160k", "aac" => "-c:a aac -b:a 256k", "wma" => "-c:a wmav2 -b:a 192k -ac 2", "aiff" => "-c:a pcm_s16be", "ac3" => "-c:a ac3 -b:a 448k",
            "m4r" => "-t 30 -c:a aac -b:a 256k -f ipod", _ => "-c:a libvorbis -q:a 7" }); // a ringtone: 30 seconds, the iPhone takes no more
        return v;
    }
    p("-map 0:V:0 -map 0:a:0? -sn -dn");
    let sound = a.sound.as_deref().unwrap_or("");
    match to {
        "webm" => p(&format!("-c:v libvpx-vp9 -crf 31 -b:v 0 -row-mt 1 -deadline good -cpu-used 4 -pix_fmt yuv420p -vf {even} -c:a libopus -b:a 160k")),
        "avi" => p(&format!("-c:v mpeg4 -vtag xvid -q:v 3 -vf {even},format=yuv420p -c:a libmp3lame -b:a 192k")),
        "wmv" => p(&format!("-c:v wmv2 -q:v 3 -vf {even},format=yuv420p -c:a wmav2 -b:a 192k -ac 2")),
        "mpg" => p(&format!("-c:v mpeg2video -q:v 3 -vf fps=30,{even},format=yuv420p -c:a mp2 -b:a 224k -ac 2 -ar 48000")), // knows only a few speeds
        _ => { // mp4, mov, flv, mkv: what fits is only packed anew, that takes seconds and loses nothing
            if a.h264 { p("-c:v copy") } else { p(&format!("-c:v libx264 -preset medium -crf 20 -vf {even},format=yuv420p")) }
            if sound == "aac" || (sound == "mp3" && to != "flv") { p("-c:a copy") } else { p("-c:a aac -b:a 224k") }
            if !matches!(to, "mkv" | "flv") { p("-movflags +faststart") }
        }
    }
    v
}

/// A name nobody has yet: song.mp3, song (2).mp3
fn free(from: &Path, to: &str) -> PathBuf {
    let stem = from.file_stem().unwrap_or_default().to_string_lossy().to_string();
    (1..).map(|n| from.with_file_name(if n == 1 { format!("{stem}.{to}") } else { format!("{stem} ({n}).{to}") })).find(|p| !p.exists()).unwrap()
}
fn plain(e: &str, a: &About) -> String {
    let has = |x: &str| e.contains(x);
    if has("Permission denied") || has("Read-only") { "Windows does not let Duskayde write in this folder" }
    else if has("No space left") { "The drive is full" }
    else if has("matches no streams") && !a.video { "There is no picture in it" }
    else if has("matches no streams") { "There is no sound in it" }
    else if has("Invalid data") || has("moov atom") { "The file is broken or no real one" }
    else { "This file could not be converted" }.into()
}

/// The child ends when Duskayde ends, however that happens
pub unsafe fn tie(c: &Child) {
    use std::os::windows::io::AsRawHandle;
    static TIE: Mutex<usize> = Mutex::new(0);
    let mut j = TIE.lock().unwrap();
    if *j == 0 {
        let h = CreateJobObjectW(null(), null());
        let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(h, JobObjectExtendedLimitInformation, &i as *const _ as *const c_void, size_of_val(&i) as u32);
        *j = h as usize;
    }
    AssignProcessToJobObject(*j as HANDLE, c.as_raw_handle() as HANDLE);
}

fn run(from: &Path, to: &str, id: usize) -> Result<PathBuf, String> {
    let k = kind(from).ok_or("Duskayde does not know this kind of file")?;
    if !from.is_file() { return Err("The file is gone".into()); }
    let exe = tool().ok_or("The converter (tools\\ffmpeg.exe) is missing")?;
    let quiet = 0x0800_0000 | BELOW_NORMAL_PRIORITY_CLASS; // no window, and a game comes first
    let mut a = Command::new(&exe).args(["-hide_banner", "-nostdin", "-i"]).arg(from).creation_flags(quiet).stdin(Stdio::null()).output().map(|o| about(&String::from_utf8_lossy(&o.stderr))).map_err(|_| "The converter did not start")?;
    a.icon = ext(from) == "ico";
    if sound(to) && a.sound.is_none() { return Err("There is no sound in it".into()); }
    let tmp = from.with_file_name(format!("Duskayde is converting {}-{id}.{to}", std::process::id()));
    if tmp.exists() { return Err("A file from before is in the way".into()); }
    let mut c = Command::new(&exe);
    c.args(["-hide_banner", "-loglevel", "error", "-progress", "pipe:1", "-n"]);
    // a % in the name of a picture would mean "a row of numbered pictures"
    let pipe = k == PICTURE && from.to_string_lossy().contains('%');
    if pipe { c.args(["-i", "pipe:0"]).stdin(fs::File::open(from).map_err(|_| "The file can't be opened")?); } else { c.arg("-nostdin").arg("-i").arg(from).stdin(Stdio::null()); }
    let mut c = c.args(how(k, to, &a)).arg(&tmp).creation_flags(quiet).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| "The converter did not start")?;
    unsafe { tie(&c) }
    let (out, mut err) = (c.stdout.take().unwrap(), c.stderr.take().unwrap());
    let said = std::thread::spawn(move || { let mut b = vec![]; let _ = err.read_to_end(&mut b); String::from_utf8_lossy(&b).to_string() });
    { let mut x = ALL.lock().unwrap(); if x.stop { let _ = c.kill(); } x.child = Some(c); }
    for l in BufReader::new(out).lines().map_while(Result::ok) {
        let Some(us) = l.strip_prefix("out_time_us=").and_then(|x| x.parse::<f32>().ok()) else { continue };
        if a.secs <= 0.0 { continue; }
        let part = (us / 1e6 / a.secs).clamp(0.0, 0.99);
        let mut x = ALL.lock().unwrap();
        let Some(j) = x.jobs.iter_mut().find(|j| j.id == id) else { continue };
        let new = (part * 100.0) as i32 != (j.part * 100.0) as i32;
        j.part = part;
        drop(x);
        if new { tell(NEWS) }
    }
    let mut c = ALL.lock().unwrap().child.take().unwrap();
    let ok = c.wait().is_ok_and(|s| s.success());
    let said = said.join().unwrap_or_default();
    if ok && fs::metadata(&tmp).is_ok_and(|m| m.len() > 0) {
        let new = free(from, to);
        if fs::rename(&tmp, &new).is_ok() { return Ok(new); }
    }
    let _ = fs::remove_file(&tmp); // ours, half done
    Err(plain(&said, &a))
}

// ---------------------------------------------------------------- the right click
const ASK: usize = 0x4E44_4356;
/// Duskayde.exe --convert mp3 "file": the running Duskayde does it, else we do it here
pub unsafe fn from_menu(h: HWND, to: &str, file: &str) {
    if !h.is_null() {
        let t: Vec<u16> = format!("{to}|{file}").encode_utf16().collect();
        let d = COPYDATASTRUCT { dwData: ASK, cbData: t.len() as u32 * 2, lpData: t.as_ptr() as *mut c_void };
        let mut r = 0;
        if SendMessageTimeoutW(h, WM_COPYDATA, 0, &d as *const _ as isize, SMTO_ABORTIFHUNG, 5000, &mut r) != 0 && r == 1 { return; }
    }
    let m = CreateMutexW(null(), 0, wide("Local\\DuskaydeConvert").as_ptr()); // many files at once: one after the other
    WaitForSingleObject(m, INFINITE);
    let r = made(to).ok_or_else(|| "Duskayde can't make this".to_string()).and_then(|to| run(Path::new(file), to, 0));
    ReleaseMutex(m);
    if let (Err(e), Ok(d)) = (&r, std::env::var("DUSKAYDE_DATA")) { let _ = fs::write(Path::new(&d).join("convert-error.txt"), e); return; } // a test shows no window
    if let Err(e) = r { MessageBoxW(null_mut(), crate::ar::wide(&format!("{}\n\n{e}", name(Path::new(file)))).as_ptr(), crate::ar::wide("Duskayde \u{b7} CONVERT").as_ptr(), MB_ICONWARNING | MB_SETFOREGROUND | crate::ar::side()); }
}
fn made(to: &str) -> Option<&'static str> { KINDS.iter().flat_map(|k| k.makes).find(|x| **x == to).copied() }
/// WM_COPYDATA came: 1 = taken
pub unsafe fn asked(lp: isize) -> isize {
    let d = &*(lp as *const COPYDATASTRUCT);
    if d.dwData != ASK || d.lpData.is_null() || d.cbData > 80_000 { return 0; }
    let t = String::from_utf16_lossy(std::slice::from_raw_parts(d.lpData as *const u16, d.cbData as usize / 2));
    let Some((to, f)) = t.split_once('|') else { return 0 };
    let Some(to) = made(to) else { return 0 };
    add(vec![f.into()], to, true);
    1
}

fn classes() -> String { if std::env::var("DUSKAYDE_DATA").is_ok() { r"Software\DuskaydeTest\Classes" } else { r"Software\Classes" }.into() }
unsafe fn set(key: &str, name: &str, v: &str) -> bool {
    let (v, n) = (wide(v), wide(name)); // no name = the key's own value
    RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr() as *const c_void, v.len() as u32 * 2) == 0
}
unsafe fn get(key: &str, name: &str) -> Option<String> {
    let (mut b, mut n) = (vec![0u16; 2048], 4096u32);
    (RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut c_void, &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
unsafe fn menu_away(c: &str, name: &str) {
    for k in &KINDS { for e in k.takes { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&format!(r"{c}\SystemFileAssociations\.{e}\shell\{name}")).as_ptr()); } }
    RegDeleteTreeW(HKEY_CURRENT_USER, wide(&format!(r"{c}\{name}")).as_ptr());
}
/// "Convert with Duskayde" on every kind of file it can read: one list per ending, for this user only
pub unsafe fn menu(on: bool) {
    let c = classes();
    let exe = std::env::current_exe().unwrap_or_default().display().to_string();
    // for what they are made of now; an older or moved Duskayde wrote something else
    let sign = format!("3|{exe}|{}", KINDS.iter().map(|k| format!("{}>{}", k.takes.join(","), k.makes.join(","))).collect::<Vec<_>>().join(";"));
    if get(&format!(concat!(r"{}\", old!(), ".Convert"), c), "Made").is_some() { menu_away(&c, concat!(old!(), ".Convert")) } // as it was called until 2.27
    let there = get(&format!(r"{c}\Duskayde.Convert"), "Made");
    if on && there.as_deref() == Some(&sign) || !on && there.is_none() { return; }
    menu_away(&c, "Duskayde.Convert");
    if !on { return; }
    for k in &KINDS { for e in k.takes {
        let list = format!(r"Duskayde.Convert\{e}");
        for (i, to) in k.makes.iter().filter(|m| !same(m, e)).enumerate() {
            let v = format!(r"{c}\{list}\shell\{i:02}{to}");
            let label = if k.glyph == KINDS[3].glyph && sound(to) { format!("{}  (only the sound)", to.to_uppercase()) } else { to.to_uppercase() };
            set(&v, "MUIVerb", &label);
            set(&v, "MultiSelectModel", "Player"); // more than 15 files too
            set(&format!(r"{v}\command"), "", &format!("\"{exe}\" --convert {to} \"%1\""));
        }
        let v = format!(r"{c}\SystemFileAssociations\.{e}\shell\Duskayde.Convert");
        set(&v, "MUIVerb", "Convert with Duskayde");
        set(&v, "Icon", &format!("{exe},0"));
        set(&v, "MultiSelectModel", "Player");
        set(&v, "ExtendedSubCommandsKey", &list);
    } }
    set(&format!(r"{c}\Duskayde.Convert"), "Made", &sign);
}
/// What a picked kind can become; a format all of them already have is left out
pub fn offers(k: usize, l: &[PathBuf]) -> Vec<&'static str> {
    KINDS[k].makes.iter().copied().filter(|m| !l.iter().filter(|p| kind(p) == Some(k)).all(|p| same(m, &ext(p)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_ffmpeg_says() {
        let a = about("  Duration: 00:01:02.50, start: 0.0, bitrate: 1 kb/s\n  Stream #0:0(und): Video: h264 (High) (avc1), yuv420p(tv, bt709), 1920x1080\n  Stream #0:1(und): Audio: aac (LC), 48000 Hz");
        assert_eq!(a, About { secs: 62.5, h264: true, sound: Some("aac".into()), cover: false, video: true, icon: false, side: 1920 });
        let b = about("  Duration: N/A, start\n  Stream #0:0: Audio: flac, 44100 Hz\n  Stream #0:1: Video: mjpeg (Baseline), yuvj444p, 500x500 (attached pic)");
        assert!(b.cover && !b.video && b.secs == 0.0);
        assert!(!about("Stream #0:0: Video: h264 (High 10), yuv420p10le(tv), 1x1").h264);
    }
    #[test]
    fn packs_anew_when_it_fits() {
        let a = About { h264: true, sound: Some("aac".into()), video: true, ..About::default() };
        let v = how(3, "mp4", &a).join(" ");
        assert!(v.contains("-c:v copy") && v.contains("-c:a copy"));
        assert!(how(3, "mp4", &About::default()).join(" ").contains("libx264"));
    }
    #[test]
    fn kinds_are_told_apart() {
        assert!(KINDS.iter().all(|k| k.makes.len() <= 16)); // the right click shows no more
        assert_eq!(kind(Path::new("a.JPG")), Some(0));
        assert_eq!(kind(Path::new("a.txt")), None);
        assert!(!offers(0, &["a.jpeg".into(), "b.jpg".into()]).contains(&"jpg"));
        assert!(offers(0, &["a.png".into(), "b.jpg".into()]).contains(&"jpg"));
    }
}
