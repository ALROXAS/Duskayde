//! SUPPORT: the page where people can give something for Duskayde if they like. It opens in the browser, nothing is sent from here.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const LINK: &str = "https://creators.sa/axgr";
pub const GLYPH: char = '\u{EB51}';
/// The switch SUPPORT: off = it stands nowhere
static SHOWN: AtomicBool = AtomicBool::new(true);

pub fn shown() -> bool { SHOWN.load(Relaxed) }
pub fn show(on: bool) { SHOWN.store(on, Relaxed) }
pub fn open() { crate::shell::run(LINK) }
