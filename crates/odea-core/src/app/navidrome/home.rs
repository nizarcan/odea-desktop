//! Small, account-scoped Home history: local playback merged with the server's play times.
use super::App;
use crate::model::{Loadable, Page};
use crate::navidrome::api::{Album, ArtistCredits, Collection};
use serde::{Deserialize, Serialize};

const LIMIT: usize = 24;
const FIELD_LIMIT: usize = 1024;
/// Navidrome credits compilations to this placeholder in every language.
const VARIOUS_ARTISTS: &str = "Various Artists";

#[derive(Default)]
pub struct State {
    pub error: Option<String>,
    request: u64,
    loading: bool,
    pub(super) age: super::fresh::Age,
}

impl State {
    /// The last answer still holds, or a newer one is on its way.
    pub(super) fn current(&self) -> bool {
        self.loading || self.age.fresh()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Album,
    Playlist,
    Artist,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub by: String,
    pub cover: Option<String>,
    /// Unix seconds. Absent in histories saved before play times were kept.
    #[serde(default)]
    pub played: Option<i64>,
}

impl Entry {
    pub fn page(&self) -> Page {
        let id = super::encode(&self.id);
        match self.kind {
            Kind::Album => Page::Album(id),
            Kind::Playlist => Page::Playlist(id),
            Kind::Artist => Page::Artist(id),
        }
    }

    fn valid(&self) -> bool {
        !self.id.is_empty()
            && !self.name.trim().is_empty()
            && [&self.id, &self.name, &self.by]
                .into_iter()
                .chain(self.cover.as_ref())
                .all(|text| text.len() <= FIELD_LIMIT)
    }

    fn new(kind: Kind, id: &str, name: &str, by: &str, cover: Option<&str>) -> Option<Self> {
        if id.is_empty()
            || name.trim().is_empty()
            || [id, name, by]
                .into_iter()
                .chain(cover)
                .any(|s| s.len() > FIELD_LIMIT)
        {
            return None;
        }
        Some(Self {
            kind,
            id: id.into(),
            name: name.into(),
            by: by.into(),
            cover: cover.map(str::to_owned),
            played: None,
        })
    }

    fn at(self, played: Option<i64>) -> Self {
        Self { played, ..self }
    }

    fn same(&self, other: &Self) -> bool {
        self.kind == other.kind && self.id == other.id
    }

    fn refresh(&mut self, server: &Self) {
        self.name.clone_from(&server.name);
        self.by.clone_from(&server.by);
        if server.cover.is_some() {
            self.cover.clone_from(&server.cover);
        }
        self.played = self.played.max(server.played);
    }

    fn album(album: &Album) -> Option<Self> {
        Self::new(
            Kind::Album,
            &album.id,
            &album.name,
            &album.artist,
            album.cover_art.as_deref(),
        )
        .map(|entry| entry.at(played(album)))
    }
}

fn now() -> Option<i64> {
    Some(jiff::Timestamp::now().as_second())
}

fn played(album: &Album) -> Option<i64> {
    let time: jiff::Timestamp = album.played.as_deref()?.parse().ok()?;
    Some(time.as_second())
}

/// Order by play time without letting a lagging answer move a newer local play.
fn merge(entries: &mut Vec<Entry>, server: &[Entry]) -> bool {
    let before = entries.clone();
    for entry in server {
        if let Some(old) = entries.iter_mut().find(|old| old.same(entry)) {
            old.refresh(entry);
        }
    }
    // Undated entries keep their place by taking the time of the next older one.
    let mut older = None;
    for entry in entries.iter_mut().rev() {
        entry.played = entry.played.or(older);
        older = entry.played;
    }
    for entry in server {
        match entries.iter_mut().find(|old| old.same(entry)) {
            Some(old) => old.refresh(entry),
            None => entries.push(entry.clone()),
        }
    }
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.played));
    entries.truncate(LIMIT);
    *entries != before
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub collections: Vec<Entry>,
    pub artists: Vec<Entry>,
}

impl History {
    pub fn sanitize(&mut self) {
        for (entries, artists) in [(&mut self.collections, false), (&mut self.artists, true)] {
            let mut seen = std::collections::HashSet::new();
            entries.retain(|entry| {
                seen.len() < LIMIT
                    && entry.valid()
                    && (entry.kind == Kind::Artist) == artists
                    && seen.insert((entry.kind as u8, entry.id.clone()))
            });
            entries.truncate(LIMIT);
            entries.shrink_to_fit();
        }
    }

    fn push(&mut self, mut entry: Entry) -> bool {
        if !entry.valid() {
            return false;
        }
        let entries = if entry.kind == Kind::Artist {
            &mut self.artists
        } else {
            &mut self.collections
        };
        // Sparse playback credits must not erase a previously resolved portrait.
        if entry.cover.is_none() {
            entry.cover = entries
                .iter()
                .find(|old| old.same(&entry))
                .and_then(|old| old.cover.clone());
        }
        if entries.first() == Some(&entry) {
            return false;
        }
        entries.retain(|old| !old.same(&entry));
        entries.insert(0, entry);
        entries.truncate(LIMIT);
        true
    }
}

impl App {
    pub(super) fn fetch_recent_albums(&mut self) {
        self.home.error = None;
        self.home.request = self.home.request.wrapping_add(1);
        if self.offline() {
            return;
        }
        self.home.age = Default::default();
        if let Some(client) = &self.client {
            self.home.loading = true;
            self.backend
                .send(crate::navidrome::backend::Request::RecentAlbums {
                    session: self.session,
                    request: self.home.request,
                    client: client.clone(),
                });
        }
    }

    pub(super) fn recent_albums(
        &mut self,
        session: u64,
        request: u64,
        result: Result<Vec<Album>, String>,
    ) {
        if session != self.session || request != self.home.request {
            return;
        }
        self.home.loading = false;
        let albums = match result {
            Ok(albums) => {
                self.home.age = super::fresh::Age::now();
                albums
            }
            Err(error) => {
                self.home.error = Some(error);
                return;
            }
        };
        let collections: Vec<_> = albums.iter().filter_map(Entry::album).collect();
        let artists: Vec<_> = albums
            .iter()
            .flat_map(|album| {
                artist_entries(&album.artist, &album.credits)
                    .into_iter()
                    .map(|entry| entry.at(played(album)))
            })
            .filter(|entry| entry.name != VARIOUS_ARTISTS)
            .collect();
        let history = &mut self.preferences.home_history;
        let artists_changed = merge(&mut history.artists, &artists);
        if merge(&mut history.collections, &collections) {
            // The sidebar's album order must agree with Home.
            let mut contexts: Vec<_> = history
                .collections
                .iter()
                .filter(|entry| entry.kind == Kind::Album)
                .map(|entry| format!("navidrome:album:{}", super::encode(&entry.id)))
                .collect();
            let recent = &mut self.presentation.recent_contexts;
            recent.retain(|uri| !contexts.contains(uri));
            contexts.append(recent);
            contexts.truncate(100);
            *recent = contexts;
            self.recency_revision = self.recency_revision.wrapping_add(1);
            self.mark_dirty();
        } else if artists_changed {
            self.mark_dirty();
        }
    }

    pub fn request_home_artist_cover(&mut self, id: &str) {
        let artists = &self.preferences.home_history.artists;
        if !artists
            .iter()
            .any(|entry| entry.id == id && entry.cover.is_none())
        {
            return;
        }
        let Some(client) = &self.client else { return };
        // History is capped at 24 artists. Retain no session-long catalogue cache.
        self.home_artist_covers
            .retain(|id| artists.iter().any(|entry| entry.id == *id));
        if self.home_artist_covers.insert(id.to_owned()) {
            self.backend
                .send(crate::navidrome::backend::Request::ArtistCover {
                    session: self.session,
                    client: client.clone(),
                    id: id.to_owned(),
                });
        }
    }

    pub(super) fn home_artist_cover(
        &mut self,
        session: u64,
        id: &str,
        result: Result<Option<String>, String>,
    ) {
        if session != self.session || !self.home_artist_covers.contains(id) {
            return;
        }
        match result {
            Ok(Some(cover)) if !cover.trim().is_empty() && cover.len() <= FIELD_LIMIT => {
                if let Some(entry) = self
                    .preferences
                    .home_history
                    .artists
                    .iter_mut()
                    .find(|entry| entry.id == id && entry.cover.is_none())
                {
                    entry.cover = Some(cover);
                    self.mark_dirty();
                }
            }
            // A later visit can retry a failed lookup. Missing artwork stays a
            // placeholder without sending the same request on every frame.
            Err(_) => {
                self.home_artist_covers.remove(id);
            }
            _ => {}
        }
    }

    pub(super) fn remember_home_album(&mut self, album: &Album) {
        if let Some(entry) = Entry::album(album)
            && self.preferences.home_history.push(entry.at(now()))
        {
            self.recency_revision = self.recency_revision.wrapping_add(1);
            self.mark_dirty();
        }
    }

    /// Use already loaded metadata to migrate older album-only history. No extra requests.
    pub(super) fn migrate_home_history(&mut self) {
        if !self.preferences.home_history.collections.is_empty() {
            return;
        }
        let entries: Vec<_> = self
            .presentation
            .recent_contexts
            .iter()
            .filter_map(|uri| {
                let id = super::decode(uri.strip_prefix("navidrome:album:")?)?;
                self.albums
                    .iter()
                    .find(|album| album.id == id)
                    .and_then(Entry::album)
            })
            .take(LIMIT)
            .collect();
        if !entries.is_empty() {
            self.preferences.home_history.collections = entries;
            self.preferences.home_history.sanitize();
            self.recency_revision = self.recency_revision.wrapping_add(1);
            self.mark_dirty();
        }
    }

    pub fn remember_home_playlist(&mut self) {
        let (
            Some(id),
            Loadable::Loaded(Collection::Playlist {
                name, cover_art, ..
            }),
        ) = (
            self.playing_playlist.as_deref().and_then(super::decode),
            &self.presentation.navidrome_search.collection,
        )
        else {
            return;
        };
        let entry = Entry::new(Kind::Playlist, &id, name, "", cover_art.as_deref());
        self.started_collection = Some((Kind::Playlist, id));
        if let Some(entry) = entry
            && self.preferences.home_history.push(entry.at(now()))
        {
            self.recency_revision = self.recency_revision.wrapping_add(1);
            self.mark_dirty();
        }
    }

    /// Each submitted listen dates the song's album on the server, from the moment audio
    /// started. Keep the playlist ahead of those albums.
    pub(super) fn touch_home_playlist(&mut self) {
        let Some(id) = self
            .playing_playlist
            .as_deref()
            .filter(|_| self.transport.queue.context_index().is_some())
            .and_then(super::decode)
        else {
            return;
        };
        let history = &mut self.preferences.home_history;
        if let Some(entry) = history
            .collections
            .iter()
            .find(|entry| entry.kind == Kind::Playlist && entry.id == id)
            .cloned()
            && history.push(entry.at(now()))
        {
            self.recency_revision = self.recency_revision.wrapping_add(1);
            self.mark_dirty();
        }
    }

    /// Called once on preparing a song, never by the frame or position timer.
    pub(super) fn remember_home_artists(&mut self) {
        self.touch_home_playlist();
        let Some(song) = self.transport.song() else {
            return;
        };
        let (name, credits) = if song.credits.has_ids() {
            (&song.artist, &song.credits)
        } else if let Some(album) = self
            .playing_album
            .as_ref()
            .filter(|_| self.transport.queue.context_index().is_some())
        {
            (&album.artist, &album.credits)
        } else {
            return;
        };
        let entries = artist_entries(name, credits);
        let mut changed = false;
        for entry in entries.into_iter().rev() {
            changed |= self.preferences.home_history.push(entry.at(now()));
        }
        if changed {
            self.mark_dirty();
        }
    }
}

fn artist_entries(name: &str, credits: &ArtistCredits) -> Vec<Entry> {
    let mut entries: Vec<_> = credits
        .artists
        .iter()
        .filter_map(|artist| {
            Entry::new(
                Kind::Artist,
                artist.id.as_deref()?,
                &artist.name,
                "",
                artist.cover_art.as_deref(),
            )
        })
        .take(LIMIT)
        .collect();
    if entries.is_empty()
        && let Some(id) = &credits.artist_id
    {
        entries.extend(Entry::new(Kind::Artist, id, name, "", None));
    }
    entries
}

#[cfg(feature = "navidrome-demo")]
impl App {
    pub(super) fn populate_demo_home(&mut self, flags: &[&str]) {
        self.presentation.history = vec![Page::Home];
        self.populate_demo_playlists(&[]);
        let mut history = History::default();
        if !flags.contains(&"first-visit")
            && !flags.contains(&"empty")
            && !flags.contains(&"loading")
        {
            for album in self.albums.iter().take(4).rev() {
                if let Some(entry) = Entry::album(album) {
                    history.push(entry);
                }
                history.push(Entry {
                    kind: Kind::Artist,
                    id: format!("artist-{}", album.id),
                    name: album.artist.clone(),
                    by: String::new(),
                    cover: album.cover_art.clone(),
                    played: None,
                });
            }
            for item in self
                .presentation
                .navidrome_playlists
                .list
                .get()
                .into_iter()
                .flatten()
                .take(2)
            {
                history.push(Entry {
                    kind: Kind::Playlist,
                    id: item.id.clone(),
                    name: item.name.clone(),
                    by: String::new(),
                    cover: item.cover_art.clone(),
                    played: None,
                });
            }
        }
        self.preferences.home_history = history;
        if flags.contains(&"empty") || flags.contains(&"loading") {
            self.populate_demo_playlists(flags);
        } else if flags.contains(&"error") {
            self.presentation.navidrome_playlists.error =
                Some("The server did not respond in time.".into());
        }
        if flags.contains(&"no-art") {
            for entry in self
                .preferences
                .home_history
                .collections
                .iter_mut()
                .chain(&mut self.preferences.home_history.artists)
            {
                entry.cover = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::navidrome::tests::with_app;
    use crate::navidrome::api::ArtistCredit;

    #[test]
    fn history_is_bounded_deduplicated_and_kind_specific() {
        let mut history = History::default();
        for id in 0..100 {
            history.push(Entry {
                kind: Kind::Album,
                id: id.to_string(),
                name: format!("Album {id}"),
                by: String::new(),
                cover: None,
                played: None,
            });
        }
        assert_eq!(history.collections.len(), LIMIT);
        let entry = history.collections[4].clone();
        assert!(history.push(entry.clone()));
        assert!(!history.push(entry.clone()));
        assert_eq!(history.collections[0], entry);
        assert!(history.push(Entry {
            kind: Kind::Playlist,
            ..entry.clone()
        }));
        assert!(!history.push(Entry {
            name: "x".repeat(FIELD_LIMIT + 1),
            ..entry
        }));
        assert_eq!(history.collections[1].kind, Kind::Album);
        let mut restored: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        restored.artists = restored.collections.clone();
        restored.sanitize();
        assert!(restored.artists.is_empty());
        assert_eq!(restored.collections, history.collections);
    }

    #[test]
    fn playback_records_real_credits_and_account_changes_clear_history() {
        with_app(|app, _| {
            let album = app.album.as_mut().unwrap();
            album.song[0].credits.artists = vec![ArtistCredit {
                id: Some("artist:/ع".into()),
                name: "فنان".into(),
                cover_art: Some("portrait".into()),
            }];
            app.apply(super::super::Action::Play(0));
            assert_eq!(
                app.preferences.home_history.collections[0].name,
                "Original album"
            );
            let artist = &app.preferences.home_history.artists[0];
            assert_eq!(
                artist.page(),
                Page::Artist(super::super::encode("artist:/ع"))
            );
            assert_eq!(artist.cover.as_deref(), Some("portrait"));
            app.remember_account("https://another.example", "listener");
            assert!(app.preferences.home_history.collections.is_empty());
            assert!(app.preferences.home_history.artists.is_empty());
        });
    }

    #[test]
    fn resolved_portraits_survive_sparse_credits_and_restarts() {
        with_app(|app, _| {
            let entry = Entry::new(Kind::Artist, "a", "Artist", "", None).unwrap();
            app.preferences.home_history.push(entry.clone());
            app.home_artist_covers.insert(entry.id.clone());
            app.home_artist_cover(app.session + 1, "a", Ok(Some("wrong-account".into())));
            assert!(app.preferences.home_history.artists[0].cover.is_none());
            app.home_artist_cover(app.session, "a", Ok(Some("portrait".into())));
            assert!(!app.preferences.home_history.push(entry.clone()));
            // Late metadata must not replace a newer cover or change history order.
            app.preferences
                .home_history
                .push(Entry::new(Kind::Artist, "b", "Other", "", None).unwrap());
            app.home_artist_cover(app.session, "a", Ok(Some("stale".into())));
            let json = serde_json::to_string(&app.preferences.home_history).unwrap();
            let mut restored: History = serde_json::from_str(&json).unwrap();
            restored.sanitize();
            assert_eq!(restored.artists[0].id, "b");
            assert_eq!(restored.artists[1].cover.as_deref(), Some("portrait"));
            restored.push(entry);
            assert_eq!(restored.artists[0].cover.as_deref(), Some("portrait"));
            app.preferences.home_history.artists.clear();
            app.home_artist_cover(app.session, "a", Ok(Some("late".into())));
            assert!(app.preferences.home_history.artists.is_empty());
        });
    }

    #[test]
    fn failed_portraits_retry_on_a_later_visit_but_absent_artwork_does_not() {
        with_app(|app, _| {
            app.preferences
                .home_history
                .push(Entry::new(Kind::Artist, "a", "Artist", "", None).unwrap());
            app.request_home_artist_cover("a");
            assert!(
                app.home_artist_covers.is_empty(),
                "no request before sign-in"
            );
            app.home_artist_covers.insert("a".into());
            app.home_artist_cover(app.session, "a", Ok(None));
            assert!(app.home_artist_covers.contains("a"));
            app.home_artist_cover(app.session, "a", Err("temporarily unavailable".into()));
            assert!(!app.home_artist_covers.contains("a"));
            app.home_artist_covers.insert("a".into());
            app.home_artist_cover(app.session, "a", Ok(Some("x".repeat(FIELD_LIMIT + 1))));
            assert!(app.preferences.home_history.artists[0].cover.is_none());
        });
    }

    #[test]
    fn server_plays_merge_by_time_without_undoing_local_ones() {
        let entry = |kind, id: &str, played| Entry::new(kind, id, id, "", None).unwrap().at(played);
        let ids = |entries: &[Entry]| entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        let server = [
            entry(Kind::Album, "elsewhere", Some(300)),
            entry(Kind::Album, "both", Some(200)),
            entry(Kind::Album, "old", Some(50)),
        ];

        let mut dated = vec![
            entry(Kind::Album, "both", Some(400)),
            entry(Kind::Playlist, "list", Some(100)),
        ];
        dated[0].cover = Some("cover".into());
        assert!(merge(&mut dated, &server));
        assert_eq!(ids(&dated), ["both", "elsewhere", "list", "old"]);
        assert_eq!(dated[0].played, Some(400));
        assert_eq!(dated[0].cover.as_deref(), Some("cover"));
        assert!(
            !merge(&mut dated, &server),
            "an unchanged answer saves nothing"
        );

        let mut undated = vec![
            entry(Kind::Playlist, "list", None),
            entry(Kind::Album, "both", None),
            entry(Kind::Playlist, "last", None),
        ];
        assert!(merge(&mut undated, &server));
        assert_eq!(ids(&undated), ["elsewhere", "list", "both", "old", "last"]);

        let old: Entry =
            serde_json::from_str(r#"{"kind":"Album","id":"a","name":"A","by":"","cover":null}"#)
                .unwrap();
        assert_eq!(old.played, None);
    }

    #[test]
    fn opening_home_reads_account_plays_and_failures_keep_the_cards() {
        use crate::model::Action as UiAction;
        use crate::navidrome::{
            api::Client,
            backend::Event,
            test_server::{Server, response},
        };
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;

        with_app(|app, host| {
            let failing = std::sync::Arc::new(AtomicBool::new(false));
            let fail = failing.clone();
            let server = Server::spawn(move |request| {
                let recent = request.starts_with("GET /rest/getAlbumList2.view?")
                    && request.contains("type=recent");
                let body = if !recent || fail.load(Ordering::Acquire) {
                    r#"{"subsonic-response":{"status":"failed","error":{"code":0}}}"#
                } else {
                    r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[
                            {"id":"mix","name":"Mix","artist":"Various Artists","artistId":"va","played":"2026-01-03T10:00:00.5Z"},
                            {"id":"duo","name":"Duo","artist":"A & B","artists":[{"id":"a","name":"A"},{"id":"b","name":"B"}],"played":"2026-01-02T10:00:00Z"},
                            {"id":"solo","name":"Solo","artist":"A","artistId":"a","played":"2026-01-01T10:00:00Z"}]}}}"#
                };
                response("200 OK", "", body.as_bytes())
            });
            app.apply(super::super::Action::Play(0));
            let local = app.preferences.home_history.collections[0].id.clone();
            app.presentation.open(Page::Albums);
            app.client = Some(
                Client::new(
                    &server.url,
                    "listener",
                    "dummy".into(),
                    &crate::settings::ProxyConfig::Off,
                )
                .unwrap(),
            );
            let receive = |app: &mut App| loop {
                if let Event::RecentAlbums {
                    session,
                    request,
                    result,
                } = app
                    .backend
                    .events
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap()
                {
                    break app.recent_albums(session, request, result);
                }
            };
            let ids = |entries: &[Entry]| entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();

            app.ui_action(UiAction::Open(Page::Home), host);
            receive(app);
            let expected = [local.as_str(), "mix", "duo", "solo"];
            let history = &app.preferences.home_history;
            assert_eq!(ids(&history.collections), expected);
            assert_eq!(ids(&history.artists), ["a", "b"]);
            assert_eq!(
                app.presentation.recent_contexts,
                expected.map(|id| format!("navidrome:album:{}", super::super::encode(id)))
            );

            let request = app.home.request;
            failing.store(true, Ordering::Release);
            app.ui_action(UiAction::Reload(Page::Home), host);
            app.recent_albums(app.session, request, Ok(Vec::new()));
            receive(app);
            assert!(app.home.error.is_some());
            assert_eq!(ids(&app.preferences.home_history.collections), expected);

            failing.store(false, Ordering::Release);
            app.ui_action(UiAction::Reload(Page::Home), host);
            assert!(app.home.error.is_none());
            app.recent_albums(app.session + 1, app.home.request, Err("late".into()));
            assert!(app.home.error.is_none());
        });
    }

    #[test]
    fn a_playing_playlist_stays_ahead_of_the_albums_its_songs_come_from() {
        with_app(|app, _| {
            app.apply(super::super::Action::Play(0));
            app.playing_playlist = Some(super::super::encode("list"));
            app.preferences.home_history.collections = vec![
                Entry::new(Kind::Album, "source", "Source", "", None)
                    .unwrap()
                    .at(Some(200)),
                Entry::new(Kind::Playlist, "list", "List", "", None)
                    .unwrap()
                    .at(Some(100)),
            ];
            app.apply(super::super::Action::Next);
            let first = &app.preferences.home_history.collections[0];
            assert_eq!(first.id, "list");
            assert!(first.played > Some(200));

            app.preferences.home_history.collections[0].played = Some(100);
            let listening = app.scrobbles.context(app.session, 1, true);
            let report = crate::navidrome::scrobble::Report {
                id: "song".into(),
                title: "Song".into(),
                occurrence: 1,
                time: 200_000,
                submission: true,
            };
            app.listening_report(listening, report);
            let source = Album {
                id: "source".into(),
                name: "Source".into(),
                played: Some("1970-01-01T00:03:20Z".into()),
                ..Default::default()
            };
            app.recent_albums(app.session, app.home.request, Ok(vec![source]));
            assert_eq!(app.preferences.home_history.collections[0].id, "list");
        });
    }
}
