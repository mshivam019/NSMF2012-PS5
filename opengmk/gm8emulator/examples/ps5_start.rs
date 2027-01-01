//! Development tool: starts the way the PS5 title does, with the setup if there's no game. `curl` does the downloading.
//!
//!     cargo run --release --no-default-features --example ps5_start -- GAME.exe SAVE_FOLDER [URL]
//!
//! With a URL, that's downloaded instead, to see what happens if something is wrong with a download.

use gm8emulator::{install::Chunk, ps5::gm8_run};
use std::{
    env,
    ffi::{c_char, c_int, c_void, CStr, CString},
    io::Read,
    process::{exit, Command, Stdio},
};

extern "C" fn download(url: *const c_char, chunk: Chunk, user: *mut c_void) -> c_int {
    let url = env::args().nth(3).unwrap_or_else(|| unsafe { CStr::from_ptr(url) }.to_str().unwrap().into());
    let mut curl = Command::new("curl").args(["-sSfL", &url]).stdout(Stdio::piped()).spawn().unwrap();
    let mut body = curl.stdout.take().unwrap();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let size = body.read(&mut buffer).unwrap();
        if size == 0 {
            return -curl.wait().unwrap().code().unwrap()
        }
        if chunk(user, buffer.as_ptr().cast(), size) != 0 {
            curl.kill().unwrap();
            curl.wait().unwrap();
            return 0
        }
    }
}

fn main() {
    let argument = |number| CString::new(env::args().nth(number).expect("GAME.exe SAVE_FOLDER [URL]")).unwrap();
    exit(unsafe { gm8_run(argument(1).as_ptr(), argument(2).as_ptr(), download) })
}
