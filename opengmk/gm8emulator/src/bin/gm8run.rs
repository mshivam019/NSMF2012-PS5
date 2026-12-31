//! Plays a game the way the PS5 title does: gm8run GAME.exe SAVE_FOLDER

use std::{ffi::CString, os::unix::ffi::OsStringExt, process::exit};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).filter_map(|arg| CString::new(arg.into_vec()).ok()).collect();
    let [game, save_dir] = &args[..] else {
        eprintln!("usage: gm8run GAME.exe SAVE_FOLDER");
        exit(2)
    };
    exit(unsafe { gm8emulator::ps5::gm8_run(game.as_ptr(), save_dir.as_ptr()) })
}
