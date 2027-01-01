//! Downloads New Super Mario Forever 2012 (the "Slightly-Fixed Edition") and unpacks it. For the PS5, where `setup.rs` is
//! what the player sees of it.
//!
//! The ZIP is only held in memory, and nothing is written before its checksum is right. The list of the files
//! (`storage::INDEX`) is written last: without it the game isn't installed, whatever else is there.

use crate::storage;
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    ffi::{c_char, c_int, c_void, CString},
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
    slice,
};

pub const GAME: &str = "NSMFSlightlyFixed.exe";
/// How large the ZIP and what's in it are, in bytes
pub const DOWNLOAD_SIZE: usize = 100_938_267;
pub const INSTALLED_SIZE: usize = 106_806_994;

const URL: &str =
    "https://github.com/CST1229/NSMF2012SlightlyFixed/releases/download/v1.1.1/NSMFSlightlyFixed-v1.1.1.zip";
const SHA256: &str = "27205401a6d5bdaf17ecde2c9fc75486da237d7e20474caac907fca553d8bb81";

/// Takes the next piece of a download. Anything but 0 ends the download.
pub type Chunk = extern "C" fn(user: *mut c_void, data: *const c_void, size: usize) -> c_int;
/// Gives what is at a URL to `chunk`. The result is 0, the server's answer if it wasn't 200, or a negative error.
pub type Download = extern "C" fn(url: *const c_char, chunk: Chunk, user: *mut c_void) -> c_int;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Downloading,
    Checking,
    Unpacking,
}

#[derive(Debug)]
pub enum Error {
    /// What `Download` gave, or 0 if it ended too early
    Download(c_int),
    WrongFile,
    DiskFull,
    Other(String),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        match error.raw_os_error() {
            Some(libc::ENOSPC | libc::EDQUOT) => Self::DiskFull,
            _ => Self::Other(error.to_string()),
        }
    }
}

pub fn is_installed(folder: &Path) -> bool {
    folder.join(storage::INDEX).is_file()
}

/// Installs the game to a folder. `zip` is empty at first, and keeps the right ZIP for another try if something fails
/// after the download. `report` is told how many bytes of a step are done.
pub fn install(
    download: Download,
    zip: &mut Vec<u8>,
    folder: &Path,
    report: &mut dyn FnMut(Step, usize),
) -> Result<(), Error> {
    if zip.is_empty() {
        let data = fetch(download, report)?;
        report(Step::Checking, 0);
        if hex::encode(Sha256::digest(&data)) != SHA256 {
            return Err(Error::WrongFile)
        }
        *zip = data;
    }
    unpack(zip, folder, &mut |done| report(Step::Unpacking, done))
}

fn fetch(download: Download, report: &mut dyn FnMut(Step, usize)) -> Result<Vec<u8>, Error> {
    struct Body<'a> {
        data: Vec<u8>,
        too_long: bool,
        report: &'a mut dyn FnMut(Step, usize),
    }

    extern "C" fn chunk(user: *mut c_void, data: *const c_void, size: usize) -> c_int {
        // `user` is the body below, and nothing else uses it until the download is over
        let (body, data) = unsafe { (&mut *user.cast::<Body>(), slice::from_raw_parts(data.cast::<u8>(), size)) };
        body.too_long = size > DOWNLOAD_SIZE - body.data.len();
        if !body.too_long {
            body.data.extend_from_slice(data);
            (body.report)(Step::Downloading, body.data.len());
        }
        body.too_long.into()
    }

    report(Step::Downloading, 0);
    let url = CString::new(URL).expect("there's no 0 in it");
    let mut body = Body { data: Vec::with_capacity(DOWNLOAD_SIZE), too_long: false, report };
    let result = download(url.as_ptr(), chunk, (&mut body as *mut Body).cast());
    if body.too_long {
        Err(Error::WrongFile)
    } else if result != 0 || body.data.len() < DOWNLOAD_SIZE {
        Err(Error::Download(result))
    } else {
        Ok(body.data)
    }
}

struct Entry<'a> {
    name: &'a str,
    deflated: bool,
    packed: &'a [u8],
    size: usize,
    crc: u32,
}

/// The files in a ZIP. None if it's damaged, or if a name leads out of the folder it's unpacked to.
fn entries(zip: &[u8]) -> Option<Vec<Entry>> {
    let part = |at: usize, size: usize| zip.get(at..at.checked_add(size)?);
    let u16_at = |at: usize| part(at, 2).map(|bytes| usize::from(u16::from_le_bytes([bytes[0], bytes[1]])));
    let u32_at = |at: usize| part(at, 4).map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));

    let end = zip.windows(4).rposition(|bytes| bytes == b"PK\x05\x06")?;
    let mut at = u32_at(end + 16)? as usize;
    let mut entries = Vec::new();
    for _ in 0..u16_at(end + 10)? {
        if part(at, 4)? != b"PK\x01\x02" {
            return None
        }
        let name_size = u16_at(at + 28)?;
        let name = std::str::from_utf8(part(at + 46, name_size)?).ok()?;
        // The folders are made for the files in them
        if !name.ends_with('/') {
            if name.contains(['\\', ':', '\0', '\n']) || name.split('/').any(|part| matches!(part, "" | "." | "..")) {
                return None
            }
            let deflated = match u16_at(at + 10)? {
                0 => false,
                8 => true,
                _ => return None,
            };
            let local = u32_at(at + 42)? as usize;
            let data = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
            let packed = part(data, u32_at(at + 20)? as usize)?;
            entries.push(Entry { name, deflated, packed, size: u32_at(at + 24)? as usize, crc: u32_at(at + 16)? });
        }
        at += 46 + name_size + u16_at(at + 30)? + u16_at(at + 32)?;
    }
    Some(entries)
}

fn unpack(zip: &[u8], folder: &Path, report: &mut dyn FnMut(usize)) -> Result<(), Error> {
    let damaged = || Error::Other("the ZIP is damaged".into());
    let entries = entries(zip).ok_or_else(damaged)?;
    let mut done = 0;
    report(done);
    for entry in &entries {
        let data = if entry.deflated {
            let mut data = Vec::with_capacity(entry.size);
            flate2::read::DeflateDecoder::new(entry.packed).take(entry.size as u64 + 1).read_to_end(&mut data)?;
            Cow::Owned(data)
        } else {
            Cow::Borrowed(entry.packed)
        };
        let mut crc = flate2::Crc::new();
        crc.update(&data);
        if data.len() != entry.size || crc.sum() != entry.crc {
            return Err(damaged())
        }
        let path = folder.join(entry.name);
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        let mut file = File::create(path)?;
        file.write_all(&data)?;
        file.sync_all()?;
        done += entry.size;
        report(done);
    }
    let names: Vec<_> = entries.iter().map(|entry| entry.name).collect();
    Ok(storage::write_safely(&folder.join(storage::INDEX), names.join("\n").as_bytes(), false)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ZIP with one file, which isn't compressed
    fn zip(name: &str, data: &[u8]) -> Vec<u8> {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let mut about = vec![0; 6];
        about.extend(crc.sum().to_le_bytes());
        about.extend([(data.len() as u32).to_le_bytes(); 2].concat());
        about.extend([name.len() as u8, 0, 0, 0]);
        let local = [b"PK\x03\x04\x0a\0", &[0; 2][..], &about, name.as_bytes(), data].concat();
        let central = [b"PK\x01\x02\x0a\0\x0a\0", &[0; 2][..], &about, &[0; 14], name.as_bytes()].concat();
        let mut end = b"PK\x05\x06\0\0\0\0\x01\0\x01\0".to_vec();
        end.extend((central.len() as u32).to_le_bytes());
        end.extend((local.len() as u32).to_le_bytes());
        end.extend([0; 2]);
        [local, central, end].concat()
    }

    #[test]
    fn unpacking() {
        let root = std::env::temp_dir().join(format!("opengmk-install-{}", std::process::id()));
        let folder = root.join("save/.game");
        unpack(&zip("data/A b.txt", b"hello"), &folder, &mut |_| ()).unwrap();
        assert_eq!(fs::read(folder.join("data/A b.txt")).unwrap(), b"hello");
        assert_eq!(fs::read_to_string(folder.join(storage::INDEX)).unwrap(), "data/A b.txt");

        fs::remove_dir_all(&root).unwrap();
        let mut wrong: Vec<_> = ["../out", "a/../../out", "/out", "a//b", "..\\out", "C:out", "", "./a"]
            .into_iter()
            .map(|name| zip(name, b"hello"))
            .collect();
        let mut damaged = zip("a", b"hello");
        // The first letter of what's in the file
        damaged[31] ^= 1;
        wrong.extend([damaged, zip("a", b"hello")[..60].to_vec(), Vec::new()]);
        for zip in wrong {
            assert!(unpack(&zip, &folder, &mut |_| ()).is_err());
            assert!(!is_installed(&folder));
        }
        assert!(!root.join("save/out").exists() && !root.join("out").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
