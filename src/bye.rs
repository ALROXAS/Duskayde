//! Duskayde is being removed: does the filter on the microphone and the headphones go with it? It lives in the sound of Windows, so it would go on by
//! itself. Yes = everything as it was before, no = it goes on without us, and a Duskayde installed again finds it.
use crate::{deep, mic, own, tune};
use std::fs;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const ASK: &str = "Your sound filter is still on\n\nTake it off the microphone and the headphones too?\n\nYES = the sound is as it was before Duskayde. Windows asks for permission once, and the sound is gone for a moment.\nNO = the filter goes on without Duskayde. To change it or take it off later, install Duskayde again.";
const AGAIN: &str = "The filter is still on, Windows was not allowed to change it.\n\nTry once more?";

/// Anything of ours in the sound of this PC
fn there() -> (bool, bool) { (!own::devices().is_empty(), mic::used(&mic::kit())) }
unsafe fn yes(s: &str) -> bool {
    if let Some(d) = tune::test() { // a test shows no window
        let f = d.join("fake");
        let _ = fs::write(f.join("asked.txt"), s);
        return fs::read_to_string(f.join("answer.txt")).is_ok_and(|t| t.trim() == "yes");
    }
    MessageBoxW(std::ptr::null_mut(), crate::ar::wide(s).as_ptr(), crate::ar::wide("Duskayde").as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST | crate::ar::side()) == IDYES
}
pub unsafe fn filter() {
    if there() == (false, false) || !yes(ASK) { return; }
    while !off() { if !yes(AGAIN) || tune::test().is_some() { return; } }
}
fn off() -> bool {
    let k = mic::kit();
    if mic::used(&k) { mic::undo(&k); mic::file_gone(&k) } // your own lines of Equalizer APO are back; the program itself is yours
    for l in own::devices().chunks(12) {
        let l = l.join("+");
        deep::ask(&format!("off:{l}"));
        if tune::test().is_some() { own::obey("off", &l, std::time::Duration::ZERO); } // in its own registry
    }
    let gone = there() == (false, false);
    if gone { own::texts_gone(); mic::file_gone(&k) } // once more: nothing holds the files now
    gone
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::own::DEVICES;
    use std::time::Duration;
    use windows_sys::Win32::System::Registry::*;
    const M: &str = "{08c42dcd-ff3e-47ba-85b5-a52f84fe8eea}";
    const H: &str = "{4b76898e-8f66-4200-8c25-b2d817e9bd1f}";
    const OWN: &str = "# mine\r\nDevice: Speakers Sound Blaster GC7\r\nInclude: headphones.txt\r\n\r\nDevice: Microphone X {08c42dcd-ff3e-47ba-85b5-a52f84fe8eea}\r\nInclude: my_mic.txt\r\n";
    /// DUSKAYDE_DATA = a new folder named own-test...: a registry and files of its own
    #[test]
    #[ignore]
    fn goes_or_stays() {
        let d = tune::test().unwrap();
        assert!(d.to_string_lossy().contains("own-test"));
        let (fx, cfg) = (|k: &str, i: &str| format!(r"{DEVICES}\{k}\{i}\FxProperties"), d.join(r"fake\apo"));
        mic::remove_tree("SOFTWARE");
        for (k, i) in [("Capture", M), ("Render", H)] { mic::make(&fx(k, i)); }
        mic::make(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Audio");
        mic::make(r"SOFTWARE\EqualizerAPO");
        mic::put(r"SOFTWARE\EqualizerAPO", "ConfigPath", REG_SZ, &mic::words(&cfg.to_string_lossy()));
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("config.txt"), OWN).unwrap();
        fs::write(cfg.join("my_mic.txt"), "Preamp: 1 dB").unwrap();
        let m = mic::Mic { id: M.into(), name: "Microphone".into(), dev: "X".into(), ..mic::list().into_iter().next().unwrap_or_default() };
        let say = |t: &str| fs::write(d.join(r"fake\answer.txt"), t).unwrap();
        let on = || {
            assert!(mic::apply(&mic::kit(), &m, &mic::Want::read(&|_| String::new()), Some("Preamp: 3 dB")).is_ok());
            for i in [M, H] { assert!(own::write(i, "Preamp: -2 dB") && own::obey("put", i, Duration::ZERO) == 1 && own::on(i)); }
            assert!(there() == (true, true));
        };
        on();
        say("no");
        unsafe { filter() }
        assert!(there() == (true, true) && own::on(M) && own::on(H) && own::folder().is_dir() && fs::read_to_string(d.join(r"fake\asked.txt")).unwrap() == ASK);
        say("yes");
        if std::env::var("LEAVE_ON").is_ok() { return; } // for the program itself: --uninstall
        unsafe { filter() }
        gone(&cfg);
        let _ = fs::remove_file(d.join(r"fake\asked.txt"));
        unsafe { filter() } // nothing there: nobody is asked
        assert!(!d.join(r"fake\asked.txt").exists());
    }
    fn gone(cfg: &std::path::Path) {
        assert!(there() == (false, false) && !own::on(M) && !own::on(H) && !own::folder().exists());
        assert!(fs::read_to_string(cfg.join("config.txt")).unwrap() == OWN && !cfg.join(concat!(sys_low!(), "_mic.txt")).exists() && cfg.join("my_mic.txt").exists());
    }
    #[test]
    #[ignore]
    fn is_gone() { gone(&tune::test().unwrap().join(r"fake\apo")) }
}
