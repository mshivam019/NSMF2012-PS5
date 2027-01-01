//! Files of a game whose own folder is read-only.
//!
//! Without a save folder the game uses the real file system, like on Windows. With one, every name the game uses is
//! looked up in these layers, from top to bottom:
//!
//! 1. files of the game which it renamed. They are only held in memory, until the game ends.
//! 2. the save folder: everything the game wrote. New files get lower-case names.
//! 3. the game's folder, never written to.
//!
//! Names are not case-sensitive and can't lead out of these folders.
//!
//! The PS5 doesn't let a title list the folder it saves in, and `std::fs::copy` doesn't work there. So neither is used,
//! except to give the names in a folder to a game that asks for them. A game that was installed there (see `install.rs`)
//! has a list of its files, `INDEX`, which is used instead.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock, Weak},
    time::{Duration, Instant},
};

/// Where in the save folder `install.rs` puts the game
pub const INSTALLED: &str = ".game";
/// The list of all files in the game's folder, one in each line
pub const INDEX: &str = ".files";

const TEMP_DIR: &str = ".temp";
const TEMP_NAME: &str = "gm_ttt_10000";
const DELETED_LIST: &str = ".deleted";
const LOG_FILE: &str = "log.txt";
const OLD_LOG_FILE: &str = "log.previous.txt";
const MAX_LOG_LINES: usize = 1000;
const TMP_SUFFIX: &str = ".tmp~";
const BACKUP_SUFFIX: &str = ".bak";

/// A file that is written to in every frame is saved at least this often.
const MAX_UNSAVED: Duration = Duration::from_secs(1);

/// Files that New Super Mario Forever 2012 asks for under another name than they have, so it runs without them on
/// Windows. Only used if there's no file with the name it asks for.
const MISNAMED: [([&str; 3], [&str; 3]); 4] = [
    (["data", "s", "mario_deploy_bomb.ogg"], ["data", "s", "mario_deploy_bomb.wav"]),
    (["data", "s", "step_oil_2.mp3"], ["data", "s", "step_oil_2.wav"]),
    (["data", "s", "BGM_SWITCH.mp3"], ["data", "m", "BGM_SWITCH.mp3"]),
    (["data", "gfx", "000-waterunder-firsplan.png"], ["data", "gfx", "000_waterunder_firsplan.png"]),
];

static STORAGE: OnceLock<Arc<Storage>> = OnceLock::new();

static BEFORE_SAVE: OnceLock<fn(&Path, &[u8])> = OnceLock::new();

/// Has a function called right before a file of the game is replaced, with its path and what will be in it.
pub fn before_save(function: fn(&Path, &[u8])) {
    let _ = BEFORE_SAVE.set(function);
}

/// Makes the game's files go through a save folder. Can be done once, before the game starts.
pub fn init(game_dir: &Path, save_dir: &Path) -> io::Result<()> {
    let storage = Storage::new(game_dir, save_dir)?;
    STORAGE.set(storage).map_err(|_| io::Error::new(io::ErrorKind::AlreadyExists, "the save folder is already set"))
}

pub fn get() -> Option<&'static Arc<Storage>> {
    STORAGE.get()
}

/// Reports a problem to the log in the save folder, if there is one, and to stderr.
pub fn log(message: &str) {
    match get() {
        Some(storage) => storage.log(message),
        None => eprintln!("{}", message),
    }
}

/// Replaces a whole file. The path is one from `gml::file::to_path`. With a save folder, problems with the disk are
/// only logged.
pub fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> io::Result<()> {
    match get() {
        Some(storage) => storage.open(as_name(path.as_ref())?, Open::Truncate)?.write_all(data.as_ref()),
        None => fs::write(path, data),
    }
}

/// Adds to the end of a file, or creates it. Otherwise the same as `write`.
pub fn append(path: impl AsRef<Path>, data: &[u8]) -> io::Result<()> {
    match get() {
        Some(storage) => {
            let mut file = storage.open(as_name(path.as_ref())?, Open::Create)?;
            file.seek(SeekFrom::End(0))?;
            file.write_all(data)
        },
        None => fs::OpenOptions::new().append(true).create(true).open(path)?.write_all(data),
    }
}

/// Reads a whole file. The path is one from `gml::file::to_path`.
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    match get() {
        Some(storage) => {
            let mut data = Vec::new();
            storage.open(as_name(path.as_ref())?, Open::Existing)?.read_to_end(&mut data)?;
            Ok(data)
        },
        None => fs::read(path),
    }
}

fn as_name(path: &Path) -> io::Result<&str> {
    path.to_str().ok_or_else(|| io::ErrorKind::InvalidInput.into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// The file has to exist.
    Existing,
    /// The file is created if it doesn't exist. What is in it is kept.
    Create,
    /// The file is created or emptied.
    Truncate,
}

#[derive(Debug)]
pub struct Storage {
    game_dir: PathBuf,
    save_dir: PathBuf,
    index: Option<Index>,
    state: Mutex<State>,
}

/// The files and folders of the game by their `key`: their real names, and whether they are folders.
#[derive(Debug)]
struct Index(HashMap<String, (String, bool)>);

impl Index {
    fn new(list: &str) -> Self {
        let mut names = HashMap::from([(String::new(), (String::new(), true))]);
        for file in list.lines() {
            for (end, _) in file.match_indices('/') {
                names.insert(file[..end].to_lowercase(), (file[..end].into(), true));
            }
            names.insert(file.to_lowercase(), (file.into(), false));
        }
        Self(names)
    }

    /// The names in a folder, and whether they are folders themselves
    fn list(&self, folder: &[&str]) -> Vec<(String, bool)> {
        let folder = key(folder);
        let split = |name: &str| name.rsplit_once('/').map_or((0, 0), |(parent, _)| (parent.len(), parent.len() + 1));
        let inside = self.0.iter().filter(|(key, _)| !key.is_empty() && key[..split(key).0] == folder);
        inside.map(|(_, (name, is_dir))| (name[split(name).1..].into(), *is_dir)).collect()
    }
}

#[derive(Debug, Default)]
struct State {
    /// Files of the game's folder which the game deleted. Kept in `DELETED_LIST`.
    deleted: HashSet<String>,
    /// The new names of files of the game's folder which the game renamed, and what's in them. They're forgotten at the
    /// end. Otherwise, being killed between renaming a file and renaming it back would leave the game without it.
    renamed: HashMap<String, Arc<Mutex<Contents>>>,
    /// The names these files had
    renamed_from: HashSet<String>,
    /// What's in the log already
    logged: HashSet<String>,
    /// Files which are open. All handles of a file share its contents, like on Windows.
    open: HashMap<PathBuf, Weak<Mutex<Contents>>>,
}

#[derive(Debug)]
struct Contents {
    target: PathBuf,
    data: Vec<u8>,
    /// When the first unsaved change was made
    unsaved_since: Option<Instant>,
    /// Whether something was written since the last call of `save_changes`
    active: bool,
    /// Whether the version from before this file was opened is already kept as the backup
    backed_up: bool,
    /// Whether this is a renamed file, which is never saved
    only_memory: bool,
}

/// A file opened by the game. It is held in memory, and saved when it's closed or by `Storage::save_changes`.
#[derive(Debug)]
pub struct StoredFile {
    storage: Arc<Storage>,
    contents: Arc<Mutex<Contents>>,
    position: u64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

fn key(name: &[&str]) -> String {
    name.join("/").to_lowercase()
}

/// Finds an entry of a folder by its name in any case.
fn entry(folder: &Path, name: &str) -> Option<PathBuf> {
    [name, &name.to_lowercase()].into_iter().map(|name| folder.join(name)).find(|path| path.exists()).or_else(|| {
        fs::read_dir(folder)
            .ok()?
            .flatten()
            .find(|entry| entry.file_name().to_str().map_or(false, |other| same_name(other, name)))
            .map(|entry| entry.path())
    })
}

/// Finds a file or folder of the game by its name in any case.
fn locate(root: &Path, name: &[&str]) -> Option<PathBuf> {
    let exact = name.iter().fold(root.to_path_buf(), |path, part| path.join(part));
    if exact.exists() {
        return Some(exact)
    }
    name.iter().try_fold(root.to_path_buf(), |folder, part| entry(&folder, part))
}

/// The names in a folder on the disk, and whether they are folders themselves
fn read_folder(path: &Path) -> Vec<(String, bool)> {
    let entries = fs::read_dir(path).into_iter().flatten().flatten();
    entries.filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path().is_dir()))).collect()
}

fn sync_folder_of(path: &Path) {
    // Not every file system can do this, and those which can't don't need it
    if let Some(folder) = path.parent() {
        let _ = File::open(folder).and_then(|folder| folder.sync_all());
    }
}

/// Replaces a file such that there is a complete one at any time, even if the program is killed.
pub fn write_safely(target: &Path, data: &[u8], backup: bool) -> io::Result<()> {
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder)?;
    }
    let tmp = with_suffix(target, TMP_SUFFIX);
    let written = File::create(&tmp).and_then(|mut file| {
        file.write_all(data)?;
        // Where this isn't possible, a save without it is better than none
        let _ = file.sync_all();
        Ok(())
    });
    if let Err(error) = written {
        let _ = fs::remove_file(&tmp);
        return Err(error)
    }
    // An empty file is no version worth keeping. If the program is killed between the two renames, the backup is used.
    if backup && fs::metadata(target).map_or(false, |metadata| metadata.len() > 0) {
        fs::rename(target, with_suffix(target, BACKUP_SUFFIX))?;
    }
    fs::rename(&tmp, target)?;
    sync_folder_of(target);
    Ok(())
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

impl Storage {
    pub fn new(game_dir: &Path, save_dir: &Path) -> io::Result<Arc<Self>> {
        let absolute = |path: &Path| if path.is_absolute() { Ok(path.to_path_buf()) } else { path.canonicalize() };
        fs::create_dir_all(save_dir)?;
        let (game_dir, save_dir) = (absolute(game_dir)?, absolute(save_dir)?);
        // Where folders can't be listed, the files stay and are overwritten
        let _ = fs::remove_dir_all(save_dir.join(TEMP_DIR));
        fs::create_dir_all(save_dir.join(TEMP_DIR).join(TEMP_NAME))?;
        let _ = fs::rename(save_dir.join(LOG_FILE), save_dir.join(OLD_LOG_FILE));

        let index = fs::read_to_string(game_dir.join(INDEX)).ok().map(|list| Index::new(&list));
        let storage = Self { game_dir, save_dir, index, state: Default::default() };
        if let Some(list) = storage.saved(&[DELETED_LIST]).and_then(|path| fs::read_to_string(path).ok()) {
            lock(&storage.state).deleted = list.lines().map(String::from).collect();
        }
        Ok(Arc::new(storage))
    }

    pub fn game_dir(&self) -> &Path {
        &self.game_dir
    }

    /// The game's temporary folder. Everything in it is deleted at the next start.
    pub fn temp_dir(&self) -> PathBuf {
        self.save_dir.join(TEMP_DIR).join(TEMP_NAME)
    }

    /// The file that keeps what the game writes to the registry
    pub fn registry(&self) -> PathBuf {
        self.save_dir.join("registry")
    }

    /// Where a file or folder is, or where it would be created.
    pub fn path(&self, name: &str) -> PathBuf {
        match self.parts(name) {
            Some(name) => self.find_parts(&name).unwrap_or_else(|| self.place(&name)),
            // Nothing can have this name, so everything that's tried with it fails
            None => "\0".into(),
        }
    }

    /// Writes a line to the log, unless it's there already: errors can happen in every frame, and writing takes long on
    /// the PS5.
    pub fn log(&self, message: &str) {
        {
            let logged = &mut lock(&self.state).logged;
            if logged.len() >= MAX_LOG_LINES || !logged.insert(message.into()) {
                return
            }
        }
        eprintln!("{}", message);
        let mut line = String::from(message);
        line.push('\n');
        let _ = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.save_dir.join(LOG_FILE))
            .and_then(|mut file| file.write_all(line.as_bytes()));
    }

    /// Splits a name the game uses into its parts, relative to the game's folder.
    /// None if it leads out of the folder or if it isn't valid.
    fn parts<'a>(&self, name: &'a str) -> Option<Vec<&'a str>> {
        let split = |c| c == '/' || c == '\\';
        let mut rest: Vec<&str> = name.split(split).filter(|part| !part.is_empty() && *part != ".").collect();
        if name.starts_with(split) {
            // The game knows its own folder from `working_directory` and the like. One of the folders can be in the other.
            let mut roots = [&self.save_dir, &self.game_dir];
            roots.sort_by_key(|root| Reverse(root.components().count()));
            let inside = roots.into_iter().find_map(|root| {
                let root: Vec<&str> = root.to_str()?.split('/').filter(|part| !part.is_empty()).collect();
                let fits = rest.len() >= root.len() && root.iter().zip(&rest).all(|(a, b)| same_name(a, b));
                fits.then(|| root.len())
            })?;
            rest.drain(..inside);
        }
        let mut parts = Vec::with_capacity(rest.len());
        for part in rest {
            if part == ".." {
                parts.pop()?;
            } else if part.contains([':', '\0']) {
                return None
            } else {
                parts.push(part);
            }
        }
        Some(parts)
    }

    /// The path that a new file in the save folder gets
    fn place(&self, name: &[&str]) -> PathBuf {
        self.save_dir.join(key(name))
    }

    /// Finds a file or folder in the save folder. The exact name is for those which the player has put there.
    fn locate_saved(&self, name: &[&str]) -> Option<PathBuf> {
        [self.save_dir.join(name.join("/")), self.place(name)].into_iter().find(|path| path.exists())
    }

    /// Finds a file or folder in the save folder. A lost file is replaced by its backup.
    fn saved(&self, name: &[&str]) -> Option<PathBuf> {
        let found = self.locate_saved(name);
        if let Some(path) = &found {
            if fs::metadata(path).map_or(false, |metadata| metadata.is_dir() || metadata.len() > 0) {
                return found
            }
        }
        let target = found.clone().unwrap_or_else(|| self.place(name));
        let backup = with_suffix(&target, BACKUP_SUFFIX);
        match fs::read(&backup) {
            Ok(data) if !data.is_empty() => {
                self.log(&format!("{} was lost, using {}", target.display(), backup.display()));
                match write_safely(&target, &data, false) {
                    Ok(()) => Some(target),
                    Err(error) => {
                        self.log(&format!("could not restore {}: {}", target.display(), error));
                        Some(backup)
                    },
                }
            },
            _ => found,
        }
    }

    /// Whether a file on the disk is a saved one. The game's folder can be in the save folder.
    fn is_saved(&self, path: &Path) -> bool {
        let in_game = self.game_dir.starts_with(&self.save_dir) && path.starts_with(&self.game_dir);
        path.starts_with(&self.save_dir) && !in_game
    }

    /// Finds a file or folder in the game's folder.
    fn locate_in_game(&self, name: &[&str]) -> Option<PathBuf> {
        match &self.index {
            Some(Index(names)) => names.get(&key(name)).map(|(name, _)| self.game_dir.join(name)),
            None => locate(&self.game_dir, name),
        }
    }

    fn in_game_dir(&self, name: &[&str]) -> Option<PathBuf> {
        let key = key(name);
        let hidden = {
            let state = lock(&self.state);
            state.deleted.contains(&key) || state.renamed_from.contains(&key)
        };
        if hidden { None } else { self.locate_in_game(name) }
    }

    /// Finds a file or folder on the disk.
    fn find_parts(&self, name: &[&str]) -> Option<PathBuf> {
        self.saved(name).or_else(|| self.in_game_dir(name)).or_else(|| {
            let same = |other: &[&str]| other.len() == name.len() && other.iter().zip(name).all(|(a, b)| same_name(a, b));
            let (_, real) = MISNAMED.iter().find(|(asked, _)| same(asked))?;
            self.in_game_dir(real)
        })
    }

    fn renamed(&self, name: &[&str]) -> Option<Arc<Mutex<Contents>>> {
        lock(&self.state).renamed.get(&key(name)).cloned()
    }

    pub fn is_file(&self, name: &str) -> bool {
        self.parts(name).map_or(false, |name| {
            self.renamed(&name).is_some() || self.find_parts(&name).map_or(false, |path| path.is_file())
        })
    }

    pub fn is_dir(&self, name: &str) -> bool {
        self.parts(name).map_or(false, |name| {
            // A folder can be in more than one layer, so `find` is not enough if a file has its name in one of them
            [self.locate_saved(&name), self.locate_in_game(&name)].into_iter().flatten().any(|path| path.is_dir())
        })
    }

    pub fn create_dir(&self, name: &str) -> io::Result<()> {
        let name = self.parts(name).ok_or(io::ErrorKind::PermissionDenied)?;
        fs::create_dir_all(self.place(&name))
    }

    pub fn open(self: &Arc<Self>, name: &str, mode: Open) -> io::Result<StoredFile> {
        let parts = self.parts(name).filter(|parts| !parts.is_empty()).ok_or(io::ErrorKind::PermissionDenied)?;
        let contents = match self.renamed(&parts) {
            Some(contents) => contents,
            None => self.contents(&parts, mode)?,
        };
        let mut file = StoredFile { storage: self.clone(), contents, position: 0 };
        if mode == Open::Truncate {
            file.set_len(0);
        }
        Ok(file)
    }

    /// What's in a file on the disk
    fn contents(&self, name: &[&str], mode: Open) -> io::Result<Arc<Mutex<Contents>>> {
        let source = self.find_parts(name);
        let target = source.clone().filter(|path| self.is_saved(path)).unwrap_or_else(|| self.place(name));
        if let Some(contents) = lock(&self.state).open.get(&target).and_then(Weak::upgrade) {
            return Ok(contents)
        }
        let (data, new) = match &source {
            Some(path) if path.is_dir() => return Err(io::ErrorKind::PermissionDenied.into()),
            Some(_) if mode == Open::Truncate => (Vec::new(), false),
            Some(path) => (fs::read(path)?, false),
            None if mode == Open::Existing => return Err(io::ErrorKind::NotFound.into()),
            None => (Vec::new(), true),
        };
        let contents = Arc::new(Mutex::new(Contents {
            target: target.clone(),
            data,
            unsaved_since: new.then(Instant::now),
            active: new,
            backed_up: false,
            only_memory: false,
        }));
        let mut state = lock(&self.state);
        state.open.retain(|_, contents| contents.strong_count() > 0);
        state.open.insert(target, Arc::downgrade(&contents));
        Ok(contents)
    }

    /// Saves what was written to files that are still open. To be called after every frame, because the game may be
    /// killed at any time and may never close a file. A file which is being written to gets a little more time.
    pub fn save_changes(&self) {
        let open: Vec<_> = lock(&self.state).open.values().filter_map(Weak::upgrade).collect();
        for contents in open {
            let mut contents = lock(&contents);
            let active = std::mem::take(&mut contents.active);
            if contents.unsaved_since.map_or(false, |since| !active || since.elapsed() >= MAX_UNSAVED) {
                self.save(&mut contents);
            }
        }
    }

    fn save(&self, contents: &mut Contents) {
        if contents.only_memory {
            contents.unsaved_since = None;
            return
        }
        if let Some(function) = BEFORE_SAVE.get() {
            function(&contents.target, &contents.data);
        }
        match write_safely(&contents.target, &contents.data, !contents.backed_up) {
            Ok(()) => {
                contents.unsaved_since = None;
                contents.backed_up = true;
            },
            Err(error) => {
                self.log(&format!("could not save {}: {}", contents.target.display(), error));
                // Try again later
                contents.unsaved_since = Some(Instant::now());
                contents.active = true;
            },
        }
    }

    fn hide_forever(&self, name: &[&str]) -> io::Result<()> {
        if self.locate_in_game(name).is_none() {
            return Ok(())
        }
        let mut list: Vec<String> = {
            let mut state = lock(&self.state);
            if !state.deleted.insert(key(name)) {
                return Ok(())
            }
            state.deleted.iter().cloned().collect()
        };
        list.sort();
        write_safely(&self.save_dir.join(DELETED_LIST), list.join("\n").as_bytes(), true)
    }

    fn remove_saved(&self, path: &Path) -> io::Result<()> {
        // The backup goes first, otherwise it would come back as the file
        remove_if_exists(&with_suffix(path, BACKUP_SUFFIX))?;
        remove_if_exists(path)?;
        sync_folder_of(path);
        Ok(())
    }

    /// Saves an open file and forgets it, for when it's about to be moved or deleted.
    fn close(&self, path: &Path) {
        // Not in the condition, because saving can need the lock again
        let contents = lock(&self.state).open.remove(path);
        if let Some(contents) = contents.and_then(|contents| contents.upgrade()) {
            let mut contents = lock(&contents);
            if contents.unsaved_since.is_some() {
                self.save(&mut contents);
            }
        }
    }

    pub fn delete(&self, name: &str) -> io::Result<()> {
        let name = self.parts(name).ok_or(io::ErrorKind::PermissionDenied)?;
        lock(&self.state).renamed.remove(&key(&name));
        let path = match self.find_parts(&name) {
            Some(path) if path.is_dir() => return Err(io::ErrorKind::PermissionDenied.into()),
            Some(path) => path,
            None => return Ok(()),
        };
        self.close(&path);
        // First, so that the game's version doesn't show up again if this is interrupted
        self.hide_forever(&name)?;
        if self.is_saved(&path) {
            self.remove_saved(&path)?;
        }
        Ok(())
    }

    /// Renames a file, unless there already is one with the new name.
    pub fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        let from = self.parts(from).filter(|parts| !parts.is_empty()).ok_or(io::ErrorKind::PermissionDenied)?;
        let to = self.parts(to).filter(|parts| !parts.is_empty()).ok_or(io::ErrorKind::PermissionDenied)?;
        if self.renamed(&to).is_some() || self.find_parts(&to).is_some() {
            return Ok(())
        }
        let renamed = lock(&self.state).renamed.remove(&key(&from));
        if let Some(contents) = renamed {
            lock(&self.state).renamed.insert(key(&to), contents);
            return Ok(())
        }
        let path = self.find_parts(&from).ok_or(io::ErrorKind::NotFound)?;
        if self.is_saved(&path) {
            self.close(&path);
            let target = self.place(&to);
            target.parent().map_or(Ok(()), fs::create_dir_all)?;
            // An old backup of the new name would come back if this file were lost
            remove_if_exists(&with_suffix(&target, BACKUP_SUFFIX))?;
            fs::rename(&path, &target)?;
            sync_folder_of(&target);
            self.hide_forever(&from)?;
            return self.remove_saved(&path)
        }
        let contents = Contents {
            target: self.place(&to),
            data: fs::read(path)?,
            unsaved_since: None,
            active: false,
            backed_up: false,
            only_memory: true,
        };
        let mut state = lock(&self.state);
        state.renamed.insert(key(&to), Arc::new(Mutex::new(contents)));
        state.renamed_from.insert(key(&from));
        Ok(())
    }

    pub fn copy(self: &Arc<Self>, from: &str, to: &str) -> io::Result<()> {
        let mut data = Vec::new();
        self.open(from, Open::Existing)?.read_to_end(&mut data)?;
        self.open(to, Open::Truncate)?.write_all(&data)
    }

    /// The names in a folder, and whether they are folders themselves. A name can't appear twice. Saved files are missing
    /// where the save folder can't be listed.
    pub fn list(&self, folder: &str) -> Vec<(String, bool)> {
        let Some(folder) = self.parts(folder) else { return Vec::new() };
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        for name in lock(&self.state).renamed.keys() {
            let inside = if folder.is_empty() { Some(&name[..]) } else { name.strip_prefix(&(key(&folder) + "/")) };
            if let Some(name) = inside.filter(|name| !name.contains('/')) {
                seen.insert(name.to_string());
                names.push((name.to_string(), false));
            }
        }
        let saved = self.locate_saved(&folder).map_or(Vec::new(), |path| read_folder(&path));
        let in_game = match &self.index {
            Some(index) => index.list(&folder),
            None => self.locate_in_game(&folder).map_or(Vec::new(), |path| read_folder(&path)),
        };
        for (from_game, entries) in [(false, saved), (true, in_game)] {
            for (name, is_dir) in entries {
                let own = !from_game
                    && (name.ends_with(TMP_SUFFIX)
                        || name.ends_with(BACKUP_SUFFIX)
                        || folder.is_empty()
                            && [INSTALLED, TEMP_DIR, DELETED_LIST, LOG_FILE, OLD_LOG_FILE].contains(&name.as_str()));
                let mut parts = folder.clone();
                parts.push(&name);
                let hidden = own || from_game && self.in_game_dir(&parts).is_none();
                if !hidden && seen.insert(name.to_lowercase()) {
                    names.push((name, is_dir));
                }
            }
        }
        names.sort();
        names
    }
}

impl StoredFile {
    pub fn set_len(&mut self, len: usize) {
        let mut contents = lock(&self.contents);
        contents.data.resize(len, 0);
        contents.changed();
    }
}

impl Contents {
    fn changed(&mut self) {
        self.active = true;
        self.unsaved_since.get_or_insert_with(Instant::now);
    }
}

impl Read for StoredFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let contents = lock(&self.contents);
        let start = (self.position as usize).min(contents.data.len());
        let count = buffer.len().min(contents.data.len() - start);
        buffer[..count].copy_from_slice(&contents.data[start..start + count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Write for StoredFile {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let mut contents = lock(&self.contents);
        let start = self.position as usize;
        let end = start + buffer.len();
        if contents.data.len() < end {
            contents.data.resize(end, 0);
        }
        contents.data[start..end].copy_from_slice(buffer);
        contents.changed();
        self.position = end as u64;
        Ok(buffer.len())
    }

    /// Nothing is lost if this isn't saved right away, see `Storage::save_changes`.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for StoredFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let (base, offset) = match to {
            SeekFrom::Start(position) => (position, 0),
            SeekFrom::Current(offset) => (self.position, offset),
            SeekFrom::End(offset) => (lock(&self.contents).data.len() as u64, offset),
        };
        // Same limit as in files, but memory for a gap is only used once something is written behind it
        self.position = base
            .checked_add_signed(offset)
            .filter(|&position| position <= i32::MAX as u64)
            .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}

impl Drop for StoredFile {
    fn drop(&mut self) {
        let mut contents = lock(&self.contents);
        if contents.unsaved_since.is_some() {
            self.storage.save(&mut contents);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    const SAVE: &str = "data/gfx/beetlee.jpg";
    const CHILD: &str = "OPENGMK_STORAGE_TEST_CHILD";

    /// A game folder with some files and an empty save folder. Deleted at the end.
    struct Folders(PathBuf);

    impl Folders {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("opengmk-storage-{}-{}", name, std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("game/data/gfx")).unwrap();
            fs::write(root.join("game").join(SAVE), b"original").unwrap();
            fs::write(root.join("game/data/gfx/Picture"), b"picture").unwrap();
            Self(root)
        }

        fn start(&self) -> Arc<Storage> {
            Storage::new(&self.0.join("game"), &self.0.join("save")).unwrap()
        }

        fn saved(&self, name: &str) -> PathBuf {
            self.0.join("save").join(name)
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn contents(storage: &Arc<Storage>, name: &str) -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        storage.open(name, Open::Existing)?.read_to_end(&mut data)?;
        Ok(data)
    }

    fn replace(storage: &Arc<Storage>, name: &str, data: &[u8]) {
        storage.open(name, Open::Truncate).unwrap().write_all(data).unwrap();
    }

    #[test]
    fn changing_a_file_of_the_game_in_place() {
        let folders = Folders::new("in-place");
        let storage = folders.start();
        let mut file = storage.open("./data/gfx/beetlee.jpg", Open::Create).unwrap();
        file.seek(SeekFrom::Start(2)).unwrap();
        file.write_all(b"XX").unwrap();
        drop(file);
        assert_eq!(fs::read(folders.saved(SAVE)).unwrap(), b"orXXinal");
        assert_eq!(fs::read(folders.0.join("game").join(SAVE)).unwrap(), b"original");
        assert_eq!(contents(&folders.start(), SAVE).unwrap(), b"orXXinal");
    }

    #[test]
    fn files_with_a_wrong_name() {
        let folders = Folders::new("misnamed");
        let game = folders.0.join("game/data");
        fs::create_dir_all(game.join("m")).unwrap();
        fs::write(game.join("gfx/000_waterunder_firsplan.png"), b"water").unwrap();
        fs::write(game.join("m/BGM_SWITCH.mp3"), b"switch").unwrap();
        let storage = folders.start();
        assert_eq!(contents(&storage, "./data/gfx/000-waterunder-firsplan.png").unwrap(), b"water");
        assert_eq!(contents(&storage, "data\\s\\bgm_switch.MP3").unwrap(), b"switch");
        assert!(contents(&storage, "data/s/step_oil_2.mp3").is_err());
        // The right name comes first
        fs::write(game.join("gfx/000-waterunder-firsplan.png"), b"other").unwrap();
        assert_eq!(contents(&storage, "data/gfx/000-waterunder-firsplan.png").unwrap(), b"other");
    }

    #[test]
    fn only_reading_changes_nothing() {
        let folders = Folders::new("reading");
        let storage = folders.start();
        let mut data = Vec::new();
        storage.open(SAVE, Open::Create).unwrap().read_to_end(&mut data).unwrap();
        assert_eq!(data, b"original");
        assert!(!folders.saved(SAVE).exists());

        replace(&storage, SAVE, b"1");
        replace(&storage, SAVE, b"2");
        drop(storage.open(SAVE, Open::Create).unwrap());
        assert_eq!(fs::read(folders.saved("data/gfx/beetlee.jpg.bak")).unwrap(), b"1");
    }

    #[test]
    fn spellings_of_the_same_name() {
        let folders = Folders::new("spellings");
        let storage = folders.start();
        replace(&storage, r".\Data\GFX\New Save.DAT", b"1");
        let absolute = format!("{}/data/gfx/new save.dat", storage.game_dir().display());
        for name in ["data/gfx/new save.dat", r"DATA\\gfx\.\x\..\NEW SAVE.dat", &absolute] {
            assert_eq!(contents(&storage, name).unwrap(), b"1", "{}", name);
        }
        replace(&storage, "data/gfx/new save.dat", b"2");
        assert_eq!(contents(&storage, r"Data\GFX\New Save.DAT").unwrap(), b"2");
        assert_eq!(contents(&storage, "data/gfx/PICTURE").unwrap(), b"picture");
    }

    #[test]
    fn names_which_lead_out_of_the_folders() {
        let folders = Folders::new("escape");
        fs::write(folders.0.join("outside"), b"secret").unwrap();
        let storage = folders.start();
        assert!(fs::write(storage.path("../new"), b"").is_err());
        let absolute = folders.0.join("outside");
        for name in ["../outside", r"data\..\..\outside", absolute.to_str().unwrap(), r"C:\outside", ""] {
            assert!(!storage.is_file(name), "{}", name);
            for mode in [Open::Existing, Open::Create, Open::Truncate] {
                assert!(storage.open(name, mode).is_err(), "{}", name);
            }
            assert!(storage.rename(SAVE, name).is_err());
            assert!(storage.copy(SAVE, name).is_err());
        }
        assert_eq!(fs::read(absolute).unwrap(), b"secret");
    }

    #[test]
    fn backup_replaces_a_lost_or_empty_file() {
        let folders = Folders::new("backup");
        let storage = folders.start();
        replace(&storage, SAVE, b"1");
        replace(&storage, SAVE, b"2");
        fs::write(folders.saved(SAVE), b"").unwrap();
        assert_eq!(contents(&storage, SAVE).unwrap(), b"1");

        replace(&storage, SAVE, b"3");
        fs::remove_file(folders.saved(SAVE)).unwrap();
        assert_eq!(contents(&storage, r"DATA\gfx\Beetlee.jpg").unwrap(), b"1");
    }

    #[test]
    fn deleted_files_stay_deleted() {
        let folders = Folders::new("delete");
        let storage = folders.start();
        replace(&storage, SAVE, b"1");
        replace(&storage, SAVE, b"2");
        storage.delete(SAVE).unwrap();
        for storage in [storage, folders.start()] {
            assert_eq!(contents(&storage, SAVE).unwrap_err().kind(), io::ErrorKind::NotFound);
            assert_eq!(storage.list("data/gfx"), [("Picture".into(), false)]);
        }
        let storage = folders.start();
        replace(&storage, SAVE, b"3");
        assert_eq!(contents(&storage, SAVE).unwrap(), b"3");
    }

    #[test]
    fn files_of_the_game_are_renamed_until_the_end() {
        let folders = Folders::new("rename-game");
        let storage = folders.start();
        storage.rename("data/gfx/picture", "data/gfx/picture.png").unwrap();
        assert!(!storage.is_file("data/gfx/picture"));
        replace(&storage, "data/gfx/picture.png", b"broken");
        assert_eq!(contents(&storage, "data/gfx/PICTURE.png").unwrap(), b"broken");
        assert_eq!(storage.list(r"data\gfx"), [("beetlee.jpg".into(), false), ("picture.png".into(), false)]);
        // Back again, as the original game does with all of its pictures
        storage.rename("data/gfx/picture.png", "data/gfx/picture").unwrap();
        assert_eq!(contents(&storage, "data/gfx/picture").unwrap(), b"broken");
        assert!(!storage.is_file("data/gfx/picture.png"));
        assert_eq!(contents(&folders.start(), "data/gfx/picture").unwrap(), b"picture");
        assert!(!folders.start().is_file("data/gfx/picture.png"));
    }

    #[test]
    fn saves_are_renamed_forever() {
        let folders = Folders::new("rename-save");
        let storage = folders.start();
        replace(&storage, SAVE, b"1");
        replace(&storage, SAVE, b"2");
        storage.rename(SAVE, "new").unwrap();
        // The new name is taken now
        replace(&storage, "other", b"other");
        storage.rename("other", "new").unwrap();
        let storage = folders.start();
        assert!(!storage.is_file(SAVE));
        assert_eq!(contents(&storage, "new").unwrap(), b"2");
        assert_eq!(contents(&storage, "other").unwrap(), b"other");
    }

    #[test]
    fn handles_of_the_same_file_share_it() {
        let folders = Folders::new("share");
        let storage = folders.start();
        let mut never_closed = storage.open(SAVE, Open::Create).unwrap();
        replace(&storage, SAVE, b"12345678");
        never_closed.write_all(b"X").unwrap();
        assert_eq!(contents(&storage, SAVE).unwrap(), b"X2345678");
        // Not closed, but saved in the frame after
        storage.save_changes();
        storage.save_changes();
        assert_eq!(fs::read(folders.saved(SAVE)).unwrap(), b"X2345678");
    }

    /// The PS5 is like that: files can be used there, but the save folder can't be listed.
    #[cfg(unix)]
    #[test]
    fn save_folder_that_cannot_be_listed() {
        use std::os::unix::fs::PermissionsExt;
        let folders = Folders::new("no-list");
        drop(folders.start());
        let dirs = ["", "data", "data/gfx"].map(|dir| folders.saved(dir));
        fs::create_dir_all(&dirs[2]).unwrap();
        let set_mode = |mode| dirs.iter().for_each(|dir| fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap());
        set_mode(0o311);
        assert!(fs::read_dir(&dirs[0]).is_err());
        let storage = folders.start();
        replace(&storage, r"Data\GFX\Beetlee.JPG", b"1");
        replace(&storage, SAVE, b"2");
        storage.copy(SAVE, "Copy").unwrap();
        storage.rename("copy", "Renamed").unwrap();
        fs::write(folders.saved(SAVE), b"").unwrap();
        let storage = folders.start();
        let results = [SAVE, "RENAMED"].map(|name| contents(&storage, name));
        storage.delete(SAVE).unwrap();
        let deleted = contents(&folders.start(), SAVE).is_err();
        set_mode(0o755);
        assert_eq!(results.map(Result::unwrap), [b"1", b"2"]);
        assert!(deleted);
    }

    /// That's how `install.rs` leaves a game on the PS5
    #[cfg(unix)]
    #[test]
    fn game_in_a_save_folder_that_cannot_be_listed() {
        use std::os::unix::fs::PermissionsExt;
        let folders = Folders::new("installed");
        let game = folders.saved(INSTALLED);
        fs::create_dir_all(folders.saved("")).unwrap();
        fs::rename(folders.0.join("game"), &game).unwrap();
        fs::write(game.join("Game.exe"), b"exe").unwrap();
        fs::write(game.join(INDEX), format!("Game.exe\n{}\ndata/gfx/Picture", SAVE)).unwrap();
        let dirs = [folders.saved(""), game.clone(), game.join("data"), game.join("data/gfx")];
        let set_mode = |mode| dirs.iter().for_each(|dir| fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap());
        set_mode(0o311);
        let start = || Storage::new(&game, &folders.saved("")).unwrap();
        let storage = start();
        let absolute = format!("{}/DATA/gfx/picture", game.display());
        let read = ["data\\GFX\\PICTURE", &absolute].map(|name| contents(&storage, name));
        let lists = ["", "Data/gfx"].map(|folder| storage.list(folder));
        let is_dir = ["data", "DATA/GFX", "game.exe", "none"].map(|name| storage.is_dir(name));
        replace(&storage, SAVE, b"saved");
        storage.delete("data/gfx/picture").unwrap();
        let storage = start();
        let after = (contents(&storage, SAVE), storage.is_file("data/gfx/picture"));
        set_mode(0o755);
        assert_eq!(read.map(Result::unwrap), [b"picture", b"picture"]);
        let list = |names: &[(&str, bool)]| names.iter().map(|&(name, dir)| (name.into(), dir)).collect::<Vec<_>>();
        assert_eq!(lists, [list(&[("Game.exe", false), ("data", true)]), list(&[("Picture", false), ("beetlee.jpg", false)])]);
        assert_eq!(is_dir, [true, true, false, false]);
        assert_eq!(after.0.unwrap(), b"saved");
        assert!(!after.1);
        assert_eq!(fs::read(folders.saved(SAVE)).unwrap(), b"saved");
        // The installed files never change
        assert_eq!(fs::read(game.join(SAVE)).unwrap(), b"original");
        assert_eq!(fs::read(game.join("data/gfx/Picture")).unwrap(), b"picture");
    }

    #[test]
    fn failing_to_write_is_logged() {
        let folders = Folders::new("failure");
        let storage = folders.start();
        // A file where the folder has to be
        fs::write(folders.saved("data"), b"in the way").unwrap();
        let mut file = storage.open(SAVE, Open::Create).unwrap();
        file.write_all(b"X").unwrap();
        storage.save_changes();
        storage.save_changes();
        drop(file);
        assert!(fs::read_to_string(folders.saved(LOG_FILE)).unwrap().contains("could not save"));
        // It works again as soon as the reason is gone
        fs::remove_file(folders.saved("data")).unwrap();
        replace(&storage, SAVE, b"1");
        assert_eq!(contents(&folders.start(), SAVE).unwrap(), b"1");
    }

    /// Not a test by itself: what `killed_at_any_time` starts and kills
    #[test]
    fn child() {
        let Ok(root) = std::env::var(CHILD) else { return };
        let (root, forever) = match root.strip_suffix("?forever") {
            Some(root) => (root, true),
            None => (root.as_str(), false),
        };
        let storage = Storage::new(&Path::new(root).join("game"), &Path::new(root).join("save")).unwrap();
        let mut file = storage.open(SAVE, Open::Create).unwrap();
        file.write_all(b"half").unwrap();
        fs::write(Path::new(root).join("ready"), b"").unwrap();
        if forever {
            drop(file);
            for i in 0u8.. {
                replace(&storage, SAVE, &vec![i; 100_000]);
            }
        }
        std::thread::sleep(Duration::from_secs(60));
    }

    fn kill_child(folders: &Folders, forever: bool, delay: Duration) {
        let ready = folders.0.join("ready");
        let _ = fs::remove_file(&ready);
        let root = folders.0.to_str().unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "storage::tests::child"])
            .env(CHILD, format!("{}{}", root, if forever { "?forever" } else { "" }))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        while !ready.exists() {
            assert!(child.try_wait().unwrap().is_none(), "the child ended by itself");
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(delay);
        // SIGKILL
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn killed_between_write_and_close() {
        let folders = Folders::new("kill");
        kill_child(&folders, false, Duration::ZERO);
        assert_eq!(contents(&folders.start(), SAVE).unwrap(), b"original");

        replace(&folders.start(), SAVE, b"saved before");
        kill_child(&folders, false, Duration::ZERO);
        assert_eq!(contents(&folders.start(), SAVE).unwrap(), b"saved before");
    }

    #[test]
    fn killed_at_any_time() {
        let folders = Folders::new("kill-forever");
        for i in 0..25 {
            kill_child(&folders, true, Duration::from_micros(5_000 + i * 1_370));
            let data = contents(&folders.start(), SAVE).unwrap();
            // Either from the loop or, if it was too early for that, from before it
            let whole = data.len() == 100_000 && data.iter().all(|&byte| byte == data[0]);
            assert!(whole || data == b"halfinal", "{} bytes", data.len());
        }
    }
}
