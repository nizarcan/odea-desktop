//! Track bytes shared by every source of a song. The download belongs to the
//! entry, so replacing a source on a seek keeps both the bytes and the request.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::io;
use std::sync::{
    Arc, Condvar, Mutex, MutexGuard, OnceLock,
    atomic::{AtomicU8, AtomicU64, Ordering},
};
use std::time::Duration;

use tokio::{sync::Notify, time::Instant};

use super::super::{api::network_error, cache::Lease};
use super::{HttpSource, StreamHttp, parse_range};

pub(super) const BLOCK: u64 = 256 * 1024;
const MIB: u64 = 1024 * 1024;
const BUDGET: u64 = 96 * MIB;
const FIRST_REQUEST: u64 = MIB;
const JUMP_REQUEST: u64 = 2 * BLOCK;
const FULL_REQUEST: u64 = 5 * MIB;
const GROWTH: u64 = 5;
const READ_AHEAD: u64 = 20 * MIB;
const KEEP_BEHIND: u64 = 10 * MIB;
/// Container headers, which every new source reads again before it seeks.
const KEEP_HEAD: u64 = MIB;
/// A response this close to the wanted byte arrives sooner than a new request.
const REACHABLE: u64 = MIB;
const UNREAD_GRACE: Duration = Duration::from_secs(2);
const CANCEL_POLL: Duration = Duration::from_millis(20);
const PREPARED_SECONDS: f64 = 20.0;

const INCOMPLETE: &str = "The server returned incomplete audio.";

/// How much of a song to hold before it plays: about 20 seconds.
pub(crate) fn reserve(size: Option<u64>, duration: f64) -> u64 {
    match size {
        Some(size) if duration > 0.0 => ((size as f64 / duration * PREPARED_SECONDS) as u64)
            .clamp(MIB, FULL_REQUEST)
            .next_multiple_of(BLOCK),
        _ => FULL_REQUEST,
    }
}

/// Identifies one playback; reads stop as soon as it is replaced.
#[derive(Clone)]
pub(crate) struct Ticket {
    pub current: Arc<AtomicU64>,
    pub generation: u64,
    /// A prepared occurrence can be invalidated without stopping the current one.
    pub guard: Option<Arc<AtomicU8>>,
}

impl Ticket {
    pub(super) fn check(&self) -> io::Result<()> {
        if self.valid() {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Playback was replaced.",
            ))
        }
    }
    fn valid(&self) -> bool {
        self.current.load(Ordering::Acquire) == self.generation && self.gate() != 0
    }
    pub(super) fn active(&self) -> bool {
        self.gate() == 2
    }
    fn gate(&self) -> u8 {
        self.guard.as_ref().map_or(2, |g| g.load(Ordering::Acquire))
    }
}

pub(crate) struct Request {
    pub url: reqwest::Url,
    pub ticket: Ticket,
    pub cache: Option<Lease>,
    pub reserve: u64,
}

#[derive(Clone)]
pub(crate) struct Buffers {
    pub(super) shared: Arc<Shared>,
    runtime: Arc<Runtime>,
    pub(crate) http: StreamHttp,
}

/// Tasks never own this, so it is always dropped outside its own threads.
pub(super) struct Runtime {
    shared: Arc<Shared>,
    tokio: OnceLock<tokio::runtime::Runtime>,
}

impl Runtime {
    fn handle(&self) -> io::Result<&tokio::runtime::Handle> {
        if self.tokio.get().is_none() {
            let built = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("odea-download")
                .enable_all()
                .build()?;
            if let Err(extra) = self.tokio.set(built) {
                extra.shutdown_background();
            }
        }
        Ok(self.tokio.get().expect("initialized above").handle())
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // Timers panic once the runtime is going away, so end the tasks first.
        self.shared.clear();
        if let Some(runtime) = self.tokio.take() {
            runtime.shutdown_background();
        }
    }
}

impl Buffers {
    pub(crate) fn new(http: StreamHttp) -> Self {
        Self::with_budget(http, BUDGET)
    }

    fn with_budget(http: StreamHttp, budget: u64) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            budget,
        });
        Self {
            runtime: Arc::new(Runtime {
                shared: shared.clone(),
                tokio: OnceLock::new(),
            }),
            shared,
            http,
        }
    }

    /// Discards every byte and stops every download.
    pub(crate) fn clear(&self) {
        self.shared.clear();
    }

    /// Drops audio the decoder rejected, so the next load downloads it again.
    pub(crate) fn forget(&self, key: &str) {
        let mut state = self.shared.lock();
        state.reset(key);
        state.sweep();
    }

    pub(super) fn attach(&self, key: &str, request: Request) -> io::Result<HttpSource> {
        let runtime = self.runtime.handle()?;
        let stored = request.cache.as_ref().and_then(Lease::length);
        let failure = Arc::new(OnceLock::new());
        let mut state = self.shared.lock();
        // Clearing the store follows invalidation, so a stale load cannot refill it.
        request.ticket.check()?;
        state.serial += 1;
        let serial = state.serial;
        let entry = state
            .entries
            .entry(key.to_owned())
            .or_insert_with(|| Entry::new(serial));
        entry.length = entry.length.or(stored);
        entry.touched = serial;
        entry.unread_since = None;
        entry.halted = false;
        let ticket = request.ticket.clone();
        entry.readers.push(Reader {
            id: serial,
            position: 0,
            waiting: false,
            failure: failure.clone(),
            request,
        });
        let id = entry.id;
        if entry.downloading {
            entry.wake.notify_one();
        } else {
            entry.downloading = true;
            runtime.spawn(download(
                self.shared.clone(),
                self.http.clone(),
                key.to_owned(),
                id,
                entry.wake.clone(),
            ));
        }
        drop(state);
        Ok(HttpSource {
            shared: self.shared.clone(),
            _runtime: self.runtime.clone(),
            key: key.to_owned(),
            entry: id,
            reader: serial,
            active: ticket.active(),
            ticket,
            position: 0,
            length: 0,
            start: 0,
            bytes: Arc::from([]),
            failure,
        })
    }
}

pub(super) struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    budget: u64,
}

#[derive(Default)]
struct State {
    entries: HashMap<String, Entry>,
    bytes: u64,
    serial: u64,
}

struct Entry {
    id: u64,
    touched: u64,
    length: Option<u64>,
    blocks: BTreeMap<u64, Arc<[u8]>>,
    readers: Vec<Reader>,
    unread_since: Option<Instant>,
    wake: Arc<Notify>,
    downloading: bool,
    /// The last request failed before a reader needed it. Wait for one that does.
    halted: bool,
    request_size: u64,
    downloaded_to: u64,
}

struct Reader {
    id: u64,
    position: u64,
    waiting: bool,
    failure: Arc<OnceLock<String>>,
    request: Request,
}

struct Fetch {
    start: u64,
    end: u64,
    length: Option<u64>,
    url: reqwest::Url,
    cache: Option<Lease>,
}

enum Interest {
    Wanted,
    Unread(Instant),
    Obsolete,
}

struct Failure {
    message: String,
    /// The file changed on the server, so buffered bytes belong to another version.
    replaced: bool,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            replaced: false,
        }
    }
}
impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

impl Entry {
    fn new(id: u64) -> Self {
        Self {
            id,
            touched: id,
            length: None,
            blocks: BTreeMap::new(),
            readers: Vec::new(),
            unread_since: None,
            wake: Arc::default(),
            downloading: false,
            halted: false,
            request_size: 0,
            downloaded_to: 0,
        }
    }

    fn block(&self, position: u64) -> Option<(u64, &Arc<[u8]>)> {
        let (start, bytes) = self.blocks.range(..=position).next_back()?;
        (position < start + bytes.len() as u64).then_some((*start, bytes))
    }

    /// End of the bytes held without a gap from `position`.
    fn buffered_to(&self, mut position: u64) -> u64 {
        while let Some((start, bytes)) = self.block(position) {
            position = start + bytes.len() as u64;
        }
        position
    }

    fn starved(&self, reader: &Reader) -> bool {
        reader.waiting
            && self.length.is_none_or(|length| reader.position < length)
            && self.block(reader.position).is_none()
    }

    /// The reader the next request serves: a starved one first, then the playing
    /// song, then the newest.
    fn leading(&self) -> Option<&Reader> {
        self.readers
            .iter()
            .filter(|reader| reader.request.ticket.valid())
            .max_by_key(|reader| {
                (
                    self.starved(reader),
                    reader.request.ticket.active(),
                    reader.id,
                )
            })
    }

    fn plan(&mut self) -> Option<Fetch> {
        let reader = self.leading()?;
        let starved = self.starved(reader);
        if self.halted && !starved {
            return None;
        }
        let aligned = reader.position / BLOCK * BLOCK;
        let start = self.buffered_to(aligned);
        let length = self.length;
        if length.is_some_and(|length| start >= length) {
            return None;
        }
        let mut size = if length.is_none() {
            FIRST_REQUEST
        } else if start == self.downloaded_to {
            (self.request_size * GROWTH).clamp(JUMP_REQUEST, FULL_REQUEST)
        } else if starved {
            JUMP_REQUEST
        } else {
            FULL_REQUEST
        };
        if !reader.request.ticket.active() {
            let left = reader.request.reserve.saturating_sub(start);
            if left == 0 && !starved {
                return None;
            }
            size = size.min(left.max(JUMP_REQUEST));
        }
        let next = self.blocks.range(start..).next().map(|(start, _)| *start);
        let end = (start + size)
            .min(next.unwrap_or(u64::MAX))
            .min(length.unwrap_or(u64::MAX));
        if !starved && end - aligned > READ_AHEAD {
            return None;
        }
        let fetch = Fetch {
            start,
            end,
            length,
            url: reader.request.url.clone(),
            cache: reader.request.cache.clone(),
        };
        self.halted = false;
        self.request_size = size;
        Some(fetch)
    }

    /// Whether a response still to deliver `cursor..end` is worth finishing.
    fn interest(&self, cursor: u64, end: u64) -> Interest {
        if self.readers.is_empty() {
            return self.unread_since.map_or(Interest::Obsolete, |since| {
                Interest::Unread(since + UNREAD_GRACE)
            });
        }
        match self.leading().filter(|reader| self.starved(reader)) {
            Some(reader)
                if !(cursor..end.min(cursor + REACHABLE + BLOCK)).contains(&reader.position) =>
            {
                Interest::Obsolete
            }
            _ => Interest::Wanted,
        }
    }

    /// The block this entry can best do without. `spare` also gives up bytes
    /// close behind the reader, which only matters when nothing else is left.
    fn victim(&self, spare: bool) -> Option<u64> {
        if self.readers.is_empty() {
            return self.blocks.keys().next_back().copied();
        }
        let behind = if spare { 0 } else { KEEP_BEHIND };
        let outside = |start: &u64| {
            *start >= KEEP_HEAD
                && self.readers.iter().all(|reader| {
                    start + BLOCK + behind <= reader.position
                        || *start > reader.position + READ_AHEAD
                })
        };
        let nearest = self.readers.iter().map(|r| r.position).min()?;
        self.blocks
            .range(..nearest)
            .map(|(start, _)| start)
            .find(|start| outside(start))
            .or_else(|| self.blocks.keys().rev().find(|start| outside(start)))
            .copied()
    }
}

impl State {
    fn entry(&mut self, key: &str, id: u64) -> Option<&mut Entry> {
        self.entries.get_mut(key).filter(|entry| entry.id == id)
    }

    fn reset(&mut self, key: &str) {
        if let Some(entry) = self.entries.get_mut(key) {
            let blocks = std::mem::take(&mut entry.blocks);
            self.bytes -= blocks.values().map(|b| b.len() as u64).sum::<u64>();
            entry.length = None;
            entry.downloaded_to = 0;
        }
    }

    fn sweep(&mut self) {
        self.entries.retain(|_, entry| {
            entry.downloading || !entry.readers.is_empty() || !entry.blocks.is_empty()
        });
    }

    fn evict(&mut self, budget: u64) {
        while self.bytes > budget {
            let idle = self
                .entries
                .iter()
                .filter(|(_, entry)| entry.readers.is_empty() && !entry.blocks.is_empty())
                .min_by_key(|(_, entry)| entry.touched)
                .map(|(key, _)| key.clone());
            let read = |spare| {
                self.entries
                    .iter()
                    .find(|(_, entry)| entry.victim(spare).is_some())
                    .map(|(key, _)| key.clone())
            };
            let spare = idle.is_none() && read(false).is_none();
            let Some(key) = idle.or_else(|| read(spare)) else {
                break;
            };
            let entry = self.entries.get_mut(&key).expect("chosen above");
            let start = entry.victim(spare).expect("chosen above");
            if let Some(block) = entry.blocks.remove(&start) {
                self.bytes -= block.len() as u64;
            }
        }
        self.sweep();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn clear(&self) {
        let mut state = self.lock();
        state.bytes = 0;
        for entry in std::mem::take(&mut state.entries).into_values() {
            entry.wake.notify_one();
        }
        self.changed.notify_all();
    }

    fn publish(&self, key: &str, id: u64, start: u64, bytes: &[u8]) {
        let mut state = self.lock();
        let Some(entry) = state.entry(key, id) else {
            return;
        };
        entry.downloaded_to = start + bytes.len() as u64;
        let replaced = entry.blocks.insert(start, Arc::from(bytes));
        state.bytes += bytes.len() as u64;
        state.bytes -= replaced.map_or(0, |old| old.len() as u64);
        state.evict(self.budget);
        self.changed.notify_all();
    }

    /// Confirms the length reported with a response.
    fn sized(&self, key: &str, id: u64, length: u64) -> Result<(), Failure> {
        let mut state = self.lock();
        if let Some(entry) = state.entry(key, id) {
            if entry.length.is_some_and(|known| known != length) {
                return Err(Failure {
                    message: "The server returned an unexpected audio byte range.".into(),
                    replaced: true,
                });
            }
            entry.length = Some(length);
            self.changed.notify_all();
        }
        Ok(())
    }

    fn fail(&self, key: &str, id: u64, progressed: bool, failure: Failure) {
        let mut state = self.lock();
        if failure.replaced && state.entry(key, id).is_some() {
            state.reset(key);
        }
        let Some(entry) = state.entry(key, id) else {
            return;
        };
        entry.halted = true;
        for reader in &entry.readers {
            if failure.replaced
                && let Some(cache) = &reader.request.cache
            {
                cache.invalidate();
            }
            if failure.replaced || (!progressed && entry.starved(reader)) {
                let _ = reader.failure.set(failure.message.clone());
            }
        }
        self.changed.notify_all();
    }

    async fn obsolete(&self, key: &str, id: u64, wake: &Notify, cursor: u64, end: u64) {
        loop {
            let interest = self
                .lock()
                .entry(key, id)
                .map_or(Interest::Obsolete, |entry| entry.interest(cursor, end));
            match interest {
                Interest::Wanted => wake.notified().await,
                Interest::Unread(deadline) => {
                    if tokio::time::timeout_at(deadline, wake.notified())
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
                Interest::Obsolete => return,
            }
        }
    }

    /// Waits for the block at `position`. Returns it with the length of the file.
    pub(super) fn read(
        &self,
        source: &HttpSource,
        position: u64,
    ) -> io::Result<(u64, Arc<[u8]>, u64)> {
        let mut state = self.lock();
        let mut asked = false;
        loop {
            source.ticket.check()?;
            let Some(entry) = state.entry(&source.key, source.entry) else {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "Playback was replaced.",
                ));
            };
            let index = entry
                .readers
                .iter()
                .position(|reader| reader.id == source.reader)
                .expect("a source detaches only when dropped");
            entry.readers[index].position = position;
            let found = match entry.length {
                Some(length) if position >= length => Some((position, Arc::from([]), length)),
                Some(length) => entry
                    .block(position)
                    .map(|(start, bytes)| (start, bytes.clone(), length)),
                None => None,
            };
            entry.readers[index].waiting = found.is_none();
            if !asked {
                asked = true;
                entry.wake.notify_one();
            }
            if let Some(found) = found {
                return Ok(found);
            }
            if let Some(message) = source.failure.get() {
                return Err(io::Error::other(message.clone()));
            }
            state = self
                .changed
                .wait_timeout(state, CANCEL_POLL)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    /// Whether memory and the disk cache together hold every byte before `end`.
    pub(super) fn holds(&self, source: &HttpSource, end: u64) -> bool {
        let mut position = 0;
        loop {
            let cache = {
                let mut state = self.lock();
                let Some(entry) = state.entry(&source.key, source.entry) else {
                    return false;
                };
                position = entry.buffered_to(position);
                entry
                    .readers
                    .iter()
                    .find(|reader| reader.id == source.reader)
                    .and_then(|reader| reader.request.cache.clone())
            };
            if position >= end {
                return true;
            }
            match cache.and_then(|cache| cache.block_end(position)) {
                Some(next) => position = next,
                None => return false,
            }
        }
    }

    pub(super) fn wake(&self, key: &str, id: u64) {
        if let Some(entry) = self.lock().entry(key, id) {
            entry.wake.notify_one();
        }
    }

    pub(super) fn detach(&self, key: &str, id: u64, reader: u64) {
        let mut state = self.lock();
        state.serial += 1;
        let serial = state.serial;
        if let Some(entry) = state.entry(key, id) {
            entry.readers.retain(|other| other.id != reader);
            entry.touched = serial;
            if entry.readers.is_empty() {
                entry.unread_since = Some(Instant::now());
            }
            entry.wake.notify_one();
        }
        state.sweep();
    }
}

async fn download(shared: Arc<Shared>, http: StreamHttp, key: String, id: u64, wake: Arc<Notify>) {
    loop {
        let fetch = {
            let mut state = shared.lock();
            let Some(entry) = state.entry(&key, id) else {
                return;
            };
            if entry.readers.is_empty() {
                entry.downloading = false;
                state.sweep();
                return;
            }
            entry.plan()
        };
        let Some(fetch) = fetch else {
            wake.notified().await;
            continue;
        };
        let mut cursor = fetch.start;
        let transfer = Transfer {
            shared: &shared,
            key: &key,
            id,
            wake: &wake,
        };
        if let Err(failure) = transfer.run(&http, &fetch, &mut cursor).await {
            shared.fail(&key, id, cursor > fetch.start, failure);
        }
    }
}

struct Transfer<'a> {
    shared: &'a Shared,
    key: &'a str,
    id: u64,
    wake: &'a Notify,
}

impl Transfer<'_> {
    /// `None` once no reader needs the rest of this response.
    async fn wanted<T>(&self, cursor: u64, end: u64, work: impl Future<Output = T>) -> Option<T> {
        tokio::select! {
            biased;
            () = self.shared.obsolete(self.key, self.id, self.wake, cursor, end) => None,
            result = work => Some(result),
        }
    }

    async fn run(&self, http: &StreamHttp, fetch: &Fetch, cursor: &mut u64) -> Result<(), Failure> {
        let mut end = fetch.end;
        if let Some(cache) = &fetch.cache {
            let hit = tokio::task::block_in_place(|| cache.read(fetch.start, BLOCK as usize));
            if let Some(bytes) = hit.filter(|bytes| {
                let len = bytes.len() as u64;
                len == BLOCK || Some(fetch.start + len) == fetch.length
            }) {
                self.shared.publish(self.key, self.id, fetch.start, &bytes);
                return Ok(());
            }
            end = end.min(cache.next_block(fetch.start).unwrap_or(u64::MAX));
        }
        let request = http
            .downloads()
            .map_err(|error| error.to_string())?
            .get(fetch.url.clone())
            .header(
                reqwest::header::RANGE,
                format!("bytes={}-{}", fetch.start, end - 1),
            )
            .send();
        let Some(response) = self.wanted(*cursor, end, request).await else {
            return Ok(());
        };
        let mut response = response.map_err(network_error)?;
        let (end, length) = accepted(&response, fetch.start, end)?;
        self.shared.sized(self.key, self.id, length)?;
        if response
            .content_length()
            .is_some_and(|len| len != end - fetch.start)
        {
            return Err(INCOMPLETE.into());
        }
        let mut block = Vec::with_capacity(BLOCK as usize);
        while *cursor + (block.len() as u64) < end {
            let Some(chunk) = self.wanted(*cursor, end, response.chunk()).await else {
                return Ok(());
            };
            let chunk = chunk
                .map_err(|_| {
                    "Audio download was interrupted. Check the connection and press Play to retry."
                })?
                .ok_or(INCOMPLETE)?;
            let mut chunk = &chunk[..];
            while !chunk.is_empty() {
                let full = BLOCK.min(end - *cursor) as usize;
                let (head, rest) = chunk.split_at(chunk.len().min(full - block.len()));
                block.extend_from_slice(head);
                chunk = rest;
                if block.len() < full {
                    break;
                }
                // A server may answer with less than it was asked for.
                if full as u64 == BLOCK || end == length {
                    self.shared.publish(self.key, self.id, *cursor, &block);
                    if let Some(cache) = &fetch.cache {
                        tokio::task::block_in_place(|| cache.store(*cursor, &block, Some(length)));
                    }
                    *cursor += full as u64;
                    block.clear();
                }
                if *cursor + block.len() as u64 >= end {
                    break;
                }
            }
        }
        // Reading past the last byte returns the connection to the pool.
        let _ = self.wanted(*cursor, end, response.chunk()).await;
        if *cursor == fetch.start && length > 0 {
            return Err(INCOMPLETE.into());
        }
        Ok(())
    }
}

/// Validates the response head. Returns the end of its body and the file length.
fn accepted(
    response: &reqwest::Response,
    start: u64,
    requested_end: u64,
) -> Result<(u64, u64), Failure> {
    let status = response.status();
    if status == reqwest::StatusCode::PARTIAL_CONTENT {
        let (first, last, length) = response
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|value| value.to_str().ok())
            .and_then(parse_range)
            .ok_or("The server returned an invalid audio byte range.")?;
        if first != start || last < first || last >= requested_end || length <= last {
            return Err("The server returned an unexpected audio byte range.".into());
        }
        Ok((last + 1, length))
    } else if status == reqwest::StatusCode::OK
        && start == 0
        && let Some(length) = response.content_length().filter(|length| *length <= BLOCK)
    {
        Ok((length, length))
    } else if status.is_redirection() {
        Err("The audio request was redirected. Use your server's final URL.".into())
    } else if !status.is_success() {
        Err(format!(
            "The server refused audio playback (HTTP {}).",
            status.as_u16()
        )
        .into())
    } else {
        Err("Original-file playback needs HTTP byte ranges. Check that your reverse proxy forwards Range headers and that the server allows original streaming.".into())
    }
}

#[cfg(test)]
mod tests;
