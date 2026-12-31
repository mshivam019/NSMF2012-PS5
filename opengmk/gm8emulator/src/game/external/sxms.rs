//! SXMS.dll (Shaltif's SXMS-3, a wrapper around FMOD 3 and Winamp plug-ins), implemented natively.
//!
//! Behaviour was matched against the DLL's code:
//! - there is one music stream (`C_*`, `S_*`); starting another one ends it, a file that can't be opened is silence
//! - `C_Loop` and `C_Pause` take a real which must be 0 to toggle the state; both return the new state
//! - sound effects are loaded into numbered slots; playing one returns a channel handle
//! - `SFX_Volume` has a bug: it ignores the volume it is given and only returns the current one
//! - `WAP_*` plays console music files (PSF) with a Winamp plug-in. That needs a PlayStation emulator, so here a file
//!   with the same name plus `.ogg` or `.mp3` is played if there is one, and otherwise it's silent
//!
//! Volumes and pans are linear and go from 0 to 255, as in FMOD 3: a mono sound in the middle plays at half its
//! amplitude in each speaker, and so does a stereo sound unless its pan was never set.

use super::emulated::{arg_path, arg_real as real};
use crate::{
    game::{
        audio::dll_audio::{
            decode::{Decoder, SoundData},
            read_file,
        },
        Game,
    },
    gml::{self, Function, Value},
};
use std::sync::{Arc, Mutex, MutexGuard};
use udon::source::{ChannelCount, SampleRate, Source};

/// Channel 0 belongs to the music stream
const CHANNELS: usize = 128;
/// Handles are the channel plus how many sounds were started on it, so old handles don't reach newer sounds
const HANDLE_SHIFT: u32 = 12;
const CENTRE: f32 = 128.0;
const ALL_CHANNELS: i32 = -3;

/// A sound effect, decoded when it's loaded
struct Sound {
    pcm: Box<[i16]>,
    channels: usize,
    rate: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Looping {
    Off,
    Normal,
    PingPong,
}

struct Voice {
    slot: i32,
    sound: Arc<Sound>,
    generation: u32,
    /// In sample frames
    position: f64,
    backwards: bool,
    frequency: f64,
    volume: f32,
    /// Whether the volume is independent of the master volume
    absolute: bool,
    pan: Option<f32>,
    looping: Looping,
    paused: bool,
}

struct Music {
    data: SoundData,
    decoder: Decoder,
    /// The size of the file, which positions are given in
    bytes: u64,
    /// The sample frame the decoder is at, which is where `buffer` ends
    decoded: u64,
    buffer: Vec<f32>,
    /// The next frame in `buffer`, and how far between it and the one after it the output is
    index: usize,
    fraction: f64,
    looping: bool,
    playing: bool,
    volume: f32,
}

struct State {
    sounds: Vec<Option<Arc<Sound>>>,
    voices: Vec<Option<Voice>>,
    generations: [u32; CHANNELS],
    master_volume: f32,
    music: Option<Music>,
    music_looping: bool,
    music_paused: bool,
    wap: Option<Music>,
    wap_volume: f32,
}

/// Everything SXMS knows, shared with the mixer
#[derive(Clone)]
pub struct Sxms(Arc<Mutex<State>>);

/// What SXMS plays, as one endless source
pub struct Output {
    state: Sxms,
    channels: ChannelCount,
    sample_rate: SampleRate,
    mix: Vec<[f32; 2]>,
}

impl Default for Sxms {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(State {
            sounds: Vec::new(),
            voices: (0..CHANNELS).map(|_| None).collect(),
            generations: [0; CHANNELS],
            master_volume: 255.0,
            music: None,
            music_looping: false,
            music_paused: false,
            wap: None,
            wap_volume: 255.0,
        })))
    }
}

impl Sxms {
    fn state(&self) -> MutexGuard<State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Stops all sound effects, but not the music
    pub fn stop_sounds(&self) {
        self.state().voices.fill_with(|| None);
    }

    /// Plays a music file instead of what's playing. Returns whether that worked.
    pub fn play_music(&self, path: &str) -> bool {
        let looping = {
            let mut state = self.state();
            state.music = None;
            state.music_paused = false;
            state.music_looping
        };
        // Read and opened without the lock, so the mixer doesn't have to wait
        let music = load(path, |file| Music::open(file, looping));
        let playing = music.is_some();
        self.state().music = music;
        playing
    }

    pub fn output(&self, channels: ChannelCount, sample_rate: SampleRate) -> Output {
        Output { state: self.clone(), channels, sample_rate, mix: Vec::new() }
    }
}

impl State {
    /// The voice for a channel handle. A number that is only a channel stands for whatever plays there.
    fn voice(&mut self, handle: i32) -> Option<&mut Voice> {
        let handle = u32::try_from(handle).ok()?;
        let generation = handle >> HANDLE_SHIFT;
        let voice = self.voices.get_mut((handle & ((1 << HANDLE_SHIFT) - 1)) as usize)?.as_mut()?;
        (generation == 0 || generation == voice.generation).then_some(voice)
    }

    fn play(&mut self, slot: i32) -> i32 {
        let sound = usize::try_from(slot).ok().and_then(|i| self.sounds.get(i)).and_then(|s| s.clone());
        let Some(sound) = sound else { return -1 };
        // FMOD takes over the least important channel if all are in use. They all have the same priority here, so
        // that's the one which has the least left to play.
        let channel = (1..CHANNELS).find(|&i| self.voices[i].is_none()).unwrap_or_else(|| {
            let left = |i: usize| match &self.voices[i] {
                Some(v) if v.looping == Looping::Off => v.sound.frames() as f64 - v.position,
                _ => f64::INFINITY,
            };
            (1..CHANNELS).min_by(|&a, &b| left(a).total_cmp(&left(b))).unwrap()
        });
        let generation = self.generations[channel] % ((1 << (31 - HANDLE_SHIFT)) - 1) + 1;
        self.generations[channel] = generation;
        self.voices[channel] = Some(Voice {
            slot,
            generation,
            position: 0.0,
            backwards: false,
            frequency: sound.rate.into(),
            volume: 255.0,
            absolute: false,
            pan: (sound.channels == 1).then_some(CENTRE),
            looping: Looping::Off,
            paused: false,
            sound,
        });
        (channel as u32 | (generation << HANDLE_SHIFT)) as i32
    }

    fn mix(&mut self, out: &mut [[f32; 2]], rate: u32) {
        out.fill([0.0; 2]);
        if !self.music_paused {
            if let Some(music) = &mut self.music {
                let volume = music.volume;
                music.mix(out, rate, volume);
            }
        }
        if let Some(wap) = &mut self.wap {
            wap.mix(out, rate, self.wap_volume);
        }
        for voice in &mut self.voices {
            let ended = match voice {
                Some(v) if !v.paused => {
                    let master = if v.absolute { 255.0 } else { self.master_volume };
                    !v.mix(out, rate, master)
                },
                _ => false,
            };
            if ended {
                *voice = None;
            }
        }
        // FMOD's mixer has 16 bits
        for sample in out.iter_mut().flatten() {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
}

/// How loud a sound is on the left and on the right
fn gains(volume: f32, pan: Option<f32>) -> [f32; 2] {
    let volume = volume / 255.0;
    match pan {
        Some(pan) => [volume * (255.0 - pan) / 255.0, volume * pan / 255.0],
        None => [volume; 2],
    }
}

/// Reads one sample frame between two others
#[inline(always)]
fn interpolate<T: Copy + Into<f32>>(pcm: &[T], channels: usize, frame: usize, next: usize, fraction: f32) -> [f32; 2] {
    let read = |channel: usize| {
        let a: f32 = pcm[frame * channels + channel].into();
        let b: f32 = pcm[next * channels + channel].into();
        a + (b - a) * fraction
    };
    let left = read(0);
    [left, if channels > 1 { read(1) } else { left }]
}

impl Voice {
    /// Returns whether the sound is still playing
    fn mix(&mut self, out: &mut [[f32; 2]], rate: u32, master: f32) -> bool {
        let gains = gains(self.volume * master / 255.0 / f32::from(i16::MAX), self.pan);
        let frames = self.sound.frames();
        let end = frames as f64;
        let step = self.frequency / f64::from(rate);
        if frames == 0 || !(step > 0.0) {
            return false
        }
        for out in out {
            if self.position >= end || self.position < 0.0 {
                match self.looping {
                    Looping::Off => return false,
                    Looping::Normal => self.position %= end,
                    Looping::PingPong => {
                        self.backwards = !self.backwards;
                        self.position = if self.backwards { end - 1.0 } else { 0.0 };
                    },
                }
            }
            let frame = self.position as usize;
            let next = match self.looping {
                Looping::Normal => (frame + 1) % frames,
                _ => (frame + 1).min(frames - 1),
            };
            let fraction = (self.position - frame as f64) as f32;
            let sample = interpolate(&self.sound.pcm, self.sound.channels, frame, next, fraction);
            out[0] += sample[0] * gains[0];
            out[1] += sample[1] * gains[1];
            self.position += if self.backwards { -step } else { step };
        }
        true
    }
}

impl Music {
    fn open(file: Vec<u8>, looping: bool) -> Option<Self> {
        let bytes = file.len() as u64;
        let data = SoundData::new(file)?;
        Some(Self {
            decoder: data.decoder(),
            data,
            bytes,
            decoded: 0,
            buffer: Vec::new(),
            index: 0,
            fraction: 0.0,
            looping,
            playing: true,
            volume: 255.0,
        })
    }

    fn position(&self) -> u64 {
        self.decoded.saturating_sub((self.buffer.len() / self.data.channels() - self.index) as u64)
    }

    /// Adds what comes next in the file to the buffer. Returns false at its end.
    fn decode(&mut self) -> bool {
        let before = self.buffer.len();
        while self.buffer.len() == before {
            if !self.decoder.read(&mut self.buffer) {
                return false
            }
        }
        self.decoded += ((self.buffer.len() - before) / self.data.channels()) as u64;
        true
    }

    /// Goes back to the start of the file, without dropping what is still in the buffer
    fn rewind(&mut self) -> bool {
        self.decoded = 0;
        self.decoder.seek(0);
        true
    }

    /// Goes to a position in bytes of the file
    fn seek(&mut self, position: u64) -> bool {
        if position >= self.bytes {
            return false
        }
        self.decoded = self.data.total_frames() * position / self.bytes;
        self.decoder.seek(self.decoded);
        self.buffer.clear();
        self.index = 0;
        true
    }

    fn mix(&mut self, out: &mut [[f32; 2]], rate: u32, volume: f32) {
        if !self.playing {
            return
        }
        let channels = self.data.channels();
        let gains = gains(volume, (channels == 1).then_some(CENTRE));
        let step = f64::from(self.data.sample_rate()) / f64::from(rate);
        for out in out {
            // The frame after this one is needed too
            while self.index + 1 >= self.buffer.len() / channels {
                if self.index > 0 {
                    // A step can go past what is in the buffer
                    let used = self.index.min(self.buffer.len() / channels);
                    self.buffer.drain(..used * channels);
                    self.index -= used;
                }
                if !self.decode() && !(self.looping && self.rewind() && self.decode()) {
                    self.playing = false;
                    return
                }
            }
            let sample = interpolate(&self.buffer, channels, self.index, self.index + 1, self.fraction as f32);
            out[0] += sample[0] * gains[0];
            out[1] += sample[1] * gains[1];
            self.fraction += step;
            let whole = self.fraction as usize;
            self.fraction -= whole as f64;
            self.index += whole;
        }
    }
}

impl Source for Output {
    fn channel_count(&self) -> ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn write_samples(&mut self, buffer: &mut [f32]) -> usize {
        let channels = usize::from(self.channels.get());
        self.mix.resize(buffer.len() / channels, [0.0; 2]);
        self.state.state().mix(&mut self.mix, self.sample_rate.get());
        for (out, [left, right]) in buffer.chunks_mut(channels).zip(&self.mix) {
            out.fill(0.0);
            match out {
                [mono] => *mono = (left + right) / 2.0,
                [l, r, ..] => (*l, *r) = (*left, *right),
                [] => (),
            }
        }
        buffer.len()
    }

    fn reset(&mut self) {}
}

impl Sound {
    fn new(file: Vec<u8>) -> Option<Self> {
        let data = SoundData::new(file)?;
        let mut decoder = data.decoder();
        let (mut pcm, mut part) = (Vec::new(), Vec::new());
        while decoder.read(&mut part) {
            pcm.extend(part.drain(..).map(|s| (s * f32::from(i16::MAX)) as i16));
        }
        Some(Self { pcm: pcm.into(), channels: data.channels(), rate: data.sample_rate() })
    }

    fn frames(&self) -> usize {
        self.pcm.len() / self.channels
    }
}

// The DLL's functions

/// The DLL cuts off fractions
fn int(args: &[Value], index: usize) -> i32 {
    real(args, index) as i32
}

/// Reads and decodes a file, or says so if that isn't possible
fn load<T>(path: &str, decode: impl FnOnce(Vec<u8>) -> Option<T>) -> Option<T> {
    let loaded = read_file(path).and_then(|mut file| {
        // Some MP3s start with zeros, which FMOD skips
        let start = file.iter().position(|&b| b != 0)?;
        file.drain(..start);
        decode(file)
    });
    if loaded.is_none() {
        eprintln!("SXMS: can't play {}", path);
    }
    loaded
}

fn state(game: &Game) -> MutexGuard<State> {
    game.audio.sxms.state()
}

/// Returns the function for an exported symbol of the DLL. Those that aren't here do nothing and return 0.
pub fn lookup(symbol: &str) -> Option<Function> {
    type Call = fn(&mut Game, &[Value]) -> gml::Result<Value>;
    let call: Call = match symbol {
        "SXMS_I_Init" => |game, _| {
            game.audio.start_sxms();
            Ok(1.into())
        },
        "SXMS_I_Close" => |game, _| {
            let mut state = state(game);
            state.music = None;
            state.wap = None;
            state.voices.fill_with(|| None);
            Ok(0.into())
        },

        // Music
        "SXMS_C_Play" => |game, args| {
            let path = arg_path(game, args, 0);
            Ok(if game.audio.sxms.play_music(&path) { 2 } else { 0 }.into())
        },
        "SXMS_C_Stop" => |game, _| {
            if let Some(music) = &mut state(game).music {
                music.playing = false;
            }
            Ok(0.into())
        },
        "SXMS_C_Pause" => |game, args| {
            let mut state = state(game);
            state.music_paused ^= real(args, 0) == 0.0;
            Ok(state.music_paused.into())
        },
        "SXMS_C_Loop" => |game, args| {
            let mut state = state(game);
            state.music_looping ^= real(args, 0) == 0.0;
            Ok(state.music_looping.into())
        },
        "SXMS_C_Volume" => |game, args| {
            let volume = real(args, 0);
            Ok(match &mut state(game).music {
                Some(music) if volume == -1.0 => f64::from(music.volume).into(),
                Some(music) => {
                    music.volume = volume.clamp(0.0, 255.0).trunc() as f32;
                    1.into()
                },
                None => 0.into(),
            })
        },
        "SXMS_C_IsPlaying" => |game, _| Ok(if state(game).music.as_ref().map_or(false, |m| m.playing) { 2 } else { 0 }.into()),
        "SXMS_C_Time" => |game, _| {
            Ok(state(game).music.as_ref().map_or(0.0, |m| (m.position() * 1000 / u64::from(m.data.sample_rate())) as f64).into())
        },
        "SXMS_S_Position" => |game, args| {
            let position = real(args, 0);
            Ok(match &mut state(game).music {
                Some(music) if position == 0.0 => {
                    ((music.position() * music.bytes / music.data.total_frames().max(1)) as f64).into()
                },
                Some(music) => music.seek(position as u64).into(),
                None => 0.into(),
            })
        },

        // Sound effects
        "SXMS_SFX_Load" => |game, args| {
            let slot = int(args, 0);
            let sound = load(&arg_path(game, args, 1), Sound::new);
            if let Ok(slot @ 0..=65535) = usize::try_from(slot) {
                let mut state = state(game);
                if state.sounds.len() <= slot {
                    state.sounds.resize_with(slot + 1, || None);
                }
                state.sounds[slot] = sound.map(Arc::new);
            }
            Ok(0.into())
        },
        "SXMS_SFX_Free" => |game, args| {
            let slot = int(args, 0);
            let mut state = state(game);
            for voice in &mut state.voices {
                if voice.as_ref().map_or(false, |v| v.slot == slot) {
                    *voice = None;
                }
            }
            if let Some(sound) = usize::try_from(slot).ok().and_then(|slot| state.sounds.get_mut(slot)) {
                *sound = None;
            }
            Ok(0.into())
        },
        "SXMS_SFX_Play" => |game, args| Ok(state(game).play(int(args, 0)).into()),
        "SXMS_SFX_PlayExt" => |game, args| {
            let mut state = state(game);
            let handle = state.play(int(args, 0));
            if let Some(voice) = state.voice(handle) {
                // -1 keeps the default
                if real(args, 1) != -1.0 {
                    voice.pan = Some(int(args, 1).clamp(0, 255) as f32);
                }
                if real(args, 2) != -1.0 {
                    voice.volume = int(args, 2).clamp(0, 255) as f32;
                }
                if real(args, 3) != -1.0 {
                    voice.frequency = int(args, 3).into();
                }
                voice.looping = looping(real(args, 4)).unwrap_or(Looping::Off);
            }
            Ok(handle.into())
        },
        "SXMS_SFX_LoopMode" => |game, args| {
            if let (Some(voice), Some(looping)) = (state(game).voice(int(args, 0)), looping(real(args, 1))) {
                voice.looping = looping;
            }
            Ok(0.into())
        },
        "SXMS_SFX_Pause" => |game, args| {
            Ok(state(game).voice(int(args, 0)).map(|v| v.paused = real(args, 1) != 0.0).is_some().into())
        },
        "SXMS_SFX_Stop" => |game, args| {
            let handle = int(args, 0);
            let mut state = state(game);
            if handle == ALL_CHANNELS {
                state.voices.fill_with(|| None);
            } else if state.voice(handle).is_some() {
                state.voices[handle as usize & ((1 << HANDLE_SHIFT) - 1)] = None;
            }
            Ok(1.into())
        },
        "SXMS_SFX_Pan" => |game, args| {
            let pan = int(args, 1).clamp(0, 255) as f32;
            Ok(state(game).voice(int(args, 0)).map(|v| v.pan = Some(pan)).is_some().into())
        },
        "SXMS_SFX_Volume" => |game, args| {
            Ok(state(game).voice(int(args, 0)).map_or(0.0, |v| f64::from(v.volume)).into())
        },
        "SXMS_SFX_VolumeAbsolute" => |game, args| {
            let volume = int(args, 1).clamp(0, 255) as f32;
            Ok(state(game).voice(int(args, 0)).map(|v| (v.volume, v.absolute) = (volume, true)).is_some().into())
        },
        "SXMS_SFX_Frequency" => |game, args| {
            let frequency = int(args, 1);
            Ok(state(game).voice(int(args, 0)).map(|v| v.frequency = frequency.into()).is_some().into())
        },
        "SXMS_SFX_MasterVolume" => |game, args| {
            let mut state = state(game);
            if real(args, 0) == -1.0 {
                return Ok(f64::from(state.master_volume).into())
            }
            state.master_volume = int(args, 0).clamp(0, 255) as f32;
            Ok(0.into())
        },
        "SXMS_SFX_GetLength" => |game, args| {
            let state = state(game);
            let sound = usize::try_from(int(args, 0)).ok().and_then(|i| state.sounds.get(i)).and_then(|s| s.as_ref());
            Ok(sound.map_or(0, |s| s.frames() as i32).into())
        },
        // The first argument is 1 to get the position, and anything else to set it
        "SXMS_SFX_Position" => |game, args| {
            let mut state = state(game);
            Ok(match state.voice(int(args, 1)) {
                Some(voice) if real(args, 0) == 1.0 => voice.position.trunc().into(),
                Some(voice) => {
                    let position = int(args, 2);
                    let valid = position >= 0 && (position as usize) < voice.sound.frames();
                    if valid {
                        voice.position = position.into();
                    }
                    valid.into()
                },
                None => 0.into(),
            })
        },

        // Winamp plug-ins
        "SXMS_WAP_LoadPlugIn" | "SXMS_WAP_LoadPlugOut" => |_, _| Ok(1.into()),
        "SXMS_WAP_Play" => |game, args| {
            state(game).wap = None;
            let path = arg_path(game, args, 0);
            let music = ["ogg", "mp3"].iter().find_map(|extension| {
                Music::open(read_file(&format!("{}.{}", path, extension))?, true)
            });
            state(game).wap = music;
            Ok(1.into())
        },
        "SXMS_WAP_Stop" => |game, _| {
            state(game).wap = None;
            Ok(0.into())
        },
        "SXMS_WAP_IsPlaying" => |game, _| Ok(state(game).wap.is_some().into()),
        "SXMS_WAP_Volume" => |game, args| {
            let mut state = state(game);
            if real(args, 0) == 0.0 {
                state.wap_volume = int(args, 1).clamp(0, 255) as f32;
                Ok(0.into())
            } else {
                Ok(f64::from(state.wap_volume).into())
            }
        },
        _ => |_, _| Ok(0.into()),
    };
    Some(Function::Engine(call))
}

fn looping(mode: f64) -> Option<Looping> {
    match mode {
        m if m == 0.0 => Some(Looping::Off),
        m if m == 1.0 => Some(Looping::Normal),
        m if m == 2.0 => Some(Looping::PingPong),
        _ => None,
    }
}
