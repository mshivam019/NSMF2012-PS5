//! SDL2 through plain declarations: a 3.3 core context, a moving triangle, the controller
//! and a quiet tone.

use crate::{check, log, Outcome};
use std::{
    ffi::{c_char, c_int, c_void, CStr},
    mem, ptr,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    time::Instant,
};

const INIT: u32 = 0x10 | 0x20 | 0x200 | 0x2000; // audio, video, joystick, game controller

#[repr(C)]
struct AudioSpec {
    frequency: c_int,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: Option<unsafe extern "C" fn(*mut c_void, *mut u8, c_int)>,
    user: *mut c_void,
}

#[repr(C)]
#[derive(Default)]
struct DisplayMode {
    format: u32,
    width: c_int,
    height: c_int,
    refresh: c_int,
    driver: usize,
}

#[repr(C, align(8))]
struct Event([u8; 56]);

#[cfg_attr(target_os = "linux", link(name = "SDL2"))]
extern "C" {
    fn SDL_SetMainReady();
    fn SDL_Init(flags: u32) -> c_int;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_GetCurrentVideoDriver() -> *const c_char;
    fn SDL_GetCurrentAudioDriver() -> *const c_char;
    fn SDL_GetDesktopDisplayMode(display: c_int, mode: *mut DisplayMode) -> c_int;
    fn SDL_CreateWindow(title: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyWindow(window: *mut c_void);
    fn SDL_GL_SetAttribute(attribute: c_int, value: c_int) -> c_int;
    fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void;
    fn SDL_GL_DeleteContext(context: *mut c_void);
    fn SDL_GL_GetProcAddress(name: *const c_char) -> *mut c_void;
    fn SDL_GL_SetSwapInterval(interval: c_int) -> c_int;
    fn SDL_GL_SwapWindow(window: *mut c_void);
    fn SDL_PollEvent(event: *mut Event) -> c_int;
    fn SDL_NumJoysticks() -> c_int;
    fn SDL_IsGameController(index: c_int) -> c_int;
    fn SDL_JoystickOpen(index: c_int) -> *mut c_void;
    fn SDL_JoystickClose(joystick: *mut c_void);
    fn SDL_JoystickName(joystick: *mut c_void) -> *const c_char;
    fn SDL_JoystickNumAxes(joystick: *mut c_void) -> c_int;
    fn SDL_JoystickNumButtons(joystick: *mut c_void) -> c_int;
    fn SDL_JoystickNumHats(joystick: *mut c_void) -> c_int;
    fn SDL_JoystickGetAxis(joystick: *mut c_void, axis: c_int) -> i16;
    fn SDL_JoystickGetButton(joystick: *mut c_void, button: c_int) -> u8;
    fn SDL_OpenAudioDevice(name: *const c_char, capture: c_int, want: *const AudioSpec, got: *mut AudioSpec, changes: c_int) -> u32;
    fn SDL_PauseAudioDevice(device: u32, pause: c_int);
    fn SDL_CloseAudioDevice(device: u32);
}

unsafe fn string(value: *const c_char) -> String {
    if value.is_null() { "(null)".into() } else { CStr::from_ptr(value).to_string_lossy().into_owned() }
}

fn error(what: &str) -> String {
    format!("{what}: {}", unsafe { string(SDL_GetError()) })
}

macro_rules! gl {
    ($($name:ident($($type:ty),*) $(-> $result:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Gl { $($name: unsafe extern "C" fn($($type),*) $(-> $result)?,)* }
        impl Gl {
            unsafe fn load() -> Result<Self, String> {
                Ok(Self { $($name: {
                    let address = SDL_GL_GetProcAddress(concat!("gl", stringify!($name), "\0").as_ptr().cast());
                    if address.is_null() { return Err(error(stringify!($name))); }
                    mem::transmute(address)
                },)* })
            }
        }
    };
}

gl! {
    GetString(u32) -> *const c_char;
    GetError() -> u32;
    Viewport(i32, i32, i32, i32);
    ClearColor(f32, f32, f32, f32);
    Clear(u32);
    CreateShader(u32) -> u32;
    ShaderSource(u32, i32, *const *const c_char, *const i32);
    CompileShader(u32);
    CreateProgram() -> u32;
    AttachShader(u32, u32);
    LinkProgram(u32);
    GetProgramiv(u32, u32, *mut i32);
    GetProgramInfoLog(u32, i32, *mut i32, *mut c_char);
    UseProgram(u32);
    GetUniformLocation(u32, *const c_char) -> i32;
    Uniform1f(i32, f32);
    GenVertexArrays(i32, *mut u32);
    BindVertexArray(u32);
    GenBuffers(i32, *mut u32);
    BindBuffer(u32, u32);
    BufferData(u32, isize, *const c_void, u32);
    VertexAttribPointer(u32, i32, u32, u8, i32, *const c_void);
    EnableVertexAttribArray(u32);
    DrawArrays(u32, i32, i32);
    ReadPixels(i32, i32, i32, i32, u32, u32, *mut c_void);
}

const VERTEX: &str = "#version 330 core
layout(location = 0) in vec2 position;
layout(location = 1) in vec3 color;
uniform float shift;
out vec3 shade;
void main() { shade = color; gl_Position = vec4(position.x + shift, position.y, 0.0, 1.0); }\0";
const FRAGMENT: &str = "#version 330 core
in vec3 shade;
out vec4 result;
void main() { result = vec4(shade, 1.0); }\0";

static CALLBACKS: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" fn tone(phase: *mut c_void, data: *mut u8, size: c_int) {
    CALLBACKS.fetch_add(1, Relaxed);
    let phase = &mut *phase.cast::<f32>();
    let samples = std::slice::from_raw_parts_mut(data.cast::<f32>(), size as usize / 4);
    for frame in samples.chunks_exact_mut(2) {
        *phase = (*phase + 440.0 / 44100.0).fract();
        frame.fill((*phase * std::f32::consts::TAU).sin() * 0.03);
    }
}

pub fn run(seconds: f64) -> Outcome {
    unsafe {
        SDL_SetMainReady();
        if SDL_Init(INIT) != 0 {
            return Err(error("SDL_Init"));
        }
        let result = session(seconds);
        SDL_Quit();
        log("SDL_Quit returned");
        result
    }
}

unsafe fn session(seconds: f64) -> Outcome {
    log(&format!("drivers: video {}, audio {}", string(SDL_GetCurrentVideoDriver()), string(SDL_GetCurrentAudioDriver())));
    let mut mode = DisplayMode::default();
    if SDL_GetDesktopDisplayMode(0, &mut mode) != 0 {
        return Err(error("SDL_GetDesktopDisplayMode"));
    }
    log(&format!("display {}x{} at {} Hz", mode.width, mode.height, mode.refresh));
    for (attribute, value) in [(17, 3), (18, 3), (21, 1), (5, 1)] {
        SDL_GL_SetAttribute(attribute, value); // major, minor, core profile, double buffer
    }
    let window = SDL_CreateWindow(b"Rust Self Test\0".as_ptr().cast(), 0, 0, mode.width, mode.height, 0x2);
    if window.is_null() {
        return Err(error("SDL_CreateWindow"));
    }
    log("window created");
    let context = SDL_GL_CreateContext(window);
    let result = if context.is_null() { Err(error("SDL_GL_CreateContext")) } else { frames(window, &mode, seconds) };
    if !context.is_null() {
        SDL_GL_DeleteContext(context);
    }
    SDL_DestroyWindow(window);
    result
}

unsafe fn triangle(gl: &Gl) -> Result<i32, String> {
    let program = (gl.CreateProgram)();
    for (kind, source) in [(0x8B31, VERTEX), (0x8B30, FRAGMENT)] {
        let shader = (gl.CreateShader)(kind);
        (gl.ShaderSource)(shader, 1, &source.as_ptr().cast(), ptr::null());
        (gl.CompileShader)(shader);
        (gl.AttachShader)(program, shader);
    }
    (gl.LinkProgram)(program);
    let mut linked = 0;
    (gl.GetProgramiv)(program, 0x8B82, &mut linked);
    if linked == 0 {
        let mut message = [0 as c_char; 1024];
        (gl.GetProgramInfoLog)(program, 1023, ptr::null_mut(), message.as_mut_ptr());
        return Err(format!("shaders: {}", string(message.as_ptr())));
    }
    (gl.UseProgram)(program);
    #[rustfmt::skip]
    let corners: [f32; 15] = [
        -0.3, -0.5, 1.0, 0.2, 0.2,
         0.3, -0.5, 0.2, 1.0, 0.2,
         0.0,  0.5, 0.2, 0.4, 1.0,
    ];
    let (mut array, mut buffer) = (0, 0);
    (gl.GenVertexArrays)(1, &mut array);
    (gl.BindVertexArray)(array);
    (gl.GenBuffers)(1, &mut buffer);
    (gl.BindBuffer)(0x8892, buffer);
    (gl.BufferData)(0x8892, mem::size_of_val(&corners) as isize, corners.as_ptr().cast(), 0x88E4);
    (gl.VertexAttribPointer)(0, 2, 0x1406, 0, 20, ptr::null());
    (gl.VertexAttribPointer)(1, 3, 0x1406, 0, 20, 8 as *const c_void);
    (gl.EnableVertexAttribArray)(0);
    (gl.EnableVertexAttribArray)(1);
    Ok((gl.GetUniformLocation)(program, b"shift\0".as_ptr().cast()))
}

struct Pad {
    handle: *mut c_void,
    buttons: Vec<u8>,
    axes: Vec<i16>,
}

unsafe fn open_pad() -> Option<Pad> {
    let handle = (SDL_NumJoysticks() > 0).then(|| SDL_JoystickOpen(0)).filter(|h| !h.is_null())?;
    let (buttons, axes) = (SDL_JoystickNumButtons(handle), SDL_JoystickNumAxes(handle));
    log(&format!(
        "controller {:?}: {buttons} buttons, {axes} axes, {} hats, SDL game controller mapping: {}",
        string(SDL_JoystickName(handle)),
        SDL_JoystickNumHats(handle),
        SDL_IsGameController(0) != 0
    ));
    Some(Pad { handle, buttons: vec![0; buttons.max(0) as usize], axes: vec![0; axes.max(0) as usize] })
}

/// Logs what changed; returns the number of button presses.
unsafe fn read_pad(pad: &mut Pad) -> u32 {
    let mut presses = 0;
    for (i, old) in pad.buttons.iter_mut().enumerate() {
        let now = SDL_JoystickGetButton(pad.handle, i as c_int);
        if now != mem::replace(old, now) && now != 0 {
            log(&format!("button {i} pressed"));
            presses += 1;
        }
    }
    for (i, old) in pad.axes.iter_mut().enumerate() {
        let now = SDL_JoystickGetAxis(pad.handle, i as c_int);
        if (now as i32 - *old as i32).abs() > 24000 {
            log(&format!("axis {i} moved from {old} to {now}"));
            *old = now;
        }
    }
    presses
}

unsafe fn frames(window: *mut c_void, mode: &DisplayMode, seconds: f64) -> Outcome {
    let gl = Gl::load()?;
    log(&format!("OpenGL {}, {}", string((gl.GetString)(0x1F02)), string((gl.GetString)(0x1F01))));
    let shift = triangle(&gl)?;
    log("shaders and buffers ready");
    (gl.Viewport)(0, 0, mode.width, mode.height);
    if SDL_GL_SetSwapInterval(1) != 0 {
        log(&error("SDL_GL_SetSwapInterval"));
    }

    let mut phase = 0f32;
    let want = AudioSpec {
        frequency: 44100,
        format: 0x8120, // f32, little endian
        channels: 2,
        silence: 0,
        samples: 1024,
        padding: 0,
        size: 0,
        callback: Some(tone),
        user: ptr::addr_of_mut!(phase).cast(),
    };
    let mut got: AudioSpec = mem::zeroed();
    let audio = SDL_OpenAudioDevice(ptr::null(), 0, &want, &mut got, 0);
    let audio_error = if audio == 0 { error("SDL_OpenAudioDevice") } else { String::new() };
    log(&format!("audio device {audio}, {} Hz, {} samples {audio_error}", got.frequency, got.samples));
    if audio != 0 {
        SDL_PauseAudioDevice(audio, 0);
    }

    let mut pad = open_pad();
    let mut event = Event([0; 56]);
    let (mut count, mut presses, mut pixel) = (0u32, 0, [0u8; 4]);
    let start = Instant::now();
    let mut report = 5.0;
    let mut gl_error = 0;
    loop {
        let now = start.elapsed().as_secs_f64();
        if now >= seconds {
            break;
        }
        while SDL_PollEvent(&mut event) != 0 {
            let kind = u32::from_ne_bytes([event.0[0], event.0[1], event.0[2], event.0[3]]);
            if kind == 0x100 || kind == 0x605 || kind == 0x606 {
                log(&format!("event {kind:#x} (0x100 quit, 0x605 controller added, 0x606 removed)"));
            }
        }
        match &mut pad {
            Some(pad) => presses += read_pad(pad),
            None if count % 60 == 0 => pad = open_pad(),
            None => {},
        }
        (gl.ClearColor)(0.05, 0.08, 0.15, 1.0);
        (gl.Clear)(0x4000);
        (gl.Uniform1f)(shift, if count == 0 { 0.0 } else { (now.sin() * 0.6) as f32 });
        (gl.DrawArrays)(4, 0, 3);
        if count == 0 {
            (gl.ReadPixels)(mode.width / 2, mode.height / 2, 1, 1, 0x1908, 0x1401, pixel.as_mut_ptr().cast());
        }
        gl_error |= (gl.GetError)();
        SDL_GL_SwapWindow(window);
        if count == 0 {
            log(&format!("first frame shown, centre pixel {pixel:?}, expected about [102, 128, 153, 255]"));
        }
        count += 1;
        if now >= report {
            log(&format!("{count} frames after {now:.1} s, {} audio callbacks", CALLBACKS.load(Relaxed)));
            report += 5.0;
        }
    }
    if let Some(pad) = &pad {
        SDL_JoystickClose(pad.handle);
    }
    if audio != 0 {
        SDL_CloseAudioDevice(audio);
    }
    let callbacks = CALLBACKS.load(Relaxed);
    check(gl_error == 0, format!("OpenGL error {gl_error:#x}"))?;
    check(pixel.iter().zip([102, 128, 153, 255]).all(|(a, b)| a.abs_diff(b) <= 3), format!("centre pixel {pixel:?}"))?;
    check(audio != 0 && callbacks > 0, format!("no sound: {audio_error}"))?;
    Ok(format!(
        "{count} frames in {seconds} s ({:.1} per second), {callbacks} audio callbacks, controller {}, {presses} button presses",
        count as f64 / seconds,
        if pad.is_some() { "found" } else { "NOT found" }
    ))
}
