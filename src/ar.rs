//! Duskayde in Arabic. The program itself keeps its English texts; the moment one is drawn, or stands in a menu or a question,
//! its Arabic comes out of ar.txt. Digits stay as they are. A new text needs a line there: English, a tab, Arabic, {} for what changes.
use std::{borrow::Cow, cell::RefCell, collections::HashMap, rc::Rc, sync::{atomic::{AtomicBool, Ordering::Relaxed}, OnceLock}};

pub const TEXTS: &str = include_str!("ar.txt");
#[link(name = "kernel32")] extern "system" { fn GetUserDefaultUILanguage() -> u16; }
static ON: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool { ON.load(Relaxed) }
/// The language of the settings: "" = that of Windows. True when it is another one now
pub fn set(s: &crate::store::Store) -> bool {
    let ar = match s.text("lang") { "ar" => true, "en" => false, _ => unsafe { GetUserDefaultUILanguage() & 0x3ff == 1 } };
    ON.swap(ar, Relaxed) != ar
}
/// What is written by you or a file: never translated
const RAW: char = '\u{2060}';
pub fn raw(s: &str) -> String { format!("{RAW}{s}") }
pub fn is_arabic(c: char) -> bool { ('\u{590}'..'\u{900}').contains(&c) || ('\u{fb1d}'..'\u{fefd}').contains(&c) }
/// The first letter with a direction decides
pub fn from_right(s: &str) -> bool { s.chars().find(|c| c.is_alphabetic()).is_some_and(is_arabic) }

struct Pat { en: Vec<String>, ar: Vec<&'static str>, letters: usize }
struct Book { whole: HashMap<String, String>, parts: Vec<Pat> }
fn low(s: &str) -> String { s.to_ascii_lowercase() }
fn letters(s: &str) -> usize { s.bytes().filter(u8::is_ascii_alphabetic).count() }
fn book() -> &'static Book {
    static B: OnceLock<Book> = OnceLock::new();
    B.get_or_init(|| {
        let mut b = Book { whole: HashMap::new(), parts: vec![] };
        for l in TEXTS.lines().chain(crate::extra::TEXTS.lines()) {
            let Some((en, ar)) = l.split_once('\t') else { continue };
            if en.contains("{}") {
                let en: Vec<String> = low(&en.replace("\\n", "\n")).split("{}").map(String::from).collect();
                b.parts.push(Pat { letters: en.iter().map(|x| letters(x)).sum(), en, ar: ar.split("{}").collect() })
            } else { b.whole.insert(low(en.replace("\\n", "\n").trim()), ar.replace("\\n", "\n").trim().to_string()); }
        }
        b.parts.sort_by_key(|p| std::cmp::Reverse(p.letters));
        b
    })
}
/// The pieces between the fixed words, when the text is made like this
fn holes<'a>(p: &Pat, s: &'a str, l: &str) -> Option<Vec<&'a str>> {
    let last = p.en.len() - 1;
    if !l.starts_with(p.en[0].as_str()) || !l.ends_with(p.en[last].as_str()) || l.len() < p.en[0].len() + p.en[last].len() { return None; }
    let (mut at, end) = (p.en[0].len(), l.len() - p.en[last].len());
    let mut v = vec![];
    for x in &p.en[1..last] {
        let n = if x.is_empty() { return None } else { l.get(at..end)?.find(x.as_str())? };
        v.push(s.get(at..at + n)?);
        at += n + x.len();
    }
    v.push(s.get(at..end)?);
    // few fixed letters: it is a name unless numbers stand there
    let number = |x: &&str| x.trim_start_matches(['-', '+', '~']).starts_with(|c: char| c.is_ascii_digit());
    (p.letters > 4 && v.iter().all(|x| !x.is_empty() || p.letters > 12) || p.letters > 0 && v.iter().all(number)).then_some(v)
}
const SEP: &str = "\u{b7}";
/// A date, a length of time: every word of it on its own
fn words(s: &str) -> Option<String> {
    let b = book();
    let (mut some, mut number) = (false, false);
    let mut out = vec![];
    for w in s.split(' ') {
        let core = w.trim_matches([',', '.', ':', '(', ')']);
        if core.is_empty() || !core.contains(|c: char| c.is_ascii_alphabetic()) { number |= core.contains(|c: char| c.is_ascii_digit()); out.push(w.to_string()); continue }
        let day = |x: &str| DAYS.contains(&x);
        let l = low(core);
        let ar = if day(&l) { b.whole.get(&l).cloned() } else if number { UNITS.iter().find(|u| u.0 == l).map(|u| u.1.to_string()) } else { None };
        out.push(w.replacen(core, &ar?, 1));
        some = true;
    }
    some.then(|| out.join(" "))
}
const DAYS: &[&str] = &["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sun", "mon", "tue", "wed", "thu", "fri", "sat",
    "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep", "oct", "nov", "dec", "am", "pm"];
const UNITS: &[(&str, &str)] = &[("h", "س"), ("min", "د"), ("m", "د"), ("s", "ث"), ("sec", "ث"), ("d", "ي"), ("days", "أيام"), ("day", "يوم"), ("hours", "ساعة"), ("hour", "ساعة"), ("minutes", "دقيقة"), ("minute", "دقيقة"),
    ("am", "ص"), ("pm", "م"), ("gb", "GB"), ("mb", "MB"), ("kb", "KB"), ("tb", "TB"), ("mb/s", "MB/s"), ("kb/s", "KB/s"), ("ms", "ms")];
fn find(s: &str, deep: u8) -> Option<String> {
    let t = s.trim();
    if letters(t) == 0 || t.starts_with(RAW) { return None; }
    let (a, z) = (s.find(t).unwrap_or(0), s.len());
    let back = |x: String| format!("{}{x}{}", &s[..a], &s[a + t.len()..z]);
    let (b, l) = (book(), low(t));
    if let Some(x) = b.whole.get(&l) { return Some(back(x.clone())); }
    if deep == 0 { return words(t).map(back); }
    let sub = |x: &str| find(x, deep - 1).unwrap_or_else(|| x.to_string());
    for p in &b.parts {
        let Some(v) = holes(p, t, &l) else { continue };
        let mut o = String::new();
        for (i, x) in p.ar.iter().enumerate() { o += &x.replace("\\n", "\n"); if let Some(h) = v.get(i).filter(|h| **h != "s" || !p.en[i].ends_with(|c: char| c.is_ascii_alphabetic())) { o += &sub(h) } } // the s of many
        return Some(back(o));
    }
    for sep in ["\n", SEP, ": "] {
        if !t.contains(sep) { continue }
        let v: Vec<Option<String>> = t.split(sep).map(|x| find(x, deep - 1)).collect();
        if v.iter().any(Option::is_some) { return Some(back(t.split(sep).zip(v).map(|(x, y)| y.unwrap_or_else(|| x.to_string())).collect::<Vec<_>>().join(sep))); }
    }
    if t.contains(", ") { // a list, when every part of it is known
        let v: Vec<Option<String>> = t.split(", ").map(|x| find(x, deep - 1).or_else(|| x.starts_with(|c: char| c.is_ascii_digit()).then(|| x.to_string()))).collect();
        if let Some(v) = v.into_iter().collect::<Option<Vec<_>>>().filter(|v| v.iter().any(|x| x.contains(is_arabic))) { return Some(back(v.join("، "))); }
    }
    words(t).map(back)
}
/// In a line from the right "95 KB" would turn into "KB 95", and "C:" into ":C": a mark nobody sees keeps them together
fn order(s: &str) -> String {
    const LEFT: char = '\u{200e}';
    if !s.contains(is_arabic) { return s.to_string(); }
    let c: Vec<char> = s.chars().collect();
    let latin = |i: usize| c.get(i).is_some_and(|x| x.is_ascii_alphabetic());
    let mut o = String::with_capacity(s.len() + 12);
    for i in 0..c.len() {
        if c[i].is_ascii_digit() && !(i > 0 && (c[i - 1].is_ascii_alphanumeric() || matches!(c[i - 1], '.' | ',' | ':'))) {
            let e = (i..c.len()).find(|j| !(c[*j].is_ascii_digit() || matches!(c[*j], '.' | ',' | ':'))).unwrap_or(c.len());
            if latin(e) || c.get(e) == Some(&' ') && latin(e + 1) { o.push(LEFT) }
        }
        o.push(c[i]);
        if c[i] == ':' && i > 0 && c[i - 1].is_ascii_uppercase() && !(i > 1 && latin(i - 2)) { o.push(LEFT) } // a drive
    }
    o
}
thread_local! { static SEEN: RefCell<HashMap<String, Option<Rc<str>>>> = RefCell::new(HashMap::new()) }
/// The Arabic of it, when Duskayde speaks Arabic and knows it
pub fn get(s: &str) -> Option<Rc<str>> {
    if !on() || letters(s) == 0 { return None; }
    SEEN.with(|m| {
        if let Some(x) = m.borrow().get(s) { return x.clone(); }
        let r: Option<Rc<str>> = find(s, 3).map(|x| order(&x).into());
        #[cfg(debug_assertions)]
        if r.is_none() && !s.starts_with(RAW) && letters(s) > 1 { if let Some(d) = std::env::var_os("DUSKAYDE_AR") { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(d) { let _ = writeln!(f, "{}", s.replace('\n', "\\n")); } } }
        let mut m = m.borrow_mut();
        if m.len() > 4000 { m.clear() }
        m.insert(s.to_string(), r.clone());
        r
    })
}
pub fn of(s: &str) -> Cow<'_, str> { get(s).map_or(Cow::Borrowed(s.strip_prefix(RAW).unwrap_or(s)), |x| Cow::Owned(x.to_string())) }
/// For menus and questions of Windows
pub fn wide(s: &str) -> Vec<u16> { crate::gfx::wide(&of(s)) }
/// How a question stands: from the right
pub fn side() -> u32 { if on() { 0x0018_0000 } else { 0 } }

#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> String { find(s, 3).unwrap_or_else(|| s.to_string()) }
    #[test]
    fn every_line_fits() {
        for l in TEXTS.lines().chain(crate::extra::TEXTS.lines()) {
            let (a, b) = l.split_once('\t').expect(l);
            assert_eq!(a.matches("{}").count(), b.matches("{}").count(), "{l}");
            assert!(!b.trim().is_empty() && !b.contains(|c| ('\u{660}'..='\u{669}').contains(&c)), "{l}");
            for bad in ["أغاني", "أغنية", "موسيق"] { assert!(!b.contains(bad), "{l}") }
        }
    }
    #[test]
    fn translates() {
        assert_eq!(t("SETTINGS"), "الإعدادات");
        assert_eq!(t("Wednesday 30 December"), "الأربعاء 30 ديسمبر");
        assert_eq!(t("1 January 2027"), "1 يناير 2027");
        assert_eq!(t("3 h 20 min"), "3 س 20 د");
        assert_eq!(t("in 5 days"), "بعد 5 أيام");
        assert_eq!(order("قبل 2 أيام \u{b7} 95 KB"), "قبل 2 أيام \u{b7} \u{200e}95 KB");
        assert_eq!(order("القرص C: فيه 1.5 GB"), "القرص C:\u{200e} فيه \u{200e}1.5 GB");
        assert_eq!(t("THEME: STAINED   \u{b7}   CHANGE THE LOOK  \u{203a}"), "الثيم: زجاج ملوّن   \u{b7}   غيّر الشكل  \u{203a}");
        for s in ["Call of Duty", "Elden Ring", "NieR: Automata", "62%", "\u{2060}Settings", "C:\\Games\\a.exe", "Sea of Thieves"] { assert_eq!(t(s), s) }
    }
}
