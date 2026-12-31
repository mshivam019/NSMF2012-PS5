//! AAudio backend for Android (added by IWannaOpen, not part of upstream udon).
//!
//! AAudio is available from Android 8.0 (API level 26). The stream pulls samples from the [`Source`] in a
//! real-time callback. Whenever a stream stops working, a new one is opened with the same source: when the output
//! device changes (for example headphones are unplugged), when the stream can't be started, or when it stops asking
//! for samples.
//!
//! No stream is kept open while paused (while the app is in the background or the game's menu is open). A paused
//! stream can be disconnected in the background without the error callback being called, and then it can't be
//! started again. On a Pixel 7 (Android 17), after the app had been frozen in the background for a few minutes,
//! `AAudioStream_requestStart` failed with `AAUDIO_ERROR_INVALID_STATE` ("stream is disconnected") and the game
//! stayed silent. So the stream is closed when the game pauses, and a new one is opened when it continues.
//!
//! The buffer starts as small as AAudio makes it, for sounds without a delay. Each time it runs dry it gets a little
//! bigger (see [`MOST_BURSTS`]), as AAudio's documentation suggests.

use crate::{
    error::Error,
    session,
    source::{ChannelCount, SampleRate, Source},
};
use std::{
    ffi::{c_void, CString},
    os::raw::c_char,
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
        Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

#[allow(non_camel_case_types)]
type aaudio_result_t = i32;

#[repr(C)]
struct AAudioStreamBuilder {
    _private: [u8; 0],
}

#[repr(C)]
struct AAudioStream {
    _private: [u8; 0],
}

type DataCallback =
    unsafe extern "C" fn(stream: *mut AAudioStream, user_data: *mut c_void, audio_data: *mut c_void, num_frames: i32) -> i32;
type ErrorCallback = unsafe extern "C" fn(stream: *mut AAudioStream, user_data: *mut c_void, error: aaudio_result_t);

const AAUDIO_OK: aaudio_result_t = 0;
const AAUDIO_ERROR_DISCONNECTED: aaudio_result_t = -899;
const AAUDIO_DIRECTION_OUTPUT: i32 = 0;
const AAUDIO_FORMAT_PCM_I16: i32 = 1;
const AAUDIO_FORMAT_PCM_FLOAT: i32 = 2;
const AAUDIO_SHARING_MODE_SHARED: i32 = 1;
const AAUDIO_PERFORMANCE_MODE_LOW_LATENCY: i32 = 12;
const AAUDIO_STREAM_STATE_DISCONNECTED: i32 = 13;
const AAUDIO_CALLBACK_RESULT_CONTINUE: i32 = 0;
const AAUDIO_CALLBACK_RESULT_STOP: i32 = 1;

#[link(name = "aaudio")]
extern "C" {
    fn AAudio_createStreamBuilder(builder: *mut *mut AAudioStreamBuilder) -> aaudio_result_t;
    fn AAudioStreamBuilder_setDirection(builder: *mut AAudioStreamBuilder, direction: i32);
    fn AAudioStreamBuilder_setSharingMode(builder: *mut AAudioStreamBuilder, mode: i32);
    fn AAudioStreamBuilder_setPerformanceMode(builder: *mut AAudioStreamBuilder, mode: i32);
    fn AAudioStreamBuilder_setFormat(builder: *mut AAudioStreamBuilder, format: i32);
    fn AAudioStreamBuilder_setChannelCount(builder: *mut AAudioStreamBuilder, channel_count: i32);
    fn AAudioStreamBuilder_setSampleRate(builder: *mut AAudioStreamBuilder, sample_rate: i32);
    fn AAudioStreamBuilder_setDataCallback(
        builder: *mut AAudioStreamBuilder,
        callback: Option<DataCallback>,
        user_data: *mut c_void,
    );
    fn AAudioStreamBuilder_setErrorCallback(
        builder: *mut AAudioStreamBuilder,
        callback: Option<ErrorCallback>,
        user_data: *mut c_void,
    );
    fn AAudioStreamBuilder_openStream(
        builder: *mut AAudioStreamBuilder,
        stream: *mut *mut AAudioStream,
    ) -> aaudio_result_t;
    fn AAudioStreamBuilder_delete(builder: *mut AAudioStreamBuilder) -> aaudio_result_t;
    fn AAudioStream_requestStart(stream: *mut AAudioStream) -> aaudio_result_t;
    fn AAudioStream_requestStop(stream: *mut AAudioStream) -> aaudio_result_t;
    fn AAudioStream_close(stream: *mut AAudioStream) -> aaudio_result_t;
    fn AAudioStream_getState(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getChannelCount(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getFormat(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getXRunCount(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getFramesPerBurst(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_getBufferSizeInFrames(stream: *mut AAudioStream) -> i32;
    fn AAudioStream_setBufferSizeInFrames(stream: *mut AAudioStream, num_frames: i32) -> aaudio_result_t;
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(priority: i32, tag: *const c_char, text: *const c_char) -> i32;
}

const ANDROID_LOG_WARN: i32 = 5;

/// Writes a warning to the app's log (`adb logcat -s IWannaOpen`). Never call this from the data callback.
fn log_warn(text: &str) {
    if let Ok(text) = CString::new(format!("AAudio: {}", text)) {
        unsafe { __android_log_write(ANDROID_LOG_WARN, b"IWannaOpen\0".as_ptr().cast(), text.as_ptr()) };
    }
}

/// Set while the app is in the background or the game's menu is open: no stream is kept open then, and the source
/// is not advanced.
static PAUSED: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_paused(paused: bool) {
    PAUSED.store(paused, Ordering::Relaxed);
}

/// How the output has done since the program started
struct Stats {
    /// Streams opened, and how often one ran out of samples (each time is a gap in the sound)
    streams: AtomicU32,
    gaps: AtomicU32,
    /// Seconds from the first stream to the last gap
    last_gap: AtomicU32,
    /// The longest the source took to give samples, in microseconds
    longest: AtomicU32,
    /// Frames that are asked for at a time, and that are buffered
    burst: AtomicU32,
    buffer: AtomicU32,
}

static STATS: Stats = Stats {
    streams: AtomicU32::new(0),
    gaps: AtomicU32::new(0),
    last_gap: AtomicU32::new(0),
    longest: AtomicU32::new(0),
    burst: AtomicU32::new(0),
    buffer: AtomicU32::new(0),
};

/// When the first stream started
static STARTED: OnceLock<Instant> = OnceLock::new();

pub(crate) fn stats() -> String {
    let get = |value: &AtomicU32| value.load(Ordering::Relaxed);
    let since_start = STARTED.get().map_or(0, |started| started.elapsed().as_secs());
    let gaps = get(&STATS.gaps);
    let last = if gaps > 0 {
        format!(", the last {} s ago", since_start.saturating_sub(get(&STATS.last_gap).into()))
    } else {
        String::new()
    };
    format!(
        "{} gaps in {} s{}; longest wait for samples {:.1} ms; buffer {} frames, {} at a time; {} streams opened",
        gaps,
        since_start,
        last,
        f64::from(get(&STATS.longest)) / 1000.0,
        get(&STATS.buffer),
        get(&STATS.burst),
        get(&STATS.streams),
    )
}

const CHANNELS: u16 = 2;
const SAMPLE_RATE: u32 = 48000;

/// How often the playing thread checks on the stream
const POLL: Duration = Duration::from_millis(50);
/// A started stream that hasn't asked for samples for this long is treated as broken
const STALL: Duration = Duration::from_secs(1);
/// A stream that has played for this long counts as working, which ends a run of failed attempts
const WORKED: Duration = Duration::from_secs(1);
/// How many bursts (what the stream asks for at a time, some 2 ms on a Pixel 7) the buffer grows by at most
const MOST_BURSTS: i32 = 4;

pub struct Device;
pub struct OutputStream;
pub struct Session;

impl Device {
    pub fn channel_count(&self) -> ChannelCount {
        ChannelCount::new(CHANNELS).unwrap()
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
        session_wrap!(Ok(Device), Device(DeviceImpl), AAudio)
    }

    pub fn open_output_stream(&self, _device: session::Device) -> Result<session::OutputStream, Error> {
        session_wrap!(Ok(OutputStream), OutputStream(OutputStreamImpl), AAudio)
    }
}

struct CallbackData {
    source: Mutex<Box<dyn Source + Send>>,
    /// Interleaved float samples, used when the stream gives us 16-bit output.
    scratch: Mutex<Vec<f32>>,
    channels: usize,
    float_output: AtomicBool,
    /// Set by the error callback: the stream has to be replaced
    error: AtomicI32,
    ended: AtomicBool,
    /// Counts the data callbacks, to notice a stream that has stopped asking for samples
    callbacks: AtomicU32,
}

unsafe extern "C" fn data_callback(
    stream: *mut AAudioStream,
    user_data: *mut c_void,
    audio_data: *mut c_void,
    num_frames: i32,
) -> i32 {
    let started = Instant::now();
    let result = give_samples(stream, user_data, audio_data, num_frames);
    let time = started.elapsed().as_micros().min(u32::MAX.into()) as u32;
    STATS.longest.fetch_max(time, Ordering::Relaxed);
    result
}

unsafe fn give_samples(
    _stream: *mut AAudioStream,
    user_data: *mut c_void,
    audio_data: *mut c_void,
    num_frames: i32,
) -> i32 {
    let data = &*(user_data as *const CallbackData);
    data.callbacks.fetch_add(1, Ordering::Relaxed);
    let len = num_frames.max(0) as usize * data.channels;
    let paused = PAUSED.load(Ordering::Relaxed);
    if data.float_output.load(Ordering::Relaxed) {
        let out = std::slice::from_raw_parts_mut(audio_data as *mut f32, len);
        if paused {
            out.fill(0.0);
            return AAUDIO_CALLBACK_RESULT_CONTINUE
        }
        let written = match data.source.lock() {
            Ok(mut source) => source.write_samples(out),
            Err(_) => 0,
        };
        if written < len {
            out[written..].fill(0.0);
            data.ended.store(true, Ordering::Relaxed);
            return AAUDIO_CALLBACK_RESULT_STOP
        }
    } else {
        let out = std::slice::from_raw_parts_mut(audio_data as *mut i16, len);
        if paused {
            out.fill(0);
            return AAUDIO_CALLBACK_RESULT_CONTINUE
        }
        let mut scratch = match data.scratch.lock() {
            Ok(s) => s,
            Err(_) => return AAUDIO_CALLBACK_RESULT_STOP,
        };
        scratch.resize(len, 0.0);
        let written = match data.source.lock() {
            Ok(mut source) => source.write_samples(&mut scratch[..]),
            Err(_) => 0,
        };
        for (o, s) in out.iter_mut().zip(scratch.iter().take(written)) {
            *o = (s.max(-1.0).min(1.0) * 32767.0) as i16;
        }
        if written < len {
            out[written..].fill(0);
            data.ended.store(true, Ordering::Relaxed);
            return AAUDIO_CALLBACK_RESULT_STOP
        }
    }
    AAUDIO_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn error_callback(_stream: *mut AAudioStream, user_data: *mut c_void, error: aaudio_result_t) {
    // The stream must not be closed from this callback. Let the playing thread replace it.
    let data = &*(user_data as *const CallbackData);
    data.error.store(if error == AAUDIO_OK { AAUDIO_ERROR_DISCONNECTED } else { error }, Ordering::Relaxed);
}

/// Why a stream couldn't be opened
enum OpenError {
    /// AAudio can't be used at all
    Unavailable,
    /// There's no usable output now (e.g. while devices are switching), but there may be later
    Failed(String),
}

unsafe fn open_stream(data: &CallbackData) -> Result<*mut AAudioStream, OpenError> {
    let mut builder = std::ptr::null_mut();
    if AAudio_createStreamBuilder(&mut builder) != AAUDIO_OK || builder.is_null() {
        return Err(OpenError::Unavailable)
    }
    AAudioStreamBuilder_setDirection(builder, AAUDIO_DIRECTION_OUTPUT);
    AAudioStreamBuilder_setSharingMode(builder, AAUDIO_SHARING_MODE_SHARED);
    AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
    AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_FLOAT);
    AAudioStreamBuilder_setChannelCount(builder, i32::from(CHANNELS));
    AAudioStreamBuilder_setSampleRate(builder, SAMPLE_RATE as i32);
    let user_data = data as *const CallbackData as *mut c_void;
    AAudioStreamBuilder_setDataCallback(builder, Some(data_callback), user_data);
    AAudioStreamBuilder_setErrorCallback(builder, Some(error_callback), user_data);
    let mut stream = std::ptr::null_mut();
    let result = AAudioStreamBuilder_openStream(builder, &mut stream);
    AAudioStreamBuilder_delete(builder);
    if result != AAUDIO_OK || stream.is_null() {
        return Err(OpenError::Failed(format!("couldn't open a stream (error {})", result)))
    }
    let channels = AAudioStream_getChannelCount(stream);
    if channels != i32::from(CHANNELS) {
        AAudioStream_close(stream);
        return Err(OpenError::Failed(format!("the stream has {} channels", channels)))
    }
    match AAudioStream_getFormat(stream) {
        AAUDIO_FORMAT_PCM_FLOAT => data.float_output.store(true, Ordering::Relaxed),
        AAUDIO_FORMAT_PCM_I16 => data.float_output.store(false, Ordering::Relaxed),
        format => {
            AAudioStream_close(stream);
            return Err(OpenError::Failed(format!("the stream has sample format {}", format)))
        },
    }
    Ok(stream)
}

/// Stops and closes a stream. Stopping it first and waiting a little gives a running data callback time to return
/// (Oboe does the same: closing a stream while its callback was running crashed some versions of Android).
unsafe fn close_stream(stream: *mut AAudioStream) {
    AAudioStream_requestStop(stream);
    thread::sleep(Duration::from_millis(10));
    AAudioStream_close(stream);
}

/// Why a stream was closed
enum End {
    /// The source has no more samples
    Ended,
    /// The game paused
    Paused,
    /// The stream stopped working, for the reason given
    Lost(String),
}

/// Starts the stream and watches it until it has to be closed. Once it has played for [`WORKED`], `failures` (the
/// failed attempts in a row before it) goes back to 0.
unsafe fn run(stream: *mut AAudioStream, data: &CallbackData, failures: &mut u32) -> End {
    let result = AAudioStream_requestStart(stream);
    if result != AAUDIO_OK {
        return End::Lost(format!("couldn't start the stream (error {})", result))
    }
    let started = Instant::now();
    let mut callbacks = data.callbacks.load(Ordering::Relaxed);
    let mut last_callback = started;
    let burst = AAudioStream_getFramesPerBurst(stream);
    let mut buffer = AAudioStream_getBufferSizeInFrames(stream);
    let (first_buffer, mut gaps) = (buffer, 0);
    let first = STARTED.get_or_init(|| started);
    STATS.streams.fetch_add(1, Ordering::Relaxed);
    STATS.burst.store(burst.max(0) as u32, Ordering::Relaxed);
    STATS.buffer.store(buffer.max(0) as u32, Ordering::Relaxed);
    loop {
        thread::sleep(POLL);
        let count = AAudioStream_getXRunCount(stream);
        if count > gaps {
            STATS.gaps.fetch_add((count - gaps) as u32, Ordering::Relaxed);
            STATS.last_gap.store(first.elapsed().as_secs().min(u32::MAX.into()) as u32, Ordering::Relaxed);
            gaps = count;
            if burst > 0 && buffer > 0 && buffer < first_buffer + burst * MOST_BURSTS {
                // Gives the size it really is then, or an error, which leaves it as it was
                let bigger = AAudioStream_setBufferSizeInFrames(stream, buffer + burst);
                if bigger > 0 {
                    buffer = bigger;
                    STATS.buffer.store(buffer as u32, Ordering::Relaxed);
                }
            }
        }
        if data.ended.load(Ordering::Relaxed) {
            return End::Ended
        }
        if PAUSED.load(Ordering::Relaxed) {
            return End::Paused
        }
        let error = data.error.load(Ordering::Relaxed);
        if error != AAUDIO_OK {
            return End::Lost(format!("the stream was disconnected (error {})", error))
        }
        if AAudioStream_getState(stream) == AAUDIO_STREAM_STATE_DISCONNECTED {
            return End::Lost("the stream was disconnected".into())
        }
        let now = Instant::now();
        let count = data.callbacks.load(Ordering::Relaxed);
        if count != callbacks {
            callbacks = count;
            last_callback = now;
            if *failures > 0 && now.duration_since(started) >= WORKED {
                log_warn(&format!("playing again after {} failed attempts", failures));
                *failures = 0;
            }
        } else if now.duration_since(last_callback) >= STALL {
            return End::Lost("the stream stopped asking for samples".into())
        }
    }
}

impl OutputStream {
    /// Plays the source until it ends. This blocks the calling thread, like the other backends.
    pub fn play(&self, source: impl Source + Send + 'static) -> Result<(), Error> {
        let data = Box::new(CallbackData {
            source: Mutex::new(Box::new(source)),
            scratch: Mutex::new(Vec::new()),
            channels: usize::from(CHANNELS),
            float_output: AtomicBool::new(true),
            error: AtomicI32::new(AAUDIO_OK),
            ended: AtomicBool::new(false),
            callbacks: AtomicU32::new(0),
        });
        // Attempts in a row that didn't give a working stream. As there may be no usable output for a while, they
        // are spaced out more and more, and only some of them are logged.
        let mut failures = 0u32;
        loop {
            // No stream is kept open while paused (see the top of this file)
            while PAUSED.load(Ordering::Relaxed) {
                thread::sleep(POLL);
            }
            if failures > 0 {
                thread::sleep(if failures < 10 { Duration::from_millis(200) } else { Duration::from_secs(1) });
                if PAUSED.load(Ordering::Relaxed) {
                    continue
                }
            }
            data.error.store(AAUDIO_OK, Ordering::Relaxed);
            let end = match unsafe { open_stream(&data) } {
                Ok(stream) => unsafe {
                    let end = run(stream, &data, &mut failures);
                    close_stream(stream);
                    end
                },
                Err(OpenError::Unavailable) => {
                    log_warn("not available");
                    return Err(Error::ApiNotAvailable)
                },
                Err(OpenError::Failed(why)) => End::Lost(why),
            };
            match end {
                End::Ended => return Ok(()),
                End::Paused => (),
                End::Lost(why) => {
                    failures += 1;
                    if failures.is_power_of_two() {
                        log_warn(&format!("{} (failed attempts in a row: {})", why, failures));
                    }
                },
            }
        }
    }
}
