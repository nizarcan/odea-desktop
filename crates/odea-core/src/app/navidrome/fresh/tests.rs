use super::*;
use crate::app::navidrome::{App, host::TestHost, playlists, tests::with_app};
use crate::model::Action as UiAction;
use crate::navidrome::{
    api::Client,
    test_server::{Server, response},
};
use std::sync::{Arc, Mutex};

pub(in crate::app::navidrome) type Log = Arc<Mutex<Vec<String>>>;

fn library(failing: Arc<Mutex<bool>>) -> (Server, Log) {
    let log = Log::default();
    let seen = log.clone();
    let server = Server::spawn(move |request| {
        let endpoint = request
            .strip_prefix("GET /rest/")
            .and_then(|rest| rest.split_once(".view"))
            .unwrap()
            .0
            .to_owned();
        seen.lock().unwrap().push(endpoint.clone());
        if *failing.lock().unwrap() {
            return response("503 Service Unavailable", "", b"");
        }
        let body = match endpoint.as_str() {
            "getOpenSubsonicExtensions" => r#""openSubsonicExtensions":[]"#.to_owned(),
            "getUser" => r#""user":{"username":"listener","adminRole":false}"#.into(),
            "getAlbumList2" => r#""albumList2":{"album":[]}"#.into(),
            "getStarred2" => r#""starred2":{"song":[{"id":"s","title":"One"}]}"#.into(),
            "getPlaylists" => {
                r#""playlists":{"playlist":[{"id":"mix","name":"Mix","readonly":false,"songCount":1}]}"#.into()
            }
            "getPlaylist" => {
                r#""playlist":{"id":"mix","name":"Mix","readonly":false,"entry":[{"id":"s","title":"One"}]}"#
                    .into()
            }
            "getArtist" => r#""artist":{"name":"Dawn","album":[{"id":"a","name":"First"}]}"#.into(),
            "getArtistInfo2" => r#""artistInfo2":{"biography":"From the library"}"#.into(),
            "getSong" => r#""song":{"id":"s","title":"One","starred":"2026-01-01T00:00:00Z"}"#.into(),
            "createPlaylist" => {
                r#""playlist":{"id":"new","name":"New","readonly":false,"entry":[{"id":"x"}]}"#.into()
            }
            "star" | "unstar" | "setRating" | "updatePlaylist" | "deletePlaylist" => r#""openSubsonic":true"#.into(),
            "search3" => r#""searchResult3":{}"#.into(),
            "getAlbum" => {
                let id = request.split("id=").nth(1).unwrap();
                let id = id.split(['&', ' ']).next().unwrap();
                format!(r#""album":{{"id":"{id}","name":"{id}","song":[{{"id":"{id}-1","title":"One"}}]}}"#)
            }
            other => panic!("unexpected endpoint {other}"),
        };
        response(
            "200 OK",
            "",
            format!(r#"{{"subsonic-response":{{"status":"ok",{body}}}}}"#).as_bytes(),
        )
    });
    (server, log)
}

pub(in crate::app::navidrome) fn with_library(
    test: impl FnOnce(&mut App, &TestHost, &Log, &Mutex<bool>),
) {
    with_app(|app, host| {
        let failing = Arc::new(Mutex::new(false));
        let (server, log) = library(failing.clone());
        app.albums.clear();
        app.album = None;
        app.presentation.open(Page::Settings);
        app.presentation.settings.sidebar_visible = false;
        app.set_client(
            Client::new(
                &server.url,
                "listener",
                "dummy".into(),
                &crate::settings::ProxyConfig::Off,
            )
            .unwrap(),
        );
        settle(app, host);
        log.lock().unwrap().clear();
        test(app, host, &log, &failing);
    });
}

fn busy(app: &App) -> bool {
    let search = &app.presentation.navidrome_search;
    app.album_loading
        || app.home.current() && !app.home.age.fresh()
        || app.presentation.navidrome_favorites.loading
        || app.presentation.navidrome_playlists.refreshing
        || search.collection.is_loading()
        || search.artist_info.is_loading()
        || search.appearances.is_loading()
        || search.catalogue.is_loading()
        || search.playlists.is_loading()
}

/// Waits for replies, then long enough for a request nobody expected to be logged.
pub(in crate::app::navidrome) fn settle(app: &mut App, host: &TestHost) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut quiet = Instant::now();
    while quiet.elapsed() < Duration::from_millis(60) {
        assert!(Instant::now() < deadline, "library reads timed out");
        if app.poll(host) || busy(app) {
            quiet = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(in crate::app::navidrome) fn open(app: &mut App, host: &TestHost, page: Page) {
    app.ui_action(UiAction::Open(page), host);
    settle(app, host);
}

pub(in crate::app::navidrome) fn taken(log: &Log) -> Vec<String> {
    let mut seen = std::mem::take(&mut *log.lock().unwrap());
    seen.sort();
    seen
}

pub(in crate::app::navidrome) fn expire(app: &mut App) {
    app.home.age = Age::expired();
    app.album_age = Age::expired();
    app.pages.expire();
    app.presentation.navidrome_favorites.age = Age::expired();
    app.presentation.navidrome_playlists.age = Age::expired();
    app.presentation.navidrome_search.collection_age = Age::expired();
}

fn album(id: &str) -> Page {
    Page::Album(crate::app::navidrome::encode(id))
}
fn artist() -> Page {
    Page::Artist(crate::app::navidrome::encode("dawn"))
}
fn mix() -> Page {
    Page::Playlist(crate::app::navidrome::encode("mix"))
}

#[test]
fn returning_to_a_page_within_five_minutes_requests_nothing() {
    with_library(|app, host, log, _| {
        let pages = [
            Page::Home,
            Page::LikedSongs,
            Page::Playlists,
            mix(),
            artist(),
            album("a"),
            album("b"),
        ];
        for page in &pages {
            open(app, host, page.clone());
        }
        assert_eq!(
            taken(log),
            [
                "getAlbum",
                "getAlbum",
                "getAlbumList2",
                "getArtist",
                "getArtistInfo2",
                "getPlaylist",
                "getPlaylists",
                "getStarred2",
                "getUser",
                "search3",
            ]
        );
        for _ in 0..3 {
            for page in &pages {
                open(app, host, page.clone());
            }
        }
        assert_eq!(taken(log), [""; 0], "30 before pages were held");

        expire(app);
        for page in &pages {
            app.ui_action(UiAction::Open(page.clone()), host);
            let search = &app.presentation.navidrome_search;
            match page {
                Page::Album(_) => assert_eq!(app.album.as_ref().unwrap().song.len(), 1),
                Page::Artist(_) => {
                    assert!(search.artist_info.get().is_some());
                    assert!(search.collection.get().is_some());
                }
                Page::Playlist(_) => assert!(search.collection.get().is_some()),
                _ => {}
            }
            settle(app, host);
        }
        assert_eq!(
            taken(log),
            [
                "getAlbum",
                "getAlbum",
                "getAlbumList2",
                "getArtist",
                "getPlaylist",
                "getPlaylists",
                "getStarred2",
            ],
            "older pages show at once and refresh behind"
        );
    });
}

#[test]
fn explicit_refresh_always_asks_and_a_failed_one_keeps_the_page() {
    with_library(|app, host, log, failing| {
        for (page, expected) in [
            (Page::LikedSongs, vec!["getStarred2"]),
            (Page::Playlists, vec!["getPlaylists"]),
            (mix(), vec!["getPlaylist"]),
            (artist(), vec!["getArtist", "getArtistInfo2", "search3"]),
            (album("a"), vec!["getAlbum"]),
        ] {
            open(app, host, page.clone());
            taken(log);
            app.ui_action(UiAction::Reload(page.clone()), host);
            settle(app, host);
            assert_eq!(taken(log), expected);

            *failing.lock().unwrap() = true;
            app.ui_action(UiAction::Reload(page.clone()), host);
            settle(app, host);
            *failing.lock().unwrap() = false;
            match page {
                Page::Album(_) => assert_eq!(app.album.as_ref().unwrap().song.len(), 1),
                Page::Artist(_) | Page::Playlist(_) => {
                    assert!(app.presentation.navidrome_search.collection.get().is_some());
                }
                _ => {}
            }
            taken(log);
        }
    });
}

#[test]
fn a_failed_page_is_requested_again_on_the_next_visit() {
    with_library(|app, host, log, failing| {
        for page in [album("a"), mix(), Page::LikedSongs, Page::Home] {
            *failing.lock().unwrap() = true;
            open(app, host, page.clone());
            *failing.lock().unwrap() = false;
            open(app, host, Page::Settings);
            taken(log);
            open(app, host, page.clone());
            assert!(!taken(log).is_empty(), "{page:?}");
        }
    });
}

#[test]
fn playing_a_held_album_needs_no_answer_and_a_double_click_asks_once() {
    with_library(|app, host, log, _| {
        let uri = format!("navidrome:album:{}", crate::app::navidrome::encode("a"));
        open(app, host, album("a"));
        open(app, host, album("b"));
        app.ui_action(UiAction::Open(album("c")), host);
        app.ui_action(UiAction::Open(album("c")), host);
        settle(app, host);
        assert_eq!(taken(log), ["getAlbum"; 3]);
        app.client = None; // Do not open a real audio device in this fixture.
        app.ui_action(
            UiAction::PlayContext {
                uri,
                offset_index: Some(0),
                offset_uri: None,
            },
            host,
        );
        assert_eq!(app.transport.song().unwrap().id, "a-1");
        assert!(app.pending_play.is_none());
    });
}

#[test]
fn add_to_playlist_reuses_the_playlist_list() {
    with_library(|app, host, log, _| {
        let add = |app: &mut App| {
            app.playlist_action(playlists::Action::Open(Vec::new()));
            let ready = app
                .presentation
                .navidrome_playlists
                .destinations
                .get()
                .is_some();
            settle(app, host);
            ready
        };
        assert!(!add(app));
        assert_eq!(taken(log), ["getPlaylists", "getUser"]);
        for _ in 0..3 {
            assert!(add(app));
        }
        open(app, host, Page::Playlists);
        assert_eq!(taken(log), [""; 0], "4 before the list was shared");
        expire(app);
        assert!(add(app), "an older list shows while it is refreshed");
        assert_eq!(taken(log), ["getPlaylists"]);
    });
}

#[test]
fn signing_out_forgets_every_held_page() {
    with_library(|app, host, _, _| {
        for page in [mix(), artist(), album("a"), album("b")] {
            open(app, host, page);
        }
        assert_eq!(app.pages.0.len(), 3);
        app.apply(crate::app::navidrome::Action::SignOut);
        assert!(app.pages.0.is_empty());
        assert!(!app.album_age.known());
    });
}

#[test]
fn the_page_left_longest_ago_is_dropped_first() {
    let mut pages = Pages::default();
    let put = |pages: &mut Pages, id: usize| {
        pages.put(
            album(&id.to_string()),
            Age::now(),
            Held::Album(Album::default()),
        );
    };
    for id in 0..PAGES {
        put(&mut pages, id);
    }
    put(&mut pages, 0);
    put(&mut pages, PAGES);
    assert_eq!(pages.0.len(), PAGES);
    assert!(pages.take(&album("1")).is_none());
    assert!(pages.take(&album("0")).is_some());
}
