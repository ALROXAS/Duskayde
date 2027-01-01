//! Is it good for THIS PC? Every switch and job of OPTIMIZE is held against the PC it runs on, before you press it. Orange = read first, red = not for this PC.
//! What has a mark is never switched on by "all at once", and asks you before it does anything.
use crate::{deep, gfx::Color, shell, store::hex};

/// What matters about this PC
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Me { pub laptop: bool, pub battery: bool, pub gb: u32, pub insider: bool, pub office: bool, pub restart: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warn { pub red: bool, pub short: &'static str, pub en: &'static str, pub ar: &'static str }
impl Warn {
    pub fn color(&self) -> Color { if self.red { RED() } else { ORANGE() } }
    /// Something you can put right yourself is only a matter of time
    pub fn head(&self) -> &'static str { if !self.red { "READ FIRST" } else if self.short.ends_with(" first") { "NOT NOW" } else { "NOT FOR THIS PC" } }
    pub fn line(&self) -> String { format!("{}: {}", self.head(), self.short) }
}
#[allow(non_snake_case)] pub fn RED() -> Color { hex(0xFF4238) }
#[allow(non_snake_case)] pub fn ORANGE() -> Color { hex(0xFFB02E) }
#[allow(non_snake_case)] pub fn GREEN() -> Color { hex(0x4ADE80) }

#[repr(C)] #[derive(Default)] struct Power { ac: u8, flag: u8, percent: u8, saver: u8, left: u32, full: u32 }
#[link(name = "kernel32")] extern "system" { fn GetSystemPowerStatus(p: *mut Power) -> i32; }

/// Only reads. In a test: what the test says
pub unsafe fn me() -> Me {
    if crate::tune::test().is_some() {
        let t = std::env::var("DUSKAYDE_PC").unwrap_or_default();
        let has = |x: &str| t.split(' ').any(|y| y == x);
        return Me { laptop: has("laptop"), battery: has("battery"), gb: if has("small") { 8 } else { 32 }, insider: has("insider"), office: has("office"), restart: has("restart") };
    }
    let mut p = Power::default();
    let ok = GetSystemPowerStatus(&mut p) != 0;
    let laptop = ok && p.flag != 255 && p.flag & 128 == 0;
    let k = r"SOFTWARE\Microsoft\WindowsSelfHost\Applicability";
    let text = |k: &str, n: &str| !shell::reg_pc(k, n).trim().is_empty();
    Me {
        laptop, battery: laptop && p.ac == 0, gb: ((deep::ram().all as f64 / (1u64 << 30) as f64).ceil()) as u32,
        insider: shell::reg_pc_num(k, "IsBuildFlightingEnabled") == Some(1) || text(k, "BranchName"),
        office: text(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", "Domain"),
        restart: shell::pc_key(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending"),
    }
}
const fn w(red: bool, short: &'static str, en: &'static str, ar: &'static str) -> Option<Warn> { Some(Warn { red, short, en, ar }) }
/// key = as in explain.rs. None = safe on this PC
pub fn warn(key: &str, me: &Me) -> Option<Warn> {
    if me.office && key.starts_with('d') { return w(true, "it belongs to a company", "This PC belongs to a company or a school. Its administrator decides about this, ask there first.", "هذا الجهاز تابع لشركة أو مدرسة. المسؤول عنه هو اللي يقرر، اسأله أول."); }
    match key {
        "t0" if me.laptop => w(false, "warmer, battery empties faster", "This is a laptop: while you play it gets warmer and the battery empties faster. Good only when it is plugged in.", "هذا لابتوب: وإنت تلعب يسخن أكثر والبطارية تخلص أسرع. زين بس لما يكون على الشاحن."),
        "t2" => w(false, "Xbox recording may stop", "Recording with the Xbox Game Bar (Win + Alt + R, Win + Alt + G) may no longer work. OBS, NVIDIA and others are not touched.", "التسجيل من Xbox Game Bar (Win + Alt + R و Win + Alt + G) ممكن يوقف. OBS وNVIDIA وغيرها ما تتأثر."),
        "t4" => w(false, "your mouse will feel different", "Your mouse will feel different at once, also on the desktop. Many like it for shooters, others do not.", "الماوس بيتغير إحساسه على طول، حتى على سطح المكتب. ناس تحبه للتصويب وناس لا."),
        "t5" if me.gb <= 8 => w(false, "this PC has little memory", "This PC has 8 GB of memory or less. When all programs open at once, the first minute gets slower, not faster.", "هذا الجهاز رامه 8 جيجا أو أقل. لما تفتح كل البرامج مرة وحدة، أول دقيقة تصير أبطأ مو أسرع."),
        "d0" if me.insider => w(true, "Windows Insider needs it", "This PC gets test versions of Windows (Insider). Without this data they stop coming.", "هذا الجهاز ياخذ نسخ ويندوز التجريبية (Insider). بدون هذي البيانات توقف توصل."),
        "d4" if me.laptop => w(true, "it is a laptop", "This is a laptop. When the battery runs out while it sleeps, everything you had open is lost, because it can no longer hibernate.", "هذا لابتوب. لو خلصت البطارية وهو نايم يضيع كل اللي كان مفتوح، لأنه ما يقدر يدخل سبات."),
        "d4" => w(false, "no hibernate, no fast startup", "The PC can no longer hibernate, and Windows' fast startup goes with it: starting may take some seconds longer.", "الجهاز ما عاد يقدر يدخل سبات، وينطفي معه التشغيل السريع: ممكن التشغيل ياخذ كم ثانية زيادة."),
        "b0" | "b2" if me.battery => w(true, "plug it in first", "This laptop runs on its battery. If it goes off in the middle, Windows itself can break. Plug it in first.", "اللابتوب شغال على البطارية. لو طفى في النص ممكن يخرب ويندوز نفسه. حطه على الشاحن أول."),
        "b0" | "b2" if me.restart => w(true, "restart the PC first", "Windows waits for a restart to finish an update. Restart first, then start this.", "ويندوز ينتظر إعادة تشغيل عشان يكمّل تحديث. أعد التشغيل أول، وبعدها شغّل هذا."),
        "b0" => w(false, "it can't be undone", "After it the updates you have now can no longer be uninstalled. If a new update gives you trouble, wait with this.", "بعده ما تقدر تشيل التحديثات اللي عندك الحين. لو تحديث جديد مسوي لك مشكلة، أجّل هذا."),
        "j2" => w(false, "games stutter at first", "Games build it again: the first start takes longer and the first minutes can stutter.", "الألعاب تبنيه من جديد: أول تشغيل يطول وأول دقايق ممكن تقطّع."),
        "j3" => w(false, "it does not come back", "What is in the Recycle Bin is gone for good.", "اللي في سلة المحذوفات ينمسح نهائياً."),
        _ => None,
    }
}
/// Apps of Windows that somebody may really need: REMOVE ALL leaves them alone
pub fn app(id: &str) -> Option<Warn> {
    match id {
        "MicrosoftCorporationII.MicrosoftFamily" => w(true, "parents watch over children with it", "Parents set time and rules for their children with it.", "الأهل يحطون فيه وقت وقوانين لأطفالهم."),
        "Microsoft.OutlookForWindows" | "microsoft.windowscommunicationsapps" => w(false, "is your mail in it?", "If you read your mail or keep your calendar in it, leave it.", "لو تقرأ إيميلك أو عندك مواعيدك فيه، خلّه."),
        "MSTeams" | "MicrosoftTeams" | "Microsoft.SkypeApp" => w(false, "for work, school or calls?", "If you use it for work, school or calls, leave it.", "لو تستخدمه للشغل أو الدراسة أو المكالمات، خلّه."),
        "Clipchamp.Clipchamp" => w(false, "your video projects", "Videos you are still working on in it can get lost.", "مقاطع الفيديو اللي لسه تشتغل عليها فيه ممكن تضيع."),
        "Microsoft.Todos" | "Microsoft.PowerAutomateDesktop" | "Microsoft.MicrosoftOfficeHub" | "MicrosoftCorporationII.QuickAssist" | "7EE7776C.LinkedInforWindows" | "BytedancePte.Ltd.TikTok" | "Facebook.Facebook" => w(false, "only if you don't use it", "Remove it only if you don't use it.", "شيله بس إذا ما تستخدمه."),
        _ => None,
    }
}
/// A program that starts with Windows and is better left on
pub fn boot(name: &str, file: &str) -> Option<Warn> {
    let t = format!("{name} {file}").to_lowercase();
    if t.contains("onedrive") { return w(false, "your files stop syncing", "Your files are no longer kept in OneDrive until you open it yourself.", "ملفاتك ما عاد تنحفظ في OneDrive لين تفتحه بنفسك."); }
    if ["securityhealth", "defender", "avast", "avg", "bitdefender", "kaspersky", "mcafee", "norton", "eset", "malwarebytes"].iter().any(|x| t.split(|c: char| !c.is_ascii_alphanumeric()).any(|p| p.starts_with(x))) { return w(true, "it protects this PC", "It protects this PC from viruses.", "هذا يحمي جهازك من الفيروسات."); }
    if ["realtek", "rtkaud", "rtkngui", "nahimic", "sonar", "steelseries", "lghub", "logitech", "logioption", "razer", "icue", "corsair", "armoury", "wacom", "goxlr", "elgato", "wavelink", "creative", "sound blaster", "hyperx", "synaptics", "flydigi"].iter().any(|x| t.contains(x)) { return w(false, "belongs to your hardware", "It belongs to your sound, mouse, keyboard or headset. Without it their settings may be missing until you open it.", "هذا تابع للصوت أو الماوس أو الكيبورد أو السماعة. بدونه ممكن ما تشتغل إعداداتها لين تفتحه."); }
    None
}
/// "Desktop PC, 32 GB"
pub fn says(m: &Me) -> String { format!("{}, {} GB{}", if m.laptop { "Laptop" } else { "Desktop PC" }, m.gb, if m.insider { ", Windows Insider" } else if m.office { ", of a company" } else { "" }) }

#[test]
fn marks_are_right() {
    let (pc, lap) = (Me { gb: 32, ..Default::default() }, Me { laptop: true, battery: true, gb: 8, ..Default::default() });
    for k in ["t0", "t1", "t3", "t5", "t6", "t7", "t8", "d0", "d1", "d2", "d3", "b1", "b2", "b3", "j0", "j1"] { assert_eq!(warn(k, &pc), None, "{k}") }
    for k in ["d4", "b0", "b2"] { assert!(warn(k, &lap).unwrap().red, "{k}") }
    for k in ["t0", "t5"] { assert!(!warn(k, &lap).unwrap().red, "{k}") }
    assert!(!warn("d4", &pc).unwrap().red && warn("d0", &Me { insider: true, ..pc }).unwrap().red && warn("d3", &Me { office: true, ..pc }).unwrap().red);
    assert!(boot("OneDrive", "OneDrive.exe").is_some() && boot("Steam", "steam.exe").is_none() && boot("Logitech G HUB", "lghub.exe").is_some() && boot("Reset", "reset.exe").is_none());
    println!("{:?}", unsafe { me() });
}
