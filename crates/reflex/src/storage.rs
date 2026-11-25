extern crate alloc;
#[cfg(not(target_os = "none"))]
extern crate std;

use alloc::{format, string::String, vec::Vec};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Storage failures; display messages are suitable for the application status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("Invalid save path")]
    InvalidSavePath,
    #[error("Invalid save folder")]
    InvalidSaveFolder,
    #[error("Cannot create save folder")]
    CannotCreateSaveFolder,
    #[error("Invalid save file")]
    InvalidSaveFile,
    #[error("Invalid save checksum")]
    InvalidSaveChecksum,
    #[error("Save counter exhausted")]
    SaveCounterExhausted,
    #[error("Cannot encode saved data")]
    CannotEncodeSavedData,
    #[error("Saved data is too large")]
    SavedDataTooLarge,
    #[error("Cannot open save folder")]
    CannotOpenSaveFolder,
    #[error("Invalid directory entry")]
    InvalidDirectoryEntry,
    #[error("Save path is a folder")]
    SavePathIsDirectory,
    #[error("File is too large")]
    FileTooLarge,
    #[error("Invalid file path")]
    InvalidFilePath,
    #[error("Cannot open save file")]
    CannotOpenSaveFile,
    #[error("Cannot read file")]
    CannotReadFile,
    #[error("File was truncated")]
    FileTruncated,
    #[error("Cannot close file")]
    CannotCloseFile,
    #[error("Cannot close existing save")]
    CannotCloseExistingSave,
    #[error("Save already exists. Reopen app")]
    SaveAlreadyExists,
    #[error("Cannot create save file")]
    CannotCreateSaveFile,
    #[error("Cannot write save file")]
    CannotWriteSaveFile,
    #[error("Cannot flush save file")]
    CannotFlushSaveFile,
    #[error("Cannot close save file")]
    CannotCloseSaveFile,
    #[error("Cannot open file")]
    CannotOpenFile,
}

const MAX_FILE: usize = 2 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u8,
    generation: u64,
    digest: [u8; 32],
    data: Vec<u8>,
}

/// Write the inactive snapshot first; a failed write never truncates the active save.
pub struct Store {
    prefix: String,
    generation: u64,
    active: usize,
    pub recovered: bool,
}
impl Store {
    pub fn open(prefix: String) -> Result<(Self, Option<Vec<u8>>), Error> {
        #[cfg(target_os = "none")]
        {
            use crate::fs;
            use alloc::ffi::CString;
            let (parent, _) = prefix.rsplit_once('\\').ok_or(Error::InvalidSavePath)?;
            let parent = CString::new(parent).map_err(|_| Error::InvalidSaveFolder)?;
            if unsafe { fs::Directory::open(&parent) }.is_none() {
                unsafe { fs::create_dir(&parent) }.map_err(|_| Error::CannotCreateSaveFolder)?;
            }
        }
        let mut latest: Option<(usize, Record)> = None;
        let mut error = None;
        for slot in 0..2 {
            match Self::read_slot(&format!("{prefix}.{slot}.json")) {
                Ok(Some(record)) => {
                    if latest
                        .as_ref()
                        .is_none_or(|(_, old)| record.generation > old.generation)
                    {
                        latest = Some((slot, record));
                    }
                }
                Ok(None) => {}
                Err(cause) => error = Some(cause),
            }
        }
        if latest.is_none()
            && let Some(error) = error
        {
            return Err(error);
        }
        let (active, generation, data) = match latest {
            Some((slot, record)) => (slot, record.generation, Some(record.data)),
            None => (1, 0, None),
        };
        Ok((
            Self {
                prefix,
                generation,
                active,
                recovered: error.is_some(),
            },
            data,
        ))
    }
    fn read_slot(path: &str) -> Result<Option<Record>, Error> {
        let Some(bytes) = read(path, MAX_FILE)? else {
            return Ok(None);
        };
        let record: Record = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidSaveFile)?;
        if record.version != 1 || record.digest != <[u8; 32]>::from(Sha256::digest(&record.data)) {
            return Err(Error::InvalidSaveChecksum);
        }
        Ok(Some(record))
    }
    pub fn save(&mut self, data: &[u8]) -> Result<(), Error> {
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(Error::SaveCounterExhausted)?;
        let record = Record {
            version: 1,
            generation,
            digest: Sha256::digest(data).into(),
            data: data.to_vec(),
        };
        let bytes = serde_json::to_vec(&record).map_err(|_| Error::CannotEncodeSavedData)?;
        if bytes.len() > MAX_FILE {
            return Err(Error::SavedDataTooLarge);
        }
        let slot = 1 - self.active;
        write(
            &format!("{}.{slot}.json", self.prefix),
            &bytes,
            self.generation != 0,
        )?;
        self.generation = generation;
        self.active = slot;
        self.recovered = false;
        Ok(())
    }
}

#[cfg(target_os = "none")]
pub fn read(path: &str, limit: usize) -> Result<Option<Vec<u8>>, Error> {
    use crate::fs;
    use alloc::ffi::CString;
    use core::ffi::CStr;
    // Use directory entries for both presence and size, without assuming stat's missing-file code.
    let (parent, name) = path.rsplit_once('\\').ok_or(Error::InvalidSavePath)?;
    let parent = CString::new(parent).map_err(|_| Error::InvalidSaveFolder)?;
    let mut directory =
        unsafe { fs::Directory::open(&parent) }.ok_or(Error::CannotOpenSaveFolder)?;
    let mut size = None;
    while let Some(entry) = directory.read() {
        let entry_name =
            CStr::from_bytes_until_nul(&entry.name).map_err(|_| Error::InvalidDirectoryEntry)?;
        if entry_name.to_bytes().eq_ignore_ascii_case(name.as_bytes()) {
            if entry.kind == 2 {
                return Err(Error::SavePathIsDirectory);
            }
            size = Some(entry.size as usize);
            break;
        }
    }
    drop(directory);
    let Some(size) = size else {
        return Ok(None);
    };
    if size > limit {
        return Err(Error::FileTooLarge);
    }
    let path = CString::new(path).map_err(|_| Error::InvalidFilePath)?;
    let mut file = unsafe { fs::File::open(&path) }.ok_or(Error::CannotOpenSaveFile)?;
    let mut bytes = alloc::vec![0; size];
    let mut offset = 0;
    while offset < size {
        let count = file
            .read(&mut bytes[offset..])
            .map_err(|_| Error::CannotReadFile)?;
        if count == 0 {
            return Err(Error::FileTruncated);
        }
        offset += count;
    }
    file.close().map_err(|_| Error::CannotCloseFile)?;
    Ok(Some(bytes))
}
#[cfg(target_os = "none")]
fn write(path: &str, data: &[u8], replace: bool) -> Result<(), Error> {
    use crate::fs;
    use alloc::ffi::CString;
    let path = CString::new(path).map_err(|_| Error::InvalidFilePath)?;
    if !replace && let Some(file) = unsafe { fs::File::open(&path) } {
        file.close().map_err(|_| Error::CannotCloseExistingSave)?;
        return Err(Error::SaveAlreadyExists);
    }
    let mut file = unsafe { fs::File::create(&path) }.ok_or(Error::CannotCreateSaveFile)?;
    file.write(data).map_err(|_| Error::CannotWriteSaveFile)?;
    file.flush().map_err(|_| Error::CannotFlushSaveFile)?;
    file.close().map_err(|_| Error::CannotCloseSaveFile)
}
#[cfg(not(target_os = "none"))]
pub fn read(path: &str, limit: usize) -> Result<Option<Vec<u8>>, Error> {
    use std::{fs, io::Read};
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error::CannotOpenFile),
    };
    let mut bytes = Vec::new();
    (&mut file)
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::CannotReadFile)?;
    if bytes.len() > limit {
        return Err(Error::FileTooLarge);
    }
    Ok(Some(bytes))
}
#[cfg(not(target_os = "none"))]
fn write(path: &str, data: &[u8], replace: bool) -> Result<(), Error> {
    use std::{fs, io::Write};
    let mut options = fs::OpenOptions::new();
    options.write(true);
    if replace {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    let mut file = options
        .open(path)
        .map_err(|_| Error::CannotCreateSaveFile)?;
    file.write_all(data)
        .map_err(|_| Error::CannotWriteSaveFile)?;
    file.sync_all().map_err(|_| Error::CannotFlushSaveFile)
}
