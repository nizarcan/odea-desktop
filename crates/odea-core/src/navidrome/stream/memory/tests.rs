use super::*;
use crate::{
    navidrome::{
        cache::{Cache, Config},
        test_server::{Server, response},
    },
    settings::ProxyConfig,
};
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::mpsc;

const FAMILY: &str = "family";
const PATIENCE: Duration = Duration::from_secs(20);

fn file(length: u64) -> Arc<Vec<u8>> {
    let mut bytes = vec![0; length as usize];
    for (page, chunk) in bytes.chunks_mut(4096).enumerate() {
        chunk.fill((page % 251) as u8);
    }
    Arc::new(bytes)
}

fn requested(request: &str) -> (u64, u64) {
    let range = request
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("range: bytes=")
                .map(str::to_owned)
        })
        .expect("a range request");
    let (start, end) = range.trim().split_once('-').unwrap();
    (start.parse().unwrap(), end.parse::<u64>().unwrap() + 1)
}

fn head(start: u64, end: u64, length: u64) -> String {
    format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nConnection: close\r\nContent-Range: bytes {start}-{}/{length}\r\n\r\n",
        end - start,
        end - 1
    )
}

struct Fixture {
    file: Arc<Vec<u8>>,
    server: Server,
    buffers: Buffers,
    log: Arc<Mutex<Vec<(u64, u64)>>>,
    current: Arc<AtomicU64>,
}

impl Fixture {
    fn new(length: u64) -> Self {
        Self::serving(length, BUDGET, |file, start, end, socket| {
            let _ = socket.write_all(&file[start as usize..end as usize]);
        })
    }

    /// `body` writes the bytes that follow a correct response head.
    fn serving(
        length: u64,
        budget: u64,
        body: impl Fn(&[u8], u64, u64, &mut std::net::TcpStream) + Send + Sync + 'static,
    ) -> Self {
        let file = file(length);
        let log = Arc::new(Mutex::new(Vec::new()));
        let (seen, content) = (log.clone(), file.clone());
        let server = Server::streaming(move |request, socket| {
            let (start, end) = requested(request);
            let end = end.min(length);
            seen.lock().unwrap().push((start, end));
            if socket
                .write_all(head(start, end, length).as_bytes())
                .is_ok()
            {
                body(&content, start, end, socket);
            }
        });
        Self {
            file,
            server,
            buffers: Buffers::with_budget(StreamHttp::new(ProxyConfig::Off), budget),
            log,
            current: Arc::new(AtomicU64::new(1)),
        }
    }

    fn request(&self, guard: Option<Arc<AtomicU8>>) -> Request {
        Request {
            url: reqwest::Url::parse(&self.server.url).unwrap(),
            ticket: Ticket {
                current: self.current.clone(),
                generation: self.current.load(Ordering::Acquire),
                guard,
            },
            cache: None,
            reserve: 2 * MIB,
        }
    }

    fn open(&self, key: &str) -> HttpSource {
        HttpSource::open(&self.buffers, key, self.request(None)).unwrap()
    }

    fn requests(&self) -> Vec<(u64, u64)> {
        self.log.lock().unwrap().clone()
    }

    fn expect(&self, source: &mut HttpSource, position: u64, length: u64) {
        source.seek(SeekFrom::Start(position)).unwrap();
        let mut bytes = vec![0; length as usize];
        source.read_exact(&mut bytes).unwrap();
        let range = position as usize..(position + length) as usize;
        assert!(bytes == self.file[range], "wrong bytes at {position}");
    }

    fn wait(&self, what: &str, done: impl Fn(&State) -> bool) {
        let deadline = std::time::Instant::now() + PATIENCE;
        let mut state = self.buffers.shared.lock();
        while !done(&state) {
            assert!(std::time::Instant::now() < deadline, "never saw: {what}");
            state = self
                .buffers
                .shared
                .changed
                .wait_timeout(state, CANCEL_POLL)
                .unwrap()
                .0;
        }
    }

    fn wait_buffered(&self, key: &str, from: u64, to: u64) {
        self.wait(&format!("{key} buffered to {to}"), |state| {
            state
                .entries
                .get(key)
                .is_some_and(|entry| entry.buffered_to(from) >= to)
        });
    }

    /// Requests that arrive although nothing should be asking.
    fn assert_quiet(&self, expected: usize) {
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(self.requests().len(), expected, "{:?}", self.requests());
    }
}

#[test]
fn a_song_takes_one_small_request_then_whole_five_mebibyte_ranges() {
    let fixture = Fixture::new(29 * MIB + 300);
    let mut source = fixture.open("song");
    let mut bytes = Vec::new();
    source.read_to_end(&mut bytes).unwrap();
    assert!(bytes == *fixture.file);
    let mut expected = vec![(0, MIB)];
    expected.extend((0..5).map(|n| (MIB + n * FULL_REQUEST, MIB + (n + 1) * FULL_REQUEST)));
    expected.push((26 * MIB, 29 * MIB + 300));
    assert_eq!(fixture.requests(), expected);
}

#[test]
fn read_ahead_is_bounded_and_refills_with_whole_requests() {
    let fixture = Fixture::new(60 * MIB);
    let mut source = fixture.open("song");
    fixture.wait_buffered("song", 0, 16 * MIB);
    fixture.assert_quiet(4);
    fixture.expect(&mut source, MIB - BLOCK, BLOCK);
    fixture.assert_quiet(4);
    fixture.expect(&mut source, MIB, 1);
    fixture.wait_buffered("song", 0, 21 * MIB);
    fixture.assert_quiet(5);
    assert_eq!(fixture.requests()[4], (16 * MIB, 21 * MIB));
}

#[test]
fn rewinding_and_reopening_reuse_buffered_bytes_without_a_request() {
    let fixture = Fixture::new(10 * MIB);
    let mut source = fixture.open("song");
    fixture.expect(&mut source, 0, 4 * MIB);
    fixture.wait_buffered("song", 0, 10 * MIB);
    let before = fixture.requests().len();
    fixture.expect(&mut source, 3 * MIB, MIB);
    drop(source);
    fixture.current.store(2, Ordering::Release);
    let mut source = fixture.open("song");
    fixture.expect(&mut source, 0, 10 * MIB);
    fixture.assert_quiet(before);
}

#[test]
fn replacing_a_source_keeps_the_request_in_flight() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let fixture = Fixture::serving(6 * MIB, BUDGET, move |file, start, end, socket| {
        let middle = start + (end - start) / 2;
        let _ = socket.write_all(&file[start as usize..middle as usize]);
        if start == MIB {
            let _ = gate.lock().unwrap().recv_timeout(PATIENCE);
        }
        let _ = socket.write_all(&file[middle as usize..end as usize]);
    });
    let source = fixture.open("song");
    fixture.wait_buffered("song", 0, 3 * MIB);
    fixture.current.store(2, Ordering::Release);
    drop(source);
    let mut source = fixture.open("song");
    fixture.expect(&mut source, 2 * MIB, 1024);
    release.send(()).unwrap();
    fixture.expect(&mut source, 0, 6 * MIB);
    assert_eq!(fixture.requests(), [(0, MIB), (MIB, 6 * MIB)]);
}

#[test]
fn a_prepared_song_holds_a_short_reserve_until_it_plays() {
    let fixture = Fixture::new(12 * MIB);
    let gate = Arc::new(AtomicU8::new(1));
    let mut source = HttpSource::open(
        &fixture.buffers,
        "next",
        fixture.request(Some(gate.clone())),
    )
    .unwrap();
    fixture.wait_buffered("next", 0, 2 * MIB);
    fixture.assert_quiet(2);
    gate.store(2, Ordering::Release);
    fixture.expect(&mut source, 0, 1);
    fixture.wait_buffered("next", 0, 12 * MIB);
    assert_eq!(
        fixture.requests()[..2],
        [(0, MIB), (MIB, 2 * MIB)],
        "the reserve is exactly what was asked for"
    );
}

#[test]
fn prepared_reserve_follows_the_song_bitrate_within_bounds() {
    assert_eq!(reserve(Some(30 * MIB), 240.0), 2 * MIB + 2 * BLOCK);
    assert_eq!(reserve(Some(3 * MIB), 240.0), MIB);
    assert_eq!(reserve(Some(600 * MIB), 600.0), FULL_REQUEST);
    assert_eq!(reserve(None, 240.0), FULL_REQUEST);
    assert_eq!(reserve(Some(30 * MIB), 0.0), FULL_REQUEST);
}

#[test]
fn seeking_one_song_keeps_the_prepared_song() {
    let fixture = Fixture::new(4 * MIB);
    let playing = fixture.open("playing");
    let gate = Arc::new(AtomicU8::new(1));
    let next = HttpSource::open(
        &fixture.buffers,
        "next",
        fixture.request(Some(gate.clone())),
    )
    .unwrap();
    fixture.wait_buffered("playing", 0, 4 * MIB);
    fixture.wait_buffered("next", 0, 2 * MIB);
    let before = fixture.requests().len();
    gate.store(0, Ordering::Release);
    fixture.current.store(2, Ordering::Release);
    drop((playing, next));
    let mut playing = fixture.open("playing");
    fixture.expect(&mut playing, 2 * MIB, MIB);
    let gate = Arc::new(AtomicU8::new(1));
    let mut next = HttpSource::open(&fixture.buffers, "next", fixture.request(Some(gate))).unwrap();
    fixture.expect(&mut next, 0, 2 * MIB);
    fixture.assert_quiet(before);
}

#[test]
fn audio_is_readable_before_a_large_body_completes() {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let fixture = Fixture::serving(8 * MIB, BUDGET, move |file, start, end, socket| {
        let split = (start + BLOCK).min(end);
        let _ = socket.write_all(&file[start as usize..split as usize]);
        if start == MIB {
            let _ = gate.lock().unwrap().recv_timeout(PATIENCE);
        }
        let _ = socket.write_all(&file[split as usize..end as usize]);
    });
    let mut source = fixture.open("song");
    fixture.expect(&mut source, 0, MIB + BLOCK);
    assert_eq!(fixture.requests(), [(0, MIB), (MIB, 6 * MIB)]);
    release.send(()).unwrap();
    fixture.expect(&mut source, MIB, 7 * MIB);
}

#[test]
fn a_jump_abandons_a_stalled_response_and_starts_small_again() {
    let (closed, abandoned) = mpsc::channel();
    let closed = Mutex::new(closed);
    let fixture = Fixture::serving(40 * MIB, BUDGET, move |file, start, end, socket| {
        if start == MIB {
            let _ = socket.set_read_timeout(Some(PATIENCE));
            let gone =
                !matches!(socket.read(&mut [0]), Err(e) if e.kind() == io::ErrorKind::WouldBlock);
            let _ = closed.lock().unwrap().send(gone);
            return;
        }
        let _ = socket.write_all(&file[start as usize..end as usize]);
    });
    let mut source = fixture.open("song");
    fixture.wait_buffered("song", 0, MIB);
    let deadline = std::time::Instant::now() + PATIENCE;
    while fixture.requests().len() < 2 {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    let started = std::time::Instant::now();
    fixture.expect(&mut source, 30 * MIB + 10, 100);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(abandoned.recv_timeout(PATIENCE).unwrap());
    fixture.wait_buffered("song", 30 * MIB, 40 * MIB);
    assert_eq!(
        fixture.requests()[2..],
        [
            (30 * MIB, 30 * MIB + JUMP_REQUEST),
            (30 * MIB + JUMP_REQUEST, 33 * MIB),
            (33 * MIB, 38 * MIB),
            (38 * MIB, 40 * MIB),
        ]
    );
}

#[test]
fn ranges_stop_before_bytes_already_held() {
    let fixture = Fixture::new(12 * MIB);
    let mut source = fixture.open("song");
    fixture.wait_buffered("song", 0, 12 * MIB);
    {
        let mut state = fixture.buffers.shared.lock();
        let entry = state.entries.get_mut("song").unwrap();
        let hole: Vec<_> = entry
            .blocks
            .extract_if(4 * MIB..5 * MIB, |_, _| true)
            .collect();
        state.bytes -= hole.iter().map(|(_, b)| b.len() as u64).sum::<u64>();
    }
    let before = fixture.requests().len();
    fixture.expect(&mut source, 0, 12 * MIB);
    let ranges = fixture.requests()[before..].to_vec();
    assert_eq!(ranges.first().unwrap().0, 4 * MIB);
    assert_eq!(ranges.last().unwrap().1, 5 * MIB);
    assert_eq!(ranges.iter().map(|(s, e)| e - s).sum::<u64>(), MIB);
}

#[test]
fn a_file_over_the_budget_plays_through_a_sliding_window() {
    let budget = 40 * MIB;
    let fixture = Fixture::serving(100 * MIB, budget, |file, start, end, socket| {
        let _ = socket.write_all(&file[start as usize..end as usize]);
    });
    let mut source = fixture.open("long");
    for position in (0..100).map(|n| n * MIB) {
        fixture.expect(&mut source, position, MIB);
        let state = fixture.buffers.shared.lock();
        assert!(state.bytes <= budget, "{} at {position}", state.bytes);
        let entry = &state.entries["long"];
        assert!(entry.buffered_to(0) >= MIB, "headers stay");
        let kept = position.saturating_sub(KEEP_BEHIND - MIB);
        assert!(entry.buffered_to(kept) >= position + MIB);
    }
    let sequential = fixture.requests().len();
    assert_eq!(sequential, 21);
    fixture.expect(&mut source, 92 * MIB, 8 * MIB);
    fixture.assert_quiet(sequential);
}

#[test]
fn unread_songs_leave_first_and_oldest_first() {
    let fixture = Fixture::serving(4 * MIB, 10 * MIB, |file, start, end, socket| {
        let _ = socket.write_all(&file[start as usize..end as usize]);
    });
    for key in ["oldest", "previous", "playing"] {
        let mut source = fixture.open(key);
        fixture.expect(&mut source, 0, 4 * MIB);
        if key == "playing" {
            let state = fixture.buffers.shared.lock();
            assert!(state.bytes <= 10 * MIB);
            assert_eq!(state.entries["oldest"].buffered_to(0), 2 * MIB);
            assert_eq!(state.entries["previous"].buffered_to(0), 4 * MIB);
        }
    }
}

#[test]
fn an_unread_download_stops_after_a_short_grace_period() {
    let fixture = Fixture::serving(40 * MIB, BUDGET, |file, start, end, socket| {
        for chunk in file[start as usize..end as usize].chunks(16 * 1024) {
            if socket.write_all(chunk).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    drop(fixture.open("song"));
    fixture.wait("the download to stop", |state| {
        !state.entries["song"].downloading
    });
    assert_eq!(fixture.requests().len(), 1);
    assert!(fixture.buffers.shared.lock().bytes > 0);
}

#[test]
fn clearing_discards_every_song_and_a_stale_load_cannot_return() {
    let fixture = Fixture::new(40 * MIB);
    let mut source = fixture.open("song");
    let stale = fixture.request(None);
    fixture.current.store(0, Ordering::Release);
    fixture.buffers.clear();
    assert_eq!(
        source.read(&mut [0; 1]).unwrap_err().kind(),
        io::ErrorKind::Interrupted
    );
    let refused = HttpSource::open(&fixture.buffers, "song", stale).err();
    assert_eq!(refused.unwrap().kind(), io::ErrorKind::Interrupted);
    std::thread::sleep(Duration::from_millis(100));
    let requests = fixture.requests().len();
    fixture.assert_quiet(requests);
    let state = fixture.buffers.shared.lock();
    assert_eq!(state.bytes, 0);
    assert!(state.entries.is_empty());
}

#[test]
fn cancellation_interrupts_a_wait_without_waiting_for_http() {
    let fixture = Fixture::serving(8 * MIB, BUDGET, |file, start, end, socket| {
        if start == 0 {
            let _ = socket.write_all(&file[..end as usize]);
        } else {
            let _ = socket.set_read_timeout(Some(PATIENCE));
            let _ = socket.read(&mut [0]);
        }
    });
    let mut source = fixture.open("song");
    source.seek(SeekFrom::Start(MIB)).unwrap();
    let (send, done) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(source.read(&mut [0; 1]).unwrap_err().kind());
    });
    fixture.wait("a starved reader", |state| {
        let entry = &state.entries["song"];
        entry.readers.iter().any(|reader| entry.starved(reader))
    });
    fixture.current.store(2, Ordering::Release);
    assert_eq!(
        done.recv_timeout(Duration::from_secs(2)).unwrap(),
        io::ErrorKind::Interrupted
    );
}

#[test]
fn an_interrupted_body_resumes_after_the_bytes_it_delivered() {
    let cut = Arc::new(AtomicU8::new(0));
    let once = cut.clone();
    let fixture = Fixture::serving(6 * MIB, BUDGET, move |file, start, end, socket| {
        let end = if start == MIB && once.fetch_add(1, Ordering::AcqRel) == 0 {
            start + 2 * MIB + 5
        } else {
            end
        };
        let _ = socket.write_all(&file[start as usize..end as usize]);
    });
    let mut source = fixture.open("song");
    fixture.expect(&mut source, 0, 6 * MIB);
    assert_eq!(cut.load(Ordering::Acquire), 1);
    assert_eq!(fixture.requests()[2].0, 3 * MIB);
}

#[test]
fn a_failure_reaches_the_reader_and_a_later_load_retries() {
    let broken = Arc::new(AtomicU8::new(1));
    let fails = broken.clone();
    let fixture = Fixture::serving(6 * MIB, BUDGET, move |file, start, end, socket| {
        if start == 0 || fails.load(Ordering::Acquire) == 0 {
            let _ = socket.write_all(&file[start as usize..end as usize]);
        }
    });
    let mut source = fixture.open("song");
    fixture.wait_buffered("song", 0, MIB);
    source.seek(SeekFrom::Start(MIB)).unwrap();
    let message = "Audio download was interrupted. Check the connection and press Play to retry.";
    for _ in 0..2 {
        assert_eq!(source.read(&mut [0; 1]).unwrap_err().to_string(), message);
    }
    assert_eq!(source.failure().get().unwrap(), message);
    broken.store(0, Ordering::Release);
    let before = fixture.requests().len();
    let mut source = fixture.open("song");
    fixture.expect(&mut source, 0, 6 * MIB);
    assert!(source.failure().get().is_none());
    assert_eq!(
        fixture.requests()[before].0,
        MIB,
        "bytes from before the failure are kept"
    );
}

#[test]
fn a_replaced_file_never_mixes_with_buffered_bytes() {
    let server = Server::spawn(|request| {
        let (start, end) = requested(request);
        let length = if start == 0 { 3 * MIB } else { 4 * MIB };
        let mut reply = head(start, end, length).into_bytes();
        reply.extend(vec![1; (end - start) as usize]);
        reply
    });
    let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
    let request = Request {
        url: reqwest::Url::parse(&server.url).unwrap(),
        ticket: Ticket {
            current: Arc::new(AtomicU64::new(1)),
            generation: 1,
            guard: None,
        },
        cache: None,
        reserve: MIB,
    };
    let mut source = HttpSource::open(&buffers, "song", request).unwrap();
    source.seek(SeekFrom::Start(MIB)).unwrap();
    assert_eq!(
        source.read(&mut [0; 1]).unwrap_err().to_string(),
        "The server returned an unexpected audio byte range."
    );
    let state = buffers.shared.lock();
    assert_eq!(state.bytes, 0);
    assert_eq!(state.entries["song"].length, None);
}

fn open_reply(reply: Vec<u8>) -> Result<HttpSource, String> {
    let server = Server::spawn(move |_| reply.clone());
    HttpSource::open(
        &Buffers::new(StreamHttp::new(ProxyConfig::Off)),
        "song",
        Request {
            url: reqwest::Url::parse(&server.url).unwrap(),
            ticket: Ticket {
                current: Arc::new(AtomicU64::new(1)),
                generation: 1,
                guard: None,
            },
            cache: None,
            reserve: MIB,
        },
    )
    .map_err(|error| error.to_string())
}

#[test]
fn unusable_replies_are_refused_with_their_reason() {
    let partial = |range: &str, body: &[u8]| {
        response(
            "206 Partial Content",
            &format!("Content-Range: bytes {range}\r\n"),
            body,
        )
    };
    for (reply, reason) in [
        (partial("0-100/1000", b"short"), INCOMPLETE),
        (partial("0-4/1000", b"short"), INCOMPLETE),
        (partial("1-5/1000", b"wrong"), "unexpected audio byte range"),
        (partial("0-4/*", b"wrong"), "invalid audio byte range"),
        (
            response("302 Found", "Location: http://127.0.0.1:1/secret\r\n", b""),
            "redirected",
        ),
        (
            response("200 OK", "", &vec![0; BLOCK as usize + 1]),
            "needs HTTP byte ranges",
        ),
        (response("404 Not Found", "", b""), "(HTTP 404)"),
    ] {
        let message = open_reply(reply).err().expect("refused");
        assert!(message.contains(reason), "{message}");
        assert!(!message.contains("127.0.0.1"), "{message}");
    }
}

#[test]
fn a_small_whole_body_plays_without_ranges() {
    for body in [&b"short"[..], b""] {
        let mut source = open_reply(response("200 OK", "", body)).unwrap();
        let mut bytes = Vec::new();
        source.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, body);
    }
}

#[test]
fn disk_blocks_are_used_before_the_network_and_bound_its_ranges() {
    let fixture = Fixture::new(4 * MIB);
    let root = std::env::temp_dir().join(format!("odea-memory-{:016x}", rand::random::<u64>()));
    let cache = Cache::default();
    cache.configure(
        root.clone(),
        Config {
            enabled: true,
            ..Default::default()
        },
        false,
    );
    let key = "a".repeat(64);
    let lease = cache.open(key.clone(), false).unwrap();
    for start in [0, 2 * MIB] {
        let range = start as usize..(start + BLOCK) as usize;
        lease.store(start, &fixture.file[range], Some(4 * MIB));
    }
    let mut request = fixture.request(None);
    request.cache = Some(lease.clone());
    let mut source = HttpSource::open(&fixture.buffers, &key, request).unwrap();
    fixture.expect(&mut source, 0, 4 * MIB);
    let requests = fixture.requests();
    assert_eq!(requests.first().unwrap().0, BLOCK);
    assert!(
        requests
            .iter()
            .all(|(start, end)| *end <= 2 * MIB || *start >= 2 * MIB + BLOCK),
        "{requests:?}"
    );
    fixture.wait("every block on disk", |_| {
        lease.complete_length() == Some(4 * MIB)
    });
    drop(source);
    drop(lease);
    let _ = std::fs::remove_dir_all(root);
}

fn ticket(current: &Arc<AtomicU64>) -> Ticket {
    Ticket {
        current: current.clone(),
        generation: current.load(Ordering::Acquire),
        guard: None,
    }
}

fn convert(buffers: &Buffers, url: &str, ticket: Ticket, start: f64) -> io::Result<HttpSource> {
    let conversion = Conversion {
        family: FAMILY.into(),
        start,
        kbps: 128,
        seekable: true,
    };
    let reserve = conversion.reserve();
    HttpSource::convert(
        buffers,
        conversion,
        Request {
            url: reqwest::Url::parse(url).unwrap(),
            ticket,
            cache: None,
            reserve,
        },
    )
}

#[test]
fn converted_bodies_need_no_length_and_never_claim_one() {
    for chunked in [false, true] {
        let server = Server::spawn(move |request| {
            assert!(!request.to_lowercase().contains("range:"));
            if chunked {
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n".to_vec()
            } else {
                b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nabcdef".to_vec()
            }
        });
        let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
        let current = Arc::new(AtomicU64::new(1));
        let mut source = convert(&buffers, &server.url, ticket(&current), 0.0).unwrap();
        use symphonia::core::io::MediaSource;
        assert_eq!(source.byte_len(), None);
        assert!(!source.is_seekable());
        assert!(source.seek(SeekFrom::Start(1)).is_err());
        let mut bytes = Vec::new();
        source.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"abcdef");
        current.store(2, Ordering::Release);
        assert_eq!(
            source.read(&mut [0; 1]).unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
    }
}

#[test]
fn redirected_and_failed_conversions_return_no_source() {
    for status in ["302 Found", "500 Internal Server Error"] {
        let server = Server::spawn(move |_| {
            response(status, "Location: http://example.invalid/\r\n", b"failed")
        });
        let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
        let current = Arc::new(AtomicU64::new(1));
        let error = convert(&buffers, &server.url, ticket(&current), 0.0)
            .err()
            .expect("refused")
            .to_string();
        assert!(!error.contains("127.0.0.1") && !error.contains("example"));
        assert!(
            buffers
                .converted(FAMILY, 0.0, &ticket(&current), MIB)
                .is_none()
        );
    }
}

/// Sends `sent` bytes of an endless conversion, then waits for a hang-up.
fn encoder(sent: usize) -> (Server, Arc<AtomicU64>) {
    let count = Arc::new(AtomicU64::new(0));
    let seen = count.clone();
    let server = Server::streaming(move |_, socket| {
        seen.fetch_add(1, Ordering::AcqRel);
        let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
        if socket.write_all(&vec![5; sent]).is_ok() {
            let _ = socket.set_read_timeout(Some(PATIENCE));
            let _ = socket.read(&mut [0]);
        }
    });
    (server, count)
}

fn held(buffers: &Buffers) -> u64 {
    buffers.shared.lock().bytes
}

fn wait_held(buffers: &Buffers, bytes: u64) {
    let deadline = std::time::Instant::now() + PATIENCE;
    while held(buffers) < bytes {
        assert!(std::time::Instant::now() < deadline, "{}", held(buffers));
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn an_open_conversion_is_reused_only_for_audio_it_already_holds() {
    // 512 KiB hold at least 32.7 seconds at 128 kbps.
    let (server, count) = encoder(512 * 1024);
    let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
    let current = Arc::new(AtomicU64::new(1));
    let first = convert(&buffers, &server.url, ticket(&current), 100.0).unwrap();
    wait_held(&buffers, 512 * 1024);
    current.store(2, Ordering::Release);
    drop(first);
    let reuse = |position| buffers.converted(FAMILY, position, &ticket(&current), MIB);
    assert!(reuse(99.0).is_none(), "nothing before the start");
    assert!(reuse(140.0).is_none(), "not converted yet");
    assert!(
        buffers
            .converted("other quality", 100.0, &ticket(&current), MIB)
            .is_none()
    );
    for position in [100.0, 130.0] {
        let (mut source, conversion) = reuse(position).unwrap();
        assert_eq!(conversion.start, 100.0);
        source.read_exact(&mut vec![0; 512 * 1024]).unwrap();
    }
    assert_eq!(count.load(Ordering::Acquire), 1);
}

#[test]
fn an_abandoned_conversion_is_discarded_instead_of_reused() {
    let (server, _) = encoder(512 * 1024);
    let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
    let current = Arc::new(AtomicU64::new(1));
    drop(convert(&buffers, &server.url, ticket(&current), 0.0).unwrap());
    let deadline = std::time::Instant::now() + PATIENCE;
    while !buffers.shared.lock().entries.is_empty() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(held(&buffers), 0);
    assert!(
        buffers
            .converted(FAMILY, 0.0, &ticket(&current), MIB)
            .is_none()
    );
}

#[test]
fn a_conversion_is_downloaded_only_as_far_as_its_reader_needs() {
    let (server, _) = encoder(40 * MIB as usize);
    let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
    let current = Arc::new(AtomicU64::new(1));
    let gate = Arc::new(AtomicU8::new(1));
    let mut prepared = ticket(&current);
    prepared.guard = Some(gate.clone());
    let mut source = convert(&buffers, &server.url, prepared, 0.0).unwrap();
    wait_held(&buffers, MIB);
    std::thread::sleep(Duration::from_millis(100));
    assert!(held(&buffers) < MIB + BLOCK);
    gate.store(2, Ordering::Release);
    source.read_exact(&mut [0; 16]).unwrap();
    wait_held(&buffers, READ_AHEAD);
    std::thread::sleep(Duration::from_millis(100));
    assert!(held(&buffers) < READ_AHEAD + BLOCK);
    source.read_exact(&mut vec![0; 2 * MIB as usize]).unwrap();
    wait_held(&buffers, READ_AHEAD + MIB);
}

#[test]
fn an_interrupted_conversion_plays_what_arrived_and_is_not_reused() {
    let server = Server::spawn(|_| {
        let mut reply = b"HTTP/1.1 200 OK\r\nContent-Length: 200000\r\n\r\n".to_vec();
        reply.extend([3; 100_000]);
        reply
    });
    let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
    let current = Arc::new(AtomicU64::new(1));
    let mut source = convert(&buffers, &server.url, ticket(&current), 0.0).unwrap();
    let mut bytes = Vec::new();
    let error = source.read_to_end(&mut bytes).unwrap_err();
    assert_eq!(bytes.len(), 100_000);
    assert_eq!(error.to_string(), CONVERSION_INTERRUPTED);
    assert!(
        buffers
            .converted(FAMILY, 0.0, &ticket(&current), MIB)
            .is_none()
    );
    drop(source);
    assert!(buffers.shared.lock().entries.is_empty());
}

#[test]
fn forgetting_a_rejected_conversion_releases_its_other_readers() {
    let (server, _) = encoder(1000);
    let buffers = Buffers::new(StreamHttp::new(ProxyConfig::Off));
    let current = Arc::new(AtomicU64::new(1));
    let source = convert(&buffers, &server.url, ticket(&current), 0.0).unwrap();
    let (mut other, _) = buffers
        .converted(FAMILY, 0.0, &ticket(&current), MIB)
        .unwrap();
    buffers.forget(source.key());
    assert_eq!(
        other.read_to_end(&mut Vec::new()).unwrap_err().to_string(),
        CONVERSION_INTERRUPTED
    );
    assert_eq!(held(&buffers), 0);
}
