//! Android backend (added by IWannaOpen, not part of upstream ramen).
//!
//! On Android the app's Java side owns the real window (a `SurfaceView`), so there is nothing to create here.
//! Instead, the host glue code forwards the native surface, its size and the input to this module:
//!
//! - [`set_window`] when the surface is created, changed or destroyed,
//! - [`push_event`] for keys and other events,
//! - [`set_paused`] when the app goes to the background or comes back.
//!
//! A ramen [`Window`](crate::window::Window) on Android just drains the queued events. The renderer reads
//! [`surface`] to find the `ANativeWindow` to draw into, and reports back with [`renderer_switched`] once it has
//! let go of an old one, so the host can release it.

use crate::{error::Error, event::Event, window};
use std::{
    collections::VecDeque,
    ffi::c_void,
    sync::{Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// The native surface as seen by both the UI thread and the game thread.
pub struct SurfaceState {
    /// The current `ANativeWindow*`, or null while there is no surface. The host owns one reference to it.
    pub window: *mut c_void,
    /// Size of the surface in pixels.
    pub size: (u16, u16),
    /// Incremented every time `window` changes.
    pub generation: u64,
    /// The `generation` the renderer has switched to. Anything older is no longer used by the renderer.
    pub renderer_generation: u64,
    /// Whether a renderer is attached at all. If not, nobody needs to be waited for.
    pub renderer_attached: bool,
    /// True while the app is in the background, during which the game should not advance.
    pub paused: bool,
}

// The raw pointer is only an opaque handle, protected by the mutex.
unsafe impl Send for SurfaceState {}

static SURFACE: Mutex<SurfaceState> = Mutex::new(SurfaceState {
    window: std::ptr::null_mut(),
    size: (0, 0),
    generation: 0,
    renderer_generation: 0,
    renderer_attached: false,
    paused: false,
});
static SURFACE_CHANGED: Condvar = Condvar::new();
static EVENTS: Mutex<VecDeque<Event>> = Mutex::new(VecDeque::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Locks and returns the shared surface state.
pub fn surface() -> MutexGuard<'static, SurfaceState> {
    lock(&SURFACE)
}

/// Waits until the surface state changes (or `timeout` passes), then returns the guard again.
pub fn wait_surface_change(
    guard: MutexGuard<'static, SurfaceState>,
    timeout: Option<Duration>,
) -> MutexGuard<'static, SurfaceState> {
    match timeout {
        Some(t) => SURFACE_CHANGED.wait_timeout(guard, t).map(|(g, _)| g).unwrap_or_else(|e| e.into_inner().0),
        None => SURFACE_CHANGED.wait(guard).unwrap_or_else(|e| e.into_inner()),
    }
}

/// Host side: sets the current `ANativeWindow*` (already acquired by the caller) and its size, or null when the
/// surface is gone. Returns the previous window, which the caller should release once the renderer no longer uses
/// it (see [`wait_renderer`]). If the window did not change, only the size is updated and null is returned.
pub fn set_window(window: *mut c_void, size: (u16, u16)) -> (*mut c_void, u64) {
    let mut s = surface();
    let old_size = s.size;
    s.size = size;
    let result = if s.window == window {
        (std::ptr::null_mut(), s.generation)
    } else {
        let old = s.window;
        s.window = window;
        s.generation += 1;
        (old, s.generation)
    };
    SURFACE_CHANGED.notify_all();
    drop(s);
    if !window.is_null() && old_size != size {
        push_event(Event::Resize(size));
    }
    result
}

/// Host side: waits (up to `timeout`) until the renderer has switched to `generation`, i.e. stopped using any older
/// window. Returns immediately if no renderer is attached.
pub fn wait_renderer(generation: u64, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    let mut s = surface();
    loop {
        if !s.renderer_attached || s.renderer_generation >= generation {
            return true
        }
        let now = Instant::now();
        if now >= deadline {
            return false
        }
        s = wait_surface_change(s, Some(deadline - now));
    }
}

/// Renderer side: reports that the renderer now uses `generation` (and has released anything older).
pub fn renderer_switched(state: &mut SurfaceState, generation: u64) {
    state.renderer_generation = generation;
    SURFACE_CHANGED.notify_all();
}

/// Renderer side: marks whether a renderer is attached to the surface.
pub fn set_renderer_attached(state: &mut SurfaceState, attached: bool) {
    state.renderer_attached = attached;
    SURFACE_CHANGED.notify_all();
}

/// Host side: pauses or resumes the game (e.g. when the app goes to the background).
pub fn set_paused(paused: bool) {
    let mut s = surface();
    s.paused = paused;
    SURFACE_CHANGED.notify_all();
    drop(s);
    push_event(Event::Focus(!paused));
}

/// Wakes the game thread if it's waiting for the surface to change (e.g. while paused), so it can look at something
/// else that changed, such as the picture's zoom.
pub fn wake() {
    let _s = surface();
    SURFACE_CHANGED.notify_all();
}

/// Host side: queues an event for the window, e.g. a key press.
pub fn push_event(event: Event) {
    lock(&EVENTS).push_back(event);
}

pub(crate) struct Connection;

impl Connection {
    pub(crate) fn new() -> Result<Self, Error> {
        Ok(Connection)
    }
}

pub(crate) struct Window {
    events: Vec<Event>,
}

impl Window {
    pub(crate) fn new(_builder: window::Builder) -> Result<Self, Error> {
        // The "window" always has the size of the surface. Report it straight away so the game knows.
        let size = surface().size;
        if size.0 > 0 && size.1 > 0 {
            push_event(Event::Resize(size));
        }
        Ok(Window { events: Vec::new() })
    }

    pub(crate) fn events(&self) -> &[Event] {
        &self.events
    }

    pub(crate) fn poll_events(&mut self) {
        self.events.clear();
        self.events.extend(lock(&EVENTS).drain(..));
    }

    pub(crate) fn set_borderless(&self, _borderless: bool) {}

    pub(crate) fn set_maximised(&self, _maximised: bool) {}

    pub(crate) fn set_position(&self, _position: (i16, i16)) {}

    pub(crate) fn set_resizable(&self, _resizable: bool) {}

    /// The surface can't be resized by the game, so answer with the real size instead.
    pub(crate) fn set_size(&self, _size: (u16, u16)) {
        let size = surface().size;
        if size.0 > 0 && size.1 > 0 {
            push_event(Event::Resize(size));
        }
    }

    pub(crate) fn set_title(&self, _title: &str) {}

    pub(crate) fn set_visible(&self, _visible: bool) {}
}
