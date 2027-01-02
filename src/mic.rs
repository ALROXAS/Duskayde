//! MICROPHONE: a good preset for Equalizer APO from what you say about your microphone and from how your own voice sounds, and a guard that
//! brings the microphone back when Windows forgot that it belongs to Equalizer APO. What the presets know comes from real microphones
//! that were measured and corrected until they were good: dynamic, condenser and headset, near and far.
use crate::{dsp::*, fit::{self, Found, Take, Tuned}};
use crate::{gfx::{wide, Com, Ptr}, updates::tell, vc};
use std::{fs, path::{Path, PathBuf}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{Foundation::*, Media::Audio::*, System::{Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree}, Registry::*, Threading::*}}};

pub const NEWS: usize = 18; // 17 closes Duskayde: keep.rs
const MICS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture";
pub const APO: &str = "{EACD2258-FCAC-4FF4-B36D-419E924A6D79}";
pub const EFFECT: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}"; // which effects a device has, by their place
pub const MODES: &str = "{d3993a3f-99c2-4402-b5ec-a92a0367664b}";
pub const NORMAL: &str = "{C18E2F7E-933D-4965-B7D1-1EEF228D2AF3}"; // the ordinary way sound is worked on
pub const NO_EFFECTS: &str = "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5"; // 1 = "audio enhancements" are off
pub const EMPTY: &str = "{00000000-0000-0000-0000-000000000000}";
const FILE: &str = concat!(sys_low!(), "_mic.txt");
const BEGIN: &str = concat!("# >>> ", sys!(), " microphone (written by ", sys!(), ")");
const END: &str = concat!("# <<< ", sys!(), " microphone");
const AWAY: &str = concat!("#", sys!(), " put aside# ");

// ---------------------------------------------------------------- the registry of the whole PC; a test has its own
pub fn place(k: &str) -> (HKEY, Vec<u16>) {
    if crate::tune::test().is_some() { (HKEY_CURRENT_USER, wide(&format!(r"Software\DuskaydeTest\pc\{k}"))) } else { (HKEY_LOCAL_MACHINE, wide(k)) }
}
pub fn bytes(k: &str, n: &str) -> Option<(u32, Vec<u8>)> {
    let ((root, k), n) = (place(k), wide(n));
    let (mut b, mut l, mut kind) = (vec![0u8; 4096], 4096u32, 0u32);
    if unsafe { RegGetValueW(root, k.as_ptr(), n.as_ptr(), RRF_RT_ANY | RRF_NOEXPAND, &mut kind, b.as_mut_ptr() as _, &mut l) } != 0 { return None; }
    b.truncate(l as usize);
    Some((kind, b))
}
pub fn text(k: &str, n: &str) -> String {
    let b = bytes(k, n).map_or(vec![], |x| x.1);
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&w)
}
pub fn number(k: &str, n: &str) -> Option<u32> { bytes(k, n)?.1.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
pub fn there(k: &str) -> bool { unsafe { let ((r, k), mut h) = (place(k), null_mut()); let ok = RegOpenKeyExW(r, k.as_ptr(), 0, KEY_READ, &mut h) == 0; if ok { RegCloseKey(h); } ok } }
pub fn put(k: &str, n: &str, kind: u32, d: &[u8]) -> bool {
    unsafe {
        let ((r, k), mut h) = (place(k), null_mut());
        if RegOpenKeyExW(r, k.as_ptr(), 0, KEY_SET_VALUE, &mut h) != 0 { return false; } // only where Windows made a place already
        let ok = RegSetValueExW(h, wide(n).as_ptr(), 0, kind, d.as_ptr(), d.len() as u32) == 0;
        RegCloseKey(h);
        ok
    }
}
/// Makes a place, also the ones above it
pub fn make(k: &str) -> bool {
    unsafe { let ((r, k), mut h) = (place(k), null_mut()); let ok = RegCreateKeyExW(r, k.as_ptr(), 0, null(), 0, KEY_WRITE, null(), &mut h, null_mut()) == 0; if ok { RegCloseKey(h); } ok }
}
/// Only for places Duskayde made itself
pub fn remove_tree(k: &str) -> bool {
    if crate::tune::test().is_none() && !k.contains(concat!(sys!(), " Sound")) && !k.contains(&format!("{{{}", crate::extra::CLASS)) { return false; }
    let (r, k) = place(k);
    unsafe { RegDeleteTreeW(r, k.as_ptr()) == 0 }
}
pub fn below(k: &str) -> Vec<String> {
    let ((r, k), mut h, mut out) = (place(k), null_mut(), vec![]);
    unsafe {
        if RegOpenKeyExW(r, k.as_ptr(), 0, KEY_READ, &mut h) != 0 { return out; }
        loop {
            let (mut b, mut n) = ([0u16; 256], 256);
            if RegEnumKeyExW(h, out.len() as u32, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) != 0 { break; }
            out.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        RegCloseKey(h);
    }
    out
}
pub fn words(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }

// ---------------------------------------------------------------- the microphones of this PC
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Mic { pub id: String, pub name: String, pub dev: String, pub apo: bool, pub ours: bool, pub off: bool, pub rate: u32, pub at_end: bool } // at_end: the effect sits where nobody can get past it
impl Mic {
    /// What stays the same when Windows gives it a new number: "Microphone|Sound Blaster GC7"
    pub fn key(&self) -> String { format!("{}|{}", self.name, plain(&self.dev)) }
}
/// In another USB plug Windows calls it "2- Fifine"
pub fn plain(d: &str) -> &str { d.split_once("- ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(d, |x| x.1) }
fn fx(id: &str) -> String { format!(r"{MICS}\{id}\FxProperties") }
pub fn list() -> Vec<Mic> {
    let mut l: Vec<Mic> = below(MICS).into_iter().filter(|i| number(&format!(r"{MICS}\{i}"), "DeviceState") == Some(1)).map(|id| {
        let p = format!(r"{MICS}\{id}\Properties");
        let f = fx(&id);
        let rate = bytes(&p, "{f19f064d-082c-4e27-bc73-6882a1bb8e4c},0").map_or(0, |x| [12, 4].iter().filter_map(|o| x.1.get(*o..*o + 4)).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).find(|r| (8000..=384_000).contains(r)).unwrap_or(0));
        Mic { name: text(&p, "{a45c254e-df1c-4efd-8020-67d146a850e0},2"), dev: text(&p, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6"), apo: has_apo(&f), ours: crate::own::has(&id), off: number(&f, NO_EFFECTS) == Some(1), rate, at_end: place_at(&f) == Some(7) || crate::own::deepest(&id), id }
    }).filter(|m| !["what u hear", "stereo mix", "line in", "digital", "spdif"].iter().any(|x| m.name.to_lowercase().contains(x))).collect();
    l.sort_by_key(|m| (!m.ours, !m.apo, m.dev.clone(), m.name.clone()));
    l
}
fn has_apo(f: &str) -> bool { [1, 2, 5, 6, 7, 13, 14, 15].iter().any(|i| text(f, &format!("{EFFECT},{i}")).to_uppercase().contains(APO)) }

// ---------------------------------------------------------------- Equalizer APO and its helpers
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Kit { pub dir: Option<PathBuf>, pub cfg: Option<PathBuf>, pub noise: Option<PathBuf>, pub rea: Option<PathBuf> }
pub fn kit() -> Kit {
    let get = |n: &str| Some(text(r"SOFTWARE\EqualizerAPO", n)).filter(|x| !x.is_empty()).map(PathBuf::from).filter(|p| p.is_dir());
    let (dir, cfg) = (get("InstallPath"), get("ConfigPath"));
    let mut at: Vec<PathBuf> = vec![];
    if let Some(c) = &cfg { at.push(c.join(sys!())) }
    if let Some(d) = &dir { at.push(d.join("VSTPlugins")) }
    if crate::tune::test().is_none() || std::env::var("DUSKAYDE_VST").is_ok() {
        let p = std::env::var("ProgramFiles").unwrap_or(r"C:\Program Files".into());
        for d in ["VSTPlugins", r"Steinberg\VstPlugins", r"Common Files\VST2"] { at.push(Path::new(&p).join(d)) }
    }
    let find = |l: &[&str]| at.iter().flat_map(|d| l.iter().map(move |f| d.join(f))).find(|f| f.is_file());
    let rea = find(&[r"ReaPlugs\reacomp-standalone.dll", "reacomp-standalone.dll"]).and_then(|f| f.parent().map(Path::to_path_buf)).filter(|d| d.join("reagate-standalone.dll").is_file());
    Kit { noise: find(&["rnnoise_stereo.dll", r"rnnoise\rnnoise_stereo.dll", r"win-rnnoise\vst\rnnoise_stereo.dll"]), rea, dir, cfg }
}
/// Our own engine as a plug-in: it needs none of the others. Its name has a number, a new one never has to wait until the old one is free
use crate::extra::MIC_DLL as OURS;
/// The trained numbers of the noise remover stand in that file already: no second copy (a test looks whether they are still there)
pub fn noise() -> &'static [u8] { &OURS[crate::extra::MIC_AT..crate::extra::MIC_AT + 1_312_636] }
#[test]
fn the_same_noise() { assert!(noise() == include_bytes!("noise.bin")) }
fn ours(c: &Path) -> PathBuf {
    static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    c.join(sys!()).join(format!(concat!(sys_low!(), "_mic_{:08x}.dll"), N.get_or_init(|| OURS.iter().fold(0x811c_9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193)))))
}
fn bring(c: &Path) -> bool {
    let f = ours(c);
    let new = f.with_extension("new");
    if !fs::metadata(&f).is_ok_and(|m| m.len() == OURS.len() as u64) && (fs::create_dir_all(c.join(sys!())).is_err() || fs::write(&new, OURS).is_err() || fs::rename(&new, &f).is_err()) { return false; }
    for o in fs::read_dir(c.join(sys!())).into_iter().flatten().flatten().map(|e| e.path()) { // older ones; one that still works stays
        if o != f && o.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with(concat!(sys_low!(), "_mic_")) && n.ends_with(".dll") }) { let _ = fs::remove_file(o); }
    }
    true
}
/// Is an engine of an older Duskayde in use?
pub fn stale(k: &Kit, w: &Want) -> bool {
    let Some(c) = k.cfg.as_ref().filter(|_| w.engine && used(k)) else { return false };
    let own = |t: &str| t.contains(concat!(sys_low!(), "_mic_"));
    fs::read_to_string(c.join(FILE)).is_ok_and(|t| own(&t) && !t.contains(&*ours(c).file_name().unwrap().to_string_lossy()))
}
pub const PAGES: [(&str, &str, &str); 3] = [
    ("EQUALIZER APO", "Works on the sound of your microphone. In its setup tick your microphone", "https://sourceforge.net/projects/equalizerapo/"),
    ("RNNOISE", "Takes fans, air conditioning and keyboard away. The file: win-rnnoise.zip", "https://github.com/werman/noise-suppression-for-voice/releases/latest"),
    ("REAPLUGS", "Keeps your voice even and never too loud. The file: 64-bit", "https://www.reaper.fm/reaplugs/"),
];
/// RNNoise is only a zip: the one in your Downloads
pub fn zip() -> Option<PathBuf> {
    let d = std::env::var("DUSKAYDE_DOWN").map(PathBuf::from).unwrap_or_else(|_| if crate::tune::test().is_some() { PathBuf::new() } else { PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Downloads") });
    let mut l: Vec<_> = fs::read_dir(d).ok()?.flatten().filter(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); n.ends_with(".zip") && n.contains("rnnoise") && !n.contains("linux") && !n.contains("mac") }).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    l.sort();
    l.pop().map(|x| x.1)
}
/// Takes the one file that is needed out of it, next to the settings of Equalizer APO
pub fn unpack(z: &Path) -> Result<(), &'static str> {
    let d = kit().cfg.ok_or("Install Equalizer APO first")?.join(sys!());
    let t = d.join("coming");
    let _ = fs::remove_dir_all(&t);
    fs::create_dir_all(&t).map_err(|_| "Windows did not let Duskayde write there")?;
    let _ = crate::extras::hidden("tar.exe").arg("-xf").arg(z).arg("-C").arg(&t).output();
    fn look(d: &Path, deep: u8) -> Option<PathBuf> {
        let l: Vec<PathBuf> = fs::read_dir(d).ok()?.flatten().map(|e| e.path()).collect();
        l.iter().find(|p| p.is_file() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("rnnoise_stereo.dll"))).cloned().or_else(|| if deep == 0 { None } else { l.iter().filter(|p| p.is_dir()).find_map(|p| look(p, deep - 1)) })
    }
    let r = look(&t, 4).ok_or("This zip has no RNNoise for Equalizer APO in it").and_then(|f| fs::rename(f, d.join("rnnoise_stereo.dll")).map_err(|_| "Windows did not let it stay. Look at Windows Security"));
    let _ = fs::remove_dir_all(&t);
    r
}

// ---------------------------------------------------------------- the preset
/// What you say about it, what was measured, and what you wanted different afterwards
#[derive(Clone, PartialEq, Debug)]
pub struct Want { pub kind: usize, pub far: usize, pub noise: usize, pub own: bool, pub heard: Option<Heard>, pub fix: [i32; 4], pub mine: Option<Set>, pub engine: bool } // mine: made for your own voice, instead of a ready one; own: Krisp or NVIDIA Broadcast takes the noise; fix: loudness, brightness, bass, noise
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Heard { pub noise: f32, pub voice: f32, pub peak: f32 } // dBFS, without any effect
pub const KINDS: [(&str, &str); 3] = [("CONDENSER", "Wave, SoloCast, Yeti"), ("DYNAMIC", "Fifine, SM7B, MV7"), ("HEADSET", "On your headphones")];
pub const FAR: [(&str, &str); 3] = [("NEAR", "Up to 15 cm"), ("MIDDLE", "15 to 40 cm"), ("FAR", "More than 40 cm")];
pub const NOISE: [(&str, &str); 3] = [("SOFT", "Quiet room"), ("NORMAL", "Fan, keyboard"), ("STRONG", "Loud room")];
/// less, more, which number, by how much
pub const FIXES: [(&str, usize, i32); 8] = [("TOO QUIET", 0, 1), ("TOO LOUD", 0, -1), ("MUFFLED", 1, 1), ("TOO SHARP", 1, -1), ("TOO THIN", 2, 1), ("TOO MUCH BASS", 2, -1), ("NOISE IS HEARD", 3, 1), ("WORDS ARE CUT", 3, -1)];
impl Want {
    pub fn read(t: &dyn Fn(&str) -> String) -> Want {
        let n = |k: &str, max: usize, d: usize| t(k).parse().ok().filter(|x| *x <= max).unwrap_or(d);
        let l = |k: &str| t(k).split(' ').filter_map(|x| x.parse::<f32>().ok()).collect::<Vec<_>>();
        let f = l("mic_fix");
        let heard = match l("mic_heard")[..] { [noise, voice, peak] if [noise, voice, peak].iter().all(|x| x.is_finite()) => Some(Heard { noise, voice, peak }), _ => None };
        Want { kind: n("mic_kind", 2, 0), far: n("mic_far", 2, 0), noise: n("mic_noise", 2, 1), own: t("mic_own") == "1", heard, fix: std::array::from_fn(|i| f.get(i).map_or(0, |x| (*x as i32).clamp(-4, 4))), mine: Some(t("mic_set")).filter(|_| t("mic_smart") != "0").and_then(|x| Set::read(&x)), engine: t("mic_engine") != "0" }
    }
    /// The whole filter, with what you corrected
    pub fn set(&self) -> Set {
        let mut s = self.mine.clone().unwrap_or_else(|| ready(self));
        let f = self.fix.map(|x| x as f32);
        if self.mine.is_none() || self.fix != [0; 4] { // yours stays to the last number
        s.cut = (s.cut + if f[2] < 0.0 { -f[2] * 10.0 } else { -f[2] * 5.0 }).clamp(50.0, 160.0);
        s.vad = (s.vad + f[3] * 0.1).clamp(0.2, 0.92);
        s.hold = (s.hold - f[3] * 8.0).clamp(8.0, 80.0);
        s.line = (s.line + f[3] * 2.0).clamp(-60.0, -30.0);
        }
        if f[1] != 0.0 { s.eq.push(band(Kind::High, 3500.0, f[1] * 1.5, 0.7)) }
        if f[2] != 0.0 { s.eq.push(band(Kind::Low, 180.0, f[2] * 1.5, 0.7)) }
        s.up += f[0] * 2.0;
        if !self.engine { (s.loud, s.soft) = (false, 0.0); (s.ess, s.att, s.rel) = MORE } // the others know nothing of that
        if self.own { (s.clean, s.gate, s.even, s.limit) = (false, false, false, false); s.up = f[0] * 2.0; for e in &mut s.eq { if e.kind == Kind::High && e.g > 0.0 { e.g *= 0.4 } } }
        s
    }
    pub fn place(&self) -> usize { if self.kind == 2 { 0 } else { self.far } } // a headset is always near
}
/// The ready filter for what you said about your microphone
pub fn ready(w: &Want) -> Set {
    let far = w.place();
    let voice = w.heard.map_or(USUAL[w.kind][far], |h| h.voice);
    // measured: right away what is missing. Not measured: careful, a too loud one is worse than a too quiet one
    let mut pre = (GOAL - voice - if w.heard.is_some() { 0.0 } else { 2.0 }).clamp(-6.0, 20.0); // lower than -6 and the noise remover loses words
    if let Some(h) = w.heard { pre = pre.min(-1.0 - h.peak).max(pre.min(3.0)) } // the loudest moment stays below the top, as long as the voice is heard
    let pre = pre.round();
    let floor = w.heard.map(|h| h.noise + pre);
    let s = w.noise as i32 - 1;
    // near and even: how sure it must be that this is a voice. Far voices are weak: a strict one eats them
    let vad = [[0.65, 0.7, 0.55], [0.55, 0.55, 0.45], [0.6, 0.6, 0.6]][w.kind][far] + s as f32 * 0.1f32;
    let hold = [[25.0, 20.0, 40.0], [40.0, 40.0, 48.0], [35.0, 35.0, 35.0]][w.kind][far] - s as f32 * 8.0f32;
    // the voice: less room and box, more clearness
    let eq: &[(Kind, f32, f32, f32)] = match (w.kind, far) {
        (0, 0) => &[(Kind::Peak, 250.0, -2.0, 1.0), (Kind::Peak, 3500.0, 1.5, 1.0), (Kind::High, 6000.0, 1.0, 0.7)],
        (0, 1) => &[(Kind::Peak, 500.0, -4.0, 1.0), (Kind::Peak, 3500.0, 1.0, 1.0), (Kind::High, 5000.0, 5.0, 0.7)],
        (0, _) => &[(Kind::Peak, 250.0, -1.5, 1.0), (Kind::Peak, 500.0, -3.0, 1.0), (Kind::Peak, 3500.0, 2.0, 1.0), (Kind::High, 5000.0, 3.0, 0.7)],
        (1, 0) => &[(Kind::Peak, 250.0, -1.5, 1.0), (Kind::Peak, 3500.0, 2.0, 1.0)],
        (1, 1) => &[(Kind::Peak, 250.0, -2.0, 1.0), (Kind::Peak, 500.0, -1.0, 1.0), (Kind::Peak, 3500.0, 3.0, 1.0)],
        (1, _) => &[(Kind::Peak, 250.0, -3.0, 1.0), (Kind::Peak, 500.0, -2.0, 1.0), (Kind::Peak, 3000.0, 4.0, 0.8), (Kind::Peak, 7000.0, -2.0, 1.5)],
        _ => &[(Kind::Peak, 250.0, -1.5, 1.0), (Kind::Peak, 3500.0, 1.0, 1.0)],
    };
    Set {
        pre, cut: match (w.kind, far) { (1, 0) => 80.0, (0, 0) => 90.0, (_, 1) => 90.0, _ => 100.0 },
        clean: true, vad, hold, back: if far == 2 || s < 0 { 3.0 } else { 2.0 },
        // a soft gate: between words the rest gets quieter, never cut hard. Its line lies between the noise and the voice
        gate: true, line: floor.map_or([-38.0, -38.0, -42.0][far], |n| (n + 8.0).clamp(-52.0, GOAL - 9.0)), down: if w.noise == 2 { -26.0 } else { -20.0 },
        eq: eq.iter().map(|e| band(e.0, e.1, e.2, e.3)).collect(),
        // evens the voice out: 2 to 1, for a far one 3 to 1
        even: true, over: if far == 2 { -24.0 } else { -20.0 }, ratio: if far == 2 { 3.0 } else { 2.0 }, up: if far == 2 { 8.0 } else { 6.0 }, limit: true, loud: true, soft: 0.0, ess: MORE.0, att: MORE.1, rel: MORE.2,
    }
}
/// RNNoise keeps its numbers as text inside text
fn rnnoise(vad: f32, hold: f32, back: f32) -> String {
    let x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?> <RNNoise><PARAM id=\"vad_grace_period\" value=\"{hold:.1}\"/><PARAM id=\"vad_retroactive_grace_period\" value=\"{back:.1}\"/><PARAM id=\"vad_threshold\" value=\"{vad}\"/></RNNoise>");
    base64(&[b"VC2!".as_slice(), &(x.len() as u32).to_le_bytes(), x.as_bytes(), &[0]].concat())
}
fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i <= c.len() { A[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' })
    }).collect()
}
/// Ways to sound, laid over your own filter. 0 = your own
pub const VOICES: [(&str, &str); 5] = [("MY VOICE", "As it is"), ("NEUTRAL", "Nothing added"), ("CLEAR", "Every word"), ("WARM", "Soft and full"), ("RADIO", "Deep and close")];
pub fn voiced(base: &Set, i: usize) -> Set {
    let mut s = base.clone();
    s.eq.truncate(8); // four more have to fit in
    let p = |k, f, g| band(k, f, g, if k == Kind::Peak { 1.0 } else { 0.7 });
    match i {
        1 => { s.eq.clear(); s.ess = 0.0 }
        2 => { s.eq.extend([p(Kind::Peak, 280.0, -2.0), p(Kind::Peak, 3500.0, 2.5), p(Kind::High, 8000.0, 2.0)]); s.ess = s.ess.max(0.35) }
        3 => { s.eq.extend([p(Kind::Low, 170.0, 3.0), p(Kind::Peak, 3000.0, -1.0), p(Kind::High, 7000.0, -2.5)]); s.cut = s.cut.min(80.0) }
        4 => { s.eq.extend([p(Kind::Low, 130.0, 4.0), p(Kind::Peak, 420.0, -3.0), p(Kind::Peak, 3000.0, 3.0), p(Kind::High, 9000.0, 1.5)]); s.cut = s.cut.min(70.0); s.ess = s.ess.max(0.4); s.over = (s.over - 3.0).max(-60.0); s.ratio = s.ratio.max(4.0); (s.even, s.limit) = (true, true) }
        _ => return base.clone(),
    }
    s
}

// ---------------------------------------------------------------- how loud you are right now, before and after the filter
pub const LEVELS: usize = 20; // the message
static LEVEL: Mutex<[f32; 2]> = Mutex::new([-90.0; 2]); // no number = Windows does not give it
static METER: AtomicU32 = AtomicU32::new(0);
pub fn level() -> [f32; 2] { *LEVEL.lock().unwrap() }
pub fn metering() -> bool { let m = METER.load(Relaxed); m != 0 && !gone(m) }
/// Listens until it is told to stop, or until something else listens. Nothing of it is kept
pub fn meter(id: &str) {
    let me = { let g = EAR.lock().unwrap(); if g.0.works() || metering() { return; } RUN.fetch_add(1, Relaxed) + 1 };
    METER.store(me, Relaxed);
    *LEVEL.lock().unwrap() = [-90.0; 2];
    let last = std::sync::Arc::new(Mutex::new(Instant::now()));
    for raw in [true, false] {
        if raw && crate::own::deepest(id) && crate::own::playing(id) { LEVEL.lock().unwrap()[0] = f32::NAN; continue; } // the bare voice cannot be heard beside it
        let (id, last, i) = (id.to_string(), last.clone(), !raw as usize);
        std::thread::spawn(move || unsafe {
            let r = listen(me, &id, raw, f32::INFINITY, &mut |_, l| {
                if gone(me) { return; }
                { let v = &mut LEVEL.lock().unwrap()[i]; *v = l.max(*v - 3.0) } // up at once, down slowly
                let mut a = last.lock().unwrap();
                if a.elapsed().as_millis() >= 90 { *a = Instant::now(); drop(a); tell(LEVELS) }
            });
            if r.is_err() && !gone(me) { LEVEL.lock().unwrap()[i] = f32::NAN; tell(LEVELS) }
        });
    }
}
pub fn meter_off() { let m = METER.swap(0, Relaxed); if m != 0 { let _ = RUN.compare_exchange(m, m + 1, Relaxed, Relaxed); } }
/// How loud the raw voice usually is, for this kind and distance
const USUAL: [[f32; 3]; 3] = [[-26.0, -28.0, -32.0], [-33.0, -35.0, -37.0], [-34.0, -34.0, -34.0]];
const GOAL: f32 = -27.0; // the voice when it comes to the noise remover, loud enough for it
/// How it is written for Equalizer APO. What a missing plug-in would do is left out
pub fn preset(w: &Want, k: &Kit) -> String {
    let s = w.set();
    let mut o = match (&w.mine, w.heard) {
        (Some(_), _) => concat!("# Made by ", sys!(), " for your own voice\r\n").to_string(),
        (_, h) => format!(concat!("# Made by ", sys!(), " for: {}, {}, noise {}\r\n"), KINDS[w.kind].0.to_lowercase(), FAR[w.place()].0.to_lowercase(), NOISE[w.noise].0.to_lowercase()) + &h.map_or(String::new(), |h| format!("# measured: noise {:.0} dB, voice {:.0} dB, loudest {:.0} dB\r\n", h.noise, h.voice, h.peak)),
    };
    if let (true, Some(c)) = (w.engine, &k.cfg) { return o + &format!("VSTPlugin: Library \"{}\" ChunkData \"{}\"\r\n", ours(c).display(), base64(s.save().as_bytes())); }
    let mut line = |x: String| { o += &x; o += "\r\n" };
    let one = |x: f32| (x * 10.0).round() / 10.0;
    line(format!("Preamp: {} dB", one(s.pre)));
    for c in cuts(s.cut) { line(format!("Filter: ON HPQ Fc {} Hz Q {}", s.cut.round(), c.q)) } // rumble, steep: 24 dB per octave
    let clean = s.clean && k.noise.is_some();
    if let (true, Some(f)) = (clean, &k.noise) { line(format!("VSTPlugin: Library \"{}\" ChunkData \"{}\"", f.display(), rnnoise((s.vad * 100.0).round() / 100.0, s.hold.round(), s.back.round()))) }
    if let (true, Some(d)) = (s.gate, &k.rea) {
        line(format!("VSTPlugin: Library \"{}\" Thresh {:.6} Hipass 0 Attack 0.006 Release 0.05 Pre-open 0 Hold 0.12 Lowpass 1 SignIn 0 AudIn 0 Dry {:.6} Noise 3.16228e-08 Wet 1 Hystrsis 0.501187 PreviewF 0 \"RMS size\" 0 Usemidi 0 MidiNote 0.543307 MidiChan 0 InvrtWet 0", d.join("reagate-standalone.dll").display(), amp(s.line), amp(s.down)));
    }
    for e in s.eq.iter().filter(|e| e.on) {
        let kind = match e.kind { Kind::Peak => "PK", Kind::High => "HSC", Kind::Low => "LSC", Kind::Cut => { line(format!("Filter: ON HPQ Fc {:.0} Hz Q {:.3}", e.f, e.q)); continue; } };
        let g = if e.kind == Kind::High && s.clean && !clean { e.g * 0.4 } else { e.g }; // the highs are only lost where RNNoise was
        line(format!("Filter: ON {kind} Fc {:.0} Hz Gain {g:.1} dB Q {}", e.f, (e.q * 100.0).round() / 100.0));
    }
    let safe = s.limit && k.rea.is_some();
    let comp = |x: &str| k.rea.as_ref().map_or(String::new(), |d| format!("VSTPlugin: Library \"{}\" {x} Pre-comp 0 resvd 0 Lowpass 1 SignIn 0 AudIn 0 Dry 3.16228e-08 Wet 1 AutoMkUp 0 PreviewF 0", d.join("reacomp-standalone.dll").display()));
    if s.even && k.rea.is_some() { line(comp(&format!("Thresh {:.6} Hipass 0 Attack 0.01 Release 0.03 Ratio {:.6}", amp(s.over), (s.ratio - 1.0) / 99.0)) + " \"RMS size\" 0.005 Knee 0.25 AutoRel 0 ClsAttk 1 AntiAls 0") }
    // nothing would hold a shout back: then nothing more is added, only what you asked for
    let up = if safe || w.own { s.up } else { s.up.min(w.fix[0] as f32 * 2.0) };
    if up != 0.0 { line(format!("Preamp: {} dB", one(up))) }
    if safe { line(comp("Thresh 0.707946 Hipass 0 Attack 0.002 Release 0.01 Ratio 0.191919") + " \"RMS size\" 0 Knee 0 AutoRel 0 ClsAttk 1 AntiAls 0.0769231") } // never above -3 dB, also when you shout
    o
}

// ---------------------------------------------------------------- the settings of Equalizer APO: ours in a block of its own, yours only put aside
fn read_any(f: &Path) -> Option<(String, bool)> { let b = fs::read(f).ok()?; match String::from_utf8(b) { Ok(t) => Some((t, true)), Err(e) => Some((e.into_bytes().iter().map(|b| *b as char).collect(), false)) } }
fn write_any(f: &Path, t: &str, utf8: bool) -> bool {
    let b: Vec<u8> = if utf8 { t.as_bytes().to_vec() } else { t.chars().map(|c| c as u32 as u8).collect() };
    let new = f.with_extension("duskayde");
    fs::write(&new, b).is_ok() && fs::rename(&new, f).is_ok()
}
/// Does this Device line mean this microphone? As Equalizer APO reads it: all the words of one part, or "all"
pub fn means(line: &str, m: &Mic) -> bool {
    let me = format!("{} {} {}", m.name, m.dev, m.id).to_lowercase();
    line.split(';').any(|p| { let p = p.trim().to_lowercase(); p == "all" || !p.is_empty() && p.split_whitespace().all(|w| me.contains(w)) })
}
fn device(l: &str) -> Option<&str> { let (a, b) = l.trim_start_matches('\u{feff}').trim_start().split_once(':')?; a.trim().eq_ignore_ascii_case("device").then(|| b.trim()) }
/// Without our block and with what was put aside back in its place
fn without(t: &str) -> String {
    let (mut o, mut ours) = (vec![], false);
    for l in t.lines() {
        if l.starts_with(BEGIN) { ours = true; continue; }
        if l.starts_with(END) { ours = false; continue; }
        if !ours { o.push(l.strip_prefix(AWAY).unwrap_or(l)) }
    }
    while o.last().is_some_and(|l| l.trim().is_empty()) { o.pop(); }
    o.iter().map(|l| format!("{l}\r\n")).collect()
}
/// Not a line that means other devices too: those stay as they are
fn only(d: &str, m: &Mic) -> bool {
    let dev = Mic { dev: m.dev.clone(), ..Mic::default() };
    d.split(';').all(|p| means(p, m) && !p.trim().eq_ignore_ascii_case("all") && !means(p, &dev))
}
/// The lines that work only on this microphone now
fn yours(t: &str, m: &Mic) -> Vec<usize> {
    let (mut on, mut v) = (false, vec![]);
    for (i, l) in t.lines().enumerate() {
        if let Some(d) = device(l) { on = only(d, m); if on { v.push(i) } continue; }
        if on && !l.trim().is_empty() && !l.trim_start().starts_with('#') { v.push(i) }
    }
    v
}
fn with(t: &str, m: &Mic) -> String {
    let t = without(t);
    let away = yours(&t, m);
    let mut o: String = t.lines().enumerate().map(|(i, l)| {
        // the bass example that comes with Equalizer APO works on everything, the microphone too, and makes it crackle
        let example = l.trim().eq_ignore_ascii_case("include: example.txt") && t.lines().take(i).all(|l| device(l).is_none());
        format!("{}{l}\r\n", if away.contains(&i) || example { AWAY } else { "" })
    }).collect();
    // no number in it: so it still means this microphone after Windows gave it a new one
    o += &format!("\r\n{BEGIN}\r\nDevice: {} {}\r\nStage: capture\r\nInclude: {FILE}\r\nStage: post-mix capture\r\nDevice: all\r\n{END}\r\n", m.name.replace(';', " "), plain(&m.dev).replace(';', " "));
    o
}
pub fn now(k: &Kit) -> String { k.cfg.as_ref().and_then(|c| fs::read_to_string(c.join(FILE)).ok()).unwrap_or_default() }
pub fn used(k: &Kit) -> bool { k.cfg.as_ref().and_then(|c| read_any(&c.join("config.txt"))).is_some_and(|x| x.0.contains(BEGIN)) }
/// Has this microphone settings of yours that would be put aside?
pub fn has_own(k: &Kit, m: &Mic) -> bool { k.cfg.as_ref().and_then(|c| read_any(&c.join("config.txt"))).is_some_and(|x| !x.0.contains(BEGIN) && yours(&x.0, m).len() > 1) }
fn keep_first(c: &Path) { let (a, b) = (c.join("config.txt"), c.join(concat!("config_before_", sys!(), ".txt"))); if a.exists() && !b.exists() { let _ = fs::copy(a, b); } }
const NO: &str = "Windows did not let Duskayde write the settings of Equalizer APO";
pub fn apply(k: &Kit, m: &Mic, w: &Want, text: Option<&str>) -> Result<(), &'static str> {
    let c = k.cfg.as_ref().ok_or("Install Equalizer APO first")?;
    if text.is_none() && w.engine && !bring(c) { return Err("Duskayde's engine could not be put there. Look at Windows Security"); }
    let f = c.join("config.txt");
    let (t, u) = read_any(&f).unwrap_or_default_utf8();
    if !t.contains(BEGIN) { let _ = fs::remove_file(c.join(concat!("config_before_", sys!(), ".txt"))); keep_first(c) } // as it was right before
    if !write_any(&c.join(FILE), &text.map_or_else(|| preset(w, k), Into::into), true) { return Err(NO); }
    let new = with(&t, m);
    if new != t && !write_any(&f, &new, u) { return Err(NO); }
    Ok(())
}
trait Default8 { fn unwrap_or_default_utf8(self) -> (String, bool); }
impl Default8 for Option<(String, bool)> { fn unwrap_or_default_utf8(self) -> (String, bool) { self.unwrap_or((String::new(), true)) } }
/// Yours comes back, ours goes
pub fn undo(k: &Kit) -> bool {
    let Some(c) = &k.cfg else { return false };
    let f = c.join("config.txt");
    let Some((t, u)) = read_any(&f) else { return false };
    write_any(&f, &without(&t), u)
}
/// The filter itself, when nothing leads to it any more
pub fn file_gone(k: &Kit) { 
    let (Some(c), false) = (&k.cfg, used(k)) else { return };
    let _ = fs::remove_file(c.join(FILE));
    for o in fs::read_dir(c.join(sys!())).into_iter().flatten().flatten() { let n = o.file_name().to_string_lossy().to_string(); if n.starts_with(concat!(sys_low!(), "_mic_")) && n.ends_with(".dll") { let _ = fs::remove_file(o.path()); } }
    let _ = fs::remove_dir(c.join(sys!())); // only when empty
}
/// A Device line with the number this microphone had before: the new one. Everything else stays letter for letter
fn renumber(t: &str, m: &Mic, all: &[String]) -> String {
    t.split_inclusive('\n').map(|l| {
        let Some(d) = device(l.strip_prefix(AWAY).unwrap_or(l)) else { return l.to_string() }; // also in what was put aside
        let (Some(a), Some(b)) = (d.find('{'), d.find('}')) else { return l.to_string() };
        if a >= b || d.matches('{').count() != 1 || d.contains(';') { return l.to_string(); }
        let (old, rest) = (&d[a..=b], format!("{} {}", &d[..a], &d[b + 1..]));
        let same = rest.split_whitespace().next().is_some() && means(rest.trim(), m);
        if same && !old.eq_ignore_ascii_case(&m.id) && !all.iter().any(|x| x.eq_ignore_ascii_case(old)) { l.replace(old, &m.id) } else { l.to_string() }
    }).collect()
}

// ---------------------------------------------------------------- the guard
#[derive(Clone, PartialEq, Debug)]
pub enum State { Good, Away, NoApo, Lost, Off, Hand, Broken } // Away: not plugged in; Lost: Windows forgot it; Off: "audio enhancements" are off; Hand: only the setup of Equalizer APO can do it
/// What had to be done
pub fn look(key: &str) -> (State, Option<Mic>) {
    let k = kit();
    let l = list();
    let Some(m) = l.iter().find(|m| m.key() == key && (m.apo || m.ours)).or_else(|| l.iter().find(|m| m.key() == key)).cloned() else { return (State::Away, None) };
    if m.ours { return (if !crate::own::on(&m.id) { State::Lost } else if m.off { State::Off } else { State::Good }, Some(m)); }
    if k.dir.is_none() { return (State::NoApo, Some(m)); }
    let dll = text(&format!(r"SOFTWARE\Classes\CLSID\{APO}\InprocServer32"), "");
    let s = if dll.is_empty() || !Path::new(&dll).is_file() || number(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Audio", "DisableProtectedAudioDG") != Some(1) { State::Broken }
        else if !m.apo { if can(&m.id).is_some() { State::Lost } else { State::Hand } } else if m.off { State::Off } else { State::Good };
    (s, Some(m))
}
/// The free place for Equalizer APO; None = something else is there, or Windows has not made the place
fn can(id: &str) -> Option<u32> {
    let f = fx(id);
    let was = found_at()?; // never seen on this microphone: that is for its own setup, which also knows what was there before
    (there(&f) && [String::new(), EMPTY.into()].contains(&text(&f, &format!("{EFFECT},{was}")))).then_some(was)
}
static PLACE: AtomicU32 = AtomicU32::new(0); // where Equalizer APO sat in this microphone, 0 = not known
pub fn found_at() -> Option<u32> { Some(PLACE.load(Relaxed)).filter(|p| *p != 0) }
pub fn was_at(p: u32) { PLACE.store(if matches!(p, 1 | 2 | 5 | 6 | 7) { p } else { 0 }, Relaxed) }
fn place_at(f: &str) -> Option<u32> { [5, 6, 7, 1, 2].into_iter().find(|i| text(f, &format!("{EFFECT},{i}")).to_uppercase().contains(APO)) }
/// Brings it back. Only what this user may write; no administrator, no question
pub fn repair(m: &Mic) -> bool {
    if m.ours { return crate::own::mend(&m.id) && (!m.off || put(&fx(&m.id), NO_EFFECTS, REG_DWORD, &0u32.to_le_bytes())); }
    let f = fx(&m.id);
    if !m.apo {
        let Some(i) = can(&m.id) else { return false };
        if i >= 5 && !put(&f, &format!("{MODES},{i}"), REG_MULTI_SZ, &[words(NORMAL), vec![0, 0]].concat()) { return false; }
        if !put(&f, &format!("{EFFECT},{i}"), REG_SZ, &words(APO)) { return false; }
    }
    if m.off && !put(&f, NO_EFFECTS, REG_DWORD, &0u32.to_le_bytes()) { return false; }
    has_apo(&f) && number(&f, NO_EFFECTS) != Some(1)
}
/// The number in your own settings follows. true = it was an old one
fn follow(m: &Mic) -> bool {
    let Some(c) = kit().cfg else { return false };
    let f = c.join("config.txt");
    let Some((t, u)) = read_any(&f) else { return false };
    let new = renumber(&t, m, &below(MICS));
    if new == t { return false; }
    let _ = fs::copy(&f, c.join(concat!("config_before_", sys!(), "_number.txt")));
    write_any(&f, &new, u)
}
// ---------------------------------------------------------------- nobody hears you: off with it, as it was before
pub const APO2: &str = "{EC1CC9CE-FAED-4822-828A-82A81A6F018F}"; // its second half
const SPOTS: [u32; 5] = [1, 2, 5, 6, 7];
fn held(id: &str) -> Vec<u32> { let f = fx(id); SPOTS.into_iter().filter(|i| { let t = text(&f, &format!("{EFFECT},{i}")).to_uppercase(); t.contains(APO) || t.contains(APO2) }).collect() }
/// Is Equalizer APO on a microphone, also on one that is not there now?
pub fn on_any() -> bool { below(MICS).iter().any(|i| !held(i).is_empty() || crate::own::has(i)) }
/// Does Equalizer APO still work on one that is plugged in?
pub fn on_apo() -> bool { list().iter().any(|m| m.apo) }
/// Off every microphone. Equalizer APO wrote down what was there before: that comes back. false = Windows did not let us
pub fn release() -> bool {
    let mut ok = crate::own::off_mics(); // first ours: under it Equalizer APO may come back
    for id in below(MICS) {
        for i in held(&id) {
            let n = format!("{EFFECT},{i}");
            let old = text(&format!(r"SOFTWARE\EqualizerAPO\Child APOs\{id}"), &n);
            let fits = old.starts_with('{') && old.ends_with('}') && ![APO, APO2].iter().any(|a| old.to_uppercase().contains(a));
            ok &= if fits { put(&fx(&id), &n, REG_SZ, &words(&old)) } else { unput(&fx(&id), &n) };
        }
    }
    ok && !below(MICS).iter().any(|i| !held(i).is_empty())
}
pub fn unput(k: &str, n: &str) -> bool {
    unsafe {
        let ((r, k), mut h) = (place(k), null_mut());
        if RegOpenKeyExW(r, k.as_ptr(), 0, KEY_SET_VALUE, &mut h) != 0 { return false; }
        let ok = RegDeleteValueW(h, wide(n).as_ptr()) == 0;
        RegCloseKey(h);
        ok
    }
}
static FREED: Mutex<Option<bool>> = Mutex::new(None);
pub fn freed() -> Option<bool> { FREED.lock().unwrap().take() }
/// Windows asks you, then Duskayde with rights does it and starts the sound of Windows again
pub fn free() {
    static RUNS: AtomicBool = AtomicBool::new(false);
    if RUNS.swap(true, Relaxed) { return; }
    std::thread::spawn(|| {
        let ok = crate::deep::ask("mic:0").is_some_and(|c| c >= crate::deep::OKAY);
        if crate::tune::test().is_some() { release(); }
        *FREED.lock().unwrap() = Some(ok && !on_any());
        RUNS.store(false, Relaxed);
        tell(NEWS)
    });
}
#[derive(Clone, PartialEq, Debug)]
pub enum Said { Back, Hand }
static KEY: Mutex<String> = Mutex::new(String::new()); // the microphone to watch, "" = none
static SAID: Mutex<Option<Said>> = Mutex::new(None);
static POKE: AtomicIsize = AtomicIsize::new(0);
static TIMES: Mutex<Vec<Instant>> = Mutex::new(vec![]);
pub fn said() -> Option<Said> { SAID.lock().unwrap().take() }
/// One look. What it did, if something had to be done
pub fn check(key: &str) -> Option<Said> {
    if crate::own::busy() { return None; } // Duskayde is changing it itself
    let (s, m) = look(key);
    let m = m?;
    if let Some(i) = place_at(&fx(&m.id)).filter(|i| found_at() != Some(*i)) { was_at(i); tell(NEWS) } // the panel keeps it
    let moved = !m.ours && follow(&m);
    match s {
        State::Good => moved.then_some(Said::Back),
        State::Lost | State::Off => {
            { // somebody else takes it away again and again: no fight
                let mut t = TIMES.lock().unwrap();
                t.retain(|x| x.elapsed() < Duration::from_secs(900));
                if t.len() >= 3 { return None; }
                t.push(Instant::now());
            }
            Some(if repair(&m) { Said::Back } else { Said::Hand })
        }
        State::Hand | State::Broken => Some(Said::Hand),
        _ => None,
    }
}
/// Watches this microphone. Windows wakes it up when something about microphones changes; until then it does nothing at all
pub fn guard(key: &str) {
    let new = { let mut k = KEY.lock().unwrap(); let new = *k != key; *k = key.into(); new };
    static RUNS: AtomicBool = AtomicBool::new(false);
    if key.is_empty() || RUNS.swap(true, Relaxed) { if new { let e = POKE.load(Relaxed); if e != 0 { unsafe { SetEvent(e as HANDLE); } } } return; }
    std::thread::spawn(|| unsafe {
        let e = CreateEventW(null(), 0, 0, null());
        POKE.store(e as isize, Relaxed);
        let (mut told, mut soft): (Option<Said>, u32) = (None, 0);
        loop {
            let key = KEY.lock().unwrap().clone();
            let ((r, k), mut h) = (place(MICS), null_mut());
            let open = RegOpenKeyExW(r, k.as_ptr(), 0, KEY_NOTIFY | KEY_READ, &mut h) == 0;
            // first ask to be woken, then look: nothing gets lost in between
            if open && !key.is_empty() { RegNotifyChangeKeyValue(h, 1, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, e, 1); }
            if !key.is_empty() {
                let mut x = check(&key);
                // while the PC starts, devices are not ready yet: look again twice before it asks you for anything
                if x == Some(Said::Hand) && told != x { soft += 1; if soft < 3 { x = None } } else { soft = 0 }
                if x.is_some() && (x != told || x == Some(Said::Back)) { *SAID.lock().unwrap() = x.clone(); tell(NEWS) }
                told = x;
            }
            WaitForSingleObject(e, if (1..3).contains(&soft) { if crate::tune::test().is_some() { 300 } else { 20_000 } } else { INFINITE });
            if open { RegCloseKey(h); }
            std::thread::sleep(Duration::from_millis(if crate::tune::test().is_some() { 300 } else { 2500 })); // changes come in a row
            ResetEvent(e);
        }
    });
}
/// The setup of Equalizer APO: it asks Windows for the rights itself, and mends itself
pub fn setup() -> bool {
    let Some(f) = kit().dir.map(|d| d.join("DeviceSelector.exe")).filter(|f| f.is_file()) else { return false };
    if let Some(t) = crate::tune::test() { return fs::write(t.join(r"fake\setup.txt"), "asked").is_ok(); }
    crate::shell::run(&f.to_string_lossy());
    true
}

// ---------------------------------------------------------------- hearing you: only when you press, nothing is kept or sent
#[derive(Clone, PartialEq, Debug)]
pub enum Ear { No, Quiet(u8), Talk(u8), Shout(u8), Keys(u8), Think(u8), Play(u8), Bad(&'static str), Done } // seconds that are left
static EAR: Mutex<(Ear, f32)> = Mutex::new((Ear::No, -90.0)); // and how loud right now
static HEARD: Mutex<Option<Heard>> = Mutex::new(None);
pub fn ear() -> (Ear, f32) { EAR.lock().unwrap().clone() }
pub fn heard() -> Option<Heard> { HEARD.lock().unwrap().take() }
pub fn busy() -> bool { ear().0.works() }
impl Ear { pub fn works(&self) -> bool { matches!(self, Ear::Quiet(_) | Ear::Talk(_) | Ear::Shout(_) | Ear::Keys(_) | Ear::Think(_) | Ear::Play(_)) } }
/// Every time it listens has a number. A cancelled one may say nothing more, whatever it still does
static RUN: AtomicU32 = AtomicU32::new(0);
fn ear_is(me: u32, e: Ear, l: f32) { let mut g = EAR.lock().unwrap(); if gone(me) { return; } let new = *g != (e.clone(), l); *g = (e, l); drop(g); if new { tell(NEWS) } }
fn gone(me: u32) -> bool { RUN.load(Relaxed) != me }
fn begin(e: Ear) -> u32 { let mut g = EAR.lock().unwrap(); let me = RUN.fetch_add(1, Relaxed) + 1; *g = (e, -90.0); drop(g); tell(NEWS); me }
/// Right away: what was heard is thrown away, nothing of yours changes
pub fn cancel() -> bool {
    let mut g = EAR.lock().unwrap();
    if !g.0.works() { return false; }
    RUN.fetch_add(1, Relaxed);
    *g = (Ear::No, -90.0);
    drop(g);
    tell(NEWS);
    true
}
/// What the voice is like: first part silence, then you talk
pub fn measure(x: &[f32], rate: u32, quiet: f32) -> Result<Heard, &'static str> {
    let hop = rate as usize / 50;
    let l: Vec<f32> = x.chunks_exact(hop.max(1)).map(|c| db((c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt())).collect();
    let cut = ((quiet * 50.0) as usize).min(l.len());
    let sorted = |v: &[f32]| { let mut v = v.to_vec(); v.sort_by(f32::total_cmp); v };
    let (a, b) = (sorted(&l[(cut / 5).min(cut)..cut]), sorted(&l[cut..]));
    if a.is_empty() || b.len() < 50 { return Err("The microphone sent nothing. Is another program holding it?"); }
    if b[b.len() - 1] < -75.0 { return Err("Nothing was heard. Is the microphone muted?"); }
    let noise = a[a.len() / 2].min(b[b.len() / 20]); // also the breaks between the words count, you may have moved in the silence
    let v: Vec<f32> = b.iter().copied().filter(|v| *v > noise + 9.0).collect();
    if v.len() < 40 { return Err("Your voice was hardly louder than the room. Come nearer and try again"); }
    let voice = 10.0 * (v.iter().map(|x| 10f32.powf(x / 10.0)).sum::<f32>() / v.len() as f32).log10();
    let peak = db(x[(cut * hop).min(x.len())..].iter().fold(0.0, |a, v| a.max(v.abs())));
    Ok(Heard { noise: noise.max(-90.0), voice, peak })
}
const MMENUM: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
const IENUM: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const CLIENT2: GUID = GUID::from_u128(0x726778cd_f60a_4eda_82de_e47610cd78aa);
const CAPTURE: GUID = GUID::from_u128(0xc8adbd64_e71e_48a0_a4de_185c395cd317);
const DENIED: &str = "Windows does not let Duskayde hear the microphone. Look at Settings, Privacy, Microphone";
/// Listens for so many seconds. raw = past every effect; each(seconds that passed, loudness)
unsafe fn listen(me: u32, id: &str, raw: bool, secs: f32, each: &mut dyn FnMut(f32, f32)) -> Result<(Vec<f32>, u32), &'static str> {
    if let Some(t) = crate::tune::test() { return paper(me, &t, raw, secs, each); }
    CoInitializeEx(null(), 0);
    const LOST: &str = "This microphone is not there now";
    let (mut p, mut d, mut c, mut f, mut r) = (null_mut(), null_mut(), null_mut(), null_mut::<u8>(), null_mut());
    if CoCreateInstance(&MMENUM, null_mut(), 23, &IENUM, &mut p) < 0 || p.is_null() { return Err(LOST); }
    let e = Com(p);
    if vc!(e.0, 5, (*const u16, *mut Ptr) -> i32; wide(&format!("{{0.0.1.00000000}}.{id}")).as_ptr(), &mut d) < 0 || d.is_null() { return Err(LOST); }
    let d = Com(d);
    if vc!(d.0, 3, (*const GUID, u32, Ptr, *mut Ptr) -> i32; &CLIENT2, 23, null_mut(), &mut c) < 0 || c.is_null() { return Err(LOST); }
    let c = Com(c);
    if raw {
        #[repr(C)] struct Ask { size: u32, offload: i32, kind: i32, how: i32 }
        let a = Ask { size: 16, offload: 0, kind: 0, how: 1 };
        if vc!(c.0, 16, (*const Ask) -> i32; &a) < 0 { return Err("RAW"); }
    }
    if vc!(c.0, 8, (*mut *mut u8) -> i32; &mut f) < 0 || f.is_null() { return Err(LOST); }
    let g = |o: usize| u16::from_le_bytes([*f.add(o), *f.add(o + 1)]);
    let (tag, ch, rate, bits) = (g(0), g(2).max(1) as usize, u32::from_le_bytes([*f.add(4), *f.add(5), *f.add(6), *f.add(7)]), g(14));
    let float = tag == 3 || tag == 0xFFFE && g(24) == 3;
    let ok = vc!(c.0, 3, (i32, u32, i64, i64, *const u8, *const GUID) -> i32; 0, 0, 10_000_000, 0, f, null());
    CoTaskMemFree(f as _);
    if ok == 0x80070005u32 as i32 { return Err(DENIED); }
    if ok < 0 && raw { return Err("RAW"); }
    if ok < 0 { return Err("Another program holds this microphone alone"); }
    if vc!(c.0, 14, (*const GUID, *mut Ptr) -> i32; &CAPTURE, &mut r) < 0 || r.is_null() { return Err(LOST); }
    let r = Com(r);
    if vc!(c.0, 10, () -> i32;) < 0 { return Err(LOST); }
    let on = secs.is_infinite(); // only how loud it is counts: nothing is kept
    let (mut x, at) = (Vec::with_capacity((rate as f32 * if on { 1.0 } else { secs }) as usize + 4800), Instant::now());
    while at.elapsed().as_secs_f32() < secs {
        std::thread::sleep(Duration::from_millis(40));
        if gone(me) { return Err(""); }
        if on { x.clear() }
        let from = x.len();
        loop {
            let (mut n, mut b, mut n2, mut fl) = (0u32, null_mut::<u8>(), 0u32, 0u32);
            if vc!(r.0, 5, (*mut u32) -> i32; &mut n) < 0 { return Err(LOST); }
            if n == 0 { break; }
            if vc!(r.0, 3, (*mut *mut u8, *mut u32, *mut u32, *mut u64, *mut u64) -> i32; &mut b, &mut n2, &mut fl, null_mut(), null_mut()) < 0 { return Err(LOST); }
            for i in 0..n2 as usize {
                if fl & 2 != 0 || b.is_null() { x.push(0.0); continue; }
                let one = |j: usize| { let o = i * ch + j; match (float, bits) { (true, 32) => (b as *const f32).add(o).read_unaligned(), (_, 16) => (b as *const i16).add(o).read_unaligned() as f32 / 32768.0, (_, 32) => (b as *const i32).add(o).read_unaligned() as f32 / 2_147_483_648.0,
                    (_, 24) => { let q = b.add(o * 3); (i32::from_le_bytes([0, *q, *q.add(1), *q.add(2)]) >> 8) as f32 / 8_388_608.0 } _ => 0.0 } };
                x.push((0..ch).map(one).fold(0.0f32, |a, v| if v.abs() > a.abs() { v } else { a })); // a microphone on one side only is as loud
            }
            vc!(r.0, 4, (u32) -> i32; n2);
        }
        let new = &x[from..];
        if !new.is_empty() { each(at.elapsed().as_secs_f32(), db((new.iter().map(|v| v * v).sum::<f32>() / new.len() as f32).sqrt())) }
    }
    vc!(c.0, 11, () -> i32;);
    Ok((x, rate))
}
/// A test has a recording instead of a microphone: 48000 Hz, one side, 16 bit, no head
fn paper(me: u32, t: &Path, raw: bool, secs: f32, each: &mut dyn FnMut(f32, f32)) -> Result<(Vec<f32>, u32), &'static str> {
    let b = fs::read(t.join(if raw { "mic_raw.pcm" } else { "mic_wet.pcm" })).map_err(|_| "This microphone is not there now")?;
    let x: Vec<f32> = b.chunks_exact(2).take((secs * 48000.0) as usize).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
    for (i, c) in x.chunks(4800).enumerate() { std::thread::sleep(Duration::from_millis(20)); if gone(me) { return Err(""); } each(i as f32 / 10.0, db((c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt())) }
    Ok((x, 48000))
}
const QUIET: f32 = 3.0;
const TALK: f32 = 7.0;
/// What the last round brought
pub struct Round { pub t: Tuned, pub more: Vec<Found>, pub first: bool }
static ROUND: Mutex<Option<Round>> = Mutex::new(None);
/// The last recordings, only here and only until Duskayde closes: to hear before and after, and for the next round
static TAKES: Mutex<Vec<Take>> = Mutex::new(vec![]);
pub fn round() -> Option<Round> { ROUND.lock().unwrap().take() }
pub fn can_play() -> bool { !TAKES.lock().unwrap().is_empty() }
pub fn forget() { TAKES.lock().unwrap().clear() }
const LONG: f32 = 12.0; // talk
const LOUD: f32 = 4.0; // shout
const KEYS: f32 = 4.0;
/// Without any effect: `rest` = our own filter has to be silent for that, this driver has no way past it
unsafe fn bare(me: u32, id: &str, at_end: bool, secs: f32, show: &mut dyn FnMut(f32, f32)) -> Result<(Vec<f32>, u32), &'static str> {
    static ONE: Mutex<()> = Mutex::new(()); // the next one waits until a cancelled one has put your filter back
    let _one = ONE.lock().unwrap();
    let r = if at_end { Err("RAW") } else { listen(me, id, true, secs, show) };
    if r != Err("RAW") { return r; }
    if crate::own::on(id) {
        let Some(t) = crate::own::mine(id).filter(|_| crate::own::playing(id)) else { return listen(me, id, false, secs, show) };
        crate::own::give(id, &t, false);
        std::thread::sleep(Duration::from_millis(500));
        let r = listen(me, id, false, secs, show);
        crate::own::give(id, &t, true);
        return r;
    }
    let f = kit().cfg.filter(|_| used(&kit())).map(|c| c.join(FILE));
    let was = f.as_ref().and_then(|f| fs::read(f).ok());
    match (&f, &was) {
        (Some(f), Some(b)) => { let _ = fs::write(f, concat!("# ", sys!(), " is measuring\r\n")); std::thread::sleep(Duration::from_millis(400)); let r = listen(me, id, false, secs, show); let _ = fs::write(f, b); r }
        _ if !list().iter().any(|m| m.id == id && m.apo) => listen(me, id, false, secs, show),
        _ => Err("Press USE THIS FILTER first, then it can be measured"),
    }
}
/// One round: silence, talk, a shout, keyboard; then thousands of settings are tried. now = the filter you have, live = it is on right now
pub fn learn(id: String, at_end: bool, now: Option<Set>, keep: bool, live: bool, can: (bool, bool), engine: bool) {
    if busy() { return; }
    let me = begin(Ear::Quiet(QUIET as u8));
    std::thread::spawn(move || unsafe {
        let all = QUIET + LONG + LOUD + KEYS;
        let mut show = |s: f32, l: f32| { let left = |e: f32| (e - s).ceil().max(1.0) as u8; ear_is(me, if s < QUIET { Ear::Quiet(left(QUIET)) } else if s < QUIET + LONG { Ear::Talk(left(QUIET + LONG)) } else if s < all - KEYS { Ear::Shout(left(all - KEYS)) } else { Ear::Keys(left(all)) }, l.round()) };
        // at the same time what the others hear: does it do what it should?
        let other = (now.is_some() && live && !at_end).then(|| { let id = id.clone(); std::thread::spawn(move || listen(me, &id, false, all, &mut |_, _| {})) });
        let r = bare(me, &id, at_end, all, &mut show);
        let real = other.and_then(|t| t.join().ok()).and_then(|r| r.ok());
        let (x, rate) = match r { Ok(x) => x, Err(e) => return ear_is(me, Ear::Bad(e), -90.0) };
        ear_is(me, Ear::Think(0), -90.0);
        let x = to48(&x, rate);
        let at = |s: f32| ((s * RATE) as usize / 480 * 480).min(x.len() / 480 * 480);
        if x.len() < 48000 * 16 { return ear_is(me, Ear::Bad("The microphone sent nothing. Is another program holding it?"), -90.0); }
        // you need a moment until you stop or begin
        let t = Take { quiet: at(0.4)..at(QUIET - 0.1), talk: at(QUIET)..at(QUIET + LONG), shout: at(QUIET + LONG)..at(all - KEYS), keys: at(all - KEYS + 0.8)..at(all), x };
        let mut l = vec![t];
        if now.is_some() { l.extend(TAKES.lock().unwrap().iter().take(2).cloned()) }
        match fit::tune(&l, now.as_ref(), keep, can, &|p| ear_is(me, Ear::Think((p * 100.0) as u8), -90.0), &|| gone(me)) {
            Ok(t) => {
                let mut more = now.as_ref().map_or(vec![], |n| fit::story(&t, n));
                if let (Some((w, r)), Some(n)) = (real, &now) {
                    let w = to48(&w, r);
                    if let Some((like, up)) = fit::same(&run(n, &l[0].x), &w) {
                        if like < 0.7 || up.abs() > 7.0 { more.push(Found { good: false, what: "YOUR FRIENDS HEAR SOMETHING ELSE".into(), more: if rate != 48000 && !engine { format!("Set the microphone to 48000 Hz in Windows, now {rate}: the noise remover needs that") } else { "Another effect works on this microphone too. Look into the program of your microphone".into() } }) }
                    }
                }
                { let _g = EAR.lock().unwrap(); if gone(me) { return; } *TAKES.lock().unwrap() = l; *ROUND.lock().unwrap() = Some(Round { t, more, first: now.is_none() }); }
                ear_is(me, Ear::Done, -90.0)
            }
            Err(e) => ear_is(me, Ear::Bad(e), -90.0),
        }
    });
}
/// The last recording as it came, or through this filter; both equally loud, so you hear what really is different
pub fn replay(s: Option<Set>, full: Set) {
    if busy() { return; }
    let Some(t) = TAKES.lock().unwrap().first().cloned() else { return };
    let secs = 8.0f32;
    let me = begin(Ear::Play(secs as u8));
    std::thread::spawn(move || unsafe {
        let part = |y: &[f32]| y[t.talk.start..(t.talk.start + (secs * RATE) as usize).min(t.talk.end).min(y.len())].to_vec();
        let loud = |y: &[f32]| { let mut l: Vec<f32> = y.chunks(4800).map(|c| c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).collect(); l.sort_by(f32::total_cmp); l[l.len() * 3 / 4..].iter().sum::<f32>().max(1e-9) };
        let y = part(&run(&full, &t.x));
        let y = match s { Some(_) => y, None => { let x = part(&t.x); let top = x.iter().fold(0.001f32, |m, x| m.max(x.abs())); let g = (loud(&y) / loud(&x)).sqrt().min(0.98 / top); x.iter().map(|x| x * g).collect() } };
        sound(me, &y, 48000);
    });
}
unsafe fn sound(me: u32, x: &[f32], rate: u32) {
    let d: Vec<u8> = x.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    let n = |x: u32| x.to_le_bytes();
    let w = [b"RIFF".as_slice(), &n(36 + d.len() as u32), b"WAVEfmt ", &n(16), &[1, 0, 1, 0], &n(rate), &n(rate * 2), &[2, 0, 16, 0], b"data", &n(d.len() as u32), &d].concat();
    ear_is(me, Ear::Play((x.len() as f32 / rate as f32).ceil() as u8), -90.0);
    if let Some(t) = crate::tune::test() { let _ = fs::write(t.join("mic_back.wav"), &w); std::thread::sleep(Duration::from_millis(300)) } else if !gone(me) {
        PlaySoundW(w.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        let (at, secs) = (Instant::now(), x.len() as f32 / rate as f32 + 0.3);
        while at.elapsed().as_secs_f32() < secs && !gone(me) { std::thread::sleep(Duration::from_millis(30)) }
        PlaySoundW(null(), null_mut(), 0); // before the memory goes
    }
    ear_is(me, Ear::No, -90.0)
}
/// Three seconds of silence, then you talk
pub fn hear(id: String, at_end: bool) {
    if busy() { return; }
    let me = begin(Ear::Quiet(QUIET as u8));
    std::thread::spawn(move || unsafe {
        let mut show = |s: f32, l: f32| { let l = l.round(); ear_is(me, if s < QUIET { Ear::Quiet((QUIET - s).ceil() as u8) } else { Ear::Talk((QUIET + TALK - s).ceil().max(1.0) as u8) }, l) };
        let r = bare(me, &id, at_end, QUIET + TALK, &mut show);
        match r.and_then(|(x, rate)| measure(&x, rate, QUIET)) { Ok(h) => { { let _g = EAR.lock().unwrap(); if gone(me) { return; } *HEARD.lock().unwrap() = Some(h); } ear_is(me, Ear::Done, -90.0) } Err(e) => ear_is(me, Ear::Bad(e), -90.0) }
    });
}
/// How the others hear you: five seconds, and back into your ears
pub fn mirror(id: String) {
    if busy() { return; }
    let me = begin(Ear::Talk(5));
    std::thread::spawn(move || unsafe {
        match listen(me, &id, false, 5.0, &mut |s, l| ear_is(me, Ear::Talk((5.0 - s).ceil().max(1.0) as u8), l.round())) {
            Ok((x, rate)) if !x.is_empty() => sound(me, &x, rate),
            Ok(_) => ear_is(me, Ear::Bad("The microphone sent nothing. Is another program holding it?"), -90.0),
            Err(e) => ear_is(me, Ear::Bad(e), -90.0),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mic() -> Mic { Mic { id: "{08c42dcd-ff3e-47ba-85b5-a52f84fe8eea}".into(), name: "Microphone".into(), dev: "Sound Blaster GC7".into(), apo: true, ours: false, off: false, rate: 48000, at_end: false } }
    fn full() -> Kit { Kit { dir: Some("C:\\A".into()), cfg: Some("C:\\A\\config".into()), noise: Some(r"C:\Program Files\VSTPlugins\rnnoise_stereo.dll".into()), rea: Some(r"C:\Program Files\VSTPlugins\ReaPlugs".into()) } }
    #[test]
    fn cancelled_says_nothing() {
        let a = begin(Ear::Talk(5));
        assert!(busy() && !gone(a) && cancel() && !busy() && gone(a) && !cancel());
        ear_is(a, Ear::Think(5), 0.0);
        assert!(!busy());
        let b = begin(Ear::Quiet(3));
        ear_is(a, Ear::Bad("x"), 0.0); // the old one comes to its end late
        assert!(ear().0 == Ear::Quiet(3) && !gone(b) && cancel());
    }
    #[test]
    fn rnnoise_numbers() { // the very line that was made by hand for the Wave
        assert_eq!(rnnoise(0.75, 15.0, 2.0), "VkMyIcMAAAA8P3htbCB2ZXJzaW9uPSIxLjAiIGVuY29kaW5nPSJVVEYtOCI/PiA8Uk5Ob2lzZT48UEFSQU0gaWQ9InZhZF9ncmFjZV9wZXJpb2QiIHZhbHVlPSIxNS4wIi8+PFBBUkFNIGlkPSJ2YWRfcmV0cm9hY3RpdmVfZ3JhY2VfcGVyaW9kIiB2YWx1ZT0iMi4wIi8+PFBBUkFNIGlkPSJ2YWRfdGhyZXNob2xkIiB2YWx1ZT0iMC43NSIvPjwvUk5Ob2lzZT4A");
    }
    #[test]
    fn your_settings_come_back() {
        let t = "# mine\r\nInclude: example.txt\r\nDevice: Speakers Sound Blaster GC7\r\nInclude: headphones.txt\r\n\r\nDevice: Microphone Sound Blaster GC7 {08c42dcd-ff3e-47ba-85b5-a52f84fe8eea}\r\nInclude: mic_near.txt\r\n# Include: mic_far.txt\r\n";
        let m = mic();
        let n = with(t, &m);
        assert!(n.contains(&format!("{AWAY}Include: mic_near.txt")) && n.contains(&format!("{AWAY}Include: example.txt")) && n.contains("\r\nInclude: headphones.txt") && n.contains(concat!("Device: Microphone Sound Blaster GC7\r\nStage: capture\r\nInclude: ", sys_low!(), "_mic.txt")));
        assert_eq!(with(&n, &m), n); // twice is the same as once
        assert_eq!(without(&n), t);
        assert!(yours(&n, &m).len() == 4 && yours(t, &m).len() == 2);
    }
    #[test]
    fn a_new_number() {
        let (mut m, t) = (mic(), "Device: Speakers Sound Blaster GC7 {3bc6bf63-0000-0000-0000-000000000000}\r\nDevice: Microphone Sound Blaster GC7 {08c42dcd-ff3e-47ba-85b5-a52f84fe8eea}\r\nInclude: x.txt");
        assert_eq!(renumber(t, &m, &[m.id.clone()]), t);
        let old = std::mem::replace(&mut m.id, "{11111111-2222-3333-4444-555555555555}".into());
        assert_eq!(renumber(t, &m, &[m.id.clone()]), t.replace(&old, &m.id));
        assert_eq!(renumber(t, &m, &[m.id.clone(), old]), t); // the old one is still there: it is another microphone
        assert_eq!(plain("2- Fifine Microphone"), "Fifine Microphone");
        assert_eq!(plain("USB- Mic"), "USB- Mic");
    }
    #[test]
    fn presets_are_whole() {
        for kind in 0..3 { for far in 0..3 { for noise in 0..3 { for heard in [None, Some(Heard { noise: -52.0, voice: -35.5, peak: -14.0 }), Some(Heard { noise: -40.0, voice: -12.0, peak: 0.0 })] {
            let w = Want { kind, far, noise, own: false, heard, fix: [0; 4], mine: None, engine: false };
            let e = preset(&Want { engine: true, ..w.clone() }, &full());
            assert!(e.lines().filter(|l| !l.starts_with('#')).count() == 1 && e.contains(concat!(r"C:\A\config\", sys!(), r"\", sys_low!(), r"_mic_")), "{e}");
            let t = preset(&w, &full());
            assert_eq!(t.lines().filter(|l| l.starts_with("VSTPlugin:")).count(), 4, "{t}");
            assert!(t.lines().all(|l| l.starts_with('#') || l.contains(": ")));
            let p: f32 = t.lines().find_map(|l| l.strip_prefix("Preamp: ")).unwrap().trim_end_matches(" dB").parse().unwrap();
            assert!((-6.0..=20.0).contains(&p));
            if heard.is_some_and(|h| h.peak == 0.0) { assert!(p <= -1.0) }
            assert!(!preset(&Want { own: true, ..w.clone() }, &full()).contains("VST") && !preset(&w, &Kit::default()).contains("VST"));
        } } } }
    }
    /// This PC as it is, only read: what is found, may it be mended without an administrator, how often Windows would wake the guard
    #[test]
    #[ignore]
    fn this_pc() {
        println!("{:?}", kit());
        for m in list() {
            let (r, k) = place(&fx(&m.id));
            let may = unsafe { let mut h = null_mut(); let ok = RegOpenKeyExW(r, k.as_ptr(), 0, KEY_SET_VALUE, &mut h) == 0; if ok { RegCloseKey(h); } ok };
            println!("{m:?}\n  state {:?}, may write {may}, own settings {}", look(&m.key()).0, has_own(&kit(), &m));
        }
        let at = Instant::now(); let mut n = 0;
        for _ in 0..200 { list(); }
        println!("one look: {:.2} ms", at.elapsed().as_secs_f32() * 5.0);
        unsafe {
            let ((r, k), mut h, e) = (place(MICS), null_mut(), CreateEventW(null(), 0, 0, null()));
            RegOpenKeyExW(r, k.as_ptr(), 0, KEY_NOTIFY | KEY_READ, &mut h);
            let at = Instant::now();
            while at.elapsed().as_secs() < 40 { RegNotifyChangeKeyValue(h, 1, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, e, 1); if WaitForSingleObject(e, 40_000) == 0 { n += 1 } }
        }
        println!("woken {n} times in 40 seconds");
    }
    /// For the listening test: MICPCM = folder with name-kind-far.pcm (48000 Hz, 16 bit), writes the preset of each next to it
    #[test]
    #[ignore]
    fn for_recordings() {
        for f in fs::read_dir(std::env::var("MICPCM").unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pcm")) {
            let n: Vec<usize> = f.file_stem().unwrap().to_string_lossy().split('-').skip(1).map(|x| x.parse().unwrap()).collect();
            let x: Vec<f32> = fs::read(&f).unwrap().chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
            let quiet: Vec<f32> = { let mut l: Vec<&[f32]> = x.chunks_exact(4800).collect(); l.sort_by(|a, b| a.iter().map(|v| v * v).sum::<f32>().total_cmp(&b.iter().map(|v| v * v).sum::<f32>())); l[..(l.len() / 12).max(3)].concat() };
            let h = measure(&[&quiet[..], &x[..]].concat(), 48000, quiet.len() as f32 / 48000.0);
            for (m, h) in [("measured", h.clone().ok()), ("guessed", None)] {
                let noise = h.map_or(1, |h| match h.voice - h.noise { x if x > 28.0 => 0, x if x > 17.0 => 1, _ => 2 });
                fs::write(f.with_extension(format!("{m}.txt")), preset(&Want { kind: n[0], far: n[1], noise, own: false, heard: h, fix: [0; 4], mine: None, engine: false }, &full())).unwrap();
            }
            println!("{} {h:?}", f.display());
            let w = Want { kind: n[0], far: n[1], noise: 1, own: false, heard: h.ok(), fix: [0; 4], mine: None, engine: false };
            let (at, y) = (Instant::now(), run(&w.set(), &x));
            println!("  engine {:?}", at.elapsed());
            fs::write(f.with_extension("eng.txt"), preset(&w, &full())).unwrap();
            fs::write(f.with_extension("eng"), y.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        }
    }
    #[test]
    fn hears_a_voice() {
        let mut seed = 1u32;
        let mut hiss = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f32 / u32::MAX as f32 * 2.0 - 1.0 };
        let x: Vec<f32> = (0..480_000).map(|i| { let t = i as f32 / 48000.0; hiss() * 0.003 + if t > 3.2 && (t * 2.0) as i32 % 2 == 0 { (t * 1000.0).sin() * 0.05 } else { 0.0 } }).collect();
        let h = measure(&x, 48000, 3.0).unwrap();
        assert!((h.noise + 55.2).abs() < 1.0 && (h.voice + 29.0).abs() < 1.0 && (h.peak + 25.6).abs() < 1.0, "{h:?}");
        assert!(measure(&vec![0.0; 480_000], 48000, 3.0).is_err() && measure(&x[..140_000], 48000, 3.0).is_err());
    }
}
