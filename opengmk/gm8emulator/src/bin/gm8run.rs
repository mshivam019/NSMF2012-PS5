//! Plays a game the way the PS5 title does: gm8run [GAME.exe [SAVE_FOLDER]]
//!
//! Without a game, it plays New Super Mario Forever 2012 from the folder `game` next to this program.

use gm8emulator::ps5;
use std::{
    env,
    ffi::{c_char, c_int, c_void, CString},
    path::{Path, PathBuf},
    process::{exit, Command},
    ptr,
};

const GAME: &str = "NSMFSlightlyFixed.exe";
const TITLE: &str = "New Super Mario Forever";
const SETUP: &str = "https://github.com/mshivam019/NSMF2012-PS5/blob/main/docs/LINUX.md";

extern "C" {
    fn SDL_ShowSimpleMessageBox(flags: u32, title: *const c_char, message: *const c_char, window: *mut c_void) -> c_int;
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() > 2 || args.first().map_or(false, |arg| arg.to_string_lossy().starts_with('-')) {
        eprintln!("usage: gm8run [GAME.exe [SAVE_FOLDER]]");
        exit(2)
    }
    let game = args.first().cloned().unwrap_or_else(default_game);
    if !game.is_file() {
        fail(&format!("The game's files are missing. This was not found:\n{}\n\nThe setup guide says where to get them:\n{}", game.display(), SETUP))
    }
    let save_dir = args.get(1).cloned().or_else(default_save_dir);
    let Some(save_dir) = save_dir else { fail("There is no folder for the saves, because HOME is not set.") };
    if let Err(error) = ps5::play(&game, &save_dir) {
        fail(&format!("{}\n\nMore may be in this file:\n{}", error, save_dir.join("log.txt").display()))
    }
}

fn default_game() -> PathBuf {
    let program = env::current_exe().unwrap_or_default();
    program.parent().unwrap_or(Path::new("")).join("game").join(GAME)
}

/// Where Linux programs keep what belongs to the user
fn default_save_dir() -> Option<PathBuf> {
    let absolute = |name| env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let data = absolute("XDG_DATA_HOME").or_else(|| Some(absolute("HOME")?.join(".local/share")))?;
    Some(data.join("nsmf2012"))
}

/// Shows why the game can't be played, also to those who didn't start it in a terminal, and ends the program.
fn fail(message: &str) -> ! {
    const ERROR: u32 = 0x10;
    eprintln!("{}", message);
    let text = |text: &str| CString::new(text.replace('\0', "")).unwrap_or_default();
    let shown =
        unsafe { SDL_ShowSimpleMessageBox(ERROR, text(TITLE).as_ptr(), text(message).as_ptr(), ptr::null_mut()) } == 0;
    // SDL can't on X servers without the old bitmap fonts, which many systems don't install any more
    if !shown && env::var_os("DISPLAY").is_some() {
        let tools: [(&str, &[&str]); 3] = [
            ("zenity", &["--error", "--no-markup", "--title", TITLE, "--text", message]),
            ("kdialog", &["--title", TITLE, "--error", message]),
            ("notify-send", &[TITLE, message]),
        ];
        let _ = tools.into_iter().find(|(tool, args)| Command::new(tool).args(*args).status().is_ok());
    }
    exit(1)
}
