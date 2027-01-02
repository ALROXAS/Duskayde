//! Names and lists that are not the same in every build. build.rs takes the folder "private" instead when there is one.
use crate::{game::Game, gfx::*, json::J, media::Song, store::{App, Store, Theme}};
use std::{collections::{HashMap, HashSet}, path::PathBuf};
use windows_sys::Win32::UI::WindowsAndMessaging::HMENU;

/// What Duskayde calls its own things in Windows, and what an older version called them
macro_rules! sys { () => { "Duskayde" } }
macro_rules! sys_low { () => { "duskayde" } }
macro_rules! sensor { () => { "Duskayde" } }
macro_rules! old { () => { "Duskayde 1" } }
macro_rules! old_low { () => { "duskayde 1" } }

pub const SOUND_DLL: &[u8; SOUND_SIZE] = include_bytes!("sound.dll");
const SOUND_SIZE: usize = 1_752_576;
/// Where the numbers of the noise remover stand in both files (own.rs and mic.rs test it)
pub const SOUND_AT: usize = 364_006;
pub const MIC_DLL: &[u8] = include_bytes!("mic.dll");
pub const MIC_AT: usize = 297_984;
/// Our parts in the sound of Windows; the last two digits are the place
pub const CLASS: &str = "6E645A10-3C1F-4D52-9B7E-4475736B61";
pub const MAGIC: &[u8; 8] = b"DUSKAYDE";
/// Where the newest version lies; more lines = tried one after the other. Empty = this Duskayde never looks.
/// 103 = 1.3. One more for every update that goes out, here and in the mark below it
pub const VERSION: u32 = 102;
pub const MARK: &[u8; 14] = b"DKVERSION=102;";
pub const LINK: &str = "https://github.com/ALROXGR/Duskayde/releases/latest/download/Duskayde.update";
pub const TEXTS: &str = "";
pub const PLAYING: &[&str] = &["playtime", "report", "boost", "savebackup", "+", "endstuck", "k_recap"];
pub const FILE: &str = "";
pub const BUTTON: &str = "";
/// A page of the notch and its key, whose place stays free here
pub const PAGE: (&str, &str) = ("-", "");
pub const KEY: (&str, &str, &str, (u32, u32)) = ("", "", "", (0, 0));
/// The number of our app at Discord. Empty = calls are not offered
pub const CALL: &str = "";
/// The key of a locked update. This edition needs none
pub const LOCK: Option<&[u8; 32]> = None;
pub const KEY_NAME: &str = "";
pub const KEY_WORD: &str = "";
pub struct Side;
impl Side {
    pub fn new() -> Side { Side }
    pub fn still(&self) -> bool { true }
    pub fn step(&mut self, _: f32) {}
    pub fn look(&mut self, _: &Store, _: Option<&Song>, _: bool) {}
    pub fn key(&self) -> String { String::new() }
    pub unsafe fn draw(&self, _: &Pen, _: &Gfx, _: Theme) {}
}
/// Game files a shortcut can't tell us, because it points at a launcher
pub const PROCS: &[(&str, &[&str])] = &[];
pub const LAUNCHERS: &[&str] = &[];
pub const NICE: &[(&str, &str)] = &[];
pub const MAKERS: &[(&str, &str)] = &[];

pub fn apart(_: &Store, _: &App) -> bool { false }
pub fn vault(_: &App) -> bool { false }
pub fn strip(_: &Store) -> bool { false }
pub unsafe fn draw(_: &Store, _: &Pen, _: f32, _: f32, _: &Theme) {}
pub fn count(_: &Store, _: &[Game], _: &HashSet<String>) {}
pub fn tell(_: &Store, _: &mut HashMap<String, i64>) -> Option<(String, String)> { None }
pub fn line_of(_: &Store, _: &App, _: &str) -> Option<String> { None }
pub unsafe fn menu(_: &Store, _: &App, _: HMENU) {}
pub fn picked(_: &mut Store, _: &App, _: usize) -> bool { false }
pub fn button(_: &Store) -> Option<&'static str> { None }
pub fn press(_: &mut Store) {}
pub fn folder(_: &str) -> Option<PathBuf> { None }
pub fn modded(_: &str) -> Option<(&'static str, &'static str)> { None }
pub fn by_ini(_: &str) -> Option<&'static str> { None }
pub fn saves() -> Option<PathBuf> { None }
pub fn import(_: &J, _: &J) -> (Vec<(&'static str, String)>, String) { (vec![], String::new()) }
