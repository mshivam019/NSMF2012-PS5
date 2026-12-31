//! SDL2 backend, for Linux and the PS5 (not part of upstream udon).
//!
//! SDL2 is linked by what uses this. The stream always has the same format; SDL converts it for the device. In contrast
//! to the other backends, `play` doesn't wait: the source is played until the program ends.

use crate::{
    error::Error,
    session,
    source::{ChannelCount, Sample, SampleRate, Source},
};
use std::{
    ffi::{c_void, CStr},
    os::raw::{c_char, c_int},
    ptr,
};

#[repr(C)]
#[allow(non_camel_case_types)]
struct SDL_AudioSpec {
    freq: c_int,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: Option<unsafe extern "C" fn(*mut c_void, *mut u8, c_int)>,
    userdata: *mut c_void,
}

const SDL_INIT_AUDIO: u32 = 0x10;
const AUDIO_F32LSB: u16 = 0x8120;

extern "C" {
    fn SDL_GetError() -> *const c_char;
    fn SDL_InitSubSystem(flags: u32) -> c_int;
    fn SDL_OpenAudioDevice(
        device: *const c_char,
        capture: c_int,
        desired: *const SDL_AudioSpec,
        obtained: *mut SDL_AudioSpec,
        allowed_changes: c_int,
    ) -> u32;
    fn SDL_PauseAudioDevice(device: u32, pause: c_int);
}

const CHANNELS: u8 = 2;
const SAMPLE_RATE: u32 = 44100;
/// Frames that are asked for at a time
const BUFFER: u16 = 1024;

pub struct Device;
pub struct OutputStream;
pub struct Session;

impl Device {
    pub fn channel_count(&self) -> ChannelCount {
        ChannelCount::new(CHANNELS.into()).unwrap()
    }

    pub fn sample_rate(&self) -> SampleRate {
        SampleRate::new(SAMPLE_RATE).unwrap()
    }
}

impl Session {
    pub fn new() -> Result<Self, Error> {
        Ok(Self)
    }

    pub fn default_output_device(&self) -> Result<session::Device, Error> {
        session_wrap!(Ok(Device), Device(DeviceImpl), Sdl)
    }

    pub fn open_output_stream(&self, _device: session::Device) -> Result<session::OutputStream, Error> {
        session_wrap!(Ok(OutputStream), OutputStream(OutputStreamImpl), Sdl)
    }
}

type AnySource = Box<dyn Source + Send>;

unsafe extern "C" fn callback(source: *mut c_void, buffer: *mut u8, size: c_int) {
    let source = &mut *source.cast::<AnySource>();
    let samples = size as usize / std::mem::size_of::<Sample>();
    let buffer = std::slice::from_raw_parts_mut(buffer.cast::<Sample>(), samples);
    let written = source.write_samples(buffer);
    buffer[written..].fill(0.0);
}

impl OutputStream {
    pub fn play(&self, source: impl Source + Send + 'static) -> Result<(), Error> {
        let source: *mut AnySource = Box::into_raw(Box::new(Box::new(source)));
        let spec = SDL_AudioSpec {
            freq: SAMPLE_RATE as c_int,
            format: AUDIO_F32LSB,
            channels: CHANNELS,
            silence: 0,
            samples: BUFFER,
            padding: 0,
            size: 0,
            callback: Some(callback),
            userdata: source.cast(),
        };
        unsafe {
            let device = match SDL_InitSubSystem(SDL_INIT_AUDIO) {
                0 => SDL_OpenAudioDevice(ptr::null(), 0, &spec, ptr::null_mut(), 0),
                _ => 0,
            };
            if device == 0 {
                eprintln!("could not open an audio device: {}", CStr::from_ptr(SDL_GetError()).to_string_lossy());
                drop(Box::from_raw(source));
                return Err(Error::DeviceNotAvailable)
            }
            SDL_PauseAudioDevice(device, 0);
        }
        Ok(())
    }
}
