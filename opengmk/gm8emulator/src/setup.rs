//! What the PS5 shows if there's no game: it asks whether to download it, and shows how far that is (see `install.rs`).

use crate::{
    asset::font::{self, Character},
    install::{self, Download, Error, Step},
    render::{atlas::AtlasBuilder, Renderer, RendererOptions, Scaling},
};
use ramen::{connection::Connection, event::Event, input::Key, window::Window};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
};

const TITLE: &str = "New Super Mario Forever";
const MEGABYTE: usize = 1_000_000;
/// The way that needs no download
const OFFLINE: [&str; 2] =
    ["No internet on this PS5? Download the game on a computer instead,", "and copy its files to this app's \"assets\" folder."];

// Everything is placed on a screen of this size
const WIDTH: f64 = 1920.0;
const HEIGHT: f64 = 1080.0;
/// How large the font's characters are on it
const TEXT: f64 = 0.5;

/// Behind everything
const BLUE: (f64, f64, f64) = (0.04, 0.1, 0.25);
const WHITE: i32 = 0xffffff;
const YELLOW: i32 = 0x40d0ff;
const GREY: i32 = 0x604030;

enum State {
    Asking,
    Installing(JoinHandle<(Vec<u8>, Result<(), Error>)>),
    /// With the ZIP, if that was downloaded already
    Failed(Vec<u8>, Error),
}

/// Installs the game to a folder if the player wants that. Gives the window for the game, as the PS5 takes seconds to
/// open another one. None if the player wants to close the app instead.
pub fn run(folder: &Path, download: Download) -> Result<Option<(Connection, Window)>, String> {
    let connection = Connection::new().map_err(|e| e.to_string())?;
    let builder = connection.builder().class_name("OpenGMK").size((1280, 720)).title(TITLE);
    let mut window = builder.build().map_err(|e| e.to_string())?;
    let mut screen = Screen::new(&connection, &window)?;

    let progress = Arc::new(Mutex::new((Step::Downloading, 0)));
    let start = |mut zip: Vec<u8>| {
        let (folder, progress) = (folder.to_path_buf(), progress.clone());
        let set = move |now| *progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = now;
        set((Step::Downloading, 0));
        let work = move || {
            let result = install::install(download, &mut zip, &folder, &mut |step, done| set((step, done)));
            (zip, result)
        };
        thread::Builder::new().spawn(work).map(State::Installing).map_err(|e| e.to_string())
    };

    let mut state = State::Asking;
    loop {
        window.poll_events();
        let (mut yes, mut no) = (false, false);
        for event in window.events() {
            match event {
                // Cross and Circle, see ramen's `PAD_ACTIONS`
                Event::KeyboardDown(Key::Z | Key::Return) => yes = true,
                Event::KeyboardDown(Key::X | Key::Escape) => no = true,
                Event::CloseRequest => return Ok(None),
                _ => (),
            }
        }
        state = match state {
            State::Asking | State::Failed(..) if no => return Ok(None),
            State::Asking if yes => start(Vec::new())?,
            State::Failed(zip, _) if yes => start(zip)?,
            State::Installing(work) if work.is_finished() => match work.join() {
                Ok((_, Ok(()))) => {
                    screen.show(&window, &["The game is installed.", "It starts now."], None, "");
                    return Ok(Some((connection, window)))
                },
                Ok((zip, Err(error))) => {
                    eprintln!("could not install the game: {:?}", error);
                    State::Failed(zip, error)
                },
                Err(_) => return Err("the installation crashed".into()),
            },
            state => state,
        };
        match &state {
            State::Asking => {
                let sizes = format!(
                    "Download: {} MB. Space needed: {} MB.",
                    install::DOWNLOAD_SIZE.div_ceil(MEGABYTE),
                    install::INSTALLED_SIZE.div_ceil(MEGABYTE),
                );
                let text = [
                    "The game is not on this PS5 yet.",
                    "This app can download it from GitHub for you. It is a free fan game.",
                    &sizes,
                    "",
                    OFFLINE[0],
                    OFFLINE[1],
                ];
                screen.show(&window, &text, None, "Cross: Download and play          Circle: Close");
            },
            State::Installing(_) => {
                let (step, done) = *progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                let (text, done) = match step {
                    Step::Downloading => {
                        let size = install::DOWNLOAD_SIZE;
                        let text = format!("Downloading: {} of {} MB", done / MEGABYTE, size.div_ceil(MEGABYTE));
                        (text, done as f64 / size as f64)
                    },
                    Step::Checking => ("Checking the download".into(), 1.0),
                    Step::Unpacking => {
                        let done = done as f64 / install::INSTALLED_SIZE as f64;
                        (format!("Installing: {} %", (done * 100.0) as u32), done)
                    },
                };
                screen.show(&window, &[&text], Some(done), "Please keep the app open.");
            },
            State::Failed(_, error) => {
                let code;
                let text = match error {
                    Error::Download(result) => {
                        code = match *result {
                            0 => "The connection ended too early.".into(),
                            1.. => format!("Answer of the server: {}", result),
                            _ => format!("Error code: {:08X}", result),
                        };
                        [
                            "The download did not work.",
                            "Check the internet connection, and the date and time of the PS5.",
                            &code,
                            "",
                            OFFLINE[0],
                            OFFLINE[1],
                        ]
                    },
                    Error::WrongFile => [
                        "The downloaded file is not the right one.",
                        "It was thrown away, and nothing was installed.",
                        "",
                        "",
                        "",
                        "",
                    ],
                    Error::DiskFull => {
                        code = format!("The game needs {} MB.", install::INSTALLED_SIZE.div_ceil(MEGABYTE));
                        ["There is not enough free space.", &code, "Delete something you do not need, then try again.", "", "", ""]
                    },
                    Error::Other(error) => ["The game could not be installed.", "", error, "", "", ""],
                };
                screen.show(&window, &text, None, "Cross: Try again          Circle: Close");
            },
        }
    }
}

struct Screen {
    renderer: Renderer,
    font: Box<[Character]>,
}

impl Screen {
    fn new(connection: &Connection, window: &Window) -> Result<Self, String> {
        let (width, height) = window.size();
        let options =
            RendererOptions { size: (width.into(), height.into()), interpolate_pixels: true, ..Default::default() };
        let mut renderer = Renderer::new((), connection, &options, window, BLUE.into())?;
        let mut atlases = AtlasBuilder::new(1024);
        let (font, _) = font::load_chars(include_bytes!("../data/setup-font.dat"), &mut atlases)?;
        renderer.push_atlases(atlases)?;
        let mut screen = Self { renderer, font };
        screen.clear();
        Ok(screen)
    }

    fn clear(&mut self) {
        let (width, height) = self.renderer.stored_size();
        self.renderer.set_view(0.0, 0.0, WIDTH, HEIGHT, 0.0, 0, 0, width as i32, height as i32);
        self.renderer.clear_view(BLUE.into(), 1.0);
    }

    /// Shows some lines, how much is done if that's given, and what the buttons do.
    fn show(&mut self, window: &Window, lines: &[&str], done: Option<f64>, buttons: &str) {
        self.text(TITLE, 170.0, 2.0 * TEXT, YELLOW);
        for (number, line) in lines.iter().enumerate() {
            self.text(line, 400.0 + 70.0 * number as f64, TEXT, WHITE);
        }
        if let Some(done) = done {
            const LEFT: f64 = 460.0;
            self.renderer.draw_rectangle(LEFT, 540.0, WIDTH - LEFT, 570.0, GREY, 1.0);
            let right = LEFT + (WIDTH - 2.0 * LEFT) * done.min(1.0);
            self.renderer.draw_rectangle(LEFT, 540.0, right, 570.0, YELLOW, 1.0);
        }
        self.text(buttons, 860.0, TEXT, WHITE);
        let (width, height) = window.size();
        self.renderer.present(width.into(), height.into(), Scaling::Full);
        self.clear();
    }

    /// Draws a line in the middle of the screen, smaller if it's too long.
    fn text(&mut self, text: &str, y: f64, scale: f64, colour: i32) {
        // What the font doesn't have is shown as a question mark
        let characters = text.bytes().map(|c| self.font[usize::from(if c.is_ascii() { c.max(b' ') } else { b'?' } - b' ')]);
        let characters: Vec<_> = characters.collect();
        let width: i32 = characters.iter().map(|c| c.offset).sum();
        let scale = scale.min((WIDTH - 200.0) / f64::from(width.max(1)));
        let mut x = (WIDTH - f64::from(width) * scale) / 2.0;
        for c in characters {
            self.renderer.draw_sprite(c.atlas_ref, x + f64::from(c.distance) * scale, y, scale, scale, 0.0, colour, 1.0);
            x += f64::from(c.offset) * scale;
        }
    }
}
