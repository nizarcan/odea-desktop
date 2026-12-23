//! Seekable HTTP input over shared, independently downloaded track buffers.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex, OnceLock};

use symphonia::core::io::MediaSource;

pub(crate) mod memory;

use memory::{Buffers, Conversion, Request, Runtime, Shared, Ticket};

/// How far a position estimated from the average bitrate may be off.
const SEARCH_MARGIN: u64 = 1024 * 1024;

#[derive(Clone)]
pub(crate) struct StreamHttp {
    proxy: crate::settings::ProxyConfig,
    client: Arc<Mutex<Option<reqwest::Client>>>,
}

impl StreamHttp {
    pub(crate) fn new(proxy: crate::settings::ProxyConfig) -> Self {
        Self {
            proxy,
            client: Arc::default(),
        }
    }

    fn client(&self) -> io::Result<reqwest::Client> {
        let mut slot = self.client.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(client) = slot.as_ref() {
            return Ok(client.clone());
        }
        let built = super::api::Client::stream_client(&self.proxy).map_err(io::Error::other)?;
        *slot = Some(built.clone());
        Ok(built)
    }

    #[cfg(test)]
    pub(crate) fn is_initialized(&self) -> bool {
        self.client.lock().unwrap().is_some()
    }
}

/// A cursor over one entry of the shared track buffers.
pub struct HttpSource {
    shared: Arc<Shared>,
    _runtime: Arc<Runtime>,
    key: String,
    entry: u64,
    reader: u64,
    ticket: Ticket,
    active: bool,
    seekable: bool,
    position: u64,
    length: u64,
    search_end: u64,
    start: u64,
    bytes: Arc<[u8]>,
    failure: Arc<OnceLock<String>>,
}

impl HttpSource {
    pub(crate) fn open(buffers: &Buffers, key: &str, request: Request) -> io::Result<Self> {
        buffers.attach(key, request)?.ready()
    }

    pub(crate) fn convert(
        buffers: &Buffers,
        conversion: Conversion,
        request: Request,
    ) -> io::Result<Self> {
        buffers.convert(conversion, request)?.ready()
    }

    /// Reports an unusable response before a decoder hides its reason.
    fn ready(mut self) -> io::Result<Self> {
        self.fetch()?;
        Ok(self)
    }

    /// The buffer to forget when a decoder rejects this audio.
    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    /// Set once a download error reached this source, unlike a decoding error.
    pub(crate) fn failure(&self) -> Arc<OnceLock<String>> {
        self.failure.clone()
    }

    /// Whether reading from the start up to this share of the file needs no request.
    pub(crate) fn holds(&self, share: f64) -> bool {
        self.shared.held_to(self) >= self.estimate(share)
    }

    /// A FLAC file without a seek table is searched from the middle of its whole
    /// length. Ending the search at the held bytes spares requests all over the
    /// file; a target past that end is still found by reading on.
    pub(crate) fn search_held(&mut self, share: f64) {
        let held = self.shared.held_to(self);
        if held >= self.estimate(share) + SEARCH_MARGIN {
            self.search_end = held;
        }
    }

    fn estimate(&self, share: f64) -> u64 {
        (self.length as f64 * share.clamp(0.0, 1.0)) as u64
    }

    fn fetch(&mut self) -> io::Result<()> {
        (self.start, self.bytes, self.length) = self.shared.read(self, self.position)?;
        Ok(())
    }
}

impl Drop for HttpSource {
    fn drop(&mut self) {
        self.shared.detach(&self.key, self.entry, self.reader);
    }
}

fn parse_range(value: &str) -> Option<(u64, u64, u64)> {
    let (range, size) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    Some((start.parse().ok()?, end.parse().ok()?, size.parse().ok()?))
}

impl Read for HttpSource {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.ticket.check()?;
        if !self.active && self.ticket.active() {
            self.active = true;
            self.shared.wake(&self.key, self.entry);
        }
        if buffer.is_empty() || self.position >= self.length {
            return Ok(0);
        }
        if self.position < self.start || self.position >= self.start + self.bytes.len() as u64 {
            self.fetch()?;
            if self.position >= self.length {
                return Ok(0);
            }
        }
        let offset = (self.position - self.start) as usize;
        let count = buffer.len().min(self.bytes.len() - offset);
        buffer[..count].copy_from_slice(&self.bytes[offset..offset + count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for HttpSource {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.ticket.check()?;
        if !self.seekable {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Converted audio uses server time offsets, not byte seeking.",
            ));
        }
        let position = match from {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::Current(n) => i128::from(self.position) + i128::from(n),
            SeekFrom::End(n) => i128::from(self.length) + i128::from(n),
        };
        if !(0..=i128::from(self.length)).contains(&position) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid audio seek.",
            ));
        }
        self.position = position as u64;
        Ok(self.position)
    }
}

impl MediaSource for HttpSource {
    fn is_seekable(&self) -> bool {
        self.seekable
    }
    fn byte_len(&self) -> Option<u64> {
        self.seekable.then_some(self.length.min(self.search_end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_parser_requires_a_known_length() {
        assert_eq!(
            parse_range("bytes 0-262143/900000"),
            Some((0, 262143, 900000))
        );
        assert_eq!(parse_range("bytes 0-99/*"), None);
        assert_eq!(parse_range("garbage"), None);
    }
}
