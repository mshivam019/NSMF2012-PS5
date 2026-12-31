//! SDL2 backend, for Linux and the PS5 (not part of upstream ramen).
//!
//! The bindings are only what's used here. SDL2 is linked by gm8emulator's build script, or on the PS5 by what makes
//! the title. There, the window always is as large as the screen, and controllers are the only input. The game doesn't
//! know controllers, so they press keys: see [`PAD_ACTIONS`].
//!
//! Everything has to be used from the main thread.

use crate::{
    error::Error,
    event::Event,
    input::{Key, MouseButton},
    util::sync::mutex_lock,
    window::{self, Cursor},
};
use std::{
    cell::{Cell, RefCell},
    ffi::{c_int, c_void, CStr, CString},
    ptr,
};

mod ffi {
    #![allow(non_camel_case_types, non_snake_case)]
    use std::ffi::{c_char, c_int, c_void};

    pub(super) enum SDL_Window {}
    pub(super) enum SDL_Cursor {}
    pub(super) enum SDL_GameController {}
    pub(super) enum SDL_Joystick {}

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_Keysym {
        pub(super) scancode: c_int,
        pub(super) sym: c_int,
        pub(super) modifiers: u16,
        pub(super) unused: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_KeyboardEvent {
        pub(super) header: [u32; 3],
        pub(super) state: u8,
        pub(super) repeat: u8,
        pub(super) padding: [u8; 2],
        pub(super) keysym: SDL_Keysym,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_WindowEvent {
        pub(super) header: [u32; 3],
        pub(super) event: u8,
        pub(super) padding: [u8; 3],
        pub(super) data1: i32,
        pub(super) data2: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_MouseMotionEvent {
        pub(super) header: [u32; 5],
        pub(super) x: i32,
        pub(super) y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_MouseButtonEvent {
        pub(super) header: [u32; 4],
        pub(super) button: u8,
        pub(super) state: u8,
        pub(super) clicks: u8,
        pub(super) padding: u8,
        pub(super) x: i32,
        pub(super) y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_MouseWheelEvent {
        pub(super) header: [u32; 4],
        pub(super) x: i32,
        pub(super) y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_TextInputEvent {
        pub(super) header: [u32; 3],
        pub(super) text: [c_char; 32],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_ControllerAxisEvent {
        pub(super) header: [u32; 2],
        pub(super) which: i32,
        pub(super) axis: u8,
        pub(super) padding: [u8; 3],
        pub(super) value: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_ControllerButtonEvent {
        pub(super) header: [u32; 2],
        pub(super) which: i32,
        pub(super) button: u8,
        pub(super) state: u8,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SDL_ControllerDeviceEvent {
        pub(super) header: [u32; 2],
        pub(super) which: i32,
    }

    #[repr(C)]
    pub(super) union SDL_Event {
        pub(super) kind: u32,
        pub(super) key: SDL_KeyboardEvent,
        pub(super) window: SDL_WindowEvent,
        pub(super) motion: SDL_MouseMotionEvent,
        pub(super) button: SDL_MouseButtonEvent,
        pub(super) wheel: SDL_MouseWheelEvent,
        pub(super) text: SDL_TextInputEvent,
        pub(super) axis: SDL_ControllerAxisEvent,
        pub(super) pad_button: SDL_ControllerButtonEvent,
        pub(super) device: SDL_ControllerDeviceEvent,
        pub(super) size: [u64; 7],
    }

    #[repr(C)]
    pub(super) struct SDL_DisplayMode {
        pub(super) format: u32,
        pub(super) w: c_int,
        pub(super) h: c_int,
        pub(super) refresh_rate: c_int,
        pub(super) driverdata: *mut c_void,
    }

    pub(super) const SDL_INIT_VIDEO: u32 = 0x20;
    pub(super) const SDL_INIT_GAMECONTROLLER: u32 = 0x2000;

    pub(super) const SDL_WINDOW_OPENGL: u32 = 0x2;
    pub(super) const SDL_WINDOW_HIDDEN: u32 = 0x8;
    pub(super) const SDL_WINDOW_BORDERLESS: u32 = 0x10;
    pub(super) const SDL_WINDOW_RESIZABLE: u32 = 0x20;
    pub(super) const SDL_WINDOW_FULLSCREEN_DESKTOP: u32 = 0x1001;
    pub(super) const SDL_WINDOW_ALLOW_HIGHDPI: u32 = 0x2000;
    pub(super) const SDL_WINDOWPOS_CENTERED: c_int = 0x2FFF0000;

    pub(super) const SDL_GL_RED_SIZE: c_int = 0;
    pub(super) const SDL_GL_GREEN_SIZE: c_int = 1;
    pub(super) const SDL_GL_BLUE_SIZE: c_int = 2;
    pub(super) const SDL_GL_ALPHA_SIZE: c_int = 3;
    pub(super) const SDL_GL_DOUBLEBUFFER: c_int = 5;
    pub(super) const SDL_GL_CONTEXT_MAJOR_VERSION: c_int = 17;
    pub(super) const SDL_GL_CONTEXT_MINOR_VERSION: c_int = 18;
    pub(super) const SDL_GL_CONTEXT_PROFILE_MASK: c_int = 21;
    pub(super) const SDL_GL_CONTEXT_PROFILE_CORE: c_int = 1;

    pub(super) const SDL_QUIT: u32 = 0x100;
    pub(super) const SDL_WINDOWEVENT: u32 = 0x200;
    pub(super) const SDL_KEYDOWN: u32 = 0x300;
    pub(super) const SDL_KEYUP: u32 = 0x301;
    pub(super) const SDL_TEXTINPUT: u32 = 0x303;
    pub(super) const SDL_MOUSEMOTION: u32 = 0x400;
    pub(super) const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
    pub(super) const SDL_MOUSEBUTTONUP: u32 = 0x402;
    pub(super) const SDL_MOUSEWHEEL: u32 = 0x403;
    pub(super) const SDL_CONTROLLERAXISMOTION: u32 = 0x650;
    pub(super) const SDL_CONTROLLERBUTTONDOWN: u32 = 0x651;
    pub(super) const SDL_CONTROLLERBUTTONUP: u32 = 0x652;
    pub(super) const SDL_CONTROLLERDEVICEADDED: u32 = 0x653;
    pub(super) const SDL_CONTROLLERDEVICEREMOVED: u32 = 0x654;

    pub(super) const SDL_WINDOWEVENT_SIZE_CHANGED: u8 = 6;
    pub(super) const SDL_WINDOWEVENT_MAXIMIZED: u8 = 8;
    pub(super) const SDL_WINDOWEVENT_RESTORED: u8 = 9;
    pub(super) const SDL_WINDOWEVENT_FOCUS_GAINED: u8 = 12;
    pub(super) const SDL_WINDOWEVENT_FOCUS_LOST: u8 = 13;
    pub(super) const SDL_WINDOWEVENT_CLOSE: u8 = 14;

    extern "C" {
        pub(super) fn SDL_SetMainReady();
        pub(super) fn SDL_InitSubSystem(flags: u32) -> c_int;
        pub(super) fn SDL_QuitSubSystem(flags: u32);
        pub(super) fn SDL_GetError() -> *const c_char;
        pub(super) fn SDL_PollEvent(event: *mut SDL_Event) -> c_int;

        pub(super) fn SDL_CreateWindow(title: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, flags: u32)
            -> *mut SDL_Window;
        pub(super) fn SDL_DestroyWindow(window: *mut SDL_Window);
        pub(super) fn SDL_ShowWindow(window: *mut SDL_Window);
        pub(super) fn SDL_HideWindow(window: *mut SDL_Window);
        pub(super) fn SDL_MaximizeWindow(window: *mut SDL_Window);
        pub(super) fn SDL_RestoreWindow(window: *mut SDL_Window);
        pub(super) fn SDL_SetWindowTitle(window: *mut SDL_Window, title: *const c_char);
        pub(super) fn SDL_SetWindowSize(window: *mut SDL_Window, w: c_int, h: c_int);
        pub(super) fn SDL_GetWindowSize(window: *mut SDL_Window, w: *mut c_int, h: *mut c_int);
        pub(super) fn SDL_SetWindowBordered(window: *mut SDL_Window, bordered: c_int);
        pub(super) fn SDL_SetWindowResizable(window: *mut SDL_Window, resizable: c_int);
        pub(super) fn SDL_SetWindowFullscreen(window: *mut SDL_Window, flags: u32) -> c_int;
        pub(super) fn SDL_GetWindowDisplayIndex(window: *mut SDL_Window) -> c_int;
        pub(super) fn SDL_GetDesktopDisplayMode(display: c_int, mode: *mut SDL_DisplayMode) -> c_int;

        pub(super) fn SDL_CreateSystemCursor(id: c_int) -> *mut SDL_Cursor;
        pub(super) fn SDL_FreeCursor(cursor: *mut SDL_Cursor);
        pub(super) fn SDL_SetCursor(cursor: *mut SDL_Cursor);
        pub(super) fn SDL_ShowCursor(toggle: c_int) -> c_int;

        pub(super) fn SDL_GL_SetAttribute(attribute: c_int, value: c_int) -> c_int;
        pub(super) fn SDL_GL_GetDrawableSize(window: *mut SDL_Window, w: *mut c_int, h: *mut c_int);

        pub(super) fn SDL_GameControllerOpen(index: c_int) -> *mut SDL_GameController;
        pub(super) fn SDL_GameControllerClose(controller: *mut SDL_GameController);
        pub(super) fn SDL_GameControllerGetJoystick(controller: *mut SDL_GameController) -> *mut SDL_Joystick;
        pub(super) fn SDL_JoystickInstanceID(joystick: *mut SDL_Joystick) -> i32;
    }
}
use ffi::*;

fn error(what: &str) -> String {
    format!("{}: {}", what, unsafe { CStr::from_ptr(SDL_GetError()) }.to_string_lossy())
}

fn key_from_scancode(scancode: c_int) -> Option<Key> {
    use Key::*;
    #[rustfmt::skip]
    const FROM_A: [Key; 79] = [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
        Alpha1, Alpha2, Alpha3, Alpha4, Alpha5, Alpha6, Alpha7, Alpha8, Alpha9, Alpha0,
        Return, Escape, Backspace, Tab, Space, Minus, Equals, BracketLeft, BracketRight, Backslash, Backslash,
        Semicolon, Apostrophe, Grave, Comma, Period, Slash, CapsLock,
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
        PrintScreen, ScrollLock, Pause, Insert, Home, PageUp, Delete, End, PageDown,
        RightArrow, LeftArrow, DownArrow, UpArrow,
    ];
    #[rustfmt::skip]
    const FROM_NUM_LOCK: [Key; 17] = [
        NumLock, KeypadDivide, KeypadMultiply, KeypadSubtract, KeypadAdd, Return,
        Keypad1, Keypad2, Keypad3, Keypad4, Keypad5, Keypad6, Keypad7, Keypad8, Keypad9, Keypad0, KeypadDecimal,
    ];
    const FROM_F13: [Key; 12] = [F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24];
    const MODIFIERS: [Key; 8] =
        [LeftControl, LeftShift, LeftAlt, LeftSuper, RightControl, RightShift, RightAlt, RightSuper];
    let (keys, first): (&[Key], _) = match scancode {
        4..=82 => (&FROM_A, 4),
        83..=99 => (&FROM_NUM_LOCK, 83),
        101 => (&[Applications], 101),
        104..=115 => (&FROM_F13, 104),
        224..=231 => (&MODIFIERS, 224),
        _ => return None,
    };
    Some(keys[(scancode - first) as usize])
}

/// Something on a controller which can be held down
#[derive(Clone, Copy, Debug, PartialEq)]
enum PadInput {
    /// An `SDL_GameControllerButton`
    Button(u8),
    /// An `SDL_GameControllerAxis`, pushed towards the negative (-1) or the positive end (1)
    Axis(u8, i8),
}

/// What a controller does instead, as the game doesn't know controllers
#[derive(Clone, Copy, Debug, PartialEq)]
enum PadAction {
    Key(Key),
    Click,
    /// Puts the mouse this far right of the middle of the window, in thousandths of its height
    Point(i16),
}

/// Controller to keyboard. The game reads these keys:
/// - in levels and on the map: the arrow keys, Z to jump and X to run and fire in the original game, but S and A in the
///   fixed edition. The other edition doesn't use them, so both are pressed.
/// - in the title menu: up, down and either Enter, Shift or Control. Not Z, so Cross is Shift too.
/// - in the choice of the language: only the position of the mouse over one of the flags, and Enter or a click
/// - to talk to somebody, to choose a map and to change keys: Enter
/// - on the map: Tab looks around, 1 opens the items and 2 the choice of the map
/// - in the choice of the saved game: Delete, which has to be held
///
/// Keys are pressed in the given order. The last one is what the game gets when it asks for any key.
#[rustfmt::skip]
const PAD_ACTIONS: &[(PadInput, &[PadAction])] = {
    use {PadAction::*, PadInput::*};
    const LEFT: &[PadAction] = &[Point(-167), Key(self::Key::LeftArrow)];
    const RIGHT: &[PadAction] = &[Point(167), Key(self::Key::RightArrow)];
    const UP: &[PadAction] = &[Key(self::Key::UpArrow)];
    const DOWN: &[PadAction] = &[Key(self::Key::DownArrow)];
    const FIRE: &[PadAction] = &[Key(self::Key::X), Key(self::Key::A)];
    const ESCAPE: &[PadAction] = &[Key(self::Key::Escape)];
    &[
        (Button(13), LEFT),
        (Button(14), RIGHT),
        (Button(11), UP),
        (Button(12), DOWN),
        (Axis(0, -1), LEFT),
        (Axis(0, 1), RIGHT),
        (Axis(1, -1), UP),
        (Axis(1, 1), DOWN),
        (Button(0), &[Click, Key(self::Key::LeftShift), Key(self::Key::Z), Key(self::Key::S)]), // Cross
        (Button(1), FIRE),                                   // Circle
        (Button(2), FIRE),                                   // Square
        (Button(3), &[Key(self::Key::Tab)]),                                 // Triangle
        (Button(9), &[Key(self::Key::Alpha1)]),                              // L1
        (Button(10), &[Key(self::Key::Alpha2)]),                             // R1
        (Button(8), &[Key(self::Key::Delete)]),                              // R3
        (Button(6), &[Key(self::Key::Return)]),                              // Options
        (Button(4), ESCAPE),                                                 // Create
        (Button(20), ESCAPE),                                                // Touchpad
    ]
};

/// How far a stick has to be pushed, and to where it has to go back
const STICK_ON: i32 = 16000;
const STICK_OFF: i32 = 12000;

#[derive(Default)]
struct Pads {
    /// Which of `PAD_ACTIONS` are held on each controller, by its instance ID
    held: Vec<(i32, u32)>,
    window_size: (u16, u16),
}

impl Pads {
    fn button(&mut self, pad: i32, button: u8, down: bool, events: &mut Vec<Event>) {
        self.set(pad, PadInput::Button(button), down, events);
    }

    fn axis(&mut self, pad: i32, axis: u8, value: i16, events: &mut Vec<Event>) {
        for side in [-1, 1] {
            let input = PadInput::Axis(axis, side);
            let pushed = i32::from(value) * i32::from(side);
            let threshold = if self.is_held(pad, input) { STICK_OFF } else { STICK_ON };
            self.set(pad, input, pushed > threshold, events);
        }
    }

    fn remove(&mut self, pad: i32, events: &mut Vec<Event>) {
        let before = self.all_held();
        self.held.retain(|(other, _)| *other != pad);
        self.report(before, events);
    }

    fn all_held(&self) -> u32 {
        self.held.iter().fold(0, |all, (_, held)| all | held)
    }

    fn is_held(&self, pad: i32, input: PadInput) -> bool {
        let held = self.held.iter().find(|(other, _)| *other == pad).map_or(0, |(_, held)| *held);
        PAD_ACTIONS.iter().position(|(other, _)| *other == input).map_or(false, |index| held & 1 << index != 0)
    }

    fn set(&mut self, pad: i32, input: PadInput, down: bool, events: &mut Vec<Event>) {
        let Some(index) = PAD_ACTIONS.iter().position(|(other, _)| *other == input) else { return };
        let before = self.all_held();
        let entry = match self.held.iter().position(|(other, _)| *other == pad) {
            Some(entry) => entry,
            None => {
                self.held.push((pad, 0));
                self.held.len() - 1
            },
        };
        let held = &mut self.held[entry].1;
        if down {
            *held |= 1 << index;
        } else {
            *held &= !(1 << index);
        }
        self.report(before, events);
    }

    /// Reports what has changed. A key which is held in two ways is only released with the last one.
    fn report(&self, before: u32, events: &mut Vec<Event>) {
        let after = self.all_held();
        let first = events.len();
        let does = |held: u32, action| {
            PAD_ACTIONS.iter().enumerate().any(|(i, (_, actions))| held & 1 << i != 0 && actions.contains(action))
        };
        for (i, (_, actions)) in PAD_ACTIONS.iter().enumerate() {
            if (before ^ after) & 1 << i == 0 {
                continue
            }
            for action in *actions {
                let down = does(after, action);
                if does(before, action) == down {
                    continue
                }
                let event = match (*action, down) {
                    (PadAction::Key(key), true) => Event::KeyboardDown(key),
                    (PadAction::Key(key), false) => Event::KeyboardUp(key),
                    (PadAction::Click, true) => Event::MouseDown(MouseButton::Left),
                    (PadAction::Click, false) => Event::MouseUp(MouseButton::Left),
                    (PadAction::Point(right), true) => {
                        let (width, height) = (i32::from(self.window_size.0), i32::from(self.window_size.1));
                        let x = width / 2 + i32::from(right) * height / 1000;
                        Event::MouseMove((x.max(0) as u16, (height / 2) as u16))
                    },
                    (PadAction::Point(..), false) => continue,
                };
                if !events[first..].contains(&event) {
                    events.push(event);
                }
            }
        }
    }
}

pub(crate) struct Connection;

impl Connection {
    pub(crate) fn new() -> Result<Self, Error> {
        unsafe {
            SDL_SetMainReady();
            if SDL_InitSubSystem(SDL_INIT_VIDEO) != 0 {
                return Err(Error::Text(error("could not start SDL's video").into()))
            }
            // The game can be played without
            if SDL_InitSubSystem(SDL_INIT_GAMECONTROLLER) != 0 {
                eprintln!("{}", error("could not start SDL's controllers"));
            }
        }
        Ok(Connection)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        unsafe { SDL_QuitSubSystem(SDL_INIT_VIDEO | SDL_INIT_GAMECONTROLLER) }
    }
}

/// The PS5 has one window, which has to be as large as the screen.
const ONLY_FULLSCREEN: bool = cfg!(target_os = "freebsd");

pub(crate) struct Window {
    window: *mut SDL_Window,
    cursor: Cell<*mut SDL_Cursor>,
    title: RefCell<String>,
    fullscreen: Cell<bool>,
    /// Whether the size has to be reported again
    size_changed: Cell<bool>,
    events: Vec<Event>,
    controllers: Vec<(i32, *mut SDL_GameController)>,
    pads: Pads,
    /// Keeps SDL running
    _connection: Option<crate::connection::Connection>,
}

// As this is what the other backends promise. See the top of this file.
unsafe impl Send for Window {}
unsafe impl Sync for Window {}

impl Window {
    pub(crate) fn new(builder: window::Builder) -> Result<Self, Error> {
        let title = CString::new(builder.title.replace('\0', "")).unwrap_or_default();
        let (mut width, mut height) = (c_int::from(builder.size.0), c_int::from(builder.size.1));
        let mut flags = SDL_WINDOW_OPENGL;
        if ONLY_FULLSCREEN {
            if let Some(mode) = desktop_mode(0) {
                (width, height) = (mode.w, mode.h);
            }
        } else {
            flags |= SDL_WINDOW_ALLOW_HIGHDPI;
            for (wanted, flag) in [
                (!builder.style.visible, SDL_WINDOW_HIDDEN),
                (builder.style.resizable, SDL_WINDOW_RESIZABLE),
                (builder.style.borderless, SDL_WINDOW_BORDERLESS),
            ] {
                if wanted {
                    flags |= flag;
                }
            }
        }
        let window = {
            let _connection = mutex_lock(&builder.connection.0);
            let attributes = [
                (SDL_GL_RED_SIZE, 8),
                (SDL_GL_GREEN_SIZE, 8),
                (SDL_GL_BLUE_SIZE, 8),
                // On a desktop, the window would be see-through
                (SDL_GL_ALPHA_SIZE, if ONLY_FULLSCREEN { 8 } else { 0 }),
                (SDL_GL_DOUBLEBUFFER, 1),
                (SDL_GL_CONTEXT_MAJOR_VERSION, 3),
                (SDL_GL_CONTEXT_MINOR_VERSION, 3),
                (SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE),
            ];
            unsafe {
                for (attribute, value) in attributes {
                    let _ = SDL_GL_SetAttribute(attribute, value);
                }
                let middle = SDL_WINDOWPOS_CENTERED;
                SDL_CreateWindow(title.as_ptr(), middle, middle, width, height, flags)
            }
        };
        if window.is_null() {
            return Err(Error::Text(error("could not create a window").into()))
        }
        let mut result = Self::with(window, Pads::default());
        result._connection = Some(builder.connection);
        result.title = RefCell::new(builder.title.into_owned());
        result.set_cursor(builder.cursor);
        Ok(result)
    }

    fn with(window: *mut SDL_Window, pads: Pads) -> Self {
        Self {
            window,
            cursor: Cell::new(ptr::null_mut()),
            title: RefCell::default(),
            fullscreen: Cell::new(false),
            size_changed: Cell::new(true),
            events: Vec::new(),
            controllers: Vec::new(),
            pads,
            _connection: None,
        }
    }

    pub(crate) fn sdl_window(&self) -> *mut c_void {
        self.window.cast()
    }

    pub(crate) fn events(&self) -> &[Event] {
        &self.events
    }

    pub(crate) fn poll_events(&mut self) {
        self.events.clear();
        let mut event = SDL_Event { size: [0; 7] };
        unsafe {
            while SDL_PollEvent(&mut event) != 0 {
                self.translate(&event);
            }
        }
        if self.size_changed.take() {
            self.pads.window_size = self.drawable_size();
            self.events.push(Event::Resize(self.pads.window_size));
        }
    }

    pub(crate) fn set_borderless(&self, borderless: bool) {
        unsafe { SDL_SetWindowBordered(self.window, (!borderless).into()) }
    }

    pub(crate) fn set_cursor(&self, cursor: Cursor) {
        let id = match cursor {
            Cursor::Blank => {
                let _ = unsafe { SDL_ShowCursor(0) };
                return
            },
            Cursor::Arrow => 0,
            Cursor::IBeam => 1,
            Cursor::Wait => 2,
            Cursor::Cross => 3,
            Cursor::Progress => 4,
            Cursor::ResizeNWSE => 5,
            Cursor::ResizeNESW => 6,
            Cursor::ResizeWE => 7,
            Cursor::ResizeNS => 8,
            Cursor::ResizeAll => 9,
            Cursor::Unavailable => 10,
            Cursor::Hand | Cursor::Help => 11,
        };
        unsafe {
            let cursor = SDL_CreateSystemCursor(id);
            SDL_SetCursor(cursor);
            SDL_FreeCursor(self.cursor.replace(cursor));
            let _ = SDL_ShowCursor(1);
        }
    }

    pub(crate) fn set_maximised(&self, maximised: bool) {
        unsafe {
            if maximised {
                SDL_MaximizeWindow(self.window)
            } else {
                SDL_RestoreWindow(self.window)
            }
        }
    }

    pub(crate) fn set_position(&self, _position: (i16, i16)) {}

    pub(crate) fn set_resizable(&self, resizable: bool) {
        unsafe { SDL_SetWindowResizable(self.window, resizable.into()) }
    }

    /// In fullscreen, the answer is the real size instead.
    pub(crate) fn set_size(&self, (width, height): (u16, u16)) {
        if !ONLY_FULLSCREEN && !self.fullscreen.get() {
            unsafe { SDL_SetWindowSize(self.window, width.into(), height.into()) }
        }
        self.size_changed.set(true);
    }

    pub(crate) fn set_title(&self, title: &str) {
        // The game does this in every frame
        if *self.title.borrow() != title {
            *self.title.borrow_mut() = title.into();
            let title = CString::new(title.replace('\0', "")).unwrap_or_default();
            unsafe { SDL_SetWindowTitle(self.window, title.as_ptr()) }
        }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        unsafe {
            if visible {
                SDL_ShowWindow(self.window)
            } else if !ONLY_FULLSCREEN {
                SDL_HideWindow(self.window)
            }
        }
    }

    pub(crate) fn is_fullscreen(&self) -> bool {
        self.fullscreen.get()
    }

    pub(crate) fn set_fullscreen(&self, fullscreen: bool) {
        if self.fullscreen.replace(fullscreen) != fullscreen && !ONLY_FULLSCREEN {
            let flags = if fullscreen { SDL_WINDOW_FULLSCREEN_DESKTOP } else { 0 };
            if unsafe { SDL_SetWindowFullscreen(self.window, flags) } != 0 {
                eprintln!("{}", error("could not change to or from fullscreen"));
            }
            self.size_changed.set(true);
        }
    }

    /// How often the screen shows a new picture in a second, or 0 if that's unknown
    pub(crate) fn refresh_rate(&self) -> u32 {
        let mode = desktop_mode(unsafe { SDL_GetWindowDisplayIndex(self.window) }.max(0));
        mode.map_or(0, |mode| mode.refresh_rate.max(0) as u32)
    }

    pub(crate) fn drawable_size(&self) -> (u16, u16) {
        let (mut width, mut height) = (0, 0);
        unsafe { SDL_GL_GetDrawableSize(self.window, &mut width, &mut height) };
        (to_u16(width), to_u16(height))
    }

    /// Converts a position in the window to pixels.
    fn mouse_position(&self, x: i32, y: i32) -> (u16, u16) {
        let (mut width, mut height) = (0, 0);
        unsafe { SDL_GetWindowSize(self.window, &mut width, &mut height) };
        let pixels = self.pads.window_size;
        (to_u16(x * i32::from(pixels.0) / width.max(1)), to_u16(y * i32::from(pixels.1) / height.max(1)))
    }

    unsafe fn translate(&mut self, event: &SDL_Event) {
        let events = &mut self.events;
        match event.kind {
            SDL_QUIT => events.push(Event::CloseRequest),
            SDL_WINDOWEVENT => match event.window.event {
                SDL_WINDOWEVENT_CLOSE => events.push(Event::CloseRequest),
                SDL_WINDOWEVENT_FOCUS_GAINED => events.push(Event::Focus(true)),
                SDL_WINDOWEVENT_FOCUS_LOST => events.push(Event::Focus(false)),
                SDL_WINDOWEVENT_MAXIMIZED => events.push(Event::Maximise(true)),
                SDL_WINDOWEVENT_RESTORED => events.push(Event::Maximise(false)),
                SDL_WINDOWEVENT_SIZE_CHANGED => {
                    self.size_changed.set(true);
                },
                _ => (),
            },
            SDL_KEYDOWN => {
                let event_of = if event.key.repeat == 0 { Event::KeyboardDown } else { Event::KeyboardRepeat };
                events.extend(key_from_scancode(event.key.keysym.scancode).map(event_of))
            },
            SDL_KEYUP => events.extend(key_from_scancode(event.key.keysym.scancode).map(Event::KeyboardUp)),
            SDL_TEXTINPUT => {
                let text = CStr::from_ptr(event.text.text.as_ptr()).to_string_lossy();
                events.extend(text.chars().map(Event::Input));
            },
            SDL_MOUSEMOTION => {
                let position = self.mouse_position(event.motion.x, event.motion.y);
                self.events.push(Event::MouseMove(position));
            },
            kind @ (SDL_MOUSEBUTTONDOWN | SDL_MOUSEBUTTONUP) => {
                let button = match event.button.button {
                    1 => MouseButton::Left,
                    2 => MouseButton::Middle,
                    3 => MouseButton::Right,
                    _ => return,
                };
                let down = kind == SDL_MOUSEBUTTONDOWN;
                events.push(if down { Event::MouseDown(button) } else { Event::MouseUp(button) });
            },
            SDL_MOUSEWHEEL if event.wheel.y > 0 => events.push(Event::ScrollUp),
            SDL_MOUSEWHEEL if event.wheel.y < 0 => events.push(Event::ScrollDown),
            SDL_CONTROLLERDEVICEADDED => {
                // Here `which` is an index. Everywhere else it's an instance ID.
                let controller = SDL_GameControllerOpen(event.device.which);
                if controller.is_null() {
                    eprintln!("{}", error("could not open a controller"));
                    return
                }
                let id = SDL_JoystickInstanceID(SDL_GameControllerGetJoystick(controller));
                self.controllers.push((id, controller));
            },
            SDL_CONTROLLERDEVICEREMOVED => {
                let id = event.device.which;
                self.pads.remove(id, events);
                self.controllers.retain(|&(other, controller)| {
                    if other == id {
                        SDL_GameControllerClose(controller);
                    }
                    other != id
                });
            },
            SDL_CONTROLLERBUTTONDOWN | SDL_CONTROLLERBUTTONUP => {
                let SDL_ControllerButtonEvent { which, button, state, .. } = event.pad_button;
                self.pads.button(which, button, state != 0, events);
            },
            SDL_CONTROLLERAXISMOTION => {
                let SDL_ControllerAxisEvent { which, axis, value, .. } = event.axis;
                self.pads.axis(which, axis, value, events);
            },
            _ => (),
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            for (_, controller) in self.controllers.drain(..) {
                SDL_GameControllerClose(controller);
            }
            SDL_FreeCursor(self.cursor.get());
            SDL_DestroyWindow(self.window);
        }
    }
}

fn to_u16(value: i32) -> u16 {
    value.clamp(0, u16::MAX.into()) as u16
}

fn desktop_mode(display: c_int) -> Option<SDL_DisplayMode> {
    let mut mode = SDL_DisplayMode { format: 0, w: 0, h: 0, refresh_rate: 0, driverdata: ptr::null_mut() };
    let found = unsafe { SDL_GetDesktopDisplayMode(display, &mut mode) } == 0;
    (found && mode.w > 0 && mode.h > 0).then_some(mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::ManuallyDrop;

    #[test]
    fn scancodes() {
        for (scancode, key) in [
            (4, Key::A),
            (39, Key::Alpha0),
            (40, Key::Return),
            (69, Key::F12),
            (82, Key::UpArrow),
            (83, Key::NumLock),
            (99, Key::KeypadDecimal),
            (115, Key::F24),
            (231, Key::RightSuper),
        ] {
            assert_eq!(key_from_scancode(scancode), Some(key));
        }
        assert_eq!(key_from_scancode(0), None);
    }

    fn button(kind: u32, button: u8) -> SDL_Event {
        let mut event = SDL_Event { size: [0; 7] };
        let state = (kind == SDL_CONTROLLERBUTTONDOWN) as u8;
        event.pad_button = SDL_ControllerButtonEvent { header: [kind, 0], which: 7, button, state };
        event
    }

    fn axis(axis: u8, value: i16) -> SDL_Event {
        let mut event = SDL_Event { size: [0; 7] };
        let header = [SDL_CONTROLLERAXISMOTION, 0];
        event.axis = SDL_ControllerAxisEvent { header, which: 7, axis, padding: [0; 3], value };
        event
    }

    /// A window that can translate events, but doesn't exist
    fn translate(sent: &[SDL_Event]) -> Vec<Event> {
        let pads = Pads { window_size: (1280, 720), ..Default::default() };
        let mut window = ManuallyDrop::new(Window::with(ptr::null_mut(), pads));
        sent.iter().for_each(|event| unsafe { window.translate(event) });
        std::mem::take(&mut window.events)
    }

    #[test]
    fn controller_buttons_are_keys() {
        use Event::*;
        let events = translate(&[button(SDL_CONTROLLERBUTTONDOWN, 6), button(SDL_CONTROLLERBUTTONUP, 6)]);
        assert_eq!(events, [KeyboardDown(Key::Return), KeyboardUp(Key::Return)]);
        // Any key: the last one has to be the one for jumping
        let events = translate(&[button(SDL_CONTROLLERBUTTONDOWN, 0)]);
        assert_eq!(events.last(), Some(&KeyboardDown(Key::S)));
        // Circle and Square are the same key
        let down = SDL_CONTROLLERBUTTONDOWN;
        let up = SDL_CONTROLLERBUTTONUP;
        let events = translate(&[button(down, 1), button(down, 2), button(up, 1), button(up, 2)]);
        assert_eq!(events, [KeyboardDown(Key::X), KeyboardDown(Key::A), KeyboardUp(Key::X), KeyboardUp(Key::A)]);
        // Pressed twice before the game looks
        let events = translate(&[button(down, 6), button(up, 6), button(down, 6)]);
        assert_eq!(events, [KeyboardDown(Key::Return), KeyboardUp(Key::Return), KeyboardDown(Key::Return)]);
        // The choice of the language: the mouse goes to 100 of the picture's 600 rows left of the middle
        let events = translate(&[button(down, 13)]);
        assert_eq!(events, [MouseMove((520, 360)), KeyboardDown(Key::LeftArrow)]);
    }

    #[test]
    fn stick_is_arrow_keys() {
        use Event::*;
        // Not pushed far enough, pushed, a little back, let go
        let events = translate(&[axis(1, -9000), axis(1, -20000), axis(1, -14000), axis(1, 0)]);
        assert_eq!(events, [KeyboardDown(Key::UpArrow), KeyboardUp(Key::UpArrow)]);
        // From one side to the other
        let events = translate(&[axis(1, i16::MIN), axis(1, i16::MAX)]);
        assert_eq!(events, [KeyboardDown(Key::UpArrow), KeyboardUp(Key::UpArrow), KeyboardDown(Key::DownArrow)]);
        // Together with the D-pad
        let events = translate(&[axis(1, i16::MIN), button(SDL_CONTROLLERBUTTONDOWN, 11), axis(1, 0)]);
        assert_eq!(events, [KeyboardDown(Key::UpArrow)]);
    }

    #[test]
    fn unplugging_a_controller_releases_its_keys() {
        let mut removed = SDL_Event { size: [0; 7] };
        removed.device = SDL_ControllerDeviceEvent { header: [SDL_CONTROLLERDEVICEREMOVED, 0], which: 7 };
        let events = translate(&[button(SDL_CONTROLLERBUTTONDOWN, 3), removed]);
        assert_eq!(events, [Event::KeyboardDown(Key::Tab), Event::KeyboardUp(Key::Tab)]);
    }
}
