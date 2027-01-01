//! The entry point for the PS5, whose title is a C program that links this library. The desktop program `gm8run` plays
//! games the same way.

use crate::{launch, storage};
use std::{
    ffi::{c_char, c_int, CStr},
    panic,
    path::Path,
};

/// Plays the game whose executable is `game_path` until it ends. The game's folder is only read; everything the game
/// writes goes to `save_dir`, and so does `log.txt`, with the reason if the game stops because of an error.
/// Gives 0 if the game ended normally. Has to be called from the main thread, and only once.
///
/// # Safety
/// Both have to be valid C strings.
#[no_mangle]
pub unsafe extern "C" fn gm8_run(game_path: *const c_char, save_dir: *const c_char) -> c_int {
    let (game_path, save_dir) = (CStr::from_ptr(game_path).to_string_lossy(), CStr::from_ptr(save_dir).to_string_lossy());
    play(Path::new(&*game_path), Path::new(&*save_dir)).is_err().into()
}

/// The same for Rust programs. An error is in the log already.
pub fn play(game_path: &Path, save_dir: &Path) -> Result<(), String> {
    let result = run(game_path, save_dir);
    if let Err(error) = &result {
        storage::log(error);
    }
    result
}

fn run(game_path: &Path, save_dir: &Path) -> Result<(), String> {
    let game_dir = game_path.parent().ok_or("the game has no folder")?;
    storage::init(game_dir, save_dir).map_err(|e| format!("can't use {} for {}: {}", save_dir.display(), game_path.display(), e))?;
    // On the PS5 a panic ends the program
    panic::set_hook(Box::new(|info| storage::log(&format!("panic: {}", info))));
    storage::log(&format!("playing {}", game_path.display()));
    launch::play(game_path, storage::get().map(|storage| storage.registry()), None)?;
    storage::log("the game has ended");
    Ok(())
}
