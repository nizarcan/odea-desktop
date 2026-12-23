//! Search state shared with the native view. Each result index belongs to one
//! group so the arrival of the other response cannot move the user's selection.
use super::{App, Duration, Instant, fresh::Held};
use crate::model::{Loadable, Page};
use crate::navidrome::api::{
    Album, ArtistCredits, ArtistInfo, Catalogue, Collection, CollectionKind, CoverSize, NamedItem,
    RequestError, SearchPart,
};
use crate::navidrome::backend::{Event, Request};

const DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Song(usize),
    Album(usize),
    Artist(usize),
    Playlist(usize),
}

#[derive(Clone, Debug)]
pub enum Action {
    Edit(String),
    Move(bool),
    Submit,
    Activate(Hit),
    Retry(SearchPart),
    PlayEntry(usize),
    PlayPlaylist(String),
}

#[derive(Default)]
pub struct State {
    pub catalogue: Loadable<Catalogue>,
    pub playlists: Loadable<Vec<NamedItem>>,
    pub selected: Option<Hit>,
    pub recent: Vec<String>,
    pub collection: Loadable<Collection>,
    pub artist_info: Loadable<ArtistInfo>,
    pub appearances: Loadable<Vec<Album>>,
    pub artist_cover: Option<String>,
    pub(super) session: u64,
    pub(super) collection_page: Option<Page>,
    collection_request: u64,
    pub(super) collection_age: super::fresh::Age,
    /// The listener asked for this page again, so a failure must be told.
    pub(super) asked: bool,
    pub(super) play_on_load: Option<Page>,
}

impl State {
    pub fn artwork_uri(&self, id: Option<&str>) -> Option<String> {
        id.filter(|id| !id.is_empty())
            .map(|id| super::presentation::artwork_uri(self.session, id, CoverSize::Sleeve))
    }

    pub fn rows(
        &self,
    ) -> impl DoubleEndedIterator<Item = (Hit, &str, Option<(&str, &ArtistCredits)>)> {
        let catalogue = self.catalogue.get();
        let songs = catalogue.map_or(&[][..], |c| c.song.as_slice());
        let albums = catalogue.map_or(&[][..], |c| c.album.as_slice());
        let artists = catalogue.map_or(&[][..], |c| c.artist.as_slice());
        let playlists = self.playlists.get().map(Vec::as_slice).unwrap_or_default();
        songs
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    Hit::Song(i),
                    s.title.as_str(),
                    Some((s.artist.as_str(), &s.credits)),
                )
            })
            .chain(albums.iter().enumerate().map(|(i, a)| {
                (
                    Hit::Album(i),
                    a.name.as_str(),
                    Some((a.artist.as_str(), &a.credits)),
                )
            }))
            .chain(
                artists
                    .iter()
                    .enumerate()
                    .map(|(i, a)| (Hit::Artist(i), a.name.as_str(), None)),
            )
            .chain(
                playlists
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (Hit::Playlist(i), p.name.as_str(), None)),
            )
    }

    fn hits(&self) -> impl DoubleEndedIterator<Item = Hit> {
        self.rows().map(|(hit, _, _)| hit)
    }

    fn move_selection(&mut self, down: bool) {
        let next = if let Some(selected) = self.selected {
            if down {
                self.hits().skip_while(|hit| *hit != selected).nth(1)
            } else {
                self.hits().rev().skip_while(|hit| *hit != selected).nth(1)
            }
        } else if down {
            self.hits().next()
        } else {
            self.hits().next_back()
        };
        self.selected = next.or(self.selected);
    }
}

impl App {
    pub(super) fn edit_search(&mut self, query: String, host: &impl super::Host) {
        let key = query.trim().to_owned();
        let search = &mut self.presentation.search;
        search.query = query;
        if search.committed == key {
            return;
        }
        self.backend.send(Request::CancelSearch);
        search.serial = search.serial.wrapping_add(1);
        search.committed = key;
        search.typed_at = (!search.committed.is_empty()).then(Instant::now);
        let state = &mut self.presentation.navidrome_search;
        state.selected = None;
        state.catalogue = Loadable::NotLoaded;
        state.playlists = Loadable::NotLoaded;
        host.repaint_after(Duration::ZERO);
    }

    pub(super) fn poll_search(&mut self, host: &impl super::Host) -> bool {
        if let Some(typed) = self.presentation.search.typed_at {
            if typed.elapsed() >= DEBOUNCE {
                self.start_search();
                return true;
            } else {
                host.repaint_after(DEBOUNCE.saturating_sub(typed.elapsed()));
            }
        }
        false
    }

    fn start_search(&mut self) {
        self.presentation.search.typed_at = None;
        self.request_search_part(SearchPart::Catalogue, false);
        self.request_search_part(SearchPart::Playlists, false);
    }

    pub(super) fn request_search_part(&mut self, part: SearchPart, force_network: bool) {
        let search = &self.presentation.search;
        if search.committed.is_empty() {
            return;
        }
        let mut shown = false;
        if part == SearchPart::Playlists {
            shown = !force_network && self.match_playlists();
            let playlists = &mut self.presentation.navidrome_playlists;
            if shown && (playlists.age.fresh() || self.client.is_none()) {
                return;
            }
            playlists.search_asked = playlists.edits();
        }
        let search = &self.presentation.search;
        let state = &mut self.presentation.navidrome_search;
        match part {
            SearchPart::Catalogue => state.catalogue = Loadable::Loading,
            SearchPart::Playlists if shown => {}
            SearchPart::Playlists => state.playlists = Loadable::Loading,
        }
        if let Some(client) = &self.client {
            self.backend.send(Request::Search {
                session: self.session,
                request: search.serial,
                client: client.clone(),
                query: search.committed.clone(),
                part,
            });
        }
        #[cfg(feature = "navidrome-demo")]
        if self.demo && self.client.is_none() {
            self.demo_search_part(part);
        }
    }

    /// Find the term in the held playlist list, if there is one.
    fn match_playlists(&mut self) -> bool {
        let Some(list) = self.presentation.navidrome_playlists.list.get() else {
            return false;
        };
        let needle = self.presentation.search.committed.to_lowercase();
        let matched = list
            .iter()
            .filter(|item| item.name.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        self.presentation.navidrome_search.playlists = Loadable::Loaded(matched);
        true
    }

    pub(super) fn search_event(&mut self, event: Event) {
        let serial = self.presentation.search.serial;
        let state = &mut self.presentation.navidrome_search;
        match event {
            Event::Catalogue {
                session,
                request,
                result,
            } if session == self.session && request == serial => {
                state.catalogue = Loadable::from_result(result)
            }
            Event::Playlists {
                session,
                request,
                result,
            } if session == self.session && request == serial => match result {
                Ok(all) => {
                    let asked = self.presentation.navidrome_playlists.search_asked;
                    self.received_playlists(all, asked);
                    self.apply_playlist_overlays();
                    self.match_playlists();
                }
                // A failed refresh keeps the matches from the held list.
                Err(error) => state.playlists.refresh(Err(error)),
            },
            Event::Collection {
                session,
                request,
                result,
            } if session == self.session && request == state.collection_request => {
                let asked = std::mem::take(&mut state.asked);
                if result.is_ok() {
                    state.collection_age = super::fresh::Age::now();
                }
                match result {
                    // The held rows stay and are asked for again on the next visit.
                    Err(error)
                        if state.collection.get().is_some()
                            && error != RequestError::Missing.to_string() =>
                    {
                        if asked {
                            self.presentation.toast_error(error);
                        }
                        self.reconcile_playlist_view();
                    }
                    result => {
                        self.presentation
                            .navidrome_playlists
                            .observed(state.collection_page.as_ref());
                        let state = &mut self.presentation.navidrome_search;
                        state.collection = Loadable::from_result(result);
                        self.reconcile_playlist_view();
                        self.split_artist_releases();
                        self.load_artist_details(asked);
                    }
                }
                self.play_requested_playlist();
            }
            Event::ArtistInfo {
                session,
                request,
                result,
            } if session == self.session && request == state.collection_request => {
                state.artist_info.refresh(result);
            }
            Event::Appearances {
                session,
                request,
                result,
            } if session == self.session && request == state.collection_request => {
                state.appearances.refresh(result.map(|mut albums| {
                    newest_first(&mut albums);
                    albums
                }));
            }
            _ => {}
        }
    }

    pub(super) fn search_action(&mut self, action: Action, host: &impl super::Host) {
        host.repaint_after(Duration::ZERO);
        match action {
            Action::Edit(query) => self.edit_search(query, host),
            Action::Move(down) => self.presentation.navidrome_search.move_selection(down),
            Action::Submit => {
                if let Some(hit) = self.presentation.navidrome_search.selected {
                    self.search_action(Action::Activate(hit), host);
                } else {
                    self.submit_query();
                }
            }
            Action::Retry(part) => self.request_search_part(part, true),
            Action::Activate(hit) => {
                self.submit_query();
                let state = &self.presentation.navidrome_search;
                let catalogue = state.catalogue.get();
                let page = match hit {
                    Hit::Song(i) => {
                        if let Some(c) = catalogue
                            && let Some(song) = c.song.get(i)
                        {
                            self.play_search_songs(vec![song.clone()], 0);
                        }
                        return;
                    }
                    Hit::Album(i) => catalogue
                        .and_then(|c| c.album.get(i))
                        .map(|a| Page::Album(super::presentation::encode(&a.id))),
                    Hit::Artist(i) => catalogue
                        .and_then(|c| c.artist.get(i))
                        .map(|a| Page::Artist(super::presentation::encode(&a.id))),
                    Hit::Playlist(i) => state
                        .playlists
                        .get()
                        .and_then(|p| p.get(i))
                        .map(|p| Page::Playlist(super::presentation::encode(&p.id))),
                };
                if let Some(page) = page {
                    self.ui_action(crate::model::Action::Open(page), host);
                }
            }
            Action::PlayPlaylist(id) => {
                self.edit_session();
                let page = Page::Playlist(super::encode(&id));
                self.presentation.navidrome_search.play_on_load = Some(page.clone());
                self.ui_action(crate::model::Action::Open(page), host);
                self.play_requested_playlist();
            }
            Action::PlayEntry(index) => {
                let state = &self.presentation.navidrome_search;
                if let Some(Collection::Playlist { songs, .. }) = state.collection.get()
                    && index < songs.len()
                {
                    self.play_search_songs(songs.clone(), index);
                    if let Page::Playlist(id) = self.presentation.page() {
                        self.playing_playlist = Some(id.clone());
                        self.remember_home_playlist();
                    }
                }
            }
        }
    }

    pub(super) fn play_requested_playlist(&mut self) {
        let current = self.presentation.page().clone();
        let state = &mut self.presentation.navidrome_search;
        if matches!(state.collection, Loadable::Loading | Loadable::NotLoaded) {
            return;
        }
        let Some(Page::Playlist(id)) = state.play_on_load.take() else {
            return;
        };
        if current != Page::Playlist(id.clone()) {
            return;
        }
        if let Some(Collection::Playlist { songs, .. }) = state.collection.get()
            && !songs.is_empty()
        {
            let songs = songs.clone();
            self.play_search_songs(songs, 0);
            self.playing_playlist = Some(id);
            self.remember_home_playlist();
        }
    }

    pub fn play_search_songs(&mut self, songs: Vec<crate::navidrome::api::Song>, index: usize) {
        self.edit_session();
        self.browse.playing = None;
        self.playing_album = None;
        self.playing_playlist = None;
        self.reset_autoplay();
        self.transport.collection_rows.clear();
        if self.transport.queue.start(songs, index) {
            self.load(0.0, false);
        }
    }

    pub(super) fn submit_query(&mut self) {
        let query = self.presentation.search.committed.clone();
        if query.is_empty() {
            return;
        }
        let recent = &mut self.presentation.navidrome_search.recent;
        let folded = query.to_lowercase();
        recent.retain(|entry| entry.to_lowercase() != folded);
        recent.insert(0, query);
        recent.truncate(10);
        self.save_recent_searches();
        if self.presentation.search.typed_at.is_some() {
            self.start_search();
        }
    }

    pub(super) fn save_recent_searches(&mut self) {
        if let Some(client) = &self.client {
            self.preferences.search_history.insert(
                client.scope.clone(),
                self.presentation.navidrome_search.recent.clone(),
            );
            self.mark_dirty();
        }
    }

    /// A confirmed edit decided this page's rows. A read that started earlier cannot undo
    /// them. `exact` means every row is known, as after a read.
    pub(super) fn settle_collection(&mut self, page: &Page, exact: bool) {
        let state = &mut self.presentation.navidrome_search;
        if state.collection_page.as_ref() == Some(page) {
            self.backend.send(Request::CancelCollection);
            state.collection_request = state.collection_request.wrapping_add(1);
            if exact {
                state.collection_age = super::fresh::Age::now();
            }
        }
    }

    /// Show the held page at once. `ask` requests it again even when it is still fresh.
    pub(super) fn fetch_collection(&mut self, page: &Page, ask: bool) {
        let state = &mut self.presentation.navidrome_search;
        if state.play_on_load.as_ref() != Some(page) {
            state.play_on_load = None;
        }
        self.backend.send(Request::CancelCollection);
        state.collection_request = state.collection_request.wrapping_add(1);
        state.asked = false;
        if state.collection_page.as_ref() != Some(page) {
            let appearances = std::mem::take(&mut state.appearances);
            let info = std::mem::take(&mut state.artist_info);
            let age = std::mem::take(&mut state.collection_age);
            state.artist_cover = None;
            if let (Some(left), Loadable::Loaded(collection)) = (
                state.collection_page.take(),
                std::mem::take(&mut state.collection),
            ) && age.known()
            {
                let held = Held::Collection {
                    collection,
                    appearances: appearances.loaded(),
                    info: info.loaded(),
                };
                self.pages.put(left, age, held);
            }
        }
        let (kind, id) = match page {
            Page::Artist(id) => (CollectionKind::Artist, id),
            Page::Playlist(id) => (CollectionKind::Playlist, id),
            _ => return,
        };
        let Some(id) = super::presentation::decode(id) else {
            return;
        };
        if state.collection_page.is_none()
            && let Some((
                age,
                Held::Collection {
                    collection,
                    appearances,
                    info,
                },
            )) = self.pages.take(page)
        {
            state.collection_age = age;
            state.collection = Loadable::Loaded(collection);
            state.appearances = appearances.map_or(Loadable::NotLoaded, Loadable::Loaded);
            state.artist_info = info.map_or(Loadable::NotLoaded, Loadable::Loaded);
        }
        state.collection_page = Some(page.clone());
        if state.collection.get().is_none() {
            state.collection = Loadable::Loading;
        }
        self.apply_playlist_overlays();
        if self.pending_playlist(&id) {
            return;
        }
        self.show_artist_cover();
        if !ask && self.presentation.navidrome_search.collection_age.fresh() {
            self.load_artist_details(false);
            return;
        }
        #[cfg(feature = "navidrome-demo")]
        if self.demo && self.client.is_none() {
            self.demo_collection(kind, &id);
            return;
        }
        if let Some(client) = &self.client {
            self.backend.send(Request::Collection {
                session: self.session,
                request: self.presentation.navidrome_search.collection_request,
                client: client.clone(),
                kind,
                id,
            });
        }
    }

    fn show_artist_cover(&mut self) {
        let state = &mut self.presentation.navidrome_search;
        if let Some(Collection::Artist { cover_art, .. }) = state.collection.get() {
            state.artist_cover = cover_art
                .as_deref()
                .filter(|id| !id.is_empty())
                .map(|id| super::presentation::artwork_uri(self.session, id, CoverSize::Portrait));
        }
    }

    /// With ArtistParticipations enabled Navidrome includes track credits in getArtist.
    /// Older responses without album-artist IDs still belong to the requested discography.
    fn split_artist_releases(&mut self) {
        self.show_artist_cover();
        let state = &mut self.presentation.navidrome_search;
        let Some(Collection::Artist { albums, .. }) = state.collection.get_mut() else {
            return;
        };
        let Some(id) = state.collection_page.as_ref().and_then(artist_id) else {
            return;
        };
        let (mut features, mut own): (Vec<_>, Vec<_>) = std::mem::take(albums)
            .into_iter()
            .partition(|album: &Album| album.credits.has_ids() && !album.credits.contains_id(&id));
        newest_first(&mut own);
        newest_first(&mut features);
        *albums = own;
        if !features.is_empty() || self.client.is_none() {
            state.appearances = Loadable::Loaded(features);
        } else if let Some(held) = state.appearances.get_mut() {
            held.retain(|album| !albums.iter().any(|own| own.id == album.id));
        }
    }

    /// Appearances and biography change rarely: one answer lasts the session unless `ask`.
    fn load_artist_details(&mut self, ask: bool) {
        let state = &mut self.presentation.navidrome_search;
        let Some(Collection::Artist { name, albums, .. }) = state.collection.get() else {
            return;
        };
        let (Some(id), Some(client)) = (
            state.collection_page.as_ref().and_then(artist_id),
            &self.client,
        ) else {
            return;
        };
        let known = state.appearances.get();
        if !name.trim().is_empty() && (known.is_none() || ask && known.is_some_and(Vec::is_empty)) {
            self.backend.send(Request::Appearances {
                session: self.session,
                request: state.collection_request,
                client: client.clone(),
                id: id.clone(),
                name: name.clone(),
                discography: albums.iter().map(|album| album.id.clone()).collect(),
            });
            if known.is_none() {
                state.appearances = Loadable::Loading;
            }
        } else if known.is_none() {
            state.appearances = Loadable::Loaded(Vec::new());
        }
        if ask || state.artist_info.get().is_none() {
            if state.artist_info.get().is_none() {
                state.artist_info = Loadable::Loading;
            }
            self.backend.send(Request::ArtistInfo {
                session: self.session,
                request: state.collection_request,
                client: client.clone(),
                id,
            });
        }
    }
}

fn artist_id(page: &Page) -> Option<String> {
    match page {
        Page::Artist(id) => super::presentation::decode(id),
        _ => None,
    }
}

/// Artist pages list releases from the most recent year to the oldest. Releases
/// without a year go last; equal years keep the server's order.
fn newest_first(albums: &mut [Album]) {
    albums.sort_by_key(|album| (album.year == 0, std::cmp::Reverse(album.year)));
}

#[cfg(feature = "navidrome-demo")]
impl App {
    fn demo_search_part(&mut self, part: SearchPart) {
        let query = self.presentation.search.committed.to_lowercase();
        let matches = |value: &str| value.to_lowercase().contains(&query);
        let state = &mut self.presentation.navidrome_search;
        match part {
            SearchPart::Catalogue => {
                let albums: Vec<_> = self
                    .albums
                    .iter()
                    .filter(|a| matches(&a.name) || matches(&a.artist))
                    .cloned()
                    .collect();
                let mut artists = Vec::new();
                for album in &self.albums {
                    if let Some(id) = &album.credits.artist_id
                        && matches(&album.artist)
                        && !artists.iter().any(|a: &NamedItem| &a.id == id)
                    {
                        artists.push(NamedItem {
                            id: id.clone(),
                            name: album.artist.clone(),
                            cover_art: album.cover_art.clone(),
                        });
                    }
                }
                let songs = self
                    .albums
                    .first()
                    .into_iter()
                    .flat_map(|a| &a.song)
                    .filter(|s| matches(&s.title) || matches(&s.artist) || matches(&s.album))
                    .cloned()
                    .collect();
                state.catalogue = Loadable::Loaded(Catalogue {
                    song: songs,
                    artist: artists,
                    album: albums,
                });
            }
            SearchPart::Playlists => {
                let name = "Bonobo favorites";
                state.playlists = Loadable::Loaded(
                    matches(name)
                        .then(|| NamedItem {
                            id: "mix".into(),
                            name: name.into(),
                            cover_art: None,
                        })
                        .into_iter()
                        .collect(),
                );
            }
        }
    }

    fn demo_collection(&mut self, kind: CollectionKind, id: &str) {
        let collection = match kind {
            CollectionKind::Artist => Collection::Artist {
                name: self
                    .albums
                    .iter()
                    .find(|a| a.credits.artist_id.as_deref() == Some(id))
                    .map_or(id, |a| &a.artist)
                    .into(),
                cover_art: None,
                albums: self
                    .albums
                    .iter()
                    .filter(|a| a.credits.artist_id.as_deref() == Some(id))
                    .cloned()
                    .collect(),
            },
            CollectionKind::Playlist => Collection::Playlist {
                name: "Bonobo favorites".into(),
                cover_art: self.albums.first().and_then(|a| a.cover_art.clone()),
                owner: Some("Demo".into()),
                writable: true,
                songs: self
                    .albums
                    .first()
                    .into_iter()
                    .flat_map(|a| &a.song)
                    .filter(|s| s.artist == "Bonobo")
                    .cloned()
                    .collect(),
            },
        };
        self.presentation.navidrome_search.collection = Loadable::Loaded(collection);
        self.split_artist_releases();
    }

    pub(super) fn populate_demo_artist(&mut self, id: &str, flags: &[&str]) {
        let page = Page::Artist(super::presentation::encode(id));
        self.presentation.history = vec![page.clone()];
        self.fetch_collection(&page, true);
        let state = &mut self.presentation.navidrome_search;
        if flags.contains(&"loading") {
            state.appearances = Loadable::Loading;
        } else if flags.contains(&"error") {
            state.appearances = Loadable::Failed("The server did not respond in time.".into());
        }
        if id == "art0" && flags.contains(&"details") {
            self.presentation.navidrome_search.artist_info = Loadable::Loaded(ArtistInfo {
                biography: Some("British producer and DJ Simon Green records as Bonobo.".into()),
                similar_artist: vec![crate::navidrome::api::ArtistCredit {
                    id: Some("art4".into()),
                    name: "Floating Points".into(),
                    ..Default::default()
                }],
            });
        }
    }

    pub(super) fn populate_demo_search(&mut self, flags: &[&str], host: &impl super::Host) {
        self.presentation.history = vec![Page::Search];
        if flags.contains(&"recent") {
            self.presentation.navidrome_search.recent = vec!["Bonobo".into(), "Promises".into()];
            return;
        }
        self.edit_search(
            if flags.contains(&"empty") {
                "Distant shores"
            } else {
                "Bonobo"
            }
            .into(),
            host,
        );
        self.start_search();
        let state = &mut self.presentation.navidrome_search;
        if flags.contains(&"loading") {
            state.catalogue = Loadable::Loading;
            state.playlists = Loadable::Loading;
        } else if flags.contains(&"error") {
            state.playlists = Loadable::Failed("The server did not respond in time.".into());
        } else {
            let first = state.hits().next();
            state.selected = first;
        }
    }
}

#[cfg(test)]
mod tests;
