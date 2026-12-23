//! One optimistic value and one serialized write per account entity.
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use super::{App, favorites::Item};
use crate::navidrome::{
    api::{Collection, RequestError},
    backend::{Event, Request},
    ratings::Kind,
};

#[derive(Clone, Debug)]
pub enum Action {
    Set { uri: String, value: u8 },
    Retry(String),
}

struct Entry {
    kind: Kind,
    id: String,
    name: String,
    confirmed: u8,
    shown: u8,
    desired: Option<u8>,
    flight: Option<Flight>,
    attempts: u8,
    durable: bool,
    /// When this session last read or wrote the value. Metadata leaves it unknown.
    age: super::fresh::Age,
}

#[derive(Clone, Copy)]
enum Flight {
    Write { token: u64, value: u8 },
    Read(u64),
}

pub struct Failure {
    pub name: String,
    pub message: String,
    value: u8,
}

#[derive(Default)]
pub struct State {
    entries: HashMap<String, Entry>,
    pub failures: BTreeMap<String, Failure>,
    // Only unsettled entries schedule work. Idle menus and playback do no scans.
    due: HashMap<String, Instant>,
    serial: u64,
}

struct Operation {
    kind: Kind,
    id: String,
    flight: Flight,
}

impl State {
    pub(super) fn release(&mut self, uri: &str) {
        self.entries.remove(uri);
        self.due.remove(uri);
        self.failures.remove(uri);
    }
    pub(super) fn hold(&mut self, kind: Kind, id: String, name: String, value: u8, pending: bool) {
        let uri = kind.uri(&id);
        self.entries.insert(
            uri.clone(),
            Entry {
                kind,
                id,
                name,
                confirmed: value,
                shown: value,
                desired: pending.then_some(value),
                flight: None,
                attempts: 0,
                durable: pending,
                age: Default::default(),
            },
        );
        self.due.remove(&uri);
        self.failures.remove(&uri);
    }

    /// The journal confirmed a write made in this session.
    pub(super) fn settled(&mut self, uri: &str) {
        if let Some(entry) = self.entries.get_mut(uri) {
            entry.age = super::fresh::Age::now();
        }
    }

    pub fn value(&self, uri: &str) -> Option<u8> {
        self.entries.get(uri).map(|e| e.shown)
    }

    fn begin(&mut self, uri: &str, value: Option<u8>) -> Option<Operation> {
        let entry = self.entries.get_mut(uri)?;
        self.serial = self.serial.wrapping_add(1);
        let flight = value.map_or(Flight::Read(self.serial), |value| Flight::Write {
            token: self.serial,
            value,
        });
        entry.flight = Some(flight);
        self.due.remove(uri);
        Some(Operation {
            kind: entry.kind,
            id: entry.id.clone(),
            flight,
        })
    }

    fn set(&mut self, uri: &str, value: u8) -> Option<Operation> {
        if value > 5 {
            return None;
        }
        let entry = self.entries.get_mut(uri)?;
        entry.shown = value;
        entry.desired = Some(value);
        entry.attempts = 0;
        self.failures.remove(uri);
        if matches!(entry.flight, Some(Flight::Write { .. })) {
            return None;
        }
        // A pre-edit read may finish later, but its token no longer owns the value.
        self.begin(uri, Some(value))
    }

    fn written(
        &mut self,
        uri: &str,
        token: u64,
        result: Result<(), RequestError>,
    ) -> Option<Operation> {
        let entry = self.entries.get_mut(uri)?;
        let Some(Flight::Write {
            token: active,
            value,
        }) = entry.flight
        else {
            return None;
        };
        if active != token {
            return None;
        }
        entry.flight = None;
        if entry.desired != Some(value) {
            return self.begin(uri, self.entries[uri].desired);
        }
        if let Err(error) = result {
            if !matches!(error, RequestError::Unconfirmed(_)) {
                entry.desired = None;
                entry.shown = entry.confirmed;
            }
            self.failures.insert(
                uri.into(),
                Failure {
                    name: entry.name.clone(),
                    message: error.to_string(),
                    value,
                },
            );
        }
        self.begin(uri, None)
    }

    fn received(&mut self, uri: &str, token: u64, result: Result<u8, String>) {
        let Some(entry) = self.entries.get_mut(uri) else {
            return;
        };
        if !matches!(entry.flight, Some(Flight::Read(active)) if active == token) {
            return;
        }
        entry.flight = None;
        if let Ok(value) = result {
            if entry.desired.is_none_or(|desired| desired == value) {
                entry.confirmed = value;
                entry.shown = value;
                entry.age = super::fresh::Age::now();
                if entry.desired.take().is_some() {
                    self.failures.remove(uri);
                }
                entry.attempts = 0;
                return;
            }
        } else if entry.desired.is_none() {
            // A failed refresh cannot erase the last known rating.
            return;
        }
        entry.attempts = entry.attempts.saturating_add(1).min(4);
        if entry.attempts < 4 {
            self.due.insert(
                uri.into(),
                Instant::now() + Duration::from_millis(250 << entry.attempts),
            );
        } else {
            if self.failures.len() >= 16 && !self.failures.contains_key(uri) {
                self.failures.pop_first();
            }
            self.failures.entry(uri.into()).or_insert_with(|| Failure {
                name: entry.name.clone(),
                message: "The server has not confirmed this rating.".into(),
                value: entry.shown,
            });
        }
    }
}

impl App {
    /// A menu shows the held value. Only a value from an earlier session, or one this
    /// session wrote or read a while ago, asks the server again.
    pub fn prepare_rating(&mut self, uri: &str) {
        if self.resolve_rating(uri) && !self.offline() {
            let op = self.ratings.begin(uri, None);
            self.send_rating(op);
        }
    }

    /// Resolve metadata once when opening a menu, never clone a collection per frame.
    /// Returns whether the value needs a read.
    fn resolve_rating(&mut self, uri: &str) -> bool {
        let known = self.ratings.entries.get(uri);
        if known.is_some_and(|e| e.flight.is_some() || e.durable || e.desired.is_some()) {
            return false;
        }
        if let Some(entry) = known.filter(|e| e.age.known()) {
            return !entry.age.fresh();
        }
        let held = self.held_rating(uri);
        let current = held.is_some();
        if known.is_some() && !current {
            return true;
        }
        let Some((kind, id, name, value)) = held.or_else(|| match self.favorite_item(uri)? {
            Item::Song(s) => Some((Kind::Song, s.id, s.title, s.user_rating)),
            Item::Album(a) => Some((Kind::Album, a.id, a.name, a.user_rating)),
            Item::Artist(_) => None,
        }) else {
            return false;
        };
        if self.ratings.entries.len() >= 1024 {
            self.ratings.entries.retain(|_, entry| {
                entry.desired.is_some()
                    || entry.flight.is_some()
                    || entry.durable
                    || entry.confirmed > 0
            });
        }
        let value = value.filter(|v| *v <= 5).unwrap_or(0);
        self.ratings.entries.insert(
            uri.into(),
            Entry {
                kind,
                id,
                name,
                confirmed: value,
                shown: value,
                desired: None,
                flight: None,
                attempts: 0,
                durable: false,
                age: Default::default(),
            },
        );
        !current
    }

    /// The item as this session's responses describe it. They omit the rating of an unrated
    /// item. Downloads, and favorites or queues saved by an earlier session, do not count.
    fn held_rating(&self, uri: &str) -> Option<(Kind, String, String, Option<u8>)> {
        let search = &self.presentation.navidrome_search;
        let favorites = &self.presentation.navidrome_favorites;
        let favorites = favorites.age.known().then_some(&favorites.list);
        let browse = self.browse.current();
        let (kind, id) = uri.strip_prefix("navidrome:")?.split_once(':')?;
        let id = super::decode(id)?;
        if kind == "track" {
            let playlist = match search.collection.get() {
                Some(Collection::Playlist { songs, .. }) => songs.as_slice(),
                _ => &[],
            };
            let queue = &self.transport.queue;
            let queued = queue
                .context()
                .iter()
                .chain(self.transport.song())
                .chain(queue.upcoming().iter().filter_map(|e| queue.song(e)))
                .filter(|_| {
                    !self.download_ready(&id) && !self.listening_session.described.contains(&id)
                });
            let song = playlist
                .iter()
                .chain(self.album.iter().flat_map(|album| &album.song))
                .chain(browse.into_iter().flat_map(|list| list.songs()))
                .chain(search.catalogue.get().into_iter().flat_map(|c| &c.song))
                .chain(favorites.into_iter().flat_map(|c| &c.song))
                .chain(queued)
                .find(|song| song.id == id)?;
            Some((Kind::Song, id, song.title.clone(), song.user_rating))
        } else if kind == "album" {
            let discography = match search.collection.get() {
                Some(Collection::Artist { albums, .. }) => albums.as_slice(),
                _ => &[],
            };
            let album = self
                .album
                .iter()
                .chain(discography)
                .chain(search.appearances.get().into_iter().flatten())
                .chain(browse.into_iter().flat_map(|list| list.albums()))
                .chain(search.catalogue.get().into_iter().flat_map(|c| &c.album))
                .chain(favorites.into_iter().flat_map(|c| &c.album))
                .chain(&self.albums)
                .find(|album| album.id == id)?;
            Some((Kind::Album, id, album.name.clone(), album.user_rating))
        } else {
            None
        }
    }

    pub(super) fn rating_action(&mut self, action: Action) {
        if !self.demo && self.client.is_some() {
            let (uri, value) = match action {
                Action::Set { uri, value } => (uri, value),
                Action::Retry(uri) => {
                    if let Some(entry) = self.ratings.entries.get(&uri) {
                        self.retry_sync(Some(format!("rating:{:?}:{}", entry.kind, entry.id)));
                    }
                    return;
                }
            };
            if value > 5 {
                return;
            }
            if !self.ratings.entries.contains_key(&uri) {
                self.resolve_rating(&uri);
            }
            let Some(e) = self.ratings.entries.get(&uri) else {
                return;
            };
            let (kind, id, name) = (e.kind, e.id.clone(), e.name.clone());
            if self.enqueue_sync(crate::navidrome::sync::Work::Rating {
                kind,
                id: id.clone(),
                name: name.clone(),
                value,
            }) {
                self.ratings.hold(kind, id, name, value, true);
            }
            return;
        }

        let op = match action {
            Action::Set { uri, value } => {
                if !self.ratings.entries.contains_key(&uri) {
                    self.prepare_rating(&uri);
                }
                self.ratings.set(&uri, value)
            }
            Action::Retry(uri) => {
                let Some(value) = self.ratings.failures.get(&uri).map(|f| f.value) else {
                    return;
                };
                self.ratings.set(&uri, value)
            }
        };
        self.send_rating(op);
    }

    fn send_rating(&mut self, operation: Option<Operation>) {
        let Some(Operation { kind, id, flight }) = operation else {
            return;
        };
        if let Some(client) = &self.client {
            let session = self.session;
            let client = client.clone();
            self.backend.send(match flight {
                Flight::Write {
                    token: request,
                    value,
                } => Request::RatingWrite {
                    session,
                    request,
                    client,
                    kind,
                    id,
                    value,
                },
                Flight::Read(request) => Request::RatingRead {
                    session,
                    request,
                    client,
                    kind,
                    id,
                },
            });
        } else if self.demo {
            let uri = kind.uri(&id);
            match flight {
                Flight::Write { token, .. } => {
                    let op = self.ratings.written(&uri, token, Ok(()));
                    self.send_rating(op);
                }
                Flight::Read(token) => {
                    let value = self.ratings.entries[&uri].shown;
                    self.ratings.received(&uri, token, Ok(value));
                }
            }
        }
    }

    pub(super) fn rating_event(&mut self, event: Event) {
        match event {
            Event::RatingWritten {
                session,
                request,
                kind,
                id,
                result,
            } if session == self.session => {
                let op = self.ratings.written(&kind.uri(&id), request, result);
                self.send_rating(op);
            }
            Event::RatingRead {
                session,
                request,
                kind,
                id,
                result,
            } if session == self.session => {
                self.ratings.received(&kind.uri(&id), request, result);
            }
            _ => {}
        }
    }

    pub(super) fn poll_ratings(&mut self, host: &impl super::Host) {
        let now = Instant::now();
        let due: Vec<_> = self
            .ratings
            .due
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(uri, _)| uri.clone())
            .collect();
        for uri in due {
            let op = self.ratings.begin(&uri, None);
            self.send_rating(op);
        }
        if let Some(at) = self.ratings.due.values().min() {
            host.repaint_after(at.saturating_duration_since(now));
        }
    }
}

impl Kind {
    pub fn uri(self, id: &str) -> String {
        use crate::navidrome::api::FavoriteKind;
        match self {
            Self::Song => FavoriteKind::Song,
            Self::Album => FavoriteKind::Album,
        }
        .uri(id)
    }
}

#[cfg(test)]
mod tests;

#[cfg(feature = "navidrome-demo")]
impl App {
    pub fn demo_rating(&mut self, uri: &str, error: bool) {
        let Some(op) = self.ratings.set(uri, 4) else {
            return;
        };
        let Flight::Write { token, .. } = op.flight else {
            return;
        };
        if error {
            let read = self.ratings.written(
                uri,
                token,
                Err(RequestError::Rejected(
                    "Your account could not save this rating.".into(),
                )),
            );
            if let Some(Operation {
                flight: Flight::Read(token),
                ..
            }) = read
            {
                self.ratings.received(uri, token, Ok(0));
            }
        } else {
            self.send_rating(Some(op));
        }
    }
}
