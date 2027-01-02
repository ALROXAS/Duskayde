//! Your things on disk: the "data" folder next to Duskayde.exe. Shortcuts, icons, order, settings, colours.
use crate::{gfx::Color, json::{json, J}, shell};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::Duration};

impl App { pub fn of(view: &'static str, file: &str) -> App { App { view, name: nice(stem(file)), file: file.into() } } }
pub const VIEWS: [&str; 4] = ["Games", "Apps", "Mods", "Vault"];

/// Every feature has a switch: key, name, what it does, on at first
pub const OPTS: &[(&str, &str, &str, bool)] = &[
    ("panel", "GAMES PANEL", "Your games and apps on the desktop. Off = all gone", true),
    ("pages", "PANEL", "Mods, downloads, optimize without your games", true),
    ("pages_pin", "PANEL STAYS", "Stays on the desktop. Off = when you open it", false),
    ("zoom", "ALL GROWS WITH THE WINDOW", "Pull a corner. The edges = more room", true),
    ("news", "WHAT'S NEW", "Opens once after an update", true),
    ("thanks", "SPECIAL THANKS", "A page beside WHAT'S NEW", true),
    ("anim", "MOVING BACKGROUND", "Off = it stands still", true),
    ("edgelight", "LIGHT ON THE EDGE", "Two lights run around the panel", true),
    ("motion", "SMOOTH MOTION", "Things glide instead of jumping", true),
    ("gone", "DELETED GAMES LEAVE", "Gone from the PC = gone from the panel. It can come back", true),
    ("vault_pic", "VAULT PICTURE", "Right click VAULT for your own picture. Off = only its letter", true),
    ("hero", "CONTINUE", "Big picture of your last game", true),
    ("hero_logo", "GAME LOGO", "Its logo instead of its name, when there is one", true),
    ("heromotion", "MOVING PICTURE", "That picture drifts slowly", true),
    ("scene_mouse", "FOLLOWS THE MOUSE", "The background leans a little to your mouse", true),
    ("grow", "ICONS GROW", "A touch, when the panel has room. Off = never", true),
    ("card", "INFO CARD", "Rest the mouse on an icon: hours, week, prizes", true),
    ("card_art", "PICTURE ON THE CARD", "The game's own picture and logo behind it", true),
    ("card_steam", "STEAM'S NUMBERS", "Your real hours and achievements, from this PC", true),
    ("arrange", "DRAG TO ARRANGE", "Pull an icon to move it, or onto a tab", true),
    ("drop", "DROP TO ADD", "Drop files from Windows on the panel", true),
    ("search", "SEARCH", "Magnifier at the top", true),
    ("guide", "GUIDE", "Explains every part, under HOME and behind the ?", true),
    ("support", "SUPPORT", "In the panel and under WHAT'S NEW", true),
    ("sound", "SOUNDS", "When you open something. Pick yours below", true),
    ("snd_more", "TABS AND SWITCHES", "They sound too, a little softer", true),
    ("snd_start", "START MENU", "When it comes and goes", false),
    ("snd_hover", "UNDER THE MOUSE", "A very soft one over every icon", false),
    ("fx_launch", "LAUNCH WAVE", "A ring of light when you open something", true),
    ("fx_shine", "SHINE", "Light runs over the icon under the mouse", true),
    ("tray", "ICON BY THE CLOCK", "Bottom right, behind the arrow. Alerts need it", true),
    ("autostart", "START WITH WINDOWS", "Opens by itself when the PC starts", false),
    ("notch", "NEON NOTCH", "At the top of the screen: point at it and it opens", false),
    ("notch_music", "AUDIO", "What plays, with its buttons", true),
    ("notch_video", "VIDEOS", "YouTube, films ... Off = nobody sees them there", false),
    ("notch_songvol", "LOUDNESS OF THE AUDIO", "Its own slider: only what plays", true),
    ("notch_skip", "10 SECONDS BACK + ON", "Two more buttons for long videos", true),
    ("notch_player", "COVER = ITS PROGRAM", "Press the cover and the program comes up", true),
    ("notch_waves", "MOVING WAVES", "Next to what plays, they follow how loud it is", true),
    ("notch_rest", "TIME LEFT", "How long it still plays, in the closed notch", true),
    ("notch_modes", "REPEAT + SHUFFLE", "Two more buttons, where the program has them", true),
    #[cfg(private)] crate::extra::SIDE,
    ("notch_played", "PLAY TIME", "How long you played today and in 7 days", true),
    ("notch_mic", "MICROPHONE", "A button that silences it in every program, and a red sign", true),
    ("notch_out", "SOUND OUTPUT", "One press between the two you used last, or pick one", true),
    ("notch_last", "CONTINUE", "Your last game, one press starts it", true),
    ("notch_power", "BATTERIES", "Mouse, headset, controller, phone", true),
    ("notch_batring", "BATTERY WHEN CLOSED", "A small ring for the one that is emptiest", true),
    ("notch_lowbat", "BATTERY LOW", "Says it once when one gets low", true),
    ("notch_pad", "SONY PAD, BLUETOOTH", "Off if an old game misses the pad", false),
    ("notch_eyes", "EYES", "They wait while you are away", true),
    ("notch_songnote", "WHAT PLAYS NEXT", "The name of the next one", true),
    ("notch_songcol", "COLOURS OF THE COVER", "NEON takes them from its picture too", false),
    #[cfg(all(private, not(plus)))] ("notch_call", "DISCORD CALL", "Who is in it and who talks, with mic and sound off", true),
    #[cfg(all(private, not(plus)))] ("notch_callfirst", "OPENS ON THE CALL", "While you are in one", true),
    #[cfg(all(private, not(plus)))] ("notch_callvol", "CALL BESIDE THE VOLUME", "Left of the volume list: who is in your call", true),
    #[cfg(all(private, not(plus)))] ("notch_callnote", "WHO COMES AND GOES", "Says it for a moment, like the other notices", true),
    #[cfg(all(private, not(plus)))] ("notch_callgame", "CALL OVER GAMES", "Stays at the top while you play: who talks, who is silent", true),
    #[cfg(all(private, not(plus)))] ("k_ncallg", "CALL OVER GAMES KEY", "Takes it away and brings it back", true),
    #[cfg(all(private, not(plus)))] ("k_ncall", "CALL KEY", "Opens the notch with your call", true),
    ("notch_board", "BOARD PAGE", "Calendar, timer, batteries ... you choose", true),
    ("notch_under", "BOXES UNDER THE AUDIO", "MIDNIGHT, COVER: they stay while it plays", false),
    ("notch_note", "NOTICES", "It grows for a moment: download done, headset, microphone", true),
    ("notch_notevol", "LOUDNESS NOTICE", "Also when it gets louder or quieter", true),
    ("notch_notegame", "NOTICES IN GAMES", "Off = in a game only what you did with a key", false),
    ("notch_use", "READINGS IN IT", "Processor, graphics card, RAM in place of the buttons", false),
    ("notch_down", "DOWNLOADS IN IT", "How far a download is, while one runs", true),
    ("notch_games", "GAMES PAGE", "Your last games, one click starts them", true),
    ("notch_shelf", "FILE SHELF", "Drag files in, drag them out later somewhere else", true),
    ("notch_tools", "TOOLS PAGE", "Quick buttons, SOUND, COPIED and TIMER", true),
    ("notch_sound", "SOUND PAGE", "The loudness of each program by itself", true),
    ("notch_copy", "COPIED TEXTS", "The last ones, kept only while Duskayde runs", true),
    ("notch_timer", "TIMER", "Counts down, also in the closed notch", true),
    ("notch_focus", "FOCUS ROUNDS", "In the timer: four rounds of work and rest", true),
    ("notch_ring", "TIMER OVER GAMES", "Shows itself when the time is up, also in a game", true),
    ("notch_beep", "TIMER SOUND", "When the time is up", true),
    ("notch_wheel", "WHEEL = LOUDNESS", "Turn the mouse wheel over it", true),
    ("notch_stay", "STAYS IN GAMES", "The notch itself is always there, also while you play", false),
    ("notch_bare", "NO BACKGROUND IN GAMES", "Only what is written and the faces, nothing dark behind", false),
    ("k_nstay", "STAYS IN GAMES KEY", "The notch itself over your game, there or not", true),
    ("notch_big", "OVER BIG WINDOWS", "Off = it waits at the top edge, rest the mouse there", false),
    ("notch_follow", "FOLLOWS THE MOUSE", "Always on the screen your mouse is on", false),
    ("k_notch", "NOTCH KEY", "Opens and closes it, also in a game", true),
    ("k_nshelf", "SHELF KEY", "Opens the notch with your files", true),
    ("k_ncopy", "COPIED KEY", "Opens the notch with your copied texts", true),
    ("k_nsound", "SOUND KEY", "Opens the notch with the loudness of each program", true),
    ("k_ntimer", "TIMER KEY", "Opens the notch with the timer", true),
    ("k_nmic", "MICROPHONE KEY", "Silences your microphone and back, also in a game", true),
    ("k_nout", "OUTPUT KEY", "The other headset or speakers, also in a game", true),
    #[cfg(private)] crate::extra::SIDE_KEY,
    ("k_nagain", "REPEAT KEY", "All, this one, or off, also in a game", true),
    ("k_nmixed", "SHUFFLE KEY", "Mixes them or not, also in a game", true),
    ("k_nboard", "BOARD KEY", "Opens the notch with your board", true),
    ("k_nbat", "BATTERIES KEY", "Opens the notch with all your batteries", true),
    ("k_nmix", "VOLUME KEY", "Every program, over your game", true),
    ("notch_mixkeys", "ARROW KEYS", "Up, down = program, sides = sound", true),
    ("notch_joy", "CONTROLLER BUTTON", "HOME opens it big. Stick = sides, arrows = loudness, X = silent", true),
    ("notch_joyonly", "HOME ONLY FOR THIS", "Steam and Xbox Game Bar leave it alone", true),
    ("notch_joyshut", "CLOSE WHAT HOME OPENS", "Big Picture, Xbox and Game Bar go away again", true),
    ("notch_joysteam", "RESTART STEAM FOR IT", "Once, when no game runs", true),
    ("notch_joygame", "GAME WAITS MEANWHILE", "Your presses do not reach the game", true),
    ("notch_mixmouse", "FREE THE MOUSE", "When the game hides or holds it", true),
    ("k_nup", "AUDIO LOUDER KEY", "Only what plays, also in a game", true),
    ("k_ndown", "AUDIO QUIETER KEY", "Only what plays, also in a game", true),
    ("k_panel", "PANEL + CLOCK KEY", "Hides and shows both, over any window", false),
    ("k_apps", "PANEL KEY", "Hides and shows only the panel", true),
    ("k_todo", "NEW TASK KEY", "Writes into TO DO, from anywhere", true),
    ("k_clock", "CLOCK KEY", "Hides and shows only the clock", true),
    ("k_desk", "DESKTOP SWITCH KEY", "Your shortcuts back on the desktop, and back here", true),
    ("selfup", "DUSKAYDE UPDATES", "Looks by itself now and then. You press UPDATE", true),
    ("borders", "WINDOW EDGES", "Edges and title bars of all windows in colour", false),
    ("au_all", "COLOURS FROM YOUR WALLPAPER", "Everything takes them by itself", false),
    ("au_panel", "PANEL + SETTINGS", "Their colours from your wallpaper", false),
    ("au_clock", "CLOCK", "Its colours from your wallpaper", false),
    ("au_notch", "NOTCH", "Its colours from your wallpaper", false),
    ("au_st", "START MENU", "Its colours from your wallpaper", false),
    ("au_ov", "OVERLAY", "Its main colour. Those you picked stay", false),
    ("au_tr", "TRANSLATE", "Box and edge. Those you picked stay", false),
    ("au_bd", "EDGES LIKE THE WALLPAPER", "Needs WINDOW EDGES to be on", false),
    ("widget", "CLOCK", "Clock and readings on the desktop", true),
    ("w_seconds", "SECONDS", "Next to the time", true),
    ("w_24h", "24 HOURS", "18:30 instead of 6:30 PM", false),
    ("w_rings", "ROUND GAUGES", "Off = bars", true),
    ("w_temps", "TEMPERATURES", "Processor and graphics card", true),
    ("w_net", "INTERNET", "Download and upload right now", true),
    ("w_disks", "DRIVES", "Free space of every drive", true),
    ("w_move", "MOVING BACKGROUND", "Off = it stands still", true),
    ("w_glide", "SMOOTH GAUGES", "They glide to the new number", true),
    ("w_down", "DOWNLOADS", "Beside the time: what comes in, how far, how long", true),
    ("w_line", "SECONDS LINE", "Fills up under the time, once a minute", true),
    ("w_game", "GAME LINE", "While you play: the game and for how long", true),
    ("dk", "BOXES", "Beside the clock. Drag them anywhere", false),
    ("px", "BOXES", "In place of the clock. Drag them anywhere", false),
    ("px_wx", "WEATHER", "Of your city, from open-meteo.com", false),
    ("px_pc", "READINGS", "Processor, graphics card and RAM", true),
    ("px_net", "INTERNET", "Download and upload under them", true),
    ("px_more", "DRIVES", "Free space of every drive under them", false),
    ("px_many", "MANY COLOURS", "Off = only those of your theme", true),
    ("px_sun", "WAY OF THE SUN", "When it comes and goes", true),
    ("px_play", "CLICK A GAME", "It opens. Off = nothing happens", true),
    ("px_wall", "PIXEL BACKGROUND", "A lake that moves, over yours", false),
    ("px_wall_all", "ON EVERY SCREEN", "That background on all of them", false),
    ("px_bar", "PIXEL TASKBAR", "Square boxes, the strip in dots", false),
    ("px_st", "LANTERNS OF YOUR TASKS", "Over the lake, with the name. Done = it glows", true),
    ("px_disc", "TURNTABLE", "Your audio on a disc. Click = pause, drag the arm", false),
    ("px_dial", "BIG CIRCLE", "The big clock of the themes, on any background. Your picture fits in it", false),
    ("mix", "MIX THEMES", "Off = every part is that of your theme", true),
    ("tint", "THEMES IN MY COLOURS", "Also their backgrounds take the colour you pick", true),
    ("skin", "THEME ON THE GAMES PANEL", "The panel takes the shapes of your theme", true),
    ("k_mix", "MIX THEMES KEY", "Your mix or the plain theme, from anywhere", true),
    ("px_disc_l", "TURNTABLE GLOWS", "Its light moves with the sound", true),
    ("px_fire", "BONFIRE", "Burns while you work. Click = start or wait", true),
    ("em", "BOXES", "In place of the clock. Drag them anywhere", false),
    ("em_wall", "EMBER BACKGROUND", "A castle under an eclipse, over yours", false),
    ("em_bar", "EMBER TASKBAR", "Dark boxes with a gold edge", false),
    ("em_move", "IT MOVES", "Off = all stands still, lightest for the PC", true),
    ("em_fire", "FIRE AROUND THE CLOCK", "Off = a calm line of light", true),
    ("em_torch", "TORCHES", "One for each task. Done = it burns", true),
    ("em_st", "ECLIPSES OF YOUR TASKS", "Each with its name. Done = it burns and joins the next", true),
    ("em_sparks", "FLYING EMBERS", "More of them when the PC works hard", true),
    ("sg", "BOXES", "In place of the clock. Drag them anywhere", false),
    ("sg_wall", "STAINED BACKGROUND", "A floor of coloured glass under northern lights", false),
    ("sg_bar", "STAINED TASKBAR", "Blue boxes with a bright edge", false),
    ("sg_light", "LIGHT FOR EACH TASK", "Done = its part of the glass lights up", false),
    ("sg_st", "FLOWERS OF YOUR TASKS", "Glass, with the name. Done = it opens and shines", true),
    ("sg_gem", "THE CRYSTAL", "Turns over the glass", true),
    ("sg_bits", "FLYING PIECES", "Glass around the crystal", true),
    ("sg_beam", "BEAMS OF LIGHT", "Out of the glass", true),
    ("rt", "BOXES", "In place of the clock. Drag them anywhere", false),
    ("rt_wall", "UPROAR BACKGROUND", "A red poster: moon, burst and two cities", false),
    ("rt_bar", "UPROAR TASKBAR", "Black shards with a white edge", false),
    ("rt_st", "STARS OF YOUR TASKS", "Each with its name. Done = red, on one string", true),
    ("rt_eq", "CITY LIGHTS", "They dance to all you hear. Nothing is recorded", true),
    ("rt_ro", "RAYS TURN", "Faster when the PC works hard", true),
    ("rt_job", "JOB DONE", "A banner for each task you finish", true),
    ("gx", "BOXES", "In place of the clock. Drag them anywhere", false),
    ("gx_wall", "GALAXY BACKGROUND", "A spiral of stars over clouds", false),
    ("gx_bar", "GALAXY TASKBAR", "Dark glass", false),
    ("gx_st", "STARS OF YOUR TASKS", "Done = it shines and joins the next", true),
    ("gx_met", "METEORS", "Now and then, and for each task you finish", true),
    ("gx_ro", "THE GALAXY TURNS", "Faster when the PC works hard", true),
    ("gx_cl", "CLOUDS", "At the lower edge", true),
    ("ag", "BOXES", "In place of the clock. Drag them anywhere", false),
    ("ag_wall", "AFTERGLOW BACKGROUND", "The last light over calm dunes", false),
    ("ag_bar", "AFTERGLOW TASKBAR", "Soft glass with a glow at its lower edge", false),
    ("ag_st", "STARS", "They twinkle a little", true),
    ("ag_ro", "DUNES GLIDE", "Very slowly", true),
    ("ag_eq", "LIGHT WITH THE SOUND", "The sun glows with what you hear. Nothing is recorded", true),
    ("ag_seen", "AFTERGLOW IN THE COLOURS OF YOUR BACKGROUND", "Looked at once when it changes. Off = its own evening colours", true),
    ("in", "BOXES", "In place of the clock. Drag them anywhere", false),
    ("in_wall", "INK BACKGROUND", "A river and mountains on old paper, over yours", false),
    ("in_bar", "INK TASKBAR", "Dark boxes out of a brush", false),
    ("in_bird", "CRANES", "Five of them fly by", true),
    ("in_lan", "LANTERNS OF YOUR TASKS", "Each with its name. Done = it lights up and flies", true),
    ("in_boat", "BOAT", "Someone fishes on the river", true),
    ("in_fog", "MIST", "Between the mountains", true),
    ("in_pet", "FLYING PETALS", "Only in clear weather", true),
    ("em_fog", "FOG", "Drifts before the castle", true),
    ("px_again", "REPEAT", "Gym 3 = every 3 days. Click = done", true),
    ("k_rep", "NEW REPEAT KEY", "Writes into REPEAT, from anywhere", true),
    ("px_games", "TOP GAMES", "The three you played longest", true),
    ("top_all", "DELETED GAMES TOO", "TOP GAMES counts all you ever played", true),
    ("px_todo", "TO DO", "Click = done, right click = delete", true),
    ("bar", "DUSKAYDE TASKBAR", "The shape above. Off = Windows' own taskbar", false),
    ("bar_logogif", "MOVING LOGO", "Your own GIF moves on the Windows button", true),
    ("bar_line", "COLOURED EDGE", "Around the boxes, or on top of the whole bar", true),
    ("bar_auto", "TASKBAR", "Its edge from your wallpaper", false),
    ("bar_dark", "DARK GLASS", "Behind the icons and the writing", true),
    ("bar_clear", "SEE-THROUGH", "No box and no edge, only the icons and the writing", false),
    ("k_clear", "SEE-THROUGH KEY", "Taskbar see-through or not, from anywhere", true),
    ("bar_logo", "NEON LOGO", "Your shape in your colours over the Windows button", true),
    ("bar_all", "EVERY SCREEN", "The other taskbars too, in their own colours", false),
    ("bar_mini", "THIN STRIP", "Readings and downloads in the free place", false),
    ("bar_mini_use", "STRIP: READINGS", "Processor, graphics card and RAM", true),
    ("bar_mini_net", "STRIP: INTERNET", "Download and upload right now", true),
    ("bar_mini_down", "STRIP: DOWNLOADS", "Only while something comes in", true),
    ("bar_mini_wx", "STRIP: NO WEATHER", "Windows' weather goes, the strip takes its place", true),
    ("bar_mini_all", "STRIP: EVERY SCREEN", "Also on the taskbars of your other screens", false),
    ("mods_list", "MODS BY PROGRAM", "Each program with its mods. Off = icons only", true),
    ("mods_pics", "PICTURES", "Small pictures of the mods that have one", true),
    ("mods_off", "ALSO MODS THAT ARE OFF", "Off = the list shows only what is on", true),
    ("mods_tools", "OTHER TOOLS", "Below: your tools without mods of their own", true),
    ("dl", "DOWNLOADS PAGE", "Newest files and updates, under MODS", true),
    ("dl_files", "LATEST DOWNLOADS", "The newest in your Downloads folder", true),
    ("dl_drv", "DRIVERS", "From NVIDIA and from Windows Update", true),
    ("dl_win", "WINDOWS", "Updates of Windows itself", true),
    ("dl_apps", "PROGRAMS", "Newer versions of what is installed", true),
    ("dl_auto", "LOOK BY ITSELF", "Once a day, never while you play. Only looks", true),
    ("dl_tell", "TELL ME", "An alert by the clock when there are updates", false),
    ("opt", "OPTIMIZE PAGE", "Clean up and game switches, under DOWNLOADS", true),
    ("opt_tips", "TIPS", "When something in this PC could be faster", true),
    ("opt_clean", "CLEAN UP", "Files nobody needs. Only goes when you click", true),
    ("opt_ram", "CLEAN MEMORY", "How full the RAM is, with a button to empty it", true),
    ("opt_cache", "CACHE OF PROGRAMS", "Harbor, browsers, launchers: what can go", true),
    ("opt_tune", "GAME SWITCHES", "What Windows can do for your games", true),
    ("opt_fast", "FASTER, CLEANER WINDOWS", "Ads, tracking, waiting: switches to end them", true),
    ("opt_jobs", "BIG JOBS", "Deep clean, refresh the drive, repair Windows", true),
    ("opt_bloat", "EXTRA APPS", "What came with Windows and you can remove", true),
    ("opt_start", "STARTS WITH WINDOWS", "Programs that open by themselves", true),
    ("opt_info", "EXPLANATIONS", "An i on every switch and job: what it does, in English or Arabic", true),
    ("opt_tools", "WINDOWS TOOLS", "Buttons to Windows' own pages", true),
    ("pc", "MY PC PAGE", "What is in your PC, at the bottom", true),
    ("conv", "CONVERT PAGE", "Inside DOWNLOADS: drop pictures, sound or video, pick the new format", true),
    ("conv_menu", "ON THE RIGHT CLICK", "Right click on a file > Show more options > Convert with Duskayde", true),
    ("tr", "TRANSLATE", "The whole translator. To stop it for a moment, press its key", true),
    ("tr_smart", "FINDS THE SUBTITLES", "Itself, in any game. Off: only the places you draw", true),
    ("tr_auto", "STARTS WITH THE GAME", "By itself, in games where you used it before", false),
    ("tr_edge", "EDGE", "A thin line in your colour around it", true),
    ("tr_both", "ENGLISH TOO", "Small, above the translation", false),
    ("tr_tint", "COLOURED WRITING", "Looks harder for yellow, blue... Costs more", false),
    ("tr_log", "LAST LINES", "What it translated last, on the page", true),
    ("k_tr", "ON / OFF KEY", "Starts and stops it while you play", true),
    ("k_tr2", "SECOND ON / OFF KEYS", "For games that let the first ones through badly", true),
    ("k_trall", "WHOLE SCREEN KEY", "Menus and notes too, until you press it again", true),
    ("k_trput", "PLACES KEY", "Draw where the subtitles of this game are", true),
    ("mic", "MIC FILTER", "In TOOLS: a filter made for your own voice", true),
    ("mic_keep", "AUTO FIX", "Windows forgot your filter? It comes back by itself", true),
    ("mic_tell", "TELL ME", "A small alert when it was brought back", true),
    ("k_mic", "PRESET KEY", "The filter of your microphone on or off, any time", true),
    ("mic_echo", "NO ECHO WHEN YOU SHARE", "For SteelSeries Sonar and Wave Link", false),
    ("mic_voices", "READY VOICES", "Neutral, clear, warm or radio, over your own filter", true),
    ("k_micv", "NEXT VOICE KEY", "Goes to the next ready voice, also in a game", true),
    ("mic_same", "KEEP MY SOUND", "START mends words and noise, not your tone or loudness", true),
    ("mic_meter", "LIVE LEVEL", "Before and after, while the page is open", false),
    ("mic_pres", "MY FILTERS", "Keep filters, add text files, change with one click", true),
    ("k_micx", "CANCEL KEY", "Stops a recording of your voice. Only taken while it listens", true),
    ("k_micn", "NEXT PRESET KEY", "Goes to your next preset, also in a game", true),
    ("ear", "HEADPHONES", "In TOOLS: an equalizer for everything you hear", true),
    ("eq_move", "MOVE FROM EQUALIZER APO", "Offers to bring your filters here while you still use it", true),
    ("k_ear", "FILTER KEY", "The filter of your headphones on or off, any time", true),
    ("st", "DUSKAYDE START MENU", "On the Windows key. Windows' own: Ctrl + Esc", false),
    ("st_mouse", "WINDOWS BUTTON TOO", "A click on it opens this one. Off = only the key", true),
    ("st_game", "IN GAMES TOO", "The key opens this one while you play. Off = the one of Windows", true),
    ("st_all", "ALL PROGRAMS", "The list on its right side", true),
    ("st_zoom", "BIGGER / SMALLER IN IT", "Two buttons over each list, or Ctrl + mouse wheel. The menu itself stays", true),
    ("st_tasks", "TASK MANAGER BUTTON", "Bottom right, next to the folder", true),
    ("st_power", "POWER BUTTON", "Sleep, restart, shut down", true),
    ("st_right", "RIGHT CLICK PANEL", "Slides in on the right: administrator, add or remove, its folder, properties, uninstall", true),
    ("st_add", "ADD YOUR OWN", "Drag programs, files or folders in, use the + button, or a right click in the search", true),
    ("st_find", "WINDOWS IN THE SEARCH", "Its settings and folders too. Nothing from the web", true),
    ("st_bin", "RECYCLE BIN BUTTON", "Bottom right, next to the power button", true),
    ("st_page", "BIG POWER MENU", "Large buttons in your colours, not the plain list", true),
    ("st_scene", "MOVING BACKGROUND", "Off = it stands still", true),
    ("playtime", "COUNT PLAY TIME", "For your games, shown under CONTINUE", true),
    ("boost", "GAME BOOST", "High performance power, wallpaper paused", false),
    ("endstuck", "END STUCK GAMES", "Closed, but still in memory after half a minute: it is ended", true),
    ("savebackup", "SAVE BACKUP", "Copies a game's saves when you start it", true),
    ("report", "SUMMARY AFTER PLAYING", "When a game closes: time, FPS and highest heat", true),
    ("bar_wave", "SOUND WAVES", "They move with what you hear. Off = no waves", true),
    ("bar_light", "LIGHT AT THE MOUSE", "It follows your mouse over the taskbar", true),
    ("bar_halo", "LIGHT UNDER THE PROGRAM", "Under the one you use, it glides to the next", true),
    ("bar_song", "STRIP: AUDIO", "Click = pause. Right click = next, looks", false),
    ("bar_clock", "STRIP: CLOCK", "Numbers, hands or words", false),
    ("bar_mic", "STRIP: MICROPHONE", "One click mutes it and brings it back", false),
    ("k_recap", "LAST SUMMARY KEY", "Shows the last summary again, any time", true),
    ("k_save", "BACKUP KEY", "Saves all your settings to a file at once", false),
    #[cfg(private)] crate::extra::MORE, #[cfg(private)] crate::extra::TELL,
    ("ov", "PERFORMANCE OVERLAY", "FPS and readings over your game", true),
    ("ov_games", "ONLY OVER GAMES", "Full screen or in a window. Off = over everything", true),
    ("ov_each", "EVERY GAME ITS OWN LOOK", "Its style, corner and size, kept for that game", true),
    ("k_look", "NEXT STYLE KEY", "While you play: another style, kept for this game", true),
    ("k_spot", "NEXT CORNER KEY", "While you play: another corner, kept for this game", true),
    ("ov_share", "SEEN IN FULL SCREEN", "Vulkan games: overlay and screen sharing keep working. Same picture", true),
    ("ov_stay", "ALWAYS ON TOP", "Stays over the game while you use something else", true),
    ("ov_all", "SHOW EVERY PROGRAM", "In the list below, not only what runs now", false),
    ("ov_key", "BLOCK KEY", "No overlay in the game you play. Again: back", true),
    ("ov_key2", "SECOND BLOCK KEYS", "For games that let the first ones through badly", true),
    ("ov_preview", "PREVIEW", "Shows on the main screen while this page is open", true),
    ("ov_flip", "RINGS LAYOUT KEY", "Side by side or stacked, while you play", true),
    ("ov_lnfade", "TWO COLOURS", "The bars run from one colour into the other", true),
    ("ov_nlfade", "TWO COLOURS", "The glowing line runs into a second colour", true),
    ("ov_nlslash", "SLASHES", "Between one part and the next", true),
    ("ov_drule", "LINE UNDER THE FPS", "Between the big number and the rest", true),
    ("ov_mbold", "BOLD LETTERS", "Thick letters; off: thin ones", true),
    ("ov_munit", "UNITS", "%, MHz, W... behind the numbers", true),
    ("ov_line", "TEXT EDGE", "Around text and rings, readable on any game", true),
    ("ov_fps", "FPS", "Frames per second", true),
    ("ov_api", "GRAPHICS API", "What the game draws with: DX11, DX12, Vulkan...", true),
    ("ov_ft", "FRAME TIME", "Milliseconds per frame", true),
    ("ov_low", "1% AND 0.1% LOW", "The slowest frames of the last 30 seconds", false),
    ("ov_avg", "AVERAGE AND LOWEST", "FPS of the last 30 seconds", false),
    ("ov_graph", "FRAME GRAPH", "A line that jumps when the game stutters", false),
    ("ov_gpu", "GPU", "Graphics card: load and temperature", true),
    ("ov_gpuclock", "GPU SPEED AND POWER", "MHz and watts", false),
    ("ov_gpulimit", "GPU POWER LIMIT", "How much of its allowed power it uses", false),
    ("ov_gpumem", "GPU MEMORY SPEED", "MHz, and how busy that memory is", false),
    ("ov_vram", "VRAM", "Memory of the graphics card, used / all", false),
    ("ov_fan", "GPU FAN", "How fast the fans turn", false),
    ("ov_cpu", "CPU", "Processor: load and temperature", true),
    ("ov_cpuclock", "CPU SPEED", "GHz right now", false),
    ("ov_cpupower", "CPU POWER", "Watts", false),
    ("ov_cpucore", "BUSIEST CORE", "Near 100% = the processor holds the game back", false),
    ("ov_ram", "RAM", "Memory of the PC, used / all", false),
    ("ov_cache", "CACHED RAM", "Kept ready by Windows, free when needed", false),
    ("ov_commit", "COMMITTED RAM", "RAM and page file promised to programs", false),
    ("ov_gameram", "RAM OF THE GAME", "How much the game itself uses", false),
    ("ov_disk", "DRIVE SPEED", "Reading and writing right now", false),
    ("ov_net", "INTERNET SPEED", "Download and upload right now", false),
    ("ov_play", "PLAY TIME", "How long the game has been open", false),
    ("ov_clock", "CLOCK", "The time, without leaving the game", false),
];
/// Keys you can pick: their switch, where they are kept, name, at first (Alt 1 + Ctrl 2 + Shift 4, the key)
pub const KEYS: [(&str, &str, &str, (u32, u32)); 42] = [("ov_key", "ov_hot", "BLOCK A GAME", (3, 79)), ("k_panel", "hk_panel", "PANEL + CLOCK", (3, 65)), ("k_apps", "hk_apps", "PANEL", (3, 80)),
    ("k_clock", "hk_widget", "CLOCK", (3, 87)), ("k_desk", "hk_desk", "DESKTOP", (3, 68)), ("ov_flip", "ov_hotflip", "LAYOUT KEY", (3, 76)),
    ("k_tr", "hk_tr", "ON / OFF", (3, 84)), ("k_trall", "hk_trall", "WHOLE SCREEN", (3, 82)), ("k_trput", "hk_trput", "PLACES", (3, 90)),
    ("k_recap", "hk_recap", "LAST SUMMARY", (3, 83)), ("k_look", "hk_look", "NEXT STYLE", (3, 78)), ("k_spot", "hk_spot", "NEXT CORNER", (3, 67)), ("k_save", "hk_save", "SAVE A BACKUP", (3, 66)),
    // the same two with the Windows key: with it down the keyboard is ours for a moment, so they arrive where a game keeps the others
    ("ov_key2", "ov_hot2", "OR WITH THIS", (9, 79)), ("k_tr2", "hk_tr2", "OR WITH THIS", (9, 84)), ("k_notch", "hk_notch", "OPEN / CLOSE", (3, 72)),
    ("k_nshelf", "hk_nshelf", "FILE SHELF", (3, 70)), ("k_ncopy", "hk_ncopy", "COPIED TEXTS", (3, 86)), ("k_nsound", "hk_nsound", "SOUND", (3, 85)), ("k_ntimer", "hk_ntimer", "TIMER", (3, 77)),
    ("k_nmic", "hk_nmic", "MICROPHONE", (3, 71)), ("k_nout", "hk_nout", "SOUND OUTPUT", (3, 88)),
    crate::extra::KEY, ("k_nagain", "hk_nagain", "REPEAT", (3, 81)), ("k_nmixed", "hk_nmixed", "SHUFFLE", (3, 74)), ("k_mic", "hk_mic", "FILTER ON / OFF", (3, 73)), ("k_micn", "hk_micn", "NEXT PRESET", (3, 89)), ("k_micx", "hk_micx", "CANCEL LISTENING", (3, 69)), ("k_ear", "hk_ear", "FILTER ON / OFF", (3, 48)),
    ("k_nbat", "hk_nbat", "BATTERIES", (3, 57)), ("k_nup", "hk_nup", "AUDIO LOUDER", (3, 33)), ("k_ndown", "hk_ndown", "AUDIO QUIETER", (3, 34)), ("k_nboard", "hk_nboard", "BOARD", (3, 56)), ("k_micv", "hk_micv", "NEXT VOICE", (3, 55)), ("k_nmix", "hk_nmix", "VOLUME", (3, 54)),
    ("k_todo", "hk_todo", "NEW TASK", (3, 53)),
    ("k_rep", "hk_rep", "NEW REPEAT", (3, 52)), ("k_clear", "hk_clear", "SEE-THROUGH", (3, 51)), ("k_mix", "hk_mix", "MIX THEMES", (3, 50)),
    if crate::call::HERE { ("k_ncall", "hk_ncall", "CALL", (3, 49)) } else { ("", "", "", (0, 0)) },
    if crate::call::HERE { ("k_ncallg", "hk_ncallg", "OVER GAMES", (3, 119)) } else { ("", "", "", (0, 0)) }, ("k_nstay", "hk_nstay", "STAYS IN GAMES", (3, 118))];
/// The same keys by their full names, for the page with all of them: a new one needs its name here too
pub const KEY_NAMES: [&str; KEYS.len()] = ["OVERLAY: BLOCK THIS GAME", "PANEL AND CLOCK", "PANEL", "CLOCK", "DESKTOP SWITCH", "OVERLAY: RINGS LAYOUT", "TRANSLATE: ON / OFF", "TRANSLATE: WHOLE SCREEN", "TRANSLATE: PLACES",
    "SUMMARY OF YOUR LAST GAME", "OVERLAY: NEXT STYLE", "OVERLAY: NEXT CORNER", "SAVE A BACKUP", "BLOCK THIS GAME, 2ND KEYS", "TRANSLATE, 2ND KEYS", "NEON NOTCH", "NOTCH: FILE SHELF", "NOTCH: COPIED TEXTS", "NOTCH: SOUND", "NOTCH: TIMER", "NOTCH: MICROPHONE ON / OFF", "NOTCH: SOUND OUTPUT", crate::extra::KEY_NAME, "AUDIO: REPEAT", "AUDIO: SHUFFLE", "MIC FILTER: ON / OFF", "MIC FILTER: NEXT PRESET", "MIC FILTER: CANCEL LISTENING", "HEADPHONES: FILTER ON / OFF", "NOTCH: BATTERIES", "AUDIO: LOUDER", "AUDIO: QUIETER", "NOTCH: BOARD", "MIC FILTER: NEXT VOICE", "NOTCH: VOLUME OVER THE GAME", "TO DO: NEW TASK", "REPEAT: A NEW ONE", "TASKBAR: SEE-THROUGH", "MIX THEMES: ON / OFF", if crate::call::HERE { "NOTCH: CALL" } else { "" }, if crate::call::HERE { "NOTCH: CALL OVER GAMES" } else { "" }, "NOTCH: STAYS IN GAMES"];
/// The same again for a button that starts a program, like on a Stream Deck: Duskayde.exe --key block. Some games let no keys of such buttons through
pub const KEY_WORDS: [&str; KEYS.len()] = ["block", "all", "panel", "clock", "desktop", "rings", "translate", "screen", "places", "summary", "style", "corner", "backup", "block2", "translate2", "notch", "shelf", "copied", "sound", "timer", "mic", "output", crate::extra::KEY_WORD, "repeat", "shuffle", "voice", "voice2", "voicex", "headphones", "batteries", "louder", "quieter", "board", "voicenext", "volume", "task", "newrepeat", "seethrough", "mix", if crate::call::HERE { "call" } else { "" }, if crate::call::HERE { "callgame" } else { "" }, "stay"];
/// Never get the overlay, until you say so
pub const BLOCK: &str = "brave.exe|chrome.exe|msedge.exe|firefox.exe|opera.exe|discord.exe|claude.exe|steamwebhelper.exe|explorer.exe";

/// name, main, second, text, labels, background
pub const THEMES: &[(&str, [u32; 5])] = &[
    ("Duskayde Crimson", [0xDC2649, 0x788CE6, 0xEBEBF5, 0x9295B9, 0x0E0D19]), ("Kingdom Gold", [0xE8A13A, 0x6FA8DC, 0xF4EEDF, 0xA79F8C, 0x120F0A]),
    ("Cyber Yellow", [0xF3E600, 0x00E5FF, 0xF2F2F2, 0x9A9A8A, 0x0C0C0C]), ("Toxic Green", [0x39FF88, 0xB4FF39, 0xE8FFF0, 0x86A893, 0x07120C]),
    ("Ocean Blue", [0x2E9BFF, 0x4DE3D8, 0xE6F2FF, 0x8AA2BD, 0x08101C]), ("Purple Haze", [0xA855F7, 0xF472B6, 0xF3E8FF, 0xA394BD, 0x0F0A1A]),
    ("Sakura", [0xFF6FAE, 0xFFC1DA, 0xFFF0F6, 0xB898A8, 0x170C12]), ("Sunset", [0xFF6B35, 0xFFB347, 0xFFF1E6, 0xB89C8C, 0x160C08]),
    ("Arctic", [0x7FDBFF, 0xFFFFFF, 0xF5FBFF, 0x93A7B5, 0x0B1218]), ("Blood Moon", [0xB3001B, 0xFF4D4D, 0xF2E6E6, 0x9E8585, 0x0D0505]),
    ("Emerald Gold", [0x10B981, 0xFBBF24, 0xECFDF5, 0x8CA89B, 0x06110D]), ("Mono", [0xFFFFFF, 0x9CA3AF, 0xF5F5F5, 0x8E8E8E, 0x0A0A0A]), ("Ember", [0xC98A3C, 0xE0603A, 0xEADFC8, 0xA08C6C, 0x100B0D]), ("Ink", [0xC93A30, 0xC9B48C, 0xF3EAD4, 0xA99C88, 0x171415]), ("Stained", [0x7C98FF, 0xFFC857, 0xF3F6FF, 0xA9B8F0, 0x0B0F33]), ("Uproar", [0xE01222, 0xF6F2EA, 0xF6F2EA, 0xB9B4AB, 0x0B0B0C]), ("Galaxy", [0xFFB98A, 0x8FA6FF, 0xF4F5FF, 0x9FA9CF, 0x0A0B1C]), ("Afterglow", [0xFF8F86, 0xF07A8C, 0xFFF4F2, 0xC9A9B4, 0x1A0D1A]),
];

pub fn hex(c: u32) -> Color { Color((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0) }
fn line_switch(id: &str) -> Option<&'static str> { Some(match id { "FPS" => "ov_fps", "GPU" => "ov_gpu", "VRAM" => "ov_vram", "CPU" => "ov_cpu", "RAM" => "ov_ram", _ => return None }) }

#[derive(Clone, Copy)]
#[derive(PartialEq, Debug)]
pub struct Theme { pub red: Color, pub steel: Color, pub text: Color, pub dim: Color, pub bg: Color }
#[derive(Clone)]
pub struct App { pub view: &'static str, pub file: String, pub name: String }
pub struct Hero { pub name: String, pub sub: String, pub art: Option<PathBuf>, pub logo: Option<PathBuf>, pub path: PathBuf, pub app: App }
pub struct Ring { pub id: String, pub on: bool, pub mid: String, pub under: String }
const RINGS: &str = "FPS:0:fps:ft|GPU:1:gpu_load:gpu_temp|VRAM:0:vram_pct:vram_used|CPU:1:cpu_load:cpu_temp|RAM:0:ram_pct:ram_used";
/// The overlay of one game; empty = as always
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Look { pub exe: String, pub name: String, pub style: String, pub place: String, pub size: String }
pub const STYLE_IDS: [&str; 5] = ["rings", "lines", "nline", "neon", "msi"];
#[derive(Clone)]
pub struct Store { pub dir: PathBuf, old: PathBuf, pub set: HashMap<String, String>, pub playing: String, held: bool } // held: the settings could not be read, so they are not written either

const NICE: &[(&str, &str)] = &[
    ("KINGDOM HEARTS -HD 1.5+2.5 ReMIX-", "Kingdom Hearts"), ("ELDEN RING NIGHTREIGN", "Nightreign"), ("Integrated Mod Manager (IMM)", "IMM"),
    ("Me3_Manager.exe - Shortcut", "Me3 Manager"), ("Thunderstore Mod Manager", "Thunderstore"),
    ("HidHide Configuration Client", "HidHide"), ("Epic Games Launcher", "Epic Games"), ("Free Download Manager", "FDM"), ("Media Player Classic", "MPC-HC"),
    ("Stick Fight The Game", "Stick Fight"), ("Monster Hunter Wilds", "MH Wilds"), ("Gears of War E-Day", "Gears E-Day"), ("Wand (WeMod)", "Wand"),
    ("Revo Uninstaller", "Revo"), ("Logitech G HUB", "G HUB"), ("Sons Of The Forest", "Sons of Forest"),
];

pub fn stem(f: &str) -> &str { f.rsplit_once('.').map_or(f, |x| x.0) }
fn nice(s: &str) -> String { NICE.iter().chain(crate::extra::NICE).find(|x| x.0 == s).map_or(s, |x| x.1).to_string() }
/// The tab a shortcut belongs in
pub unsafe fn kind(p: &Path) -> &'static str {
    let game = if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("url")) {
        let t = fs::read(p).map(|b| String::from_utf8_lossy(&b).to_lowercase()).unwrap_or_default();
        ["steam://rungameid", "com.epicgames.launcher://apps", "goggalaxy://", "uplay://", "origin2://"].iter().any(|x| t.contains(x))
    } else { crate::game::is_game(&shell::link_target(p)) };
    if game { "Games" } else { "Apps" }
}
pub fn link(f: &str) -> bool { let f = f.to_lowercase(); f.ends_with(".lnk") || f.ends_with(".url") }
fn files(d: &Path) -> Vec<String> { fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into()).collect() }
/// Written next to it first, then swapped in: a power cut never leaves half a file.
pub fn write(p: &Path, t: &str) -> bool {
    if HELD.lock().unwrap().iter().any(|x| x == p) { LOST.store(true, Relaxed); return false; } // what we have of it is not what is in it
    let tmp = p.with_extension("tmp");
    let ok = fs::write(&tmp, t).is_ok() && (0..4).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(30)) } fs::rename(&tmp, p).is_ok() }); // a scanner may hold it for a moment
    if !ok { LOST.store(true, Relaxed) }
    ok
}
/// Something could not be written: you hear it once
pub static LOST: AtomicBool = AtomicBool::new(false);
/// What is in a file of ours. Not there = empty. None = it is there, but somebody holds it: then nothing may be written over it
fn whole(p: &Path) -> Option<String> {
    let t = look(p);
    let mut l = HELD.lock().unwrap();
    l.retain(|x| x != p);
    if t.is_none() { l.push(p.into()) }
    t
}
/// Files whose last reading failed. Until one goes well they are not written
static HELD: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
pub fn text(p: &Path) -> String { whole(p).unwrap_or_default() }
fn look(p: &Path) -> Option<String> {
    for i in 0..5 {
        if i > 0 { std::thread::sleep(Duration::from_millis(40)) }
        match fs::read(p) {
            Ok(b) => return Some(match String::from_utf8(b) { Ok(t) => t, Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned() }), // an editor saved it in another way: only the odd letters are lost
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(String::new()),
            Err(_) => {}
        }
    }
    None
}

fn plays(t: &str) -> Vec<(f64, String, String)> { // minutes, last played, game
    t.lines().filter_map(|l| { let mut p = l.splitn(3, '|'); Some((p.next()?.parse().ok()?, p.next()?.into(), p.next()?.into())) }).collect()
}

/// What must not get lost: is it whole? After a power cut Windows sometimes leaves a file that is empty or full of zeros. Then the copy of the last start comes back.
fn mend(dir: &Path) {
    for (n, never_empty) in [("settings.txt", true), ("play.txt", true), ("play-days.txt", true), ("sessions.txt", true), ("todo.txt", false), ("again.txt", false)] {
        let (f, b) = (dir.join(n), dir.join("Safe").join(n));
        let Ok(now) = fs::read(&f) else { continue };
        let whole = |t: &[u8]| !t.contains(&0) && !(never_empty && t.iter().all(u8::is_ascii_whitespace));
        if whole(&now) { if std::str::from_utf8(&now).is_ok() && fs::read(&b).map_or(true, |t| t != now) { let _ = fs::create_dir_all(dir.join("Safe")); let _ = fs::copy(&f, &b); } }
        else if fs::read(&b).is_ok_and(|t| whole(&t)) { let _ = fs::copy(&b, &f); }
    }
}

impl Store {
    /// The clock was off and a theme's boxes on: nothing of it was there, so nothing comes now either
    fn clock_alone(&mut self) {
        if self.on("widget") || !(1..crate::themes::COUNT).any(|i| self.on(crate::themes::boxes(i))) { return; }
        // what was mixed in for this theme, and for the usual look that may be on without its boxes
        for m in [format!("mix{}", crate::themes::suit(self)), "mix0".into()] {
            let Some(t) = self.set.get(&m) else { continue };
            let l = t.split(' ').filter(|x| matches!(x.split(':').next(), Some("bar" | "wall" | "panel"))).collect::<Vec<_>>().join(" ");
            self.set.insert(m, l);
        }
        for k in (1..crate::themes::COUNT).map(crate::themes::boxes).chain(["dk", "px_dial"]) { if self.on(k) { self.set.insert(k.into(), "0".into()); } }
    }
    #[cfg(test)]
    pub fn empty() -> Store { Store { dir: PathBuf::new(), old: PathBuf::new(), set: HashMap::new(), playing: String::new(), held: false } }
    pub fn open(dir: PathBuf, docs: &Path) -> Store {
        let mut s = Store { dir, old: docs.join(concat!(r"Rainmeter\Skins\", old!(), r"\@Resources")), set: HashMap::new(), playing: String::new(), held: false };
        mend(&s.dir);
        if !s.dir.join("settings.txt").exists() { s.import() }
        let t = whole(&s.dir.join("settings.txt")).unwrap_or_else(|| { s.held = true; LOST.store(true, Relaxed); whole(&s.dir.join("Safe").join("settings.txt")).unwrap_or_default() }); // those of the last start, and the file stays as it is
        for l in t.lines() {
            if let Some((k, v)) = l.split_once('=') { s.set.insert(k.into(), v.into()); }
        }
        if s.text("theme") == concat!(old!(), " Crimson") { s.set.insert("theme".into(), THEMES[0].0.into()); }
        for k in ["theme", "theme_was"] { if s.text(k) == "Riot" { s.set.insert(k.into(), "Uproar".into()); } } // its name until 2026-12-29
        if let Some(x) = crate::logo::GONE.iter().find(|x| x.0 == s.text("bar_logoshape")) { s.set.insert("bar_logoshape".into(), x.1.into()); }
        // each style has a dark box of its own now: it starts as dark as the shared one was
        for (new, old) in [("ov_lbg", "ov_bg"), ("ov_mbg", "ov_bg"), ("ov_nlfade", "ov_lnfade")] {
            if let (false, Some(v)) = (s.set.contains_key(new), s.set.get(old).cloned()) { s.set.insert(new.into(), v); }
        }
        if s.set.remove("notch_full").is_some_and(|v| v == "0") { s.set.insert("notch_stay".into(), "1".into()); }
        if !s.set.contains_key("clock_alone") { // until 1.1 the clock took the boxes of a theme with it: who had it off goes on without them
            s.clock_alone();
            s.set.insert("clock_alone".into(), "1".into());
        }
        crate::paint::from_before(&mut s);
        s.import_play();
        s.import_more(docs);
        s.import_look();
        if !s.on("looks") { // every place keeps the look it has now, and from here on you pick each one by itself
            let now = [s.text("scene"), "nebula"].iter().find(|x| !x.is_empty()).unwrap().to_string();
            for k in ["w_scene", "st_look"] { if s.text(k).is_empty() { s.set.insert(k.into(), now.clone()); } }
            if let Some(l) = s.set.get("scene_light").cloned() { s.set.entry("st_light".into()).or_insert(l); }
            s.put("looks", "1".into());
        }
        s
    }

    /// Play time and overlay settings of the Rainmeter version, once.
    fn import_play(&mut self) {
        if self.dir.join("play.txt").exists() { return; }
        let d = json(&fs::read_to_string(self.old.join("playtime.json")).unwrap_or_default());
        let l: Vec<String> = d.get("games").obj().iter().map(|(k, g)| format!("{:.2}|{}|{k}", g.get("minutes").num(), g.get("last").str())).collect();
        write(&self.dir.join("play.txt"), &l.join("\n"));
        let l: Vec<String> = d.get("days").obj().iter().flat_map(|(day, g)| g.obj().iter().map(move |(k, m)| format!("{day}|{:.2}|{k}", m.num()))).collect();
        write(&self.dir.join("play-days.txt"), &l.join("\n"));
        let p = self.dir.join("opened.txt");
        let mut o = fs::read_to_string(&p).unwrap_or_default();
        for (k, t) in d.get("launched").obj() { if !o.contains(&format!("={k}")) { o += &format!("\n{}={k}", t.str()) } }
        write(&p, o.trim());
        let st = json(&fs::read_to_string(self.old.join("settings.json")).unwrap_or_default());
        if st.get("ov_scale").num() > 0.0 { self.set.insert("ov_size".into(), st.get("ov_scale").num().to_string()); }
        if let Some(i) = ["TL", "TR", "BL", "BR"].iter().position(|x| *x == st.get("ov_pos").str()) { self.set.insert("ov_place".into(), i.to_string()); }
        let b: Vec<&str> = st.get("ov_block").arr().iter().map(J::str).collect();
        if !b.is_empty() { self.set.insert("ov_block".into(), b.join("|")); }
        self.save();
    }

    /// The rest worth keeping of the Rainmeter version, once: keys, window edges, save folders, desktop switch.
    fn import_more(&mut self, docs: &Path) {
        if self.set.contains_key("more") { return; }
        self.set.insert("more".into(), "1".into());
        let j = |f: &str| json(&fs::read_to_string(self.old.join(f)).unwrap_or_default());
        let (st, play, cat) = (j("settings.json"), j("playtime.json"), j("catalog.json"));
        let mut new: Vec<(&str, String)> = vec![];
        new.push(("save_dir", crate::extra::saves().unwrap_or_else(|| docs.join("Duskayde Save Backups")).to_string_lossy().into()));
        if !st.obj().is_empty() {
            for (a, b) in [("borders", "borders"), ("boost", "boost"), ("report", "report"), ("savebackup", "savebackup"),
                ("hotkey", "k_panel"), ("appskey", "k_apps"), ("widgetkey", "k_clock"), ("deskswitch", "k_desk")] { new.push((b, (st.get(a).num() as i32).to_string())) }
            for k in ["hk_panel", "hk_apps", "hk_widget", "hk_desk"] {
                let h = st.get(k);
                if h.get("vk").num() > 0.0 { new.push((k, format!("{} {}", h.get("mods").num(), h.get("vk").num()))) }
            }
            new.push(("bd_part", st.get("border_pct").num().to_string()));
            new.push(("bd_colour", st.get("border_color").str().trim_start_matches('#').into()));
        }
        let l: Vec<String> = cat.get("games").obj().iter().filter(|x| !x.1.get("save").str().is_empty()).map(|(k, g)| {
            let n = if g.get("oxy").str().is_empty() { g.get("name").str() } else { g.get("oxy").str() };
            format!("{}|{}|{k}", g.get("save").str(), n.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "_"))
        }).collect();
        self.write("saves.txt", &l.join("\n"));
        let (l, days) = crate::extra::import(&st, &play);
        new.extend(l);
        if !days.is_empty() { self.write(crate::extra::FILE, &days) }
        let csv = fs::read_to_string(self.old.join("desktop-moves.csv")).unwrap_or_default();
        let l: Vec<String> = csv.lines().skip(1).filter_map(|l| {
            let (a, b) = l.trim().trim_matches('"').split_once("\",\"")?;
            let name = a.rsplit('\\').next()?;
            match b.split_once(r"@Resources\Shortcuts\") { Some((_, f)) => { let (v, f) = f.split_once('\\')?; Some(format!("C|{name}|{v}|{f}")) } None => Some(format!("M|{a}|{b}")) }
        }).collect();
        self.write("desk-moves.txt", &l.join("\n"));
        for (k, v) in new { self.set.insert(k.into(), v); }
        self.save();
    }

    /// How the overlay of the Rainmeter version looked and what it showed, once.
    fn import_look(&mut self) {
        if self.text("ov_heat") == "temp" { self.set.insert("ov_heat".into(), "load".into()); } // the bar follows the usage now
        if self.set.contains_key("ovlook") { return; }
        self.set.insert("ovlook".into(), "1".into());
        let t = [self.old.clone(), self.dir.join("Old")].iter().find_map(|d| fs::read_to_string(d.join("settings.json")).ok()).unwrap_or_default();
        let st = json(t.trim_start_matches('\u{feff}'));
        for (k, v) in st.obj() {
            let s = match v { J::S(s) => s.clone(), J::N(n) => n.to_string(), _ => String::new() };
            let to = match k.as_str() {
                "ov_frametime" => "ov_ft", "ov_lows" => "ov_low", "ov_avgfps" => "ov_avg", "ov_session" => "ov_play", "ov_outline" => "ov_line", "ov_outlinew" => "ov_outw", "ov_scale" => "ov_size",
                "ov_fps" | "ov_graph" | "ov_gpu" | "ov_gpuclock" | "ov_gpulimit" | "ov_gpumem" | "ov_vram" | "ov_fan" | "ov_cpu" | "ov_cpuclock" | "ov_cpupower" | "ov_cpucore" | "ov_ram" | "ov_cache" | "ov_commit"
                    | "ov_gameram" | "ov_disk" | "ov_net" | "ov_clock" | "ov_style" | "ov_font" | "ov_fpspos" | "ov_bg" | "ov_alpha" | "ov_color" | "ov_offx" | "ov_offy" | "ov_ringsize" | "ov_ringwidth" => k,
                _ => continue,
            };
            self.set.insert(to.into(), if s == "theme" || s == "auto" { String::new() } else { s });
        }
        for (k, v) in st.get("ov_colors").obj() { if !v.str().is_empty() { self.set.insert(format!("ovc_{k}"), v.str().into()); } }
        let l: Vec<String> = st.get("ov_rings").arr().iter().map(|r| format!("{}:{}:{}:{}", r.get("id").str(), r.get("on").num() as i32, r.get("center").str(), r.get("under").str().replace("game_ram", "ram_game"))).collect();
        if !l.is_empty() { self.set.insert("ov_rings".into(), l.join("|")); }
        self.save();
    }

    /// The rings of the overlay, in their order; one that is missing comes last, as it was made.
    pub fn rings(&self) -> Vec<Ring> {
        let read = |t: &str| -> Vec<Ring> { t.split('|').filter_map(|r| {
            let p: Vec<&str> = r.split(':').collect();
            if p.len() != 4 { return None; }
            let can = crate::overlay::ring_can(p[0]);
            let under = if can.contains(&p[3]) { p[3] } else { "" };
            can.contains(&p[2]).then(|| Ring { id: p[0].into(), on: p[1] == "1", mid: p[2].into(), under: under.into() })
        }).collect() };
        let mut l = read(self.text("ov_rings"));
        for r in read(RINGS) { if l.iter().all(|x| x.id != r.id) { l.push(r) } }
        l
    }
    /// The lines of the overlay, in their order. The switch of a reading and the switch of its line are one and the same.
    pub fn lines(&self) -> Vec<Ring> {
        let one = matches!(self.text("ov_heat"), "load" | "temp"); // usage and heat in one line
        let first = [("FPS", true, "fps", ""), ("GPU", true, "gpu_load", if one { "gpu_temp" } else { "" }), ("GPU 2", !one, "gpu_temp", ""), ("VRAM", true, "vram_used", ""),
            ("CPU", true, "cpu_load", if one { "cpu_temp" } else { "" }), ("CPU 2", !one, "cpu_temp", ""), ("RAM", true, "ram_used", "")];
        let mut l: Vec<Ring> = vec![];
        for r in self.text("ov_lines").split('|') {
            let p: Vec<&str> = r.split(':').collect();
            if p.len() != 4 || first.iter().all(|f| f.0 != p[0]) || l.iter().any(|x| x.id == p[0]) || !crate::overlay::line_can(p[0]).contains(&p[2]) { continue; }
            l.push(Ring { id: p[0].into(), on: p[1] == "1", mid: p[2].into(), under: if crate::overlay::line_more(p[0]).contains(&p[3]) { p[3].into() } else { String::new() } });
        }
        for f in first { if l.iter().all(|x| x.id != f.0) { l.push(Ring { id: f.0.into(), on: f.1, mid: f.2.into(), under: f.3.into() }) } }
        for x in &mut l { if let Some(k) = line_switch(&x.id) { x.on = self.on(k) } }
        l
    }
    pub fn put_lines(&mut self, l: &[Ring]) {
        for x in l { if let Some(k) = line_switch(&x.id) { self.set.insert(k.into(), (x.on as u8).to_string()); } }
        self.put("ov_lines", l.iter().map(|r| format!("{}:{}:{}:{}", r.id, r.on as u8, r.mid, r.under)).collect::<Vec<_>>().join("|"))
    }
    pub fn put_rings(&mut self, l: &[Ring]) { self.put("ov_rings", l.iter().map(|r| format!("{}:{}:{}:{}", r.id, r.on as u8, r.mid, r.under)).collect::<Vec<_>>().join("|")) }

    /// First start: copies your apps, icons, order and colours from the Rainmeter version. That one stays as it is.
    fn import(&mut self) {
        let j = |f: &str| json(&fs::read_to_string(self.old.join(f)).unwrap_or_default());
        let (order, st) = (j("order.json"), j("settings.json"));
        for v in VIEWS {
            for d in ["Shortcuts", "Icons"] {
                let to = self.dir.join(d).join(v);
                let _ = fs::create_dir_all(&to);
                for f in files(&self.old.join(d).join(v)) { let _ = fs::copy(self.old.join(d).join(v).join(&f), to.join(&f)); }
            }
            let l: Vec<&str> = order.get(v).arr().iter().map(J::str).collect();
            write(&self.dir.join(format!("order-{v}.txt")), &l.join("\n"));
        }
        let _ = fs::copy(self.old.join(r"Sounds\click.wav"), self.dir.join("click.wav"));
        let th = st.get("theme").str();
        if !th.is_empty() { self.set.insert("theme".into(), th.into()); }
        if th == "Custom" {
            let c = st.get("custom");
            let l: Vec<&str> = ["Red", "Steel", "Text", "Dim", "Bg"].iter().map(|k| c.get(k).str()).collect();
            self.set.insert("custom".into(), l.join(","));
        }
        self.save();
    }

    pub fn save(&self) {
        if self.held { return; }
        let mut l: Vec<String> = self.set.iter().map(|(k, v)| format!("{k}={v}")).collect();
        l.sort();
        write(&self.dir.join("settings.txt"), &l.join("\n"));
    }
    pub fn on(&self, k: &str) -> bool { self.set.get(k).map_or_else(|| OPTS.iter().any(|o| o.0 == k && o.3), |v| v == "1") }
    pub fn num(&self, k: &str, d: f32) -> f32 { self.set.get(k).and_then(|v| v.parse().ok()).unwrap_or(d) }
    /// How much of what is behind shows through a place: 0 = nothing, 1 = its background is gone
    pub fn clear(&self, place: &str) -> f32 { (match place { "scene" => self.num("scene_clear", 0.0), "w_scene" => self.num("w_clear", 0.0), _ => self.num("st_clear", 6.0) } / 100.0).clamp(0.0, 1.0) }
    pub fn put(&mut self, k: &str, v: String) { self.set.insert(k.into(), v); self.save() }
    pub fn text(&self, k: &str) -> &str { self.set.get(k).map_or("", |s| s) }
    pub fn read(&self, f: &str) -> String { whole(&self.dir.join(f)).unwrap_or_default() }
    pub fn write(&self, f: &str, t: &str) { write(&self.dir.join(f), t); }
    pub fn desktop(&self) -> PathBuf { std::env::var("DUSKAYDE_DESKTOP").map_or_else(|_| shell::folder(0x10), PathBuf::from) }
    pub fn hotkey(&self, i: usize) -> (u32, u32) {
        let mut n = self.text(KEYS[i].1).split(' ').filter_map(|x| x.parse().ok());
        match (n.next(), n.next()) { (Some(m), Some(k)) => (m, k), _ => KEYS[i].3 }
    }
    pub fn blocked(&self) -> impl Iterator<Item = &str> { self.set.get("ov_block").map_or(BLOCK, |s| s).split('|').filter(|x| !x.is_empty()) }
    /// Blocked with the key while you played: only the overlay stays away, the translation still works there
    fn by_key(&self, exe: &str) -> bool { self.text("ov_keyed").split('|').any(|x| x == exe) }
    /// What is no game for the translation
    pub fn no_games(&self) -> impl Iterator<Item = &str> { self.blocked().filter(|x| !self.by_key(x)) }
    /// The key: no overlay in this game, or again. True = blocked now
    pub fn block_key(&mut self, exe: &str) -> bool {
        let on = !self.blocked().any(|x| x == exe);
        if on && !self.by_key(exe) { let l = format!("{}|{exe}", self.text("ov_keyed")); self.put("ov_keyed", l.trim_start_matches('|').into()) }
        self.block(exe);
        on
    }
    /// Puts a program on the "no overlay" list, or takes it off.
    pub fn block(&mut self, exe: &str) {
        let mut l: Vec<String> = self.blocked().map(Into::into).collect();
        if let Some(i) = l.iter().position(|x| x == exe) { l.remove(i); } else { l.push(exe.into()); l.sort() }
        self.put("ov_block", l.join("|"));
    }
    /// The games whose overlay looks different from the usual one
    pub fn looks(&self) -> Vec<Look> {
        self.text("ov_looks").split('|').filter_map(|l| {
            let p: Vec<&str> = l.split(':').collect();
            let num = |i: usize, a: f32, b: f32| p[i].parse::<f32>().ok().filter(|v| (a..=b).contains(v)).map_or(String::new(), |v| v.to_string());
            (p.len() == 5 && !p[0].is_empty()).then(|| Look { exe: p[0].into(), name: p[1].into(), style: if STYLE_IDS.contains(&p[2]) { p[2].into() } else { String::new() }, place: num(3, 0.0, 3.0), size: num(4, 40.0, 300.0) })
        }).collect()
    }
    pub fn put_looks(&mut self, l: &[Look]) {
        let plain = |s: &str| s.replace([':', '|', '\n'], " ");
        self.put("ov_looks", l.iter().map(|x| format!("{}:{}:{}:{}:{}", plain(&x.exe), plain(&x.name), x.style, x.place, x.size)).collect::<Vec<_>>().join("|"))
    }
    pub fn look(&self, exe: &str) -> Option<Look> { if exe.is_empty() || !self.on("ov_each") { return None; } self.looks().into_iter().find(|l| l.exe == exe) }
    /// The settings as they are over this game
    pub fn dressed(&self, exe: &str) -> std::borrow::Cow<'_, Store> {
        let Some(l) = self.look(exe) else { return std::borrow::Cow::Borrowed(self) };
        let mut s = self.clone();
        for (k, v) in [("ov_style", l.style), ("ov_place", l.place), ("ov_size", l.size)] { if !v.is_empty() { s.set.insert(k.into(), v); } }
        std::borrow::Cow::Owned(s)
    }
    /// The next style or corner: for this game, or for all of them. Gives what it is now
    pub fn turn(&mut self, key: &str, exe: &str, name: &str) -> usize {
        let now = self.dressed(exe).text(key).to_string();
        let all: Vec<String> = if key == "ov_style" { STYLE_IDS.iter().map(|x| x.to_string()).collect() } else { (0..4).map(|i| i.to_string()).collect() };
        // clockwise: top left, top right, bottom right, bottom left
        let i = all.iter().position(|x| *x == now).unwrap_or(0);
        let i = if key == "ov_style" { (i + 1) % all.len() } else { [1, 3, 0, 2][i] };
        if exe.is_empty() || !self.on("ov_each") { self.put(key, all[i].clone()); return i; }
        let mut l = self.looks();
        if l.iter().all(|x| x.exe != exe) { l.push(Look { exe: exe.into(), name: name.into(), ..Look::default() }) }
        if let Some(x) = l.iter_mut().find(|x| x.exe == exe) { *(if key == "ov_style" { &mut x.style } else { &mut x.place }) = all[i].clone() }
        self.put_looks(&l);
        i
    }
    /// How often in a row a game dropped to the taskbar because of the overlay
    pub fn bad_full(&self, exe: &str) -> u32 { self.set.get("ov_bad").map_or("", |s| s).split('|').find_map(|x| x.strip_prefix(exe)?.strip_prefix('=')?.parse().ok()).unwrap_or(0) }
    pub fn set_bad_full(&mut self, exe: &str, n: u32) {
        let mut l: Vec<String> = self.set.get("ov_bad").map_or("", |s| s).split('|').filter(|x| !x.is_empty() && x.split('=').next() != Some(exe)).map(Into::into).collect();
        if n > 0 { l.push(format!("{exe}={n}")) }
        self.put("ov_bad", l.join("|"));
    }

    fn plays(&self) -> Vec<(f64, String, String)> { // minutes, last played, game
        plays(&self.read("play.txt"))
    }
    /// Minutes in games today and in the last seven days
    pub fn played(&self) -> (f64, f64) {
        let Some(today) = crate::card::day(&shell::now()) else { return (0.0, 0.0) };
        let mut r = (0.0, 0.0);
        for l in self.read("play-days.txt").lines() {
            let mut p = l.splitn(3, '|');
            let (Some(d), Some(m)) = (p.next().and_then(crate::card::day), p.next().and_then(|m| m.parse::<f64>().ok())) else { continue };
            if d == today { r.0 += m }
            if (0..7).contains(&(today - d)) { r.1 += m }
        }
        r
    }
    pub fn add_minutes(&self, key: &str, m: f64) {
        let now = shell::now();
        if let Some(t) = whole(&self.dir.join("play.txt")) {
        let mut l = plays(&t);
        match l.iter_mut().find(|x| x.2 == key) { Some(x) => { x.0 += m; x.1.clone_from(&now) } None => l.push((m, now.clone(), key.into())) }
        write(&self.dir.join("play.txt"), &l.iter().map(|x| format!("{:.2}|{}|{}", x.0, x.1, x.2)).collect::<Vec<_>>().join("\n"));
        }
        let (p, day) = (self.dir.join("play-days.txt"), &now[..10]);
        let Some(t) = whole(&p) else { return };
        let mine = |l: &str| { let mut p = l.splitn(3, '|'); (p.next() == Some(day)).then(|| p.next()?.parse::<f64>().ok())?.filter(|_| p.next() == Some(key)) };
        let sum = t.lines().find_map(mine).unwrap_or(0.0) + m;
        let mut l: Vec<String> = t.lines().filter(|l| mine(l).is_none()).map(Into::into).collect();
        l.push(format!("{day}|{sum:.2}|{key}"));
        write(&p, &l.join("\n"));
    }
    /// A renamed or moved game keeps its play time.
    fn rekey(&self, a: &App, b: &App) {
        crate::gone::had(self); // it exists from here on
        let (from, to) = (format!("{}/{}", a.view, a.file), format!("{}/{}", b.view, b.file));
        for (f, sep) in [("play.txt", '|'), ("play-days.txt", '|'), ("opened.txt", '='), (crate::extra::FILE, '|'), ("saves.txt", '|'), ("desk-had.txt", '|')] {
            if f.is_empty() { continue; }
            let p = self.dir.join(f);
            let Some(t) = whole(&p).filter(|t| !t.is_empty()) else { continue };
            let l: Vec<String> = t.lines().map(|l| match l.strip_suffix(&from) { Some(x) if x.ends_with(sep) => format!("{x}{to}"), _ => l.into() }).collect();
            write(&p, &l.join("\n"));
        }
    }

    /// What was picked in the setup before anything was installed: "ov=1,panel=0,widget=1,desk"
    pub fn picked(&mut self, x: &str) {
        let l: Vec<(&str, &str)> = x.split(',').filter_map(|p| p.split_once('=')).filter(|p| ["ov", "panel", "widget"].contains(&p.0)).collect();
        if l.is_empty() { return; }
        for (k, v) in l { self.set.insert(k.into(), if v == "0" { "0" } else { "1" }.into()); }
        self.save();
    }
    pub fn flip(&mut self, k: &str) {
        let v = !self.on(k);
        self.set.insert(k.into(), (v as u8).to_string());
        self.save();
        if k == "autostart" && std::env::var("DUSKAYDE_DATA").is_err() { shell::autostart(v) }
    }
    /// The parts with colours of their own
    pub const AUTO: [&'static str; 8] = ["au_panel", "au_clock", "au_notch", "au_st", "au_ov", "au_tr", "au_bd", "bar_auto"];
    pub fn theme_name(&self) -> &str { self.set.get("theme").map_or(THEMES[0].0, |s| s) }
    pub fn theme(&self) -> Theme {
        let mut c = THEMES.iter().find(|t| t.0 == self.theme_name()).unwrap_or(&THEMES[0]).1;
        if self.theme_name() == "Custom" {
            for (i, h) in self.set.get("custom").map_or("", |s| s).split(',').enumerate().take(5) {
                if let Ok(v) = u32::from_str_radix(h.trim_start_matches('#'), 16) { c[i] = v }
            }
        }
        Theme { red: hex(c[0]), steel: hex(c[1]), text: hex(c[2]), dim: hex(c[3]), bg: hex(c[4]) }
    }

    pub fn path(&self, a: &App) -> PathBuf { self.dir.join("Shortcuts").join(a.view).join(&a.file) }
    pub fn icon(&self, a: &App) -> PathBuf { self.dir.join("Icons").join(a.view).join(format!("{}.png", stem(&a.file))) }

    pub fn apps(&self, view: &'static str) -> Vec<App> {
        let o = fs::read_to_string(self.dir.join(format!("order-{view}.txt"))).unwrap_or_default();
        let mine: Vec<&str> = o.lines().collect();
        let mut v: Vec<(usize, App)> = files(&self.dir.join("Shortcuts").join(view)).into_iter().filter(|f| link(f))
            .map(|f| (mine.iter().position(|x| *x == f).unwrap_or(usize::MAX), App { view, name: nice(stem(&f)), file: f })).collect();
        v.sort_by_key(|(n, a)| (*n, a.name.to_lowercase()));
        v.into_iter().map(|x| x.1).collect()
    }
    pub fn set_order(&self, view: &str, l: &[&App]) {
        write(&self.dir.join(format!("order-{view}.txt")), &l.iter().map(|a| a.file.as_str()).collect::<Vec<_>>().join("\n"));
    }

    /// A free file name in that tab: "Game.lnk", "Game (2).lnk"...
    fn free(&self, view: &str, stem: &str, ext: &str) -> String {
        (1..).map(|i| if i == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({i}).{ext}") })
            .find(|f| !self.dir.join("Shortcuts").join(view).join(f).exists()).unwrap()
    }

    /// A new panel gets copies of the shortcuts on the desktop: games to GAMES, the rest to APPS. The desktop stays as it is.
    pub unsafe fn from_desktop(&self) -> usize {
        if VIEWS.iter().any(|v| !self.apps(v).is_empty()) { return 0; }
        for v in VIEWS { for d in ["Shortcuts", "Icons"] { let _ = fs::create_dir_all(self.dir.join(d).join(v)); } }
        let l = self.on_desktop();
        let mut n = 0;
        for p in l { n += self.add(kind(&p), &p) as usize; }
        n
    }
    /// The programs and games that lie on the desktop, yours and the one of all users
    pub fn on_desktop(&self) -> Vec<PathBuf> {
        let mut l: Vec<PathBuf> = [self.desktop(), shell::folder(0x19)].iter().take(if std::env::var("DUSKAYDE_DESKTOP").is_ok() { 1 } else { 2 }).flat_map(|d| files(d).into_iter().map(|f| d.join(f)).collect::<Vec<_>>()).collect();
        l.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        l.dedup_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        l.retain(|p| { let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase(); link(&n) && !["duskayde", old_low!(), "uninstall"].iter().any(|x| n.contains(x)) });
        l
    }
    /// Adds a program, shortcut or folder to a tab. The original stays where it is.
    pub unsafe fn add(&self, view: &'static str, src: &Path) -> bool {
        let Some(full) = src.file_name().map(|f| f.to_string_lossy().to_string()) else { return false };
        let is = link(&full);
        let name = if src.is_dir() { full.as_str() } else { stem(&full) }.trim_end_matches(" - Shortcut");
        let ext = if is { full.rsplit('.').next().unwrap().to_lowercase() } else { "lnk".into() };
        let a = App { view, file: self.free(view, name, &ext), name: String::new() };
        let to = self.path(&a);
        let done = if is { fs::copy(src, &to).is_ok() } else { shell::make_link(src, &to) };
        if done {
            shell::save_icon(src, &self.icon(&a));
            if src.parent().is_some_and(|p| p == self.desktop() || p == shell::folder(0x19)) { crate::gone::came(self, &a) }
        }
        done
    }

    /// To another tab.
    pub fn move_to(&self, a: &App, view: &'static str) {
        let (s, e) = a.file.rsplit_once('.').unwrap_or((&a.file, "lnk"));
        let b = App { view, file: self.free(view, s, e), name: String::new() };
        if fs::rename(self.path(a), self.path(&b)).is_ok() { let _ = fs::rename(self.icon(a), self.icon(&b)); self.rekey(a, &b) }
    }
    pub fn rename(&self, a: &App, name: &str) {
        let name: String = name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c) && !c.is_control()).collect();
        let name = name.trim().trim_end_matches('.');
        if name.is_empty() || name == stem(&a.file) { return; }
        let ext = a.file.rsplit('.').next().unwrap_or("lnk");
        let b = App { view: a.view, file: self.free(a.view, name, ext), name: String::new() };
        let l = self.apps(a.view); // before the rename: keeps its place
        if fs::rename(self.path(a), self.path(&b)).is_ok() {
            let _ = fs::rename(self.icon(a), self.icon(&b));
            self.rekey(a, &b);
            self.set_order(a.view, &l.iter().map(|x| if x.file == a.file { &b } else { x }).collect::<Vec<_>>());
        }
    }
    /// Off the panel: the shortcut goes to data\Removed, nothing is uninstalled or deleted.
    pub fn remove(&self, a: &App) -> Option<String> {
        let d = self.dir.join("Removed");
        let _ = fs::create_dir_all(&d);
        let to = (1..).map(|i| d.join(if i == 1 { a.file.clone() } else { format!("{i} {}", a.file) })).find(|p| !p.exists()).unwrap();
        fs::rename(self.path(a), &to).ok()?;
        let n = to.file_name()?.to_string_lossy().to_string(); // where it was, for the way back
        let mut l: Vec<String> = self.read("off.txt").lines().filter(|x| x.rsplit('|').next().is_some_and(|f| f != n && d.join(f).exists())).map(Into::into).collect();
        l.push(format!("{}|{}|{n}", a.view, a.file));
        self.write("off.txt", &l.join("\n"));
        Some(to.file_name()?.to_string_lossy().into())
    }

    /// Steam's number of a game, from its shortcut
    pub fn steam_id(&self, a: &App) -> String { self.steam_id_of(&self.path(a)) }
    pub fn steam_id_of(&self, p: &Path) -> String {
        let url = String::from_utf8_lossy(&fs::read(p).unwrap_or_default()).to_string();
        url.split("rungameid/").nth(1).unwrap_or("").chars().take_while(|c| c.is_ascii_digit()).collect()
    }

    /// What you started last from these views, the last one first
    pub fn recent(&self, views: &[&str], n: usize) -> Vec<App> {
        let (played, t) = (self.plays(), self.read("opened.txt"));
        let mut l: Vec<(&str, &str)> = t.lines().filter_map(|x| x.split_once('=')).collect();
        l.extend(played.iter().map(|x| (x.1.as_str(), x.2.as_str())));
        l.sort_by(|a, b| b.0.cmp(a.0));
        let mut v: Vec<App> = vec![];
        for (_, k) in l {
            let Some((w, f)) = k.split_once('/') else { continue };
            let Some(view) = VIEWS.iter().find(|x| **x == w && views.contains(x)) else { continue };
            if v.iter().any(|a| a.view == *view && a.file == f) { continue; }
            let a = App { view, file: f.into(), name: nice(stem(f)) };
            if self.path(&a).exists() { v.push(a) }
            if v.len() == n { break; }
        }
        v
    }
    pub fn opened(&self, a: &App) {
        let p = self.dir.join("opened.txt");
        let key = format!("{}/{}", a.view, a.file);
        let Some(t) = whole(&p) else { return };
        let mut l: Vec<String> = t.lines().filter(|x| x.split_once('=').is_some_and(|y| y.1 != key)).map(Into::into).collect();
        l.push(format!("{}={key}", shell::now()));
        write(&p, &l.join("\n"));
    }

    /// The game of this tab you played or opened last.
    pub fn hero(&self, view: &str) -> Option<Hero> {
        let played = self.plays();
        let t = fs::read_to_string(self.dir.join("opened.txt")).unwrap_or_default();
        let mut l: Vec<(&str, &str)> = t.lines().filter_map(|x| x.split_once('=')).collect();
        l.extend(played.iter().map(|x| (x.1.as_str(), x.2.as_str())));
        l.sort_by(|a, b| b.0.cmp(a.0));
        let app = l.into_iter().find_map(|(_, k)| {
            let (v, f) = k.split_once('/')?;
            let a = App { view: VIEWS.iter().find(|x| **x == v && v == view)?, file: f.into(), name: nice(stem(f)) };
            self.path(&a).exists().then_some(a)
        })?;
        let path = self.path(&app);
        let key = format!("{view}/{}", app.file);
        let min = played.iter().find(|x| x.2 == key).map_or(0.0, |x| x.0);
        let sub = if min >= 60.0 { format!("{:.0} h {:.0} min played", (min / 60.0).floor(), min % 60.0) }
            else if min >= 1.0 { format!("{min:.0} min played") } else { String::new() };
        let (art, logo) = self.pictures(&app);
        Some(Hero { name: app.name.clone(), sub, art, logo, path, app })
    }
    /// Wide picture and logo of a game: Steam's, or the ones the earlier Duskayde had
    pub fn pictures(&self, a: &App) -> (Option<PathBuf>, Option<PathBuf>) {
        let id = self.steam_id(a);
        if !id.is_empty() { return (steam_art(&id, "library_hero.jpg"), steam_art(&id, "logo.png")); }
        let p = |e: &str| Some(self.dir.join(r"Old\art").join(format!("{}{e}", crate::game::compact(stem(&a.file))))).filter(|p| p.exists());
        (p(".jpg"), p("_logo.png"))
    }
}

/// Steam keeps its own wide picture of each game on this PC.
fn steam_art(id: &str, name: &str) -> Option<PathBuf> {
    let mut todo = vec![shell::steam()?.join(r"appcache\librarycache").join(id)];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            if e.path().is_dir() { todo.push(e.path()) } else if e.file_name() == name { return Some(e.path()); }
        }
    }
    None
}

#[cfg(test)]
mod ring_tests {
    use super::*;
    #[test]
    fn rings_survive() {
        let mut s = Store { dir: std::env::temp_dir().join("nd-rings"), old: PathBuf::new(), set: HashMap::new(), playing: String::new(), held: false };
        let _ = fs::create_dir_all(&s.dir);
        assert_eq!(s.rings().iter().filter(|r| r.on).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["GPU", "CPU"]);
        s.set.insert("ov_rings".into(), "CPU:1:cpu_clock:|XX:1:a:b|GPU:1:cpu_load:|RAM:0:ram_game:ram_used".into());
        let on = |s: &Store| s.lines().iter().filter(|r| r.on).map(|r| format!("{}:{}:{}", r.id, r.mid, r.under)).collect::<Vec<_>>();
        assert_eq!(on(&s), ["FPS:fps:", "GPU:gpu_load:", "GPU 2:gpu_temp:", "CPU:cpu_load:", "CPU 2:cpu_temp:"]);
        s.set.insert("ov_heat".into(), "load".into());
        assert_eq!(on(&s), ["FPS:fps:", "GPU:gpu_load:gpu_temp", "CPU:cpu_load:cpu_temp"]);
        s.set.insert("ov_lines".into(), "RAM:0:ram_used:|GPU:1:gpu_clock:|CPU:1:cpu_temp:gpu_load|XX:1:a:b".into()); // a bar needs an end; readings of others are left out
        s.set.insert("ov_ram".into(), "1".into());
        assert_eq!(on(&s), ["RAM:ram_used:", "CPU:cpu_temp:", "FPS:fps:", "GPU:gpu_load:gpu_temp"]);
        let l = s.rings();
        assert_eq!(l.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["CPU", "RAM", "FPS", "GPU", "VRAM"]); // the broken ones start over
        s.put_rings(&l);
        assert_eq!(s.rings().len(), 5);
        assert_eq!(s.rings()[0].mid, "cpu_clock");
        let _ = fs::remove_dir_all(&s.dir);
    }
}

#[test]
fn nothing_comes_up_by_itself() {
    use crate::pixel::Pixel;
    let mut s = Store::empty();
    for (k, v) in [("widget", "0"), ("dk", "1"), ("px_dial", "1"), ("mix", "1"), (crate::themes::boxes(2), "1"), ("mix2", "todo:3 bar:4"), ("mix0", "todo:3")] { s.set.insert(k.into(), v.into()); }
    assert!(Pixel::on(&s));
    s.clock_alone();
    assert!(!Pixel::on(&s) && s.text("mix2") == "bar:4");
    // the usual look with its boxes: they were there without the clock, and stay
    let mut s = Store::empty();
    for (k, v) in [("widget", "0"), ("dk", "1")] { s.set.insert(k.into(), v.into()); }
    s.clock_alone();
    assert!(s.on("dk"));
}

#[test]
fn what_cannot_be_read_stays() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = std::env::temp_dir().join("duskayde-test-held");
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("Safe")).unwrap();
    let f = d.join("play.txt");
    fs::write(&f, "90.00|2027-01-01 10:00|Games/A.lnk\n5.00|2027-01-01 10:00|Games/B.lnk").unwrap();
    let mut s = Store::empty();
    s.dir = d.clone();
    { // a backup program holds it
        let _h = fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        assert!(whole(&f).is_none() && !write(&f, "x") && LOST.swap(false, Relaxed));
        s.add_minutes("Games/A.lnk", 1.0);
        assert_eq!(s.read("play.txt"), "");
    }
    s.write("play.txt", "what was made out of nothing");
    assert!(s.read("play.txt").starts_with("90.00|"));
    s.add_minutes("Games/A.lnk", 1.0);
    assert!(s.read("play.txt").starts_with("91.00|") && s.read("play.txt").contains("Games/B.lnk") && whole(&d.join("none.txt")) == Some(String::new()));
    // saved as ANSI by an editor: the rest stays, and the good copy too
    let set = d.join("settings.txt");
    fs::write(&set, b"clock_alone=1\nlooks=1\nmine=keep\nname=caf\xe9").unwrap();
    fs::write(d.join("Safe").join("settings.txt"), "mine=safe").unwrap();
    let t = Store::open(d.clone(), &d);
    assert!(t.text("mine") == "keep" && fs::read_to_string(d.join("Safe").join("settings.txt")).unwrap() == "mine=safe");
    // held at the start: the copy of the last start, and nothing is written over the file
    let was = fs::read(&set).unwrap();
    { let _h = fs::OpenOptions::new().read(true).share_mode(0).open(&set).unwrap(); let mut t = Store::open(d.clone(), &d); assert_eq!(t.text("mine"), "safe"); t.held = true; drop(_h); t.put("mine", "no".into()); }
    assert!(fs::read(&set).unwrap() == was);
    let _ = fs::remove_dir_all(&d);
}
