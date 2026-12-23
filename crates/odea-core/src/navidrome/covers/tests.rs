use super::*;
use crate::navidrome::test_server::{Server, response};
use std::{cell::RefCell, path::PathBuf, sync::Mutex};

const HASHED: &str = "al-album_0123456789abcdef";
const IMMUTABLE: &str = "Cache-Control: public, max-age=31536000, immutable\r\nETag: \"one\"\r\n";

struct Root(PathBuf);
impl Root {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("odea-art-{:016x}", rand::random::<u64>())))
    }
    /// A new instance is an app restart: only the directory survives.
    fn start(&self) -> Arc<Covers> {
        Arc::new(Covers::new(self.0.clone()))
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn png(edge: u32, shade: u8) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(edge, edge, image::Rgb([shade, 40, 20]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

struct Library {
    server: Server,
    requests: Arc<Mutex<Vec<String>>>,
}
impl Library {
    fn new(mut respond: impl FnMut(&str) -> Vec<u8> + Send + 'static) -> Self {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        let server = Server::spawn(move |request| {
            log.lock().unwrap().push(request.to_owned());
            respond(request)
        });
        Self { server, requests }
    }
    fn client(&self, user: &str) -> Client {
        Client::new(
            &self.server.url,
            user,
            "dummy-password".into(),
            &crate::settings::ProxyConfig::Off,
        )
        .unwrap()
    }
    fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

async fn load(
    covers: &Arc<Covers>,
    client: Client,
    id: &str,
    size: CoverSize,
) -> Vec<Result<Cover, RequestError>> {
    let replies = RefCell::new(Vec::new());
    covers
        .run(size, client, id, None, |reply| {
            replies.borrow_mut().push(reply)
        })
        .await;
    replies.into_inner()
}

fn shade(reply: &Result<Cover, RequestError>) -> u8 {
    reply.as_ref().ok().unwrap().image.get_pixel(0, 0)[0]
}

#[tokio::test]
async fn a_restart_shows_immutable_covers_without_any_request() {
    let root = Root::new();
    let library = Library::new(|_| response("200 OK", IMMUTABLE, &png(300, 120)));
    let client = library.client("listener");
    for _ in 0..3 {
        let covers = root.start();
        for index in 0..5 {
            let id = format!("al-{index}_0123456789abcdef");
            let replies = load(&covers, client.clone(), &id, CoverSize::Sleeve).await;
            assert_eq!(replies.len(), 1);
            assert_eq!(shade(&replies[0]), 120);
        }
    }
    assert_eq!(library.count(), 5, "15 before the disk cache");

    let other = library.client("another-listener");
    load(&root.start(), other, HASHED, CoverSize::Sleeve).await;
    assert_eq!(library.count(), 6, "accounts never share covers");

    for file in std::fs::read_dir(&root.0).unwrap().flatten() {
        let mut text = file.file_name().to_string_lossy().into_owned();
        text.push_str(&String::from_utf8_lossy(
            &std::fs::read(file.path()).unwrap(),
        ));
        for secret in ["dummy-password", "listener", "http://", "al-0_", "&t="] {
            assert!(!text.contains(secret), "{secret}");
        }
    }
}

#[tokio::test]
async fn unhashed_covers_show_at_once_and_revalidate_once_per_session() {
    let root = Root::new();
    let library = Library::new(|request| {
        let headers = "Cache-Control: public, no-cache\r\nETag: \"one\"\r\n";
        if request
            .to_ascii_lowercase()
            .contains("if-none-match: \"one\"")
        {
            return response("304 Not Modified", headers, b"");
        }
        response("200 OK", headers, &png(300, 120))
    });
    let client = library.client("listener");
    let id = "dc-album:1";
    load(&root.start(), client.clone(), id, CoverSize::Sleeve).await;
    let covers = root.start();
    for expected in [2, 2, 2] {
        let replies = load(&covers, client.clone(), id, CoverSize::Sleeve).await;
        assert_eq!(replies.len(), 1, "an unchanged cover is not replaced");
        assert_eq!(library.count(), expected);
    }
    load(&root.start(), client, id, CoverSize::Sleeve).await;
    assert_eq!(library.count(), 3);
    let requests = library.requests.lock().unwrap();
    assert!(requests[2].to_ascii_lowercase().contains("if-none-match"));
}

#[tokio::test]
async fn a_repeated_etag_leaves_the_body_of_an_unchanged_cover_unread() {
    let root = Root::new();
    let headers = "Cache-Control: public, no-cache\r\nETag: \"disc*.*, cover.*\"\r\n";
    // Only a body that was read could show the other shade.
    let mut shade_sent = 120;
    let library = Library::new(move |_| {
        let body = png(300, std::mem::replace(&mut shade_sent, 90));
        response("200 OK", headers, &body)
    });
    let client = library.client("listener");
    let id = "dc-album:1";
    for expected in [1, 2, 3] {
        let replies = load(&root.start(), client.clone(), id, CoverSize::Sleeve).await;
        assert_eq!(replies.iter().map(shade).collect::<Vec<_>>(), [120]);
        assert_eq!(library.count(), expected);
    }
}

#[tokio::test]
async fn a_changed_unhashed_cover_replaces_the_saved_one() {
    let root = Root::new();
    let mut version = 0;
    let library = Library::new(move |_| {
        version += 1;
        let headers = format!("Cache-Control: no-cache\r\nETag: \"{version}\"\r\n");
        response("200 OK", &headers, &png(300, 100 + version))
    });
    let client = library.client("listener");
    let id = "dc-album:1";
    load(&root.start(), client.clone(), id, CoverSize::Sleeve).await;
    let covers = root.start();
    let replies = load(&covers, client.clone(), id, CoverSize::Sleeve).await;
    assert_eq!(replies.iter().map(shade).collect::<Vec<_>>(), [101, 102]);
    let replies = load(&covers, client, id, CoverSize::Sleeve).await;
    assert_eq!(replies.iter().map(shade).collect::<Vec<_>>(), [102]);
    assert_eq!(library.count(), 2);
}

#[tokio::test]
async fn a_failed_revalidation_keeps_the_saved_cover() {
    let root = Root::new();
    let mut first = true;
    let library = Library::new(move |_| {
        if std::mem::take(&mut first) {
            response("200 OK", "ETag: \"one\"\r\n", &png(300, 120))
        } else {
            response("503 Service Unavailable", "", b"")
        }
    });
    let client = library.client("listener");
    for _ in 0..3 {
        let replies = load(&root.start(), client.clone(), "dc-a:1", CoverSize::Sleeve).await;
        assert_eq!(replies.len(), 1);
        assert_eq!(shade(&replies[0]), 120);
    }
}

#[tokio::test]
async fn a_larger_saved_cover_supplies_smaller_sizes() {
    let root = Root::new();
    let library = Library::new(|request| {
        assert!(request.contains("size=600"));
        response("200 OK", IMMUTABLE, &png(600, 120))
    });
    let client = library.client("listener");
    load(&root.start(), client.clone(), HASHED, CoverSize::Detail).await;
    let covers = root.start();
    for (size, edge) in [(CoverSize::Sleeve, 300), (CoverSize::Thumbnail, 128)] {
        let replies = load(&covers, client.clone(), HASHED, size).await;
        let cover = replies[0].as_ref().ok().unwrap();
        assert_eq!(cover.image.dimensions(), (edge, edge));
    }
    assert_eq!(library.count(), 1);
}

#[tokio::test]
async fn placeholders_originals_and_invalid_images_never_reach_the_disk() {
    let root = Root::new();
    let library = Library::new(|request| {
        if request.contains("id=placeholder") {
            response("200 OK", "Cache-Control: No-Store\r\n", &png(300, 120))
        } else if request.contains("id=broken") {
            response("200 OK", IMMUTABLE, b"not an image")
        } else {
            response("200 OK", IMMUTABLE, &png(300, 120))
        }
    });
    let client = library.client("listener");
    let covers = root.start();
    for (id, size) in [
        ("placeholder", CoverSize::Sleeve),
        ("broken", CoverSize::Sleeve),
        (HASHED, CoverSize::Original),
    ] {
        let replies = load(&covers, client.clone(), id, size).await;
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].is_ok(), id != "broken");
    }
    assert!(!root.0.exists());
}

#[tokio::test]
async fn damaged_saved_covers_are_fetched_again_and_clear_empties_the_directory() {
    let root = Root::new();
    let library = Library::new(|_| response("200 OK", IMMUTABLE, &png(300, 120)));
    let client = library.client("listener");
    load(&root.start(), client.clone(), HASHED, CoverSize::Sleeve).await;
    let file = std::fs::read_dir(&root.0).unwrap().next().unwrap().unwrap();
    std::fs::write(file.path(), b"damaged").unwrap();
    let covers = root.start();
    let replies = load(&covers, client.clone(), HASHED, CoverSize::Sleeve).await;
    assert_eq!(shade(&replies[0]), 120);
    assert_eq!(library.count(), 2);
    covers.clear().await;
    assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 0);
    load(&covers, client, HASHED, CoverSize::Sleeve).await;
    assert_eq!(library.count(), 3);
}

#[tokio::test]
async fn offline_mode_shows_any_saved_size_and_requests_nothing() {
    let root = Root::new();
    let library = Library::new(|_| response("200 OK", "ETag: \"one\"\r\n", &png(300, 120)));
    load(
        &root.start(),
        library.client("listener"),
        "dc-a:1",
        CoverSize::Sleeve,
    )
    .await;
    let offline = Client::offline(
        &library.server.url,
        "listener",
        &crate::settings::ProxyConfig::Off,
    )
    .unwrap();
    let covers = root.start();
    for size in [
        CoverSize::Thumbnail,
        CoverSize::Sleeve,
        CoverSize::Detail,
        CoverSize::Portrait,
    ] {
        let replies = load(&covers, offline.clone(), "dc-a:1", size).await;
        assert_eq!(shade(&replies[0]), 120);
    }
    let missing = load(&covers, offline, "never-seen", CoverSize::Sleeve).await;
    assert!(missing[0].is_err());
    assert_eq!(library.count(), 1);
}

#[tokio::test]
async fn a_missing_cover_is_told_apart_from_a_temporary_failure() {
    let root = Root::new();
    let library = Library::new(|request| {
        let error = |code: u64| {
            serde_json::to_vec(&serde_json::json!({"subsonic-response": {
                "status": "failed", "error": {"code": code}
            }}))
            .unwrap()
        };
        if request.contains("id=gone") {
            response("404 Not Found", "", b"")
        } else if request.contains("id=deleted") {
            response("200 OK", "Content-Type: application/json\r\n", &error(70))
        } else if request.contains("id=rejected") {
            response("200 OK", "Content-Type: application/json\r\n", &error(0))
        } else {
            response("503 Service Unavailable", "", b"")
        }
    });
    let client = library.client("listener");
    let covers = root.start();
    for id in ["gone", "deleted", "rejected", "busy"] {
        let replies = load(&covers, client.clone(), id, CoverSize::Sleeve).await;
        let missing = matches!(replies[0], Err(RequestError::Missing));
        assert_eq!(missing, matches!(id, "gone" | "deleted"), "{id}");
    }
}
