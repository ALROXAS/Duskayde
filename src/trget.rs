//! Brings the translator's files, once, when you press the button: from Microsoft and from the page of the model, and only if every one is byte for byte what it should be.
use crate::{convert::{tie, Get}, tongues, tr::NEWS, updates::tell};
use std::{fs, path::Path, process::Stdio, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Mutex}};

struct File { name: &'static str, link: String, size: u64, sha: &'static str, part: Option<(u64, u64)> } // part: only this piece of a big zip
fn runtime() -> File { File { name: "onnxruntime.dll", link: "https://github.com/microsoft/onnxruntime/releases/download/v1.32.0/onnxruntime-win-x64-1.32.0.zip".into(), size: 7_019_982, sha: "348c3d29d6995eee37e3451825eaddb7ea7400be3afda6ca2286b12bc775f042", part: Some((237_551, 7_257_532)) } }
fn model(i: usize) -> Vec<File> {
    let t = &tongues::ALL[i];
    tongues::FILES.into_iter().zip(&t.files).map(|(name, (size, sha))| File { name, link: format!("https://huggingface.co/Xenova/opus-mt-en-{}/resolve/{}/{}{name}", t.repo, t.rev, if name.ends_with(".onnx") { "onnx/" } else { "" }), size: *size, sha, part: None }).collect()
}
fn from(i: usize) -> String {
    let r = tongues::ALL[i].repo;
    format!("The files here were not made by Duskayde.\r\n\r\nonnxruntime.dll: ONNX Runtime 1.32.0, Copyright (c) Microsoft Corporation, MIT License\r\nhttps://github.com/microsoft/onnxruntime\r\n\r\nThe others: opus-mt-en-{r} by Helsinki-NLP, University of Helsinki (Apache License 2.0; some of them CC BY 4.0), made ready for ONNX by Xenova\r\nhttps://huggingface.co/Helsinki-NLP/opus-mt-en-{r}\r\nhttps://huggingface.co/Xenova/opus-mt-en-{r}\r\n")
}

/// Which language comes right now
static WHICH: AtomicUsize = AtomicUsize::new(0);
pub fn which() -> usize { WHICH.load(Relaxed) }
/// MB still to bring for this one
pub fn missing(i: usize) -> u64 { tongues::size(i) + if tongues::root().is_some_and(|r| r.join(tongues::RUNTIME).is_file()) { 0 } else { 7 } }
static GET: Mutex<Get> = Mutex::new(Get::No);
pub fn getting() -> Get { GET.lock().unwrap().clone() }
pub fn fetch(i: usize) {
    { let mut g = GET.lock().unwrap(); if matches!(*g, Get::Comes(_)) { return; } *g = Get::Comes(0); WHICH.store(i, Relaxed) }
    std::thread::spawn(move || {
        let r = bring(i);
        *GET.lock().unwrap() = match r { Ok(()) => Get::No, Err(e) => Get::Bad(e) };
        tell(NEWS);
    });
}
fn bring(i: usize) -> Result<(), &'static str> {
    const NO: &str = "The folder of Duskayde can't be written";
    let root = tongues::root().ok_or(NO)?;
    let (new, end) = (root.with_file_name("translate coming"), tongues::dir(&root, i)); // the first is ours alone
    let mut files = model(i);
    if !root.join(tongues::RUNTIME).is_file() { files.insert(0, runtime()) }
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new).map_err(|_| NO)?;
    let all: u64 = files.iter().map(|f| f.size).sum();
    let mut had = 0;
    let r = files.iter().try_for_each(|f| { let r = one(f, i, &new, had, all); had += f.size; r }).and_then(|()| {
        fs::create_dir_all(&end).map_err(|_| NO)?;
        let _ = fs::write(end.join(tongues::NOTE), from(i));
        files.iter().try_for_each(|f| fs::rename(new.join(f.name), if f.part.is_some() { root.join(f.name) } else { end.join(f.name) }).map_err(|_| "Windows did not let it stay. Look at Windows Security"))
    });
    let _ = fs::remove_dir_all(&new);
    r
}
fn one(f: &File, i: usize, d: &Path, had: u64, all: u64) -> Result<(), &'static str> {
    let to = d.join(if f.part.is_some() { "piece" } else { f.name });
    // a test brings its own files
    let own = std::env::var("DUSKAYDE_DATA").is_ok().then(|| std::env::var("DUSKAYDE_GET").unwrap_or_default()).filter(|x| x != "web");
    let link = own.map_or_else(|| f.link.clone(), |x| if f.part.is_some() { format!("{x}/onnxruntime.piece") } else if i == 0 { format!("{x}/{}", f.name) } else { format!("{x}/{}/{}", tongues::ALL[i].id, f.name) });
    let mut c = crate::extras::hidden("curl.exe");
    c.args(["-s", "-f", "-L", "--retry", "2", "--connect-timeout", "15", "--speed-limit", "1000", "--speed-time", "60", "--proto-redir", "=https", "--max-filesize", "120000000"]);
    if let (Some((a, b)), true) = (f.part, link.starts_with("https:")) { c.arg("-r").arg(format!("{a}-{b}")); }
    let mut c = c.arg("-o").arg(&to).arg("--").arg(&link).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "Windows' own downloader (curl) is missing")?;
    unsafe { tie(&c) }
    loop {
        if let Ok(Some(s)) = c.try_wait() { if s.success() { break; } return Err("No connection, or it broke off. Try again"); }
        std::thread::sleep(std::time::Duration::from_millis(200));
        let p = ((had + fs::metadata(&to).map_or(0, |m| m.len())) * 100 / all).min(99) as u8;
        let mut g = GET.lock().unwrap();
        if *g != Get::Comes(p) { *g = Get::Comes(p); drop(g); tell(NEWS) }
    }
    if f.part.is_some() { // the piece begins like a zip of its own; tar grumbles that the end is missing, what came out is checked below
        let piece = fs::File::open(&to).map_err(|_| "It could not be unpacked")?;
        let _ = crate::extras::hidden("tar.exe").args(["-xf", "-", "--strip-components", "2", "-C"]).arg(d).stdin(piece).output();
    }
    let b = fs::read(d.join(f.name)).map_err(|_| "It could not be unpacked. Is the drive full?")?;
    if crate::selfup::sha(&b).iter().map(|x| format!("{x:02x}")).collect::<String>() != f.sha { return Err("A file was damaged, so it was not used. Try again"); }
    Ok(())
}
