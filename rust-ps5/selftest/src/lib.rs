//! Checks what the engine needs from Rust's standard library, SDL2 and OpenGL inside a PS5
//! title. Every step is logged before and after it runs, so a crash names its step.

mod sdl;

use std::{
    alloc::{alloc, dealloc, Layout},
    cell::RefCell,
    collections::HashMap,
    ffi::{c_char, c_int, c_void, CStr, CString},
    fs,
    hint::black_box,
    io::{BufRead, BufReader, BufWriter, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::SeqCst},
        mpsc, Arc, Barrier, Condvar, Mutex, OnceLock, RwLock,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Outcome = Result<String, String>;

// The log uses the C calls directly, so that it works even when std::fs does not.
mod raw {
    use super::*;
    extern "C" {
        pub fn open(path: *const c_char, flags: c_int, ...) -> c_int;
        pub fn write(fd: c_int, data: *const c_void, size: usize) -> isize;
        pub fn fsync(fd: c_int) -> c_int;
    }
    #[cfg(target_os = "freebsd")]
    pub const CREATE: c_int = 0x1 | 0x8 | 0x200 | 0x400; // write only, append, create, truncate
    #[cfg(target_os = "linux")]
    pub const CREATE: c_int = 0x1 | 0x400 | 0x40 | 0x200;
}

static LOG: AtomicI32 = AtomicI32::new(-1);
static FAILED: AtomicU32 = AtomicU32::new(0);
static START: OnceLock<Instant> = OnceLock::new();

pub(crate) fn log(text: &str) {
    let time = START.get().map_or(0.0, |s| s.elapsed().as_secs_f64());
    let line = format!("[{time:8.3}] {text}\n");
    unsafe {
        raw::write(LOG.load(SeqCst), line.as_ptr().cast(), line.len());
        raw::fsync(LOG.load(SeqCst));
    }
}

fn step(name: &str, test: impl FnOnce() -> Outcome) {
    log(&format!("BEGIN {name}"));
    match test() {
        Ok(detail) => log(&format!("OK    {name}: {detail}")),
        Err(error) => {
            FAILED.fetch_add(1, SeqCst);
            log(&format!("FAIL  {name}: {error}"));
        },
    }
}

fn check(good: bool, what: impl std::fmt::Display) -> Result<(), String> {
    good.then_some(()).ok_or_else(|| what.to_string())
}

fn text(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}

fn memory() -> Outcome {
    let mut big = vec![0u8; 64 << 20];
    big.iter_mut().step_by(4096).for_each(|b| *b = 7);
    let sum: u32 = big.iter().step_by(4096).map(|b| *b as u32).sum();
    check(sum == 7 * 16384, format!("sum {sum}"))?;
    let layout = Layout::from_size_align(100_000, 65536).map_err(text)?;
    let aligned = unsafe { alloc(layout) };
    check(!aligned.is_null() && aligned as usize % 65536 == 0, format!("aligned {aligned:p}"))?;
    unsafe { dealloc(aligned, layout) };
    let mut grown = Vec::new();
    (0..1_000_000u32).for_each(|i| grown.push(i));
    check(grown.iter().map(|i| *i as u64).sum::<u64>() == 499_999_500_000, "grown vector")?;
    Ok("64 MiB block, 64 KiB alignment, growing vector".into())
}

fn strings() -> Outcome {
    let mut map = HashMap::new();
    (0..10_000).for_each(|i| {
        map.insert(format!("key {i}"), i);
    });
    check((0..10_000).all(|i| map[&format!("key {i}")] == i), "lookup")?;
    let upper = "zażółć Mario".to_uppercase();
    check(upper == "ZAŻÓŁĆ MARIO", &upper)?;
    check(b"same bytes" == black_box("same bytes").as_bytes(), "comparison")?;
    Ok(format!("{} entries, {upper}", map.len()))
}

fn close_to(name: &str, got: f64, want: f64) -> Result<(), String> {
    check((got - want).abs() <= want.abs() * 1e-14, format!("{name}: {got:?}, expected {want:?}"))
}

fn denormals() -> bool {
    black_box(f64::MIN_POSITIVE) / black_box(4.0) != 0.0
}

fn floats() -> Outcome {
    for (from, want) in [("0.1", 0.1), ("-2.5e-3", -0.0025), ("1e308", 1e308), ("123456.789", 123456.789)] {
        let got: f64 = black_box(from).parse().map_err(text)?;
        check(got == want, format!("parsed {from} as {got:?}"))?;
    }
    let printed = format!("{} {:?} {:.3} {:e}", black_box(0.1), black_box(1e21), black_box(2.0f64 / 3.0), black_box(1500.0));
    check(printed == "0.1 1e21 0.667 1.5e3", &printed)?;
    let x = black_box(1.0f64);
    close_to("sin", x.sin(), 0.8414709848078965)?;
    close_to("cos", x.cos(), 0.5403023058681398)?;
    close_to("tan", x.tan(), 1.5574077246549023)?;
    close_to("atan2", x.atan2(2.0), 0.4636476090008061)?;
    close_to("exp", x.exp(), std::f64::consts::E)?;
    close_to("ln", black_box(10.0f64).ln(), std::f64::consts::LN_10)?;
    close_to("powf", black_box(2.0f64).powf(0.5), std::f64::consts::SQRT_2)?;
    close_to("remainder", black_box(-7.5) % 2.0, -1.5)?;
    check(black_box(-2.5f64).round() == -3.0 && black_box(-2.5f64).floor() == -3.0, "rounding")?;
    check(denormals(), "denormal numbers are flushed to zero")?;
    Ok(printed)
}

fn time() -> Outcome {
    let start = Instant::now();
    thread::sleep(Duration::from_millis(50));
    let slept = start.elapsed();
    check(slept >= Duration::from_millis(50) && slept < Duration::from_millis(500), format!("slept {slept:?}"))?;
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_err(text)?.as_secs();
    check(unix > 1_577_836_800, format!("clock {unix}"))?;
    Ok(format!("50 ms sleep took {slept:?}, Unix time {unix}"))
}

thread_local! {
    static LOCAL: RefCell<Tracked> = const { RefCell::new(Tracked(0)) };
}
static DROPPED: AtomicU32 = AtomicU32::new(0);
struct Tracked(u32);
impl Drop for Tracked {
    fn drop(&mut self) {
        DROPPED.fetch_add(self.0, SeqCst);
    }
}

fn threads() -> Outcome {
    let total = Arc::new(Mutex::new(0u64));
    let barrier = Arc::new(Barrier::new(8));
    let start = Instant::now();
    let workers: Vec<_> = (0..8)
        .map(|n| {
            let (total, barrier) = (total.clone(), barrier.clone());
            thread::Builder::new().name(format!("worker {n}")).spawn(move || {
                barrier.wait();
                (0..50_000).for_each(|_| *total.lock().unwrap() += 1);
                (thread::current().name().map(str::to_owned), denormals())
            })
        })
        .collect::<Result<_, _>>()
        .map_err(text)?;
    for (n, worker) in workers.into_iter().enumerate() {
        let (name, denormals) = worker.join().map_err(text)?;
        check(name == Some(format!("worker {n}")), "thread name")?;
        check(denormals, "denormal numbers are flushed to zero in threads")?;
    }
    check(*total.lock().unwrap() == 400_000, "counter")?;
    let deep = thread::Builder::new().stack_size(32 << 20).spawn(|| {
        let block = black_box([1u8; 16 << 20]);
        block.iter().step_by(4096).map(|b| *b as u32).sum::<u32>()
    });
    check(deep.map_err(text)?.join().map_err(text)? == 4096, "32 MiB stack")?;
    let cpus = thread::available_parallelism().map_err(text)?;
    Ok(format!("8 threads, 400000 locks in {:?}, 32 MiB stack, {cpus} CPUs", start.elapsed()))
}

fn waiting() -> Outcome {
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let start = Instant::now();
    let timeout = pair.1.wait_timeout(pair.0.lock().unwrap(), Duration::from_millis(60)).map_err(text)?.1;
    let condvar = start.elapsed();
    check(timeout.timed_out() && condvar >= Duration::from_millis(60), format!("condvar {condvar:?}"))?;
    let other = pair.clone();
    let waker = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        *other.0.lock().unwrap() = true;
        other.1.notify_one();
    });
    let (ready, _) = pair.1.wait_timeout_while(pair.0.lock().unwrap(), Duration::from_secs(5), |r| !*r).map_err(text)?;
    check(*ready, "condvar was not woken")?;
    drop(ready);
    waker.join().map_err(text)?;

    let start = Instant::now();
    thread::park_timeout(Duration::from_millis(40));
    let parked = start.elapsed();
    check(parked >= Duration::from_millis(40), format!("parked {parked:?}"))?;
    let parked_thread = thread::spawn(|| thread::park());
    parked_thread.thread().unpark();
    parked_thread.join().map_err(text)?;

    let (sender, receiver) = mpsc::channel();
    check(receiver.recv_timeout(Duration::from_millis(10)).is_err(), "empty channel")?;
    thread::spawn(move || (0..1000).for_each(|i| sender.send(i).unwrap()));
    check(receiver.iter().sum::<i32>() == 499_500, "channel")?;
    let shared = RwLock::new(5);
    check(*shared.read().unwrap() + *shared.read().unwrap() == 10, "RwLock")?;
    Ok(format!("60 ms condvar {condvar:?}, 40 ms park {parked:?}, channel, RwLock"))
}

fn locals() -> Outcome {
    LOCAL.with(|l| l.borrow_mut().0 = 1000);
    let seen = thread::spawn(|| {
        LOCAL.with(|l| {
            let old = l.borrow().0;
            l.borrow_mut().0 = 5;
            old
        })
    });
    check(seen.join().map_err(text)? == 0, "another thread's value was visible")?;
    check(LOCAL.with(|l| l.borrow().0) == 1000, "own value lost")?;
    check(DROPPED.load(SeqCst) == 5, format!("destructor total {}", DROPPED.load(SeqCst)))?;
    Ok("separate values, destructor ran".into())
}

fn write_files(directory: &Path) -> Outcome {
    let _ = fs::remove_dir_all(directory);
    fs::create_dir_all(directory.join("a/b")).map_err(text)?;
    let path = directory.join("first.txt");
    let mut writer = BufWriter::new(fs::File::create(&path).map_err(text)?);
    (0..1000).try_for_each(|i| writeln!(writer, "line {i}")).map_err(text)?;
    writer.into_inner().map_err(text)?.sync_all().map_err(text)?;
    let info = fs::metadata(&path).map_err(text)?;
    let age = info.modified().map_err(text)?.elapsed().unwrap_or_default();
    check(info.is_file() && info.len() == 8890, format!("size {}", info.len()))?;
    check(age < Duration::from_secs(60), format!("modified {age:?} ago"))?;

    let mut file = fs::OpenOptions::new().read(true).append(true).open(&path).map_err(text)?;
    file.write_all(b"end").map_err(text)?;
    file.seek(SeekFrom::Start(5)).map_err(text)?;
    let mut digit = [0];
    file.read_exact(&mut digit).map_err(text)?;
    check(digit == *b"0", format!("read {digit:?} after seek"))?;
    let lines = BufReader::new(fs::File::open(&path).map_err(text)?).lines().count();
    check(lines == 1001, format!("{lines} lines"))?;

    let moved = directory.join("a/second.txt");
    fs::rename(&path, &moved).map_err(text)?;
    let missing = fs::metadata(&path).err().map(|e| e.kind());
    check(missing == Some(ErrorKind::NotFound), format!("old name gives {missing:?}"))?;
    Ok(format!("8890 bytes, modified {age:?} ago, 1001 lines, renamed"))
}

fn list_files(directory: &Path) -> Outcome {
    let at = |what: &'static str| move |e: std::io::Error| format!("{what}: {e:?}");
    let folder = directory.join("a/b");
    for i in 0..300 {
        fs::write(folder.join(format!("file number {i}")), b"x").map_err(at("writing"))?;
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(&folder).map_err(at("read_dir"))? {
        let entry = entry.map_err(at("next entry"))?;
        check(entry.file_type().map_err(at("file_type"))?.is_file(), text(entry.path()))?;
        names.push(entry.file_name().into_string().map_err(text)?);
    }
    names.sort();
    names.dedup();
    check(names.len() == 300 && names[0] == "file number 0", format!("{} names, {:?}", names.len(), names.first()))?;
    fs::remove_dir_all(&folder).map_err(at("remove_dir_all"))?;
    check(!folder.exists(), "remove_dir_all left the directory")?;
    Ok("300 names, remove_dir_all".into())
}

fn copy_file(game: &Path, directory: &Path) -> Outcome {
    let at = |what: &'static str| move |e: std::io::Error| format!("{what}: {e:?}");
    let to = directory.join("copy.txt");
    let size = fs::copy(game, &to).map_err(at("copy"))?;
    let clone = fs::File::open(&to).map_err(at("open"))?.try_clone().map_err(at("try_clone"))?;
    check(clone.metadata().map_err(at("metadata"))?.len() == size, "cloned handle")?;
    check(fs::read(&to).map_err(at("read"))? == fs::read(game).map_err(at("read"))?, "contents")?;
    Ok(format!("{size} bytes, mode {:?}, try_clone", fs::metadata(&to).map_err(at("metadata"))?.permissions()))
}

fn game_file(game: &Path) -> Outcome {
    let data = fs::read_to_string(game).map_err(text)?;
    check(data == "Rust self test asset: 0123456789\n", format!("read {data:?}"))?;
    let folder = game.parent().ok_or("no folder")?;
    let names: Vec<_> = fs::read_dir(folder).map_err(text)?.filter_map(|e| Some(e.ok()?.file_name())).collect();
    check(names.iter().any(|n| n == "selftest.txt"), format!("listing {names:?}"))?;
    let writable = fs::write(folder.join("write-test"), b"x").is_ok();
    let _ = fs::remove_file(folder.join("write-test"));
    Ok(format!("{} bytes, listing {names:?}, folder writable: {writable}", data.len()))
}

fn working_directory(game: &Path, directory: &Path) -> Outcome {
    let before = std::env::current_dir().map_err(text)?;
    std::env::set_current_dir(game.parent().ok_or("no folder")?).map_err(text)?;
    fs::metadata("selftest.txt").map_err(|e| format!("relative name: {e:?}"))?;
    std::env::set_current_dir(directory).map_err(text)?;
    fs::write("relative.txt", b"x").map_err(text)?;
    check(directory.join("relative.txt").exists(), "relative write went elsewhere")?;
    check(std::env::current_dir().map_err(text)? == directory, "current_dir")?;
    let full = fs::canonicalize("./relative.txt").map_err(text)?;
    check(full == directory.join("relative.txt"), text(&full))?;
    Ok(format!("started in {before:?}, temp_dir {:?}", std::env::temp_dir()))
}

static PANICKED: AtomicBool = AtomicBool::new(false);

/// Panics abort, so the hook is the last code that runs. The test's thread never leaves it.
fn panics() -> Outcome {
    std::panic::set_hook(Box::new(|info| {
        log(&format!("PANIC in thread {:?}: {info}", thread::current().name()));
        if thread::current().name() == Some("panic test") {
            PANICKED.store(true, SeqCst);
            loop {
                thread::park();
            }
        }
    }));
    thread::Builder::new()
        .name("panic test".into())
        .spawn(|| {
            let empty: Option<u32> = black_box(None);
            empty.expect("a panic made on purpose")
        })
        .map_err(text)?;
    let start = Instant::now();
    while !PANICKED.load(SeqCst) {
        check(start.elapsed() < Duration::from_secs(5), "the hook did not run")?;
        thread::sleep(Duration::from_millis(5));
    }
    Ok("hook ran with the message above".into())
}

unsafe fn path_argument(value: *const c_char) -> PathBuf {
    PathBuf::from(CStr::from_ptr(value).to_string_lossy().into_owned())
}

/// # Safety
/// Both arguments must be NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn gm8_run(game_path: *const c_char, save_dir: *const c_char, _download: *const ()) -> c_int {
    let (game, save) = (path_argument(game_path), path_argument(save_dir));
    let log_path = CString::new(format!("{}/rust-selftest.log", save.display())).unwrap();
    LOG.store(raw::open(log_path.as_ptr(), raw::CREATE, 0o644 as c_int), SeqCst);
    log("Rust self test");
    START.get_or_init(Instant::now);
    let directory = save.join("rust-selftest");

    step("memory", memory);
    step("strings and HashMap", strings);
    step("floating point", floats);
    step("time", time);
    step("threads and Mutex", threads);
    step("Condvar, park, channels", waiting);
    step("thread_local", locals);
    step("writing files", || write_files(&directory));
    step("listing files", || list_files(&directory));
    step("reading the game file", || game_file(&game));
    step("copying files", || copy_file(&game, &directory));
    step("working directory", || working_directory(&game, &directory));
    step("panic hook", panics);
    println!("println! from Rust");
    eprintln!("eprintln! from Rust");
    let seconds = std::env::var("RUST_SELFTEST_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(20.0);
    step("SDL, OpenGL, controller, sound", || sdl::run(seconds));

    let failed = FAILED.load(SeqCst);
    log(&format!("DONE, {failed} failed steps"));
    failed as c_int
}
