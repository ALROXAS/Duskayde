//! The call you are in: who is there, who talks, and your own microphone and headphones in it. Only the official way: Discord's own pipe on
//! this PC, after you said yes in Discord itself. Nothing touches Discord before you press CONNECT. Duskayde reads no messages and writes none,
//! and nothing of it leaves this PC. What Discord gives us to come back with is locked by Windows for your account (call.dat).
use crate::{json::{json, J}, start::wrote, tune::test};
use std::{fs, io::{Read, Write}, os::windows::io::AsRawHandle, path::{Path, PathBuf}, process::Stdio, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*, System::Pipes::{GetNamedPipeServerProcessId, PeekNamedPipe}, UI::WindowsAndMessaging::{PostMessageW, WM_APP}};

/// Only where it is allowed so far: Discord lets an app do this only for its testers
pub const HERE: bool = cfg!(all(private, not(plus)));
/// To the notch: something in it is not what it was
pub const TOLD: u32 = WM_APP + 12;
const TOKEN: &str = "https://discord.com/api/oauth2/token";
const BACK: &str = "http://127.0.0.1"; // stands in the app on Discord's page; nobody ever goes there
const SCOPES: &str = r#"["rpc","rpc.voice.read","rpc.voice.write"]"#;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Who { pub id: String, pub name: String, pub face: String, pub talks: bool, pub mute: bool, pub deaf: bool, pub vol: u16, pub quiet: bool, pub set: Option<Instant> } // vol, quiet: how loud they are for you, 0 - 200; set: you just changed it here
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Link { Off, Ask, Asking, Bad(&'static str), Away, On }
#[derive(Clone, PartialEq, Debug)]
pub struct State { pub link: Link, pub room: Option<String>, pub name: String, pub l: Vec<Who>, pub mute: bool, pub deaf: bool, pub me: String }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Connect, Mute, Deaf, Leave }

static NOW: Mutex<State> = Mutex::new(State { link: Link::Off, room: None, name: String::new(), l: vec![], mute: false, deaf: false, me: String::new() });
static DO: Mutex<Vec<Do>> = Mutex::new(vec![]);
/// How loud somebody shall be: only the newest wish for each one goes out
static LOUD: Mutex<Vec<(String, u16, bool)>> = Mutex::new(vec![]);
/// Who came and who went, for a word in the notch
static NEWS: Mutex<Vec<(String, bool)>> = Mutex::new(vec![]);
static WANT: AtomicBool = AtomicBool::new(false);
static RUNS: AtomicBool = AtomicBool::new(false);
static WIN: AtomicIsize = AtomicIsize::new(0);

fn id() -> String { if test().is_some() { std::env::var("DUSKAYDE_CALL").map_or(String::new(), |_| "1".into()) } else if HERE { crate::extra::CALL.into() } else { String::new() } }
/// Is there an app of ours at Discord at all
pub fn there() -> bool { HERE && !id().is_empty() }
pub fn now() -> State { NOW.lock().unwrap().clone() }
pub fn inside() -> bool { let n = NOW.lock().unwrap(); n.link == Link::On && n.room.is_some() }
pub fn news() -> Vec<(String, bool)> { std::mem::take(&mut *NEWS.lock().unwrap()) }
pub fn ask(d: Do) { DO.lock().unwrap().push(d) }
/// One of the others louder or quieter, for you alone, like the slider in Discord
pub fn loud(id: &str, vol: u16, quiet: bool) {
    let vol = vol.min(200);
    if let Some(x) = NOW.lock().unwrap().l.iter_mut().find(|x| x.id == id) { (x.vol, x.quiet, x.set) = (vol, quiet, Some(Instant::now())) }
    let mut l = LOUD.lock().unwrap();
    match l.iter_mut().find(|x| x.0 == id) { Some(x) => (x.1, x.2) = (vol, quiet), None => l.push((id.into(), vol, quiet)) }
}
fn tell() { unsafe { PostMessageW(WIN.load(Relaxed) as *mut _, TOLD, 0, 0); } }
fn change(f: impl FnOnce(&mut State)) { let other = { let mut n = NOW.lock().unwrap(); let old = n.clone(); f(&mut n); *n != old }; if other { tell() } }
fn link(l: Link) { change(|n| { if l != Link::On { n.room = None; n.l.clear() } n.link = l }) }

/// On or off, as the settings say. One thread, and only while it is on
pub fn want(on: bool, dir: &Path, win: isize) {
    WIN.store(win, Relaxed);
    let on = on && there();
    WANT.store(on, Relaxed);
    if !on || RUNS.swap(true, Relaxed) { return; }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || { round(&dir); link(Link::Off); RUNS.store(false, Relaxed) });
}
fn wanted() -> bool { WANT.load(Relaxed) }
fn rest(ms: u64) { let t = Instant::now(); while wanted() && t.elapsed() < Duration::from_millis(ms) && DO.lock().unwrap().is_empty() { std::thread::sleep(Duration::from_millis(100)) } }

fn round(dir: &Path) {
    while wanted() {
        let asked = { let mut d = DO.lock().unwrap(); let x = d.contains(&Do::Connect); d.clear(); x };
        let Some(key) = load(dir) else {
            if !asked { if !matches!(now().link, Link::Bad(_)) { link(Link::Ask) } rest(60_000); continue; }
            link(Link::Asking);
            match first(dir) { Ok(k) => { save(dir, &k); wrote(dir, "call: connected to Discord") } Err(e) => { wrote(dir, &format!("call: not connected, {e}")); link(Link::Bad(e)) } }
            continue;
        };
        let Some(mut p) = Pipe::open() else { link(Link::Away); rest(4000); continue };
        match serve(dir, &mut p, key) {
            End::Gone => { link(Link::Away); rest(4000) }
            End::Refused => { let _ = fs::remove_file(dir.join("call.dat")); wrote(dir, "call: Discord no longer knows us"); link(Link::Ask) }
        }
    }
}

// ---------------------------------------------------------------- Discord's pipe
struct Pipe { f: fs::File, buf: Vec<u8>, n: u32 }
impl Pipe {
    fn open() -> Option<Pipe> {
        let l: Vec<String> = match std::env::var("DUSKAYDE_CALL") { Ok(x) if test().is_some() => vec![format!(r"\\.\pipe\{x}")], _ => (0..10).map(|i| format!(r"\\.\pipe\discord-ipc-{i}")).collect() };
        for x in l {
            let Ok(f) = fs::OpenOptions::new().read(true).write(true).open(&x) else { continue };
            // any program may call its pipe like that: what lets us in goes to Discord only
            if test().is_none() {
                let mut pid = 0;
                unsafe { GetNamedPipeServerProcessId(f.as_raw_handle() as _, &mut pid) };
                let exe = unsafe { crate::game::path_of(pid) }.to_lowercase();
                if !matches!(exe.rsplit('\\').next(), Some("discord.exe" | "discordptb.exe" | "discordcanary.exe")) { continue; }
            }
            let mut p = Pipe { f, buf: vec![], n: 0 };
            if !p.send(0, &format!(r#"{{"v":1,"client_id":"{}"}}"#, id())) { continue; }
            let t = Instant::now();
            while t.elapsed().as_secs() < 8 && wanted() { match p.recv(200) { Ok(Some(j)) if j.get("evt").str() == "READY" => return Some(p), Ok(_) => {} Err(()) => break } }
        }
        None
    }
    fn send(&mut self, op: u32, t: &str) -> bool {
        let mut b = op.to_le_bytes().to_vec();
        b.extend((t.len() as u32).to_le_bytes());
        b.extend(t.as_bytes());
        self.f.write_all(&b).is_ok()
    }
    /// Asks for something; the answer carries the same number
    fn cmd(&mut self, cmd: &str, args: &str, evt: &str) -> Option<String> {
        self.n += 1;
        let n = format!("d{}", self.n);
        let evt = if evt.is_empty() { String::new() } else { format!(r#","evt":"{evt}""#) };
        self.send(1, &format!(r#"{{"cmd":"{cmd}","nonce":"{n}","args":{args}{evt}}}"#)).then_some(n)
    }
    /// The next word of Discord, or nothing within that time. Err = it is gone
    fn recv(&mut self, ms: u64) -> Result<Option<J>, ()> {
        let t = Instant::now();
        loop {
            if self.buf.len() >= 8 {
                let at = |i: usize| u32::from_le_bytes(self.buf[i..i + 4].try_into().unwrap());
                let (op, len) = (at(0), at(4) as usize);
                if len > 8 << 20 { return Err(()); }
                if self.buf.len() >= 8 + len {
                    let text = String::from_utf8_lossy(&self.buf[8..8 + len]).to_string();
                    self.buf.drain(..8 + len);
                    match op { 1 => return Ok(Some(json(&text))), 2 => return Err(()), 3 => { self.send(4, &text); } _ => {} }
                    continue;
                }
            }
            let mut there = 0;
            if unsafe { PeekNamedPipe(self.f.as_raw_handle() as _, null_mut(), 0, null_mut(), &mut there, null_mut()) } == 0 { return Err(()); }
            if there == 0 {
                if t.elapsed() >= Duration::from_millis(ms) { return Ok(None); }
                std::thread::sleep(Duration::from_millis(ms.clamp(1, 25)));
                continue;
            }
            let mut b = vec![0; there as usize];
            let n = self.f.read(&mut b).map_err(|_| ())?;
            self.buf.extend(&b[..n]);
        }
    }
    /// The answer to this number; what else comes meanwhile is not for us yet
    fn answer(&mut self, n: &str, secs: u64) -> Result<J, &'static str> {
        let t = Instant::now();
        while t.elapsed().as_secs() < secs && wanted() {
            match self.recv(200) {
                Ok(Some(j)) if j.get("nonce").str() == n => return Ok(j),
                Ok(_) => {}
                Err(()) => return Err("Discord closed"),
            }
        }
        Err("Discord did not answer")
    }
}

// ---------------------------------------------------------------- the key
struct Key { access: String, again: String, until: u64 }
fn secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// Locked and opened by Windows, for this account on this PC only
fn lock(b: &[u8], open: bool) -> Option<Vec<u8>> {
    let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut o = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if open { CryptUnprotectData(&i, null_mut(), null(), null(), null(), 1, &mut o) } else { CryptProtectData(&i, null(), null(), null(), null(), 1, &mut o) };
        if ok == 0 || o.pbData.is_null() { return None; }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        LocalFree(o.pbData as _);
        Some(v)
    }
}
fn save(dir: &Path, k: &Key) { if let Some(b) = lock(format!("{}\n{}\n{}", k.access, k.again, k.until).as_bytes(), false) { let _ = fs::write(dir.join("call.dat"), b); } }
fn load(dir: &Path) -> Option<Key> {
    let t = String::from_utf8(lock(&fs::read(dir.join("call.dat")).ok()?, true)?).ok()?;
    let mut l = t.split('\n');
    Some(Key { access: l.next()?.into(), again: l.next()?.into(), until: l.next()?.parse().ok()? })
}
fn web(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// What is secret goes to curl through its input: nobody reads it in the list of programs
fn post(dir: &Path, body: &str) -> Result<Key, String> {
    let t = match test() {
        Some(d) => { let _ = fs::write(d.join("call-post.txt"), body); fs::read_to_string(d.join("call-token.txt")).unwrap_or_default() }
        None => {
            let mut c = crate::extras::hidden("curl.exe").args(["-s", "-m", "20", "--connect-timeout", "10", "--proto", "=https", "-X", "POST", "-H", "Content-Type: application/x-www-form-urlencoded", "-d", "@-", "--", TOKEN])
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "no curl")?;
            if let Some(mut i) = c.stdin.take() { let _ = i.write_all(body.as_bytes()); }
            String::from_utf8_lossy(&c.wait_with_output().map_err(|_| "no answer")?.stdout).to_string()
        }
    };
    let j = json(&t);
    let k = Key { access: j.get("access_token").str().into(), again: j.get("refresh_token").str().into(), until: secs() + j.get("expires_in").num() as u64 };
    if !k.access.is_empty() { return Ok(k); }
    let e = format!("{} {}", j.get("error").str(), j.get("error_description").str());
    wrote(dir, &format!("call: Discord answers {}", if e.trim().is_empty() { "nothing" } else { e.trim() }));
    Err(j.get("error").str().into())
}
/// The first time: Discord shows its own window, you say yes there
fn first(dir: &Path) -> Result<Key, &'static str> {
    let mut p = Pipe::open().ok_or("Open Discord first")?;
    let mut r = [0u8; 32];
    unsafe { BCryptGenRandom(null_mut(), r.as_mut_ptr(), 32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    let secret: String = r.iter().map(|b| format!("{b:02x}")).collect();
    let n = p.cmd("AUTHORIZE", &format!(r#"{{"client_id":"{}","scopes":{SCOPES},"code_challenge":"{}","code_challenge_method":"S256"}}"#, id(), crate::selfup::base64(&crate::selfup::sha(secret.as_bytes()))), "").ok_or("Discord closed")?;
    let a = p.answer(&n, 180)?;
    let code = a.get("data").get("code").str();
    if code.is_empty() {
        wrote(dir, &format!("call: Discord says {} {}", a.get("data").get("code").num(), a.get("data").get("message").str()));
        return Err("You or Discord said no");
    }
    let body = format!("grant_type=authorization_code&client_id={}&code={}&code_verifier={secret}", id(), web(code));
    // their page does not say whether a code from the pipe needs the address
    post(dir, &format!("{body}&redirect_uri={}", web(BACK))).or_else(|_| post(dir, &body)).map_err(|_| "Discord did not let us in")
}
fn renew(dir: &Path, k: &Key) -> Result<Key, String> {
    let mut n = post(dir, &format!("grant_type=refresh_token&client_id={}&refresh_token={}", id(), web(&k.again)))?;
    if n.again.is_empty() { n.again = k.again.clone() }
    save(dir, &n);
    Ok(n)
}

// ---------------------------------------------------------------- in the call
enum End { Gone, Refused }
const ROOM: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];
fn who(j: &J) -> Who {
    let (u, v) = (j.get("user"), j.get("voice_state"));
    let on = |k: &str| v.get(k).num() > 0.0;
    let name = [j.get("nick").str(), u.get("global_name").str(), u.get("username").str()].into_iter().find(|x| !x.is_empty()).unwrap_or("?");
    Who { id: u.get("id").str().into(), name: name.into(), face: u.get("avatar").str().into(), talks: false, mute: on("mute") || on("self_mute"), deaf: on("deaf") || on("self_deaf"),
        vol: if let J::N(n) = j.get("volume") { n.clamp(0.0, 200.0).round() as u16 } else { 100 }, quiet: j.get("mute").num() > 0.0, set: None }
}
/// The same one, told anew: they still talk if they did, and what you changed a moment ago is not undone by an older word
fn anew(old: &Who, x: Who) -> Who {
    let mine = old.set.is_some_and(|t| t.elapsed().as_millis() < 1500);
    Who { talks: old.talks && !x.mute, vol: if mine { old.vol } else { x.vol }, quiet: if mine { old.quiet } else { x.quiet }, set: old.set.filter(|_| mine), ..x }
}
/// What Discord tells changes what we know
fn hear(s: &mut State, j: &J, news: &mut Vec<(String, bool)>) {
    let d = j.get("data");
    let evt = j.get("evt").str();
    match (j.get("cmd").str(), evt) {
        (_, "ERROR") => {}
        ("GET_SELECTED_VOICE_CHANNEL", _) => {
            let room = d.get("id").str();
            if room.is_empty() { (s.room, s.l) = (None, vec![]); return; }
            let was = std::mem::take(&mut s.l);
            (s.room, s.name) = (Some(room.into()), d.get("name").str().into());
            s.l = d.get("voice_states").arr().iter().map(who).filter(|x| !x.id.is_empty()).map(|x| match was.iter().find(|o| o.id == x.id) { Some(o) => anew(o, x), None => x }).collect();
        }
        ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | (_, "VOICE_SETTINGS_UPDATE") => {
            for (k, v) in d.obj() { if let J::N(n) = v { match k.as_str() { "mute" => s.mute = *n > 0.0, "deaf" => s.deaf = *n > 0.0, _ => {} } } }
        }
        ("DISPATCH", "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE") => {
            let x = who(d);
            if x.id.is_empty() { return; }
            match s.l.iter_mut().find(|o| o.id == x.id) { Some(o) => *o = anew(o, x), None => { news.push((x.name.clone(), true)); s.l.push(x) } }
        }
        ("DISPATCH", "VOICE_STATE_DELETE") => { let x = who(d); if let Some(i) = s.l.iter().position(|o| o.id == x.id) { news.push((s.l.remove(i).name, false)) } }
        ("DISPATCH", "SPEAKING_START" | "SPEAKING_STOP") => { let u = d.get("user_id").str(); if let Some(o) = s.l.iter_mut().find(|o| o.id == u) { o.talks = evt == "SPEAKING_START" } }
        _ => {}
    }
}
fn follow(p: &mut Pipe, room: &str, on: bool) { for e in ROOM { p.cmd(if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, &format!(r#"{{"channel_id":"{room}"}}"#), e); } }
fn serve(dir: &Path, p: &mut Pipe, mut key: Key) -> End {
    if key.until < secs() + 86_400 { match renew(dir, &key) { Ok(k) => key = k, Err(e) if e == "invalid_grant" => return End::Refused, Err(_) => {} } } // no internet: the old one may still do
    let enter = |p: &mut Pipe, k: &Key| { let n = p.cmd("AUTHENTICATE", &format!(r#"{{"access_token":"{}"}}"#, k.access), "").ok_or(())?; p.answer(&n, 15).map_err(|_| ()) };
    let mut me = match enter(p, &key) { Ok(j) => j, Err(()) => return End::Gone };
    if me.get("evt").str() == "ERROR" {
        match renew(dir, &key) { Ok(k) => key = k, Err(e) if e.is_empty() => return End::Gone, Err(_) => return End::Refused }
        me = match enter(p, &key) { Ok(j) => j, Err(()) => return End::Gone };
        if me.get("evt").str() == "ERROR" { return End::Refused; }
    }
    let mine = me.get("data").get("user").get("id").str().to_string();
    change(|s| s.me = mine.clone());
    LOUD.lock().unwrap().clear();
    for (c, e) in [("SUBSCRIBE", "VOICE_CHANNEL_SELECT"), ("SUBSCRIBE", "VOICE_SETTINGS_UPDATE"), ("GET_VOICE_SETTINGS", ""), ("GET_SELECTED_VOICE_CHANNEL", "")] { if p.cmd(c, "{}", e).is_none() { return End::Gone; } }
    link(Link::On);
    let mut room: Option<String> = None;
    let mut sent = Instant::now();
    while wanted() {
        if sent.elapsed().as_millis() >= 50 { // a slider on its way: some 20 words a second are enough
            for (id, v, q) in std::mem::take(&mut *LOUD.lock().unwrap()) {
                if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) { continue; }
                p.cmd("SET_USER_VOICE_SETTINGS", &format!(r#"{{"user_id":"{id}","volume":{v},"mute":{q}}}"#), "");
                sent = Instant::now();
            }
        }
        for d in std::mem::take(&mut *DO.lock().unwrap()) {
            let n = now();
            match d {
                Do::Connect => None,
                Do::Mute => p.cmd("SET_VOICE_SETTINGS", &format!(r#"{{"mute":{}}}"#, !n.mute), ""),
                Do::Deaf => p.cmd("SET_VOICE_SETTINGS", &format!(r#"{{"deaf":{}}}"#, !n.deaf), ""),
                Do::Leave => p.cmd("SELECT_VOICE_CHANNEL", r#"{"channel_id":null}"#, ""),
            };
        }
        let j = match p.recv(if room.is_some() { 25 } else { 250 }) { Ok(Some(j)) => j, Ok(None) => continue, Err(()) => return End::Gone };
        if j.get("evt").str() == "VOICE_CHANNEL_SELECT" && j.get("cmd").str() == "DISPATCH" { p.cmd("GET_SELECTED_VOICE_CHANNEL", "{}", ""); continue; }
        if j.get("evt").str() == "ERROR" && j.get("cmd").str() == "SET_USER_VOICE_SETTINGS" { // not done: show again how it really is
            wrote(dir, &format!("call: loudness of somebody, Discord says {} {}", j.get("data").get("code").num(), j.get("data").get("message").str()));
            for x in &mut NOW.lock().unwrap().l { x.set = None }
            p.cmd("GET_SELECTED_VOICE_CHANNEL", "{}", "");
            continue;
        }
        let mut news = vec![];
        change(|s| hear(s, &j, &mut news));
        let n = now();
        news.retain(|x| n.l.iter().all(|o| o.id != mine || o.name != x.0)); // not about yourself
        if !news.is_empty() { NEWS.lock().unwrap().extend(news); tell() }
        if n.room != room {
            if let Some(r) = &room { follow(p, r, false) }
            if let Some(r) = &n.room { follow(p, r, true); p.cmd("GET_SELECTED_VOICE_CHANNEL", "{}", ""); } // who came between the two
            room = n.room;
        }
        for x in &n.l { face(dir, x) }
    }
    End::Gone
}

// ---------------------------------------------------------------- faces
/// Where the picture of somebody lies; None = they have none
pub fn face_of(dir: &Path, x: &Who) -> Option<PathBuf> {
    let ok = !x.face.is_empty() && x.id.bytes().all(|b| b.is_ascii_digit()) && x.face.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    ok.then(|| dir.join("faces").join(format!("{}-{}.png", x.id, x.face)))
}
/// Fetched once from Discord, one after the other. Pictures of old calls go after a month
fn face(dir: &Path, x: &Who) {
    static ASKED: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
    let Some(f) = face_of(dir, x) else { return };
    { let mut a = ASKED.lock().unwrap(); if a.contains(&f) { return; } a.push(f.clone()); }
    if f.is_file() || test().is_some() { return; }
    let url = format!("https://cdn.discordapp.com/avatars/{}/{}.png?size=128", x.id, x.face);
    std::thread::spawn(move || {
        let d = f.parent().unwrap();
        let _ = fs::create_dir_all(d);
        if let Ok(l) = fs::read_dir(d) { for e in l.flatten() { if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() > 30 * 86_400)) { let _ = fs::remove_file(e.path()); } } }
        let part = f.with_extension("part");
        let ok = crate::extras::hidden("curl.exe").args(["-s", "-f", "-m", "20", "--proto", "=https", "--max-filesize", "400000", "-o"]).arg(&part).arg("--").arg(&url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if ok && fs::rename(&part, &f).is_ok() { tell() } else { let _ = fs::remove_file(part); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn empty() -> State { State { link: Link::On, room: None, name: String::new(), l: vec![], mute: false, deaf: false, me: String::new() } }
    #[test]
    fn a_call_as_discord_tells_it() {
        let (mut s, mut n) = (empty(), vec![]);
        let one = |id: &str, nick: &str, m: bool| format!(r#"{{"nick":"{nick}","mute":false,"volume":100,"voice_state":{{"mute":false,"deaf":false,"self_mute":{m},"self_deaf":false,"suppress":false}},"user":{{"id":"{id}","username":"u{id}","avatar":"ab{id}","bot":false}}}}"#);
        let mut h = |s: &mut State, t: String| hear(s, &json(&t), &mut n);
        h(&mut s, format!(r#"{{"cmd":"GET_SELECTED_VOICE_CHANNEL","data":{{"id":"77","name":"Lounge","voice_states":[{},{}]}},"evt":null}}"#, one("1", "Me", false), one("2", "", true)));
        assert_eq!((s.room.as_deref(), s.name.as_str(), s.l.len(), s.l[1].name.as_str(), s.l[1].mute, s.l[0].mute), (Some("77"), "Lounge", 2, "u2", true, false));
        h(&mut s, r#"{"cmd":"DISPATCH","evt":"SPEAKING_START","data":{"user_id":"1"}}"#.into());
        assert!(s.l[0].talks && !s.l[1].talks);
        h(&mut s, format!(r#"{{"cmd":"DISPATCH","evt":"VOICE_STATE_CREATE","data":{}}}"#, one("3", "Three", false)));
        h(&mut s, format!(r#"{{"cmd":"DISPATCH","evt":"VOICE_STATE_UPDATE","data":{}}}"#, one("1", "Me", true)));
        assert!(s.l.len() == 3 && s.l[0].mute && !s.l[0].talks, "who is silent does not talk");
        h(&mut s, format!(r#"{{"cmd":"DISPATCH","evt":"VOICE_STATE_DELETE","data":{}}}"#, one("2", "", true)));
        h(&mut s, r#"{"cmd":"DISPATCH","evt":"VOICE_SETTINGS_UPDATE","data":{"mute":true,"deaf":false}}"#.into());
        h(&mut s, r#"{"cmd":"DISPATCH","evt":"VOICE_SETTINGS_UPDATE","data":{"input":{"volume":9}}}"#.into());
        assert!(s.mute && !s.deaf && s.l.len() == 2);
        h(&mut s, r#"{"cmd":"GET_SELECTED_VOICE_CHANNEL","data":{"message":"no"},"evt":"ERROR"}"#.into());
        assert!(s.room.is_some(), "an error says nothing about the call");
        h(&mut s, r#"{"cmd":"GET_SELECTED_VOICE_CHANNEL","data":null}"#.into());
        assert!(s.room.is_none() && s.l.is_empty());
        assert_eq!(n, [("Three".to_string(), true), ("u2".to_string(), false)]);
    }
    #[test]
    fn how_loud_somebody_is() {
        let (mut s, mut n) = (empty(), vec![]);
        let one = |v: &str| format!(r#"{{"nick":"A",{v}"voice_state":{{}},"user":{{"id":"2","username":"a"}}}}"#);
        let say = |s: &mut State, n: &mut Vec<_>, v: &str| hear(s, &json(&format!(r#"{{"cmd":"DISPATCH","evt":"VOICE_STATE_UPDATE","data":{}}}"#, one(v))), n);
        say(&mut s, &mut n, r#""volume":140,"mute":true,"#);
        assert_eq!((s.l[0].vol, s.l[0].quiet), (140, true));
        s.l[0].vol = 60; s.l[0].set = Some(Instant::now());
        say(&mut s, &mut n, r#""volume":140,"mute":true,"#);
        assert_eq!(s.l[0].vol, 60, "what you just did is newer");
        s.l[0].set = None;
        say(&mut s, &mut n, "");
        assert_eq!((s.l[0].vol, s.l[0].quiet), (100, false));
    }
    #[test]
    fn the_key_is_locked_and_opens_again() {
        let d = std::env::temp_dir().join(format!("dk-call-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        save(&d, &Key { access: "abc".into(), again: "def".into(), until: 9 });
        let b = fs::read(d.join("call.dat")).unwrap();
        assert!(!b.windows(3).any(|w| w == b"abc" || w == b"def"));
        let k = load(&d).unwrap();
        assert_eq!((k.access.as_str(), k.again.as_str(), k.until), ("abc", "def", 9));
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn only_clean_names_become_files_and_addresses() {
        let w = |id: &str, f: &str| Who { id: id.into(), face: f.into(), ..Default::default() };
        let d = Path::new("x");
        assert!(face_of(d, &w("12", "a_9f")).is_some() && face_of(d, &w("12", "")).is_none() && face_of(d, &w("..", "a")).is_none() && face_of(d, &w("1", r"..\a")).is_none());
        assert_eq!(web("a b/ü~"), "a%20b%2F%C3%BC~");
    }
}
