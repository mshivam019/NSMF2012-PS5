//! OpenGL through SDL2, for Linux and the PS5. The window comes from ramen's SDL backend.

use ramen::{connection::Connection, window::Window};
use std::ffi::{c_char, c_int, c_void, CStr, CString};

extern "C" {
    fn SDL_GetError() -> *const c_char;
    fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void;
    fn SDL_GL_DeleteContext(context: *mut c_void);
    fn SDL_GL_GetProcAddress(name: *const c_char) -> *mut c_void;
    fn SDL_GL_GetSwapInterval() -> c_int;
    fn SDL_GL_SetSwapInterval(interval: c_int) -> c_int;
    fn SDL_GL_SwapWindow(window: *mut c_void);
}

pub struct PlatformImpl {
    window: *mut c_void,
    context: *mut c_void,
}

impl PlatformImpl {
    pub unsafe fn new(_connection: &Connection, window: &Window) -> Result<Self, String> {
        let window = window.sdl_window();
        let context = SDL_GL_CreateContext(window);
        if context.is_null() {
            let error = CStr::from_ptr(SDL_GetError()).to_string_lossy();
            return Err(format!("could not create an OpenGL context: {}", error))
        }
        Ok(Self { window, context })
    }

    pub unsafe fn get_function_loader() -> Result<Box<dyn FnMut(&'static str) -> *const c_void>, String> {
        Ok(Box::new(|name| {
            let name = CString::new(name).unwrap();
            SDL_GL_GetProcAddress(name.as_ptr())
        }))
    }

    pub unsafe fn clean_function_loader() {}

    pub unsafe fn swap_buffers(&self) {
        SDL_GL_SwapWindow(self.window);
    }

    pub unsafe fn set_swap_interval(&self, n: u32) -> bool {
        SDL_GL_SetSwapInterval(n as c_int) == 0
    }

    pub unsafe fn get_swap_interval(&self) -> u32 {
        SDL_GL_GetSwapInterval().max(0) as u32
    }

    /// Nothing to do, because showing the picture already waits.
    pub unsafe fn wait_vsync(&self) {}
}

impl Drop for PlatformImpl {
    fn drop(&mut self) {
        unsafe { SDL_GL_DeleteContext(self.context) }
    }
}
