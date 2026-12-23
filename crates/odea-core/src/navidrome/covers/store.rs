//! Disposable cover files, least recently used first out. File names are hashes, so
//! neither the server, the account nor the cover ID is readable from the directory.
use crate::navidrome::api::CoverSize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime},
};

const LIMIT: u64 = 256 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"ODEACVR1";
const DIGEST: usize = 32;
const MAX_ETAG: usize = 256;
const MAX_FILE: u64 = crate::navidrome::api::MAX_COVER as u64 + 1024;
/// Small files still occupy a filesystem block.
const BLOCK: u64 = 4096;
/// Reads only rewrite the timestamp that orders eviction once it is this old.
const TOUCH: Duration = Duration::from_secs(60 * 60);

pub(super) struct Saved {
    pub bytes: Arc<[u8]>,
    pub etag: Option<String>,
    /// The first read of an ID whose content can change. Later reads this session trust the answer.
    pub revalidate: bool,
}

struct Entry {
    size: u64,
    used: SystemTime,
    checked: bool,
}

#[derive(Default)]
struct State {
    loaded: bool,
    entries: HashMap<String, Entry>,
    bytes: u64,
}

impl State {
    fn insert(&mut self, key: String, entry: Entry) {
        self.bytes += entry.size;
        if let Some(old) = self.entries.insert(key, entry) {
            self.bytes -= old.size;
        }
    }
    fn remove(&mut self, key: &str) {
        if let Some(old) = self.entries.remove(key) {
            self.bytes -= old.size;
        }
    }
}

/// Every method does file work. Call them on a blocking worker.
pub(super) struct Store {
    root: PathBuf,
    limit: u64,
    state: Mutex<State>,
}

/// Navidrome ends an ID with the hash of its image, which makes that ID immutable.
pub(super) fn content_addressed(id: &str) -> bool {
    id.rsplit_once('_').is_some_and(|(name, hash)| {
        !name.is_empty()
            && hash.len() == 16
            && hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

pub(super) fn key(scope: &str, id: &str, size: CoverSize) -> String {
    let mut hash = Sha256::new();
    for field in [scope, id] {
        hash.update((field.len() as u64).to_le_bytes());
        hash.update(field.as_bytes());
    }
    hash.update(size.pixels().to_le_bytes());
    format!("{:x}", hash.finalize())
}

fn charge(length: u64) -> u64 {
    length.div_ceil(BLOCK) * BLOCK
}

fn encode(bytes: &[u8], etag: Option<&str>) -> Vec<u8> {
    let etag = etag.unwrap_or_default().as_bytes();
    let mut file = Vec::with_capacity(MAGIC.len() + DIGEST + 2 + etag.len() + bytes.len());
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(&[0; DIGEST]);
    file.extend_from_slice(&(etag.len() as u16).to_le_bytes());
    file.extend_from_slice(etag);
    file.extend_from_slice(bytes);
    let digest = Sha256::digest(&file[MAGIC.len() + DIGEST..]);
    file[MAGIC.len()..MAGIC.len() + DIGEST].copy_from_slice(&digest);
    file
}

fn decode(file: &[u8]) -> Option<(Arc<[u8]>, Option<String>)> {
    let file = file.strip_prefix(MAGIC)?;
    let (digest, body) = file.split_at_checked(DIGEST)?;
    if Sha256::digest(body).as_slice() != digest {
        return None;
    }
    let (length, body) = body.split_first_chunk::<2>()?;
    let (etag, bytes) = body.split_at_checked(u16::from_le_bytes(*length).into())?;
    let etag = std::str::from_utf8(etag).ok()?;
    Some((bytes.into(), (!etag.is_empty()).then(|| etag.to_owned())))
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self::with_limit(root, LIMIT)
    }

    fn with_limit(root: PathBuf, limit: u64) -> Self {
        Self {
            root,
            limit,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if !state.loaded {
            state.loaded = true;
            for file in std::fs::read_dir(&self.root)
                .into_iter()
                .flatten()
                .flatten()
            {
                let Ok(metadata) = file.metadata() else {
                    continue;
                };
                let name = file.file_name().to_string_lossy().into_owned();
                if !metadata.is_file() || name.len() != 64 {
                    let _ = std::fs::remove_file(file.path());
                    continue;
                }
                state.insert(
                    name,
                    Entry {
                        size: charge(metadata.len()),
                        used: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                        checked: false,
                    },
                );
            }
        }
        state
    }

    pub fn read(&self, key: &str, mutable: bool) -> Option<Saved> {
        use std::io::Read;
        if !self.state().entries.contains_key(key) {
            return None;
        }
        let path = self.root.join(key);
        let mut file = Vec::new();
        let opened = std::fs::File::open(&path)
            .and_then(|f| f.take(MAX_FILE + 1).read_to_end(&mut file))
            .is_ok_and(|length| length as u64 <= MAX_FILE);
        let Some((bytes, etag)) = opened.then(|| decode(&file)).flatten() else {
            self.remove(key);
            return None;
        };
        let now = SystemTime::now();
        let mut state = self.state();
        let entry = state.entries.get_mut(key)?;
        let touch = now
            .duration_since(entry.used)
            .is_ok_and(|elapsed| elapsed >= TOUCH);
        entry.used = now;
        let revalidate = mutable && !std::mem::replace(&mut entry.checked, mutable);
        drop(state);
        if touch && let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) {
            let _ = file.set_modified(now);
        }
        Some(Saved {
            bytes,
            etag,
            revalidate,
        })
    }

    /// Losing a cover only costs a later request, so failures stay silent.
    pub fn write(&self, key: &str, bytes: &[u8], etag: Option<&str>) {
        let file = encode(bytes, etag.filter(|etag| etag.len() <= MAX_ETAG));
        let size = charge(file.len() as u64);
        if size > self.limit {
            return;
        }
        let temporary = self
            .root
            .join(format!("{key}.{:016x}.tmp", rand::random::<u64>()));
        // The digest exposes a write torn by a crash. No sync is needed for disposable art.
        let written = std::fs::create_dir_all(&self.root)
            .and_then(|()| std::fs::write(&temporary, file))
            .and_then(|()| crate::util::replace_file(&temporary, &self.root.join(key)));
        if written.is_err() {
            let _ = std::fs::remove_file(temporary);
            return;
        }
        let mut state = self.state();
        state.insert(
            key.to_owned(),
            Entry {
                size,
                used: SystemTime::now(),
                checked: true,
            },
        );
        while state.bytes > self.limit {
            let Some(oldest) = state
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            let _ = std::fs::remove_file(self.root.join(&oldest));
            state.remove(&oldest);
        }
    }

    pub fn remove(&self, key: &str) {
        let _ = std::fs::remove_file(self.root.join(key));
        self.state().remove(key);
    }

    pub fn clear(&self) {
        let mut state = self.state();
        for key in std::mem::take(&mut state.entries).into_keys() {
            let _ = std::fs::remove_file(self.root.join(key));
        }
        state.bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Root(PathBuf);
    impl Root {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("odea-covers-{:016x}", rand::random::<u64>())))
        }
        fn files(&self) -> Vec<String> {
            std::fs::read_dir(&self.0)
                .into_iter()
                .flatten()
                .flatten()
                .map(|file| file.file_name().to_string_lossy().into_owned())
                .collect()
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_a_sixteen_digit_content_hash_makes_an_id_immutable() {
        assert!(content_addressed("al-4fZ_0123456789abcdef"));
        for id in [
            "dc-album:1",
            "al-4fZ_65a1b2c3",
            "al-4fZ_0123456789ABCDEF",
            "al-4fZ_0123456789abcdefa",
            "_0123456789abcdef",
            "",
        ] {
            assert!(!content_addressed(id), "{id}");
        }
    }

    #[test]
    fn saved_covers_survive_restart_and_are_scoped_without_readable_names() {
        let root = Root::new();
        let name = key("account", "al-secret", CoverSize::Sleeve);
        for other in [
            key("other", "al-secret", CoverSize::Sleeve),
            key("account", "al-other", CoverSize::Sleeve),
            key("account", "al-secret", CoverSize::Detail),
        ] {
            assert_ne!(name, other);
        }
        Store::new(root.0.clone()).write(&name, b"image", Some("\"tag\""));
        assert_eq!(root.files(), std::slice::from_ref(&name));
        let store = Store::new(root.0.clone());
        let saved = store.read(&name, true).unwrap();
        assert_eq!(&*saved.bytes, b"image");
        assert_eq!(saved.etag.as_deref(), Some("\"tag\""));
        assert!(saved.revalidate);
        assert!(!store.read(&name, true).unwrap().revalidate);
        store.clear();
        assert!(root.files().is_empty());
        assert!(store.read(&name, true).is_none());
    }

    #[test]
    fn damaged_and_abandoned_files_are_discarded() {
        let root = Root::new();
        let names: Vec<_> = ["cut", "flipped", "empty", "foreign"]
            .map(|id| key("a", id, CoverSize::Sleeve))
            .into();
        let store = Store::new(root.0.clone());
        for name in &names {
            store.write(name, b"a cover image", None);
        }
        let file = std::fs::read(root.0.join(&names[0])).unwrap();
        std::fs::write(root.0.join(&names[0]), &file[..file.len() - 1]).unwrap();
        let mut flipped = file.clone();
        *flipped.last_mut().unwrap() ^= 1;
        std::fs::write(root.0.join(&names[1]), flipped).unwrap();
        std::fs::write(root.0.join(&names[2]), b"").unwrap();
        std::fs::write(root.0.join(&names[3]), b"not a cover").unwrap();
        std::fs::write(root.0.join("interrupted.tmp"), b"part").unwrap();
        let store = Store::new(root.0.clone());
        for name in &names {
            assert!(store.read(name, false).is_none());
        }
        assert!(root.files().is_empty());
    }

    #[test]
    fn the_least_recently_viewed_cover_leaves_first() {
        let root = Root::new();
        let store = Store::with_limit(root.0.clone(), 3 * BLOCK);
        let name = |letter: &str| letter.repeat(64);
        for letter in ["a", "b", "c"] {
            store.write(&name(letter), b"image", None);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(store.read(&name("a"), false).is_some());
        store.write(&name("d"), b"image", None);
        let mut files = root.files();
        files.sort();
        assert_eq!(files, [name("a"), name("c"), name("d")]);
        store.write(&name("e"), &vec![0; 4 * BLOCK as usize], None);
        assert_eq!(root.files().len(), 3);
    }

    #[test]
    fn an_unusable_directory_only_misses() {
        let root = Root::new();
        std::fs::write(&root.0, b"a file, not a directory").unwrap();
        let store = Store::new(root.0.clone());
        store.write("a", b"image", None);
        assert!(store.read("a", false).is_none());
        store.clear();
        std::fs::remove_file(&root.0).unwrap();
    }
}
