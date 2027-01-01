//! The sounds of clicks: made here from numbers, no files. Only CLASSIC is the old click.wav.
use std::{f32::consts::TAU, path::PathBuf, ptr::null_mut, sync::{mpsc::{channel, Sender}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::Media::Audio::*;

pub const KINDS: [(&str, &str); 12] = [("pop", "POP"), ("glass", "GLASS"), ("bubble", "BUBBLE"), ("wood", "WOOD"), ("key", "KEYBOARD"), ("neon", "NEON"), ("deep", "DEEP"), ("drop", "WATER DROP"), ("tick", "TICK"), ("classic", "CLASSIC"), ("mix", "MIXED"), ("mine", "YOUR OWN")];
/// What you did: opened something, another page or button, a switch on / off, over an icon, the start menu comes / goes
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ev { Open, Tab, On, Off, Hover, Show, Hide }

const RATE: f32 = 44100.0;
/// One sound from 0 to 1. f = higher or lower than usual
fn make(kind: &str, f: f32) -> Vec<f32> {
    let long = match kind { "glass" => 0.34, "neon" | "drop" => 0.2, "deep" => 0.18, "key" | "bubble" => 0.13, _ => 0.09 };
    let n = (long * RATE) as usize;
    let (mut turn, mut noise, mut soft) = (0.0f32, 0x2545_F491u32, 0.0f32);
    let mut v: Vec<f32> = (0..n).map(|i| {
        let t = i as f32 / RATE;
        let tone = |hz: f32, fall: f32| (TAU * hz * f * t).sin() * (-t / fall).exp();
        noise ^= noise << 13; noise ^= noise >> 17; noise ^= noise << 5;
        let hiss = noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
        soft += (hiss - soft) * 0.35;
        // a tone that slides: its turns are added up
        let mut slide = |from: f32, to: f32, over: f32| { turn += TAU * f * (to + (from - to) * (-t / over).exp()) / RATE; turn.sin() };
        match kind {
            "glass" => tone(1180.0, 0.085) + 0.55 * tone(1180.0 * 2.76, 0.045) + 0.3 * tone(1180.0 * 5.4, 0.018) + 0.25 * tone(1768.0, 0.11),
            "bubble" => slide(330.0, 1050.0, 0.045) * (-t / 0.032).exp(),
            "wood" => tone(520.0, 0.016) + 0.6 * tone(1290.0, 0.009) + 0.5 * soft * (-t / 0.003).exp(),
            "key" => { // down, then the key comes up again
                let hit = |a: f32, hz: f32| if t < a { 0.0 } else { let t = t - a; soft * 1.6 * (-t / 0.0035).exp() + 0.8 * (TAU * hz * f * t).sin() * (-t / 0.014).exp() };
                hit(0.0, 210.0) + 0.45 * hit(0.058, 340.0)
            }
            "neon" => { // two steps up, warm
                let (hz, t1) = if t < 0.055 { (587.3, t) } else { (880.0, t - 0.055) };
                let x = TAU * hz * f * t;
                (x.sin() + 0.3 * (2.0 * x).sin() + 0.14 * (3.0 * x).sin()) * (-t1 / 0.05).exp() * (t1 / 0.003).min(1.0)
            }
            "deep" => slide(190.0, 62.0, 0.03) * (-t / 0.05).exp() + 0.25 * soft * (-t / 0.004).exp(),
            "drop" => slide(1500.0, 620.0, 0.012) * 0.9 * (-t / 0.02).exp() + if t > 0.05 { (TAU * (760.0 + (t - 0.05) * 5200.0) * f * (t - 0.05)).sin() * (-(t - 0.05) / 0.03).exp() } else { 0.0 },
            "tick" => tone(2300.0, 0.005) + 0.4 * tone(4100.0, 0.003),
            _ => slide(720.0, 250.0, 0.016) * (-t / 0.026).exp(),
        }
    }).collect();
    let top = v.iter().fold(0.001f32, |a, x| a.max(x.abs()));
    for (i, x) in v.iter_mut().enumerate() { *x *= (i as f32 / 44.0).min(1.0) * ((n - i) as f32 / 400.0).min(1.0) / top } // no crack at either end
    v
}
fn wave(kind: &str, e: Ev, vol: f32, turn: u32) -> Vec<u8> {
    let (f, a) = match e { Ev::Open => (1.0, 1.0), Ev::Tab => (0.86, 0.6), Ev::On => (1.16, 0.7), Ev::Off => (0.78, 0.6), Ev::Hover => (1.35, 0.22), Ev::Show => (1.05, 0.75), Ev::Hide => (0.72, 0.5) };
    let f = f * [1.0, 1.035, 0.97, 1.015][turn as usize % 4]; // never twice exactly the same
    let mut v = make(kind, f);
    if e == Ev::Show { // the menu: a second, higher one right after
        let (b, at) = (make(kind, f * 1.335), (0.055 * RATE) as usize);
        v.resize(v.len().max(at + b.len()), 0.0);
        for (i, x) in b.iter().enumerate() { v[at + i] = (v[at + i] * 0.8 + x * 0.8).clamp(-1.0, 1.0) }
    }
    wav(&v, a * vol * vol * 0.6)
}
/// A sound file out of numbers from -1 to 1
pub fn wav(v: &[f32], loud: f32) -> Vec<u8> {
    let d: Vec<u8> = v.iter().flat_map(|x| ((x * loud * 32767.0) as i16).to_le_bytes()).collect();
    let n = |x: usize| (x as u32).to_le_bytes();
    [b"RIFF".as_slice(), &n(36 + d.len()), b"WAVEfmt ", &n(16), &[1, 0, 1, 0], &n(44100), &n(88200), &[2, 0, 16, 0], b"data", &n(d.len()), &d].concat()
}

static LINE: Mutex<Option<Sender<(String, Ev, f32, PathBuf)>>> = Mutex::new(None);
/// Plays on a thread of its own, so a click never waits for the sound card.
pub fn play(kind: &str, e: Ev, vol: f32, file: PathBuf) {
    let mut l = LINE.lock().unwrap();
    let tx = l.get_or_insert_with(|| {
        let (tx, rx) = channel::<(String, Ev, f32, PathBuf)>();
        std::thread::spawn(move || {
            let (mut turn, mut held, mut last): (u32, Vec<u8>, Option<Instant>) = (0, vec![], None);
            while let Ok(mut x) = rx.recv() {
                while let Ok(y) = rx.try_recv() { x = y } // only the newest
                let (kind, e, vol, file) = x;
                if e == Ev::Hover && last.is_some_and(|t| t.elapsed() < Duration::from_millis(90)) { continue; } // never cuts a click short
                last = Some(Instant::now());
                turn = turn.wrapping_add(1);
                let kind = if kind == "mix" { KINDS[(turn as usize * 5 + e as usize) % 9].0 } else { &kind };
                unsafe {
                    if kind == "classic" && file.exists() { PlaySoundW(crate::gfx::wide(&file.to_string_lossy()).as_ptr(), null_mut(), SND_FILENAME | SND_ASYNC | SND_NODEFAULT); continue; }
                    // your own: the same every time, only softer for small things. Not there (yet)? The first one
                    let own = if kind == "mine" { std::fs::read(&file).ok().filter(|b| b.len() > 100) } else { None };
                    let new = match own {
                        Some(b) => { let a = match e { Ev::Open => 1.0, Ev::Hover => 0.22, Ev::Hide => 0.5, _ => 0.65 }; wav(&b[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect::<Vec<_>>(), a * vol * vol * 0.6) }
                        None => wave(if kind == "mine" { KINDS[0].0 } else { kind }, e, vol, turn),
                    };
                    PlaySoundW(new.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
                    drop(std::mem::replace(&mut held, new)); // it must live while it plays; the one before is silent by now
                }
            }
        });
        tx
    });
    let _ = tx.send((kind.into(), e, vol, file));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sounds_are_clean() {
        let mut seen: Vec<Vec<f32>> = vec![];
        for (k, _) in KINDS.iter().filter(|k| !matches!(k.0, "mix" | "classic" | "mine")) {
            for f in [0.7, 1.0, 1.8] {
                let v = make(k, f);
                assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{k}");
                assert!(v[0].abs() < 0.03 && v[v.len() - 1].abs() < 0.02, "{k} cracks at an end");
                // the strongest must come at once, or a click feels late
                let top = v.iter().position(|x| x.abs() > 0.5).unwrap();
                assert!(top < (RATE * 0.02) as usize, "{k} comes late: {top}");
            }
            let v = make(k, 1.0);
            let w = wave(k, Ev::Open, 0.08, 0); // nearly silent
            assert!(unsafe { PlaySoundW(w.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_SYNC | SND_NODEFAULT) } != 0, "{k} is not played");
            assert!(!seen.contains(&v));
            seen.push(v);
            for e in [Ev::Open, Ev::Show, Ev::Hover] { let w = wave(k, e, 1.0, 1); assert_eq!(w.len() as u32 - 8, u32::from_le_bytes(w[4..8].try_into().unwrap())) }
        }
    }
}
