//! Local listening-session persistence. Disk and validation work run on workers.
use super::{
    api::{Album, Client, RequestError, Song},
    queue::{Queue, Source, snapshot::Snapshot},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::{BufWriter, Read, Write},
    path::Path,
    sync::Arc,
};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// Songs beyond this many are read from the server again.
pub const MAX_SONGS: usize = 10_000;

fn serialize_arc<T: Serialize, S: serde::Serializer>(
    value: &Arc<T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    value.as_ref().serialize(serializer)
}

fn deserialize_arc<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Arc<T>, D::Error> {
    T::deserialize(deserializer).map(Arc::new)
}

#[derive(Serialize, Deserialize)]
pub struct Session {
    version: u32,
    scope: String,
    #[serde(serialize_with = "serialize_arc", deserialize_with = "deserialize_arc")]
    pub queue: Arc<Snapshot>,
    pub position: f64,
    pub repeat: String,
    pub album: Option<String>,
    pub playlist: Option<String>,
    #[serde(
        default,
        serialize_with = "serialize_arc",
        deserialize_with = "deserialize_arc"
    )]
    pub rows: Arc<Vec<String>>,
    /// Metadata for the sibling file, when it changed. Position updates leave it alone.
    #[serde(skip)]
    pub songs: Option<Vec<Song>>,
}

#[derive(Serialize, Deserialize)]
struct Songs {
    version: u32,
    scope: String,
    songs: Vec<Song>,
}

fn songs_path(path: &Path) -> std::path::PathBuf {
    path.with_extension("songs.json")
}

fn read_bounded(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}

fn write_bounded(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    atomic_write(path, |file| {
        // Buffer JSON fragments and bound the result to what the reader accepts.
        let mut writer = Limited {
            inner: BufWriter::new(file),
            remaining: MAX_BYTES as usize,
        };
        serde_json::to_writer(&mut writer, value).map_err(std::io::Error::other)?;
        writer.flush()
    })
}

fn read_songs(path: &Path, scope: &str) -> Vec<Song> {
    read_bounded(&songs_path(path))
        .and_then(|bytes| serde_json::from_slice::<Songs>(&bytes).ok())
        .filter(|saved| saved.version == VERSION && saved.scope == scope)
        .map_or_else(Vec::new, |saved| saved.songs)
}

/// Removes the queue and its metadata, so nothing about it outlives sign-out.
pub fn remove(path: &Path) -> std::io::Result<()> {
    let gone = |path: &Path| match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    };
    gone(&songs_path(path)).and(gone(path))
}

pub struct Restored {
    pub queue: Queue,
    pub position: f64,
    pub repeat: crate::player::RepeatMode,
    pub album: Option<Album>,
    pub playlist: Option<String>,
    pub rows: Vec<String>,
    /// Songs described by the saved metadata, not by a response from this session.
    pub saved: HashSet<String>,
}

impl Session {
    pub fn new(scope: String, queue: impl Into<Arc<Snapshot>>) -> Self {
        Self {
            version: VERSION,
            scope,
            queue: queue.into(),
            position: 0.0,
            repeat: "off".into(),
            album: None,
            playlist: None,
            rows: Arc::new(Vec::new()),
            songs: None,
        }
    }

    pub fn read(path: &Path, scope: &str) -> Option<Self> {
        let bytes = read_bounded(path)?;
        let session: Self = serde_json::from_slice(&bytes).ok()?;
        (session.scope == scope && session.valid()).then_some(session)
    }

    fn valid(&self) -> bool {
        self.version == VERSION
            && self.queue.valid()
            && self.position.is_finite()
            && (self.rows.is_empty() || self.rows.len() == self.queue.context_len())
            && self.rows.iter().all(|row| row.len() <= 16_384)
            && self.queue.repeats() == (self.repeat == "context")
            && matches!(self.repeat.as_str(), "off" | "context" | "track")
    }

    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        if !self.valid() {
            return Err(std::io::Error::other(
                "Invalid or oversized listening session",
            ));
        }
        if let Some(songs) = &self.songs {
            let saved = SongsRef {
                version: VERSION,
                scope: &self.scope,
                songs,
            };
            // Without metadata the next launch reads the songs from the server.
            if write_bounded(&songs_path(path), &saved).is_err() {
                let _ = std::fs::remove_file(songs_path(path));
            }
        }
        write_bounded(path, self)
    }
}

#[derive(Serialize)]
struct SongsRef<'a> {
    version: u32,
    scope: &'a str,
    songs: &'a [Song],
}

struct Limited<W> {
    inner: W,
    remaining: usize,
}
impl<W: Write> Write for Limited<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.remaining {
            return Err(std::io::Error::other("Listening session is too large"));
        }
        let written = self.inner.write(bytes)?;
        self.remaining -= written;
        Ok(written)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Flush before replacement. An interrupted or failed write leaves the old file readable.
fn atomic_write(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("No state directory"))?;
    std::fs::create_dir_all(parent)?;
    let temporary = path.with_extension("json.tmp");
    let result = (|| {
        let mut file = std::fs::File::create(&temporary)?;
        write(&mut file)?;
        file.sync_all()?;
        crate::util::replace_file(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

pub async fn restore(
    path: std::path::PathBuf,
    client: Client,
    permits: Arc<tokio::sync::Semaphore>,
) -> Result<Option<Restored>, String> {
    let scope = client.scope.clone();
    let Some((saved, metadata)) = tokio::task::spawn_blocking(move || {
        let saved = Session::read(&path, &scope)?;
        Some((saved, read_songs(&path, &scope)))
    })
    .await
    .map_err(|_| "The saved queue could not be read.")?
    else {
        return Ok(None);
    };
    let mut all_ids = saved.queue.song_ids();
    let mut songs: HashMap<_, _> = metadata
        .into_iter()
        .filter(|song| {
            all_ids.contains(&song.id) && song.duration.is_finite() && song.duration >= 0.0
        })
        .map(|song| (song.id.clone(), song))
        .collect();
    // The paused song is about to be opened. The others are checked when they play.
    let mut described: HashSet<String> = songs.keys().cloned().collect();
    for id in saved.queue.playing_order() {
        if !described.remove(id) {
            break;
        }
        let _permit = permits
            .acquire()
            .await
            .map_err(|_| "Queue restoration canceled.")?;
        if let Some(song) = client.song(id).await? {
            songs.insert(song.id.clone(), song);
            break;
        }
        songs.remove(id);
        all_ids.remove(id);
    }
    all_ids.retain(|id| !songs.contains_key(id));
    let wanted: HashSet<&str> = all_ids.iter().map(String::as_str).collect();
    // Batch-fetch the playing album or playlist in one request before falling
    // back to per-song `getSong` lookups for any remaining manual/missing IDs.
    if all_ids.len() > 1 {
        if let Some(album_id) = &saved.album {
            if let Ok(_permit) = permits.acquire().await
                && let Ok(mut album) = client.album(album_id).await
            {
                for mut song in album.song.drain(..) {
                    if song.cover_art.is_none() {
                        song.cover_art.clone_from(&album.cover_art);
                    }
                    if wanted.contains(song.id.as_str())
                        && song.duration.is_finite()
                        && song.duration >= 0.0
                    {
                        songs.insert(song.id.clone(), song);
                    }
                }
            }
        } else if let Some(playlist_id) = saved
            .playlist
            .as_deref()
            .and_then(crate::app::navidrome::decode)
            && let Ok(_permit) = permits.acquire().await
            && let Ok(playlist) = client.playlist(&playlist_id).await
        {
            for song in playlist.songs {
                if wanted.contains(song.id.as_str())
                    && song.duration.is_finite()
                    && song.duration >= 0.0
                {
                    songs.insert(song.id.clone(), song);
                }
            }
        }
    }
    let mut ids = all_ids
        .into_iter()
        .filter(|id| !songs.contains_key(id))
        .collect::<Vec<_>>()
        .into_iter();
    let mut tasks = tokio::task::JoinSet::new();
    // At most four requests/futures, sharing the library's request budget.
    loop {
        while tasks.len() < 4 {
            let Some(id) = ids.next() else {
                break;
            };
            let client = client.clone();
            let permits = permits.clone();
            tasks.spawn(async move {
                let _permit = permits
                    .acquire()
                    .await
                    .map_err(|_| "Queue restoration canceled.")?;
                client.song(&id).await
            });
        }
        let Some(result) = tasks.join_next().await else {
            break;
        };
        if let Some(song) = result.map_err(|_| "Queue restoration canceled.")?? {
            songs.insert(song.id.clone(), song);
        }
    }
    let original = saved.queue.current_id();
    let (mut queue, kept) = Arc::unwrap_or_clone(saved.queue).restore(&songs);
    let pending: Vec<_> = queue
        .upcoming()
        .iter()
        .filter_map(|e| match &e.source {
            Source::Album { id, .. } => Some((e.id, id.clone())),
            _ => None,
        })
        .collect();
    for (token, id) in pending {
        let _permit = permits
            .acquire()
            .await
            .map_err(|_| "Queue restoration canceled.")?;
        let songs = match client.checked_request("getAlbum", &[("id", id)]).await {
            Ok(mut body) => {
                let value = body
                    .as_object_mut()
                    .and_then(|map| map.remove("album"))
                    .ok_or("The server returned an invalid album.")?;
                let mut album: Album = serde_json::from_value(value)
                    .map_err(|_| "The server returned an invalid album.")?;
                album.song.sort_by_key(|s| (s.disc_number, s.track));
                for song in &mut album.song {
                    if song.cover_art.is_none() {
                        song.cover_art.clone_from(&album.cover_art);
                    }
                }
                album.song
            }
            Err(RequestError::Missing) => Vec::new(),
            Err(error) => return Err(error.to_string()),
        };
        queue.resolve(token, songs);
    }
    if queue.current().is_none() {
        queue.advance();
    }
    let position = if queue.current().map(|e| e.id) == original {
        saved.position.max(0.0).min(
            queue
                .current()
                .and_then(|e| queue.song(e))
                .map_or(0.0, |s| s.duration),
        )
    } else {
        0.0
    };
    let album = saved.album.map(|id| {
        let song = queue.context().first().cloned().unwrap_or_default();
        Album {
            id,
            name: song.album,
            artist: song.artist,
            cover_art: song.cover_art,
            credits: song.credits,
            song_count: queue.context().len() as u32,
            ..Default::default()
        }
    });
    Ok(Some(Restored {
        queue,
        position,
        repeat: crate::player::RepeatMode::from_api(&saved.repeat),
        album,
        playlist: saved.playlist,
        rows: kept
            .into_iter()
            .filter_map(|i| saved.rows.get(i).cloned())
            .collect(),
        saved: described,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navidrome::test_server::{Server, response};
    use std::{io::Write, sync::Mutex};
    fn path() -> std::path::PathBuf {
        std::env::temp_dir()
            .join(format!("odea-queue-{}", rand::random::<u64>()))
            .join("session.json")
    }
    fn song(id: &str) -> Song {
        Song {
            id: id.into(),
            duration: 90.0,
            ..Default::default()
        }
    }
    fn client(server: &Server, user: &str) -> Client {
        Client::new(
            &server.url,
            user,
            "dummy".into(),
            &crate::settings::ProxyConfig::Off,
        )
        .unwrap()
    }
    #[test]
    fn interrupted_write_keeps_last_checkpoint_and_corrupt_or_old_files_are_ignored() {
        let path = path();
        let mut q = Queue::default();
        q.start(vec![song("opaque")], 0);
        let saved = Session::new("account".into(), q.snapshot());
        saved.write(&path).unwrap();
        let original = std::fs::read(&path).unwrap();
        assert!(
            atomic_write(&path, |f| {
                f.write_all(b"partial")?;
                Err(std::io::Error::other("interrupted"))
            })
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(Session::read(&path, "another-account").is_none());
        // A crash leaves a temporary file but never replaces the last checkpoint.
        std::fs::write(path.with_extension("json.tmp"), b"interrupted").unwrap();
        assert!(Session::read(&path, "account").is_some());
        for bytes in [b"{".as_slice(), b"{}", b"{\"version\":0}"] {
            std::fs::write(&path, bytes).unwrap();
            assert!(Session::read(&path, "account").is_none());
        }
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
    #[tokio::test]
    async fn restart_validates_each_unique_id_and_clamps_position_without_losing_duplicates() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = calls.clone();
        let server = Server::spawn(move |request| {
            let url = reqwest::Url::parse(&format!(
                "http://localhost{}",
                request.split_whitespace().nth(1).unwrap()
            ))
            .unwrap();
            assert_eq!(url.path(), "/rest/getSong.view");
            let id = url
                .query_pairs()
                .find(|(k, _)| k == "id")
                .unwrap()
                .1
                .into_owned();
            seen.lock().unwrap().push(id.clone());
            let body = if id == "gone" {
                serde_json::json!({"status":"failed","error":{"code":70}})
            } else {
                serde_json::json!({"status":"ok","song":{"id":id,"duration":30,"title":"Fresh title"}})
            };
            response(
                "200 OK",
                "",
                serde_json::to_string(&serde_json::json!({"subsonic-response":body}))
                    .unwrap()
                    .as_bytes(),
            )
        });
        let client = client(&server, "a");
        let path = path();
        let mut queue = Queue::default();
        queue.start(
            vec![song("gone"), song("dup"), song("dup"), song("last")],
            2,
        );
        queue.add(vec![song("manual"), song("manual")], false);
        queue.set_shuffle(true);
        queue.set_repeat_all(true);
        let playing = queue.current().unwrap().id;
        let expected: Vec<_> = queue.upcoming().iter().map(|e| e.id).collect();
        let mut saved = Session::new(client.scope.clone(), queue.snapshot());
        saved.position = 80.0;
        saved.repeat = "context".into();
        saved.rows = Arc::new(vec![
            "gone".into(),
            "dup0".into(),
            "dup1".into(),
            "last".into(),
        ]);
        saved.write(&path).unwrap();
        let restored = restore(
            path.clone(),
            client,
            Arc::new(tokio::sync::Semaphore::new(4)),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(restored.queue.current().unwrap().id, playing);
        assert_eq!(
            restored
                .queue
                .upcoming()
                .iter()
                .map(|e| e.id)
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(restored.position, 30.0);
        assert_eq!(restored.rows, ["dup0", "dup1", "last"]);
        assert_eq!(restored.repeat, crate::player::RepeatMode::Context);
        let mut calls = calls.lock().unwrap().clone();
        calls.sort();
        assert_eq!(calls, ["dup", "gone", "last", "manual"]);
        let file = std::fs::read_to_string(&path).unwrap();
        for secret in ["dummy", "Fresh title", "http://", "stream.view"] {
            assert!(!file.contains(secret));
        }
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
    #[tokio::test]
    async fn saved_metadata_restores_the_queue_and_checks_only_the_playing_song() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = calls.clone();
        let server = Server::spawn(move |request| {
            assert!(request.starts_with("GET /rest/getSong.view?"));
            let id = request.split("&id=").nth(1).unwrap();
            let id = id.split([' ', '&']).next().unwrap().to_owned();
            seen.lock().unwrap().push(id.clone());
            let body = if id.starts_with("gone") {
                serde_json::json!({"status":"failed","error":{"code":70}})
            } else {
                serde_json::json!({"status":"ok","song":{"id":id,"duration":90,"title":"Fresh"}})
            };
            response(
                "200 OK",
                "",
                serde_json::json!({"subsonic-response": body})
                    .to_string()
                    .as_bytes(),
            )
        });
        let client = client(&server, "a");
        let titled = |id: String| Song {
            title: format!("Saved {id}"),
            ..song(&id)
        };
        for gone in [0, 2] {
            let path = path();
            let mut queue = Queue::default();
            let songs: Vec<_> = (0..50)
                .map(|i| titled(format!("{}{i}", if i < gone { "gone" } else { "s" })))
                .collect();
            queue.start(songs, 0);
            queue.add(vec![titled("last".into())], true);
            queue.advance();
            queue.previous();
            let mut saved = Session::new(client.scope.clone(), queue.snapshot());
            saved.position = 20.0;
            saved.songs = Some(queue.songs().into_iter().cloned().collect());
            saved.write(&path).unwrap();
            let permits = Arc::new(tokio::sync::Semaphore::new(2));
            let restored = restore(path.clone(), client.clone(), permits)
                .await
                .unwrap()
                .unwrap();
            let requests = std::mem::take(&mut *calls.lock().unwrap());
            let current = restored
                .queue
                .song(restored.queue.current().unwrap())
                .unwrap();
            assert_eq!(current.title, "Fresh");
            assert_eq!(restored.queue.context().len(), 50 - usize::from(gone > 0));
            if gone == 0 {
                assert_eq!(requests, ["s0"], "51 before");
                assert_eq!(restored.position, 20.0);
            } else {
                assert_eq!(
                    requests,
                    ["gone0", "last"],
                    "falls forward to a checked song"
                );
                assert_eq!(restored.position, 0.0);
            }
            assert!(!restored.saved.contains(&current.id));
            assert_eq!(restored.saved.len(), 50 - usize::from(gone > 0));

            // An older version reads the same queue, and another account reads neither file.
            let session = std::fs::read_to_string(&path).unwrap();
            assert!(!session.contains("Saved") && !session.contains("songs"));
            assert!(read_songs(&path, "another-account").is_empty());
            remove(&path).unwrap();
            assert_eq!(
                std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
                0
            );
            std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
    }

    #[tokio::test]
    async fn damaged_metadata_falls_back_to_the_server_and_oversized_metadata_is_not_kept() {
        let server = Server::spawn(|request| {
            assert!(request.starts_with("GET /rest/getSong.view?"));
            response(
                "200 OK",
                "",
                br#"{"subsonic-response":{"status":"ok","song":{"id":"song","duration":90}}}"#,
            )
        });
        let client = client(&server, "a");
        let path = path();
        let mut queue = Queue::default();
        queue.start(vec![song("song")], 0);
        let mut saved = Session::new(client.scope.clone(), queue.snapshot());
        saved.songs = Some(vec![song("song")]);
        saved.write(&path).unwrap();
        std::fs::write(songs_path(&path), b"{").unwrap();
        let permits = Arc::new(tokio::sync::Semaphore::new(2));
        let restored = restore(path.clone(), client, permits).await.unwrap();
        assert!(restored.unwrap().saved.is_empty());

        saved.songs = Some(vec![Song {
            title: "x".repeat(MAX_BYTES as usize),
            ..song("song")
        }]);
        saved.write(&path).unwrap();
        assert!(path.exists() && !songs_path(&path).exists());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[tokio::test]
    async fn changed_account_sends_no_requests_and_network_failure_keeps_the_checkpoint() {
        let server = Server::spawn(|_| response("503 Unavailable", "", b""));
        let a = client(&server, "a");
        let b = client(&server, "b");
        let path = path();
        let mut queue = Queue::default();
        queue.start(vec![song("song")], 0);
        Session::new(a.scope.clone(), queue.snapshot())
            .write(&path)
            .unwrap();
        let original = std::fs::read(&path).unwrap();
        assert!(
            restore(path.clone(), b, Arc::new(tokio::sync::Semaphore::new(4)))
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            restore(path.clone(), a, Arc::new(tokio::sync::Semaphore::new(4)))
                .await
                .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), original);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}

#[cfg(test)]
mod missing_tests {
    use super::*;
    use crate::navidrome::test_server::{Server, response};
    #[tokio::test]
    async fn missing_playing_song_falls_forward_and_pending_album_keeps_its_slot() {
        let server = Server::spawn(|request| {
            let url = reqwest::Url::parse(&format!(
                "http://localhost{}",
                request.split_whitespace().nth(1).unwrap()
            ))
            .unwrap();
            let body = match url.path() {
                "/rest/getSong.view" => serde_json::json!({"status":"failed","error":{"code":70}}),
                "/rest/getAlbum.view" => {
                    serde_json::json!({"status":"ok","album":{"id":"album","song":[{"id":"second","track":2,"duration":30},{"id":"first","track":1,"duration":30}]}})
                }
                _ => panic!("unexpected endpoint"),
            };
            response(
                "200 OK",
                "",
                serde_json::to_string(&serde_json::json!({"subsonic-response":body}))
                    .unwrap()
                    .as_bytes(),
            )
        });
        let client = Client::new(
            &server.url,
            "listener",
            "dummy".into(),
            &crate::settings::ProxyConfig::Off,
        )
        .unwrap();
        let mut queue = Queue::default();
        queue.start(
            vec![Song {
                id: "missing".into(),
                duration: 90.0,
                ..Default::default()
            }],
            0,
        );
        let pending = queue.reserve("album".into(), "album".into(), false);
        let mut saved = Session::new(client.scope.clone(), queue.snapshot());
        saved.position = 44.0;
        let root = std::env::temp_dir().join(format!("odea-pending-{}", rand::random::<u64>()));
        let path = root.join("session.json");
        saved.write(&path).unwrap();
        let restored = restore(path, client, Arc::new(tokio::sync::Semaphore::new(4)))
            .await
            .unwrap()
            .unwrap();
        let playing = restored.queue.current().unwrap();
        assert_eq!(playing.id, pending);
        assert_eq!(restored.queue.song(playing).unwrap().id, "first");
        assert_eq!(
            restored
                .queue
                .song(&restored.queue.upcoming()[0])
                .unwrap()
                .id,
            "second"
        );
        assert_eq!(restored.position, 0.0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn batch_album_restore_avoids_per_song_requests() {
        let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let log = seen.clone();
        let server = Server::spawn(move |request| {
            let path = request.split_whitespace().nth(1).unwrap().to_owned();
            log.lock().unwrap().push(path.clone());
            let body = if path.starts_with("/rest/getAlbum.view?") {
                serde_json::json!({
                    "subsonic-response": {
                        "status": "ok",
                        "album": {
                            "id": "alb-1",
                            "name": "Album",
                            "song": [
                                {"id": "a", "title": "A", "duration": 100.0},
                                {"id": "b", "title": "B", "duration": 120.0},
                                {"id": "c", "title": "C", "duration": 140.0}
                            ]
                        }
                    }
                })
            } else {
                serde_json::json!({
                    "subsonic-response": {
                        "status": "ok",
                        "song": {"id": "manual", "title": "Manual", "duration": 90.0}
                    }
                })
            };
            response(
                "200 OK",
                "Content-Type: application/json\r\n",
                &serde_json::to_vec(&body).unwrap(),
            )
        });
        let client = Client::new(
            &server.url,
            "listener",
            "secret".into(),
            &crate::settings::ProxyConfig::Off,
        )
        .unwrap();
        let mut queue = Queue::default();
        let song = |id: &str| Song {
            id: id.into(),
            duration: 100.0,
            ..Default::default()
        };
        queue.start(vec![song("a"), song("b"), song("c")], 0);
        queue.add(vec![song("manual")], false);
        let mut saved = Session::new(client.scope.clone(), queue.snapshot());
        saved.album = Some("alb-1".into());
        let root = std::env::temp_dir().join(format!("odea-batch-{}", rand::random::<u64>()));
        let file = root.join("navidrome-session.json");
        saved.write(&file).unwrap();
        let restored = restore(file, client, Arc::new(tokio::sync::Semaphore::new(4)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restored.queue.context().len(), 3);
        let calls = seen.lock().unwrap();
        assert_eq!(
            calls
                .iter()
                .filter(|p| p.starts_with("/rest/getAlbum.view?"))
                .count(),
            1
        );
        assert_eq!(
            calls
                .iter()
                .filter(|p| p.starts_with("/rest/getSong.view?"))
                .count(),
            1,
            "only the manual track outside the album needs getSong"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod worker_tests {
    use super::*;
    use crate::navidrome::backend::{Backend, Request};
    #[test]
    fn orderly_shutdown_drains_checkpoint_and_signout_removal_in_order() {
        let root = std::env::temp_dir().join(format!("odea-checkpoint-{}", rand::random::<u64>()));
        let dirs = crate::paths::AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        };
        let path = dirs.state.join("navidrome-session.json");
        let saved = || Session::new("account".into(), Queue::default().snapshot());
        let worker = Backend::spawn(Arc::new(|| {}), dirs.clone());
        worker.send(Request::SaveSession {
            path: path.clone(),
            snapshot: Some(Box::new(saved())),
        });
        drop(worker);
        assert!(Session::read(&path, "account").is_some());
        let worker = Backend::spawn(Arc::new(|| {}), dirs);
        worker.send(Request::SaveSession {
            path: path.clone(),
            snapshot: Some(Box::new(saved())),
        });
        worker.send(Request::SaveSession {
            path: path.clone(),
            snapshot: None,
        });
        drop(worker);
        assert!(!path.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
