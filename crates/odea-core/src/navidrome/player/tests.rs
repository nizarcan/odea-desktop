use super::*;
use symphonia::core::io::MediaSource;

fn original_request(url: reqwest::Url) -> Request {
    Request {
        url,
        ticket: Ticket {
            current: Arc::new(AtomicU64::new(1)),
            generation: 1,
            guard: None,
        },
        cache: None,
        reserve: 0,
    }
}

fn open_original(url: reqwest::Url) -> HttpSource {
    let buffers = Buffers::new(super::super::stream::StreamHttp::new(
        crate::settings::ProxyConfig::Off,
    ));
    HttpSource::open(&buffers, "song", original_request(url)).unwrap()
}

pub(super) fn track(generation: u64, from: u64) -> Arc<Track> {
    Arc::new(Track {
        decoded: Default::default(),
        output: Default::default(),
        quality: Quality::Original,
        seekable: std::sync::atomic::AtomicBool::new(true),
        generation,
        from,
        occurrence: generation,
        context: super::super::scrobble::Context {
            occurrence: generation,
            ..Default::default()
        },
        song: Song::default(),
        offset: 0.0,
        samples: AtomicU64::new(0),
        gate: Arc::new(std::sync::atomic::AtomicU8::new(if from == generation {
            2
        } else {
            1
        })),
        worker: 0,
    })
}
fn input(track: Arc<Track>, blocks: Vec<Vec<f32>>) -> Input {
    let (send, receive) = mpsc::sync_channel(blocks.len().max(1));
    for block in blocks {
        send.send(Ok(block)).unwrap();
    }
    drop(send);
    Input::new(track, receive)
}
fn source(
    blocks: Vec<Vec<f32>>,
    eq: crate::eq::SharedEq,
    tap: Arc<crate::vis::AudioTap>,
) -> (
    ContinuousSource,
    Arc<Preparation>,
    mpsc::Receiver<Boundary>,
    Arc<Track>,
) {
    let first = track(1, 1);
    let preparation = Arc::new(Preparation::default());
    let (send, receive) = mpsc::channel();
    (
        ContinuousSource::new(
            input(first.clone(), blocks),
            preparation.clone(),
            Arc::new(AtomicU64::new(1)),
            send,
            eq,
            tap,
        ),
        preparation,
        receive,
        first,
    )
}
fn raw(bytes: Vec<u8>, suffix: &str, position: f64) -> Vec<Vec<f32>> {
    let mut blocks = Vec::new();
    decode::decode_raw(
        Box::new(std::io::Cursor::new(bytes)),
        suffix,
        position,
        |block| {
            blocks.push(block);
            true
        },
    )
    .unwrap();
    blocks
}
fn decode(
    input: Box<dyn MediaSource>,
    suffix: &str,
    position: f64,
    eq: &crate::eq::SharedEq,
    mut consume: impl FnMut(Vec<f32>) -> bool,
) -> Result<(), String> {
    let mut blocks = Vec::new();
    decode::decode_raw(input, suffix, position, |block| {
        blocks.push(block);
        true
    })?;
    let mut source = source(blocks, eq.clone(), crate::vis::AudioTap::new()).0;
    loop {
        let block: Vec<_> = source.by_ref().take(PCM_BLOCK_SAMPLES).collect();
        if block.is_empty() || !consume(block) {
            break;
        }
    }
    Ok(())
}

#[test]
fn pcm_blocks_have_the_same_duration_for_cd_and_high_resolution_sources() {
    for rate in [RATE, 96_000, 192_000] {
        let mut sizes = Vec::new();
        decode(
            Box::new(std::io::Cursor::new(wav(rate, 2))),
            "wav",
            0.0,
            &crate::eq::shared(),
            |block| {
                sizes.push(block.len());
                true
            },
        )
        .unwrap();
        let (tail, full) = sizes.split_last().unwrap();
        assert!(
            full.iter().all(|&size| size == PCM_BLOCK_SAMPLES),
            "{rate}: {sizes:?}"
        );
        assert!(*tail > 0 && *tail <= PCM_BLOCK_SAMPLES && tail.is_multiple_of(2));
        assert!((sizes.iter().sum::<usize>() as i64 - i64::from(RATE) * 2).abs() < 128);
    }
}

fn wav(rate: u32, channels: u16) -> Vec<u8> {
    let size = rate * u32::from(channels) * 2;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&(size + 36).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    bytes.extend_from_slice(&(channels * 2).to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    for index in 0..rate {
        let sample = ((f64::from(index) * 440.0 * std::f64::consts::TAU / f64::from(rate)).sin()
            * 4000.0) as i16;
        for _ in 0..channels {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
    }
    bytes
}

fn decoded(rate: u32, channels: u16, position: f64, preamp: Option<f32>) -> Vec<f32> {
    let settings = crate::eq::EqSettings {
        on: preamp.is_some(),
        preamp_db: preamp.unwrap_or(0.0),
        ..Default::default()
    };
    let eq = Arc::new(std::sync::Mutex::new(settings));
    let mut result = Vec::new();
    decode(
        Box::new(std::io::Cursor::new(wav(rate, channels))),
        "wav",
        position,
        &eq,
        |block| {
            result.extend(block);
            true
        },
    )
    .unwrap();
    result
}

#[test]
fn mono_and_high_rate_audio_use_the_existing_stereo_dsp_format() {
    for (rate, channels) in [(RATE, 2), (48_000, 1), (96_000, 2)] {
        let audio = decoded(rate, channels, 0.0, None);
        assert!(
            (audio.len() as i64 - i64::from(RATE) * 2).abs() < 128,
            "{rate}: {}",
            audio.len()
        );
        assert!(audio.iter().any(|s| s.abs() > 0.05));
        assert!(audio.as_chunks::<2>().0.iter().all(|s| s[0] == s[1]));
    }
}

#[test]
fn accurate_seek_discards_audio_before_the_requested_time() {
    let entire = decoded(RATE, 2, 0.0, None);
    let sought = decoded(RATE, 2, 0.5, None);
    assert_eq!(sought.len(), RATE as usize);
    assert_eq!(sought, entire[RATE as usize..]);
}

#[test]
fn equalizer_changes_pcm_and_muting_output_keeps_the_visualizer() {
    let flat = decoded(RATE, 2, 0.0, None);
    let quiet = decoded(RATE, 2, 0.0, Some(-6.0));
    let rms = |samples: &[f32]| {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    };
    assert!((rms(&quiet) / rms(&flat) - 0.5012).abs() < 0.005);
    let tap = crate::vis::AudioTap::new();
    let source = source(vec![quiet.clone()], crate::eq::shared(), tap.clone()).0;
    assert!(source.amplify(0.0).all(|s| s == 0.0));
    assert!(tap.window(512, 0).iter().any(|s| s.abs() > 0.02));
}

#[test]
fn decoder_stops_when_consumer_cancels() {
    let eq = Arc::new(std::sync::Mutex::new(Default::default()));
    let mut blocks = 0;
    decode::decode_raw(
        Box::new(std::io::Cursor::new(wav(RATE, 2))),
        "wav",
        0.0,
        |_| {
            blocks += 1;
            false
        },
    )
    .unwrap();
    assert_eq!(blocks, 1);
    assert!(
        decode(
            Box::new(std::io::Cursor::new(b"not audio".to_vec())),
            "mp3",
            0.0,
            &eq,
            |_| true
        )
        .is_err()
    );
}
/// Opt-in smoke test against a disposable local Navidrome, never a user account.
#[test]
#[ignore = "requires the disposable local Navidrome fixture"]
fn local_navidrome_stream_decodes_and_seeks() {
    let server = std::env::var("ODEA_TEST_SERVER").expect("set a disposable local test server URL");
    let username = std::env::var("ODEA_TEST_USER").unwrap();
    let password = std::env::var("ODEA_TEST_PASSWORD").unwrap();
    let client = Client::new(
        &server,
        &username,
        password,
        &crate::settings::ProxyConfig::Off,
    )
    .unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let song = runtime.block_on(async {
        client.ping().await.unwrap();
        let albums = client.albums(0, true).await.unwrap();
        let album = client.album(&albums[0].id).await.unwrap();
        album.song[0].clone()
    });
    drop(runtime);
    for position in [0.0, 5.0] {
        let source = open_original(client.stream_url(&song.id));
        let eq = crate::eq::shared();
        let mut count = 0;
        let mut peak = 0.0f32;
        decode(Box::new(source), &song.suffix, position, &eq, |block| {
            count += block.len();
            peak = block.iter().fold(peak, |p, sample| p.max(sample.abs()));
            true
        })
        .unwrap();
        assert!(
            peak > 0.001,
            "the server stream must contain actual decoded audio"
        );
        assert!((count as f64 / (2.0 * f64::from(RATE)) - (song.duration - position)).abs() < 0.2);
    }
}

fn wav_section(bytes: &[u8], start: usize, end: usize) -> Vec<u8> {
    let mut section = bytes[..44].to_vec();
    section.extend_from_slice(&bytes[44 + start * 4..44 + end * 4]);
    let size = (section.len() - 8) as u32;
    section[4..8].copy_from_slice(&size.to_le_bytes());
    section[40..44].copy_from_slice(&((end - start) as u32 * 4).to_le_bytes());
    section
}

#[test]
fn split_wav_matches_continuous_reference_with_eq_and_limiter_across_boundary() {
    let bytes = wav(RATE, 2);
    let split = 12_347; // Non-silent, not a codec packet or output block boundary.
    let eq = crate::eq::shared();
    {
        let mut settings = eq.lock().unwrap();
        settings.on = true;
        settings.bands_db[2] = 9.0;
        settings.preamp_db = 12.0;
    }
    let reference: Vec<_> = source(
        raw(bytes.clone(), "wav", 0.0),
        eq.clone(),
        crate::vis::AudioTap::new(),
    )
    .0
    .collect();
    let (mut joined, preparation, events, first) = source(
        raw(wav_section(&bytes, 0, split), "wav", 0.0),
        eq,
        crate::vis::AudioTap::new(),
    );
    let second = track(2, 1);
    assert!(preparation.put(
        0,
        input(
            second.clone(),
            raw(wav_section(&bytes, split, RATE as usize), "wav", 0.0)
        )
    ));
    let before: Vec<_> = joined.by_ref().take(split * 2).collect();
    assert!(
        events.try_recv().is_err(),
        "metadata stays on the first occurrence through its last sample"
    );
    assert_eq!(first.samples.load(Ordering::Relaxed), (split * 2) as u64);
    assert_eq!(second.samples.load(Ordering::Relaxed), 0);
    let first_new = joined.next().unwrap();
    assert!(matches!(events.try_recv(), Ok(Boundary::Started(t)) if t.generation == 2));
    let actual: Vec<_> = before
        .into_iter()
        .chain([first_new])
        .chain(joined)
        .collect();
    assert_eq!(actual.len(), reference.len());
    assert_eq!(
        actual, reference,
        "no missing, repeated, overlapped or padded samples"
    );
    assert_eq!(
        second.samples.load(Ordering::Relaxed),
        ((RATE as usize - split) * 2) as u64
    );
}

#[test]
fn last_sample_queue_edit_cancels_already_decoded_successor() {
    let (mut joined, preparation, events, _) = source(
        vec![vec![0.2; 2000]],
        crate::eq::shared(),
        crate::vis::AudioTap::new(),
    );
    let second = track(2, 1);
    preparation.put(0, input(second.clone(), vec![vec![0.4; 2000]]));
    assert_eq!(joined.by_ref().take(2000).count(), 2000);
    preparation.cancel();
    assert_eq!(joined.next(), None);
    assert_eq!(second.samples.load(Ordering::Relaxed), 0);
    assert!(events.try_recv().is_err());
}

#[test]
fn late_preparation_buffers_whole_frames_without_advancing_or_repeating_audio() {
    let (mut joined, preparation, events, first) = source(
        vec![vec![0.2; 2000]],
        crate::eq::shared(),
        crate::vis::AudioTap::new(),
    );
    let second = track(2, 1);
    let (send, receive) = mpsc::sync_channel(1);
    preparation.put(0, Input::new(second.clone(), receive));
    assert!(joined.by_ref().take(2000).all(|s| s == 0.2));
    let consumed = first.samples.load(Ordering::Relaxed);
    assert_eq!(joined.next(), Some(0.0));
    send.send(Ok(vec![0.4; 1000])).unwrap();
    drop(send);
    assert_eq!(joined.next(), Some(0.0), "finish the silent stereo frame");
    assert_eq!(first.samples.load(Ordering::Relaxed), consumed);
    assert!(events.try_recv().is_err());
    assert!(joined.by_ref().all(|s| s == 0.4));
    assert_eq!(second.samples.load(Ordering::Relaxed), 1000);
    assert!(matches!(events.try_recv(), Ok(Boundary::Started(_))));
}

#[test]
fn seek_or_skip_cancels_entire_output_chain_even_after_natural_handoff() {
    let first = track(1, 1);
    let current = Arc::new(AtomicU64::new(1));
    let prep = Arc::new(Preparation::default());
    let second = track(2, 1);
    prep.put(0, input(second.clone(), vec![vec![0.4; 2000]]));
    let (send, _) = mpsc::channel();
    let mut joined = ContinuousSource::new(
        input(first, vec![vec![0.2; 2000]]),
        prep.clone(),
        current.clone(),
        send,
        crate::eq::shared(),
        crate::vis::AudioTap::new(),
    );
    assert_eq!(joined.by_ref().take(2002).count(), 2002);
    prep.cancel();
    assert_eq!(
        joined.next(),
        Some(0.4),
        "cancelling a future candidate cannot stop an already active occurrence"
    );
    current.store(3, Ordering::Release);
    assert_eq!(joined.next(), None);
}

#[test]
fn failed_preparation_reports_the_next_occurrence_after_current_tail() {
    let (mut joined, prep, events, _) = source(
        vec![vec![0.2; 2000]],
        crate::eq::shared(),
        crate::vis::AudioTap::new(),
    );
    let (send, receive) = mpsc::sync_channel(1);
    send.send(Err("The server refused this track.".into()))
        .unwrap();
    drop(send);
    prep.put(0, Input::new(track(2, 1), receive));
    assert!(joined.by_ref().take(2000).all(|s| s == 0.2));
    assert_eq!(joined.next(), None);
    assert!(matches!(events.try_recv(), Ok(Boundary::Failed(t, _)) if t.generation == 2));
}

#[test]
fn flac_and_lame_gap_metadata_preserve_track_lengths_and_continuous_output() {
    let cases: [(&str, &[u8], &[u8]); 2] = [
        (
            "flac",
            include_bytes!("../../../../../tests/fixtures/gapless/first.flac"),
            include_bytes!("../../../../../tests/fixtures/gapless/second.flac"),
        ),
        (
            "mp3",
            include_bytes!("../../../../../tests/fixtures/gapless/first.mp3"),
            include_bytes!("../../../../../tests/fixtures/gapless/second.mp3"),
        ),
    ];
    let original: Vec<_> = raw(wav(RATE, 2), "wav", 0.0)
        .into_iter()
        .flatten()
        .collect();
    for (suffix, first, second) in cases {
        let first = raw(first.to_vec(), suffix, 0.0);
        let second = raw(second.to_vec(), suffix, 0.0);
        assert_eq!(
            first.iter().map(Vec::len).sum::<usize>(),
            12347 * 2,
            "{suffix} encoder delay and padding"
        );
        assert_eq!(
            second.iter().map(Vec::len).sum::<usize>(),
            (RATE as usize - 12347) * 2
        );
        let decoded: Vec<_> = first.iter().chain(&second).flatten().copied().collect();
        if suffix == "flac" {
            assert_eq!(decoded, original);
        } else {
            let rms = (decoded
                .iter()
                .zip(&original)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f32>()
                / original.len() as f32)
                .sqrt();
            assert!(rms < 0.01, "lossy reference error {rms}");
        }
        // Exercise rodio's continuous conversion into a common 48 kHz device
        // format too. Separate per-track converters would reset at the split.
        let reference = source(
            vec![decoded],
            crate::eq::shared(),
            crate::vis::AudioTap::new(),
        )
        .0;
        let expected: Vec<_> =
            rodio::source::UniformSourceIterator::new(reference, 2, 48_000).collect();
        let (joined, prep, _, _) = source(first, crate::eq::shared(), crate::vis::AudioTap::new());
        prep.put(0, input(track(2, 1), second));
        let actual: Vec<_> = rodio::source::UniformSourceIterator::new(joined, 2, 48_000).collect();
        assert_eq!(actual, expected, "{suffix} 48 kHz output boundary");
    }
}

#[test]
fn selected_mp3_rejects_an_original_codec_before_emitting_audio() {
    let mut emitted = false;
    let result = decode::decode_mp3(Box::new(std::io::Cursor::new(wav(RATE, 2))), 0.0, |_| {
        emitted = true;
        true
    });
    assert!(result.is_err());
    assert!(!emitted);
}

#[test]
#[ignore = "requires the disposable local Navidrome fixture"]
fn local_navidrome_quality_decodes_seeks_and_reconnects() {
    let server = std::env::var("ODEA_TEST_SERVER").unwrap();
    assert!(
        server.starts_with("http://127.0.0.1:"),
        "use only an isolated local fixture"
    );
    let client = Client::new(
        &server,
        &std::env::var("ODEA_TEST_USER").unwrap(),
        std::env::var("ODEA_TEST_PASSWORD").unwrap(),
        &crate::settings::ProxyConfig::Off,
    )
    .unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let song = runtime.block_on(async {
        client.ping().await.unwrap();
        let albums = client.albums(0, true).await.unwrap();
        client.album(&albums[0].id).await.unwrap().song[0].clone()
    });
    for quality in Quality::ALL {
        for position in [0.0, 5.0, 17.0] {
            let plan = runtime
                .block_on(client.streaming_plan(&song.id, quality, position))
                .unwrap();
            assert!(plan.seekable);
            let source: Box<dyn MediaSource> = if plan.ranged {
                Box::new(open_original(plan.url))
            } else {
                let conversion = Conversion {
                    family: "song".into(),
                    start: position,
                    kbps: quality.kbps().unwrap(),
                    seekable: plan.seekable,
                };
                let buffers = Buffers::new(super::super::stream::StreamHttp::new(
                    crate::settings::ProxyConfig::Off,
                ));
                Box::new(
                    HttpSource::convert(&buffers, conversion, original_request(plan.url)).unwrap(),
                )
            };
            let mut count = 0;
            let consume = |block: Vec<f32>| {
                count += block.len();
                true
            };
            let mut observation = None;
            let expected =
                (quality != Quality::Original).then_some(symphonia::core::codecs::CODEC_TYPE_MP3);
            decode::decode_observed(
                source,
                &song.suffix,
                plan.decode_position,
                SeekMode::Accurate,
                expected,
                |facts| observation = Some(facts),
                consume,
            )
            .unwrap();
            let observed = observation.unwrap();
            assert!(observed.sample_rate > 0 && observed.channels > 0);
            if quality != Quality::Original {
                assert_eq!(observed.codec, "mp3");
            }
            let seconds = count as f64 / (2.0 * f64::from(RATE));
            assert!(
                (seconds - (song.duration - position)).abs() < 0.15,
                "{quality:?} at {position}: {seconds} decoded seconds"
            );
        }
    }
}

#[test]
#[ignore = "requires a native audio output device; opens a paused, muted sink"]
fn paused_native_output_reports_quality_failure_without_playing() {
    use crate::navidrome::test_server::{Server, response};
    let server = Server::spawn(|request| {
        let body = if request.contains("getOpenSubsonicExtensions") {
            serde_json::json!({"status":"ok","openSubsonicExtensions":[{"name":"transcoding","versions":[1]}]})
        } else {
            serde_json::json!({"status":"ok","transcodeDecision":{"canTranscode":false,"sourceStream":{"protocol":"http","container":"flac","codec":"flac","audioChannels":2,"audioBitrate":900000}}})
        };
        response(
            "200 OK",
            "Content-Type: application/json\r\n",
            &serde_json::to_vec(&serde_json::json!({"subsonic-response":body})).unwrap(),
        )
    });
    let root = std::env::current_dir()
        .unwrap()
        .join(".cache")
        .join(format!("paused-output-test-{}", next_generation()));
    let dirs = crate::paths::AppDirs {
        config: root.join("config"),
        state: root.join("state"),
        cache: root.join("cache"),
    };
    let backend = super::super::backend::Backend::spawn(Arc::new(|| {}), dirs);
    let (send, receive) = mpsc::channel();
    let player = Player::spawn(
        crate::settings::ProxyConfig::Off,
        backend.stream_resolver(),
        crate::eq::shared(),
        crate::vis::AudioTap::new(),
        Arc::new(move |event| {
            let _ = send.send(event);
        }),
    );
    player.send(Command::Volume(0.0));
    let generation = next_generation();
    player.send(Command::Load {
        quality: Quality::Mp3Standard,
        generation,
        listening: Default::default(),
        client: Client::new(
            &server.url,
            "fixture",
            "fixture-only".into(),
            &crate::settings::ProxyConfig::Off,
        )
        .unwrap(),
        song: Box::new(Song {
            id: "fixture".into(),
            duration: 40.0,
            ..Default::default()
        }),
        position: 0.0,
        paused: true,
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let event = receive
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("paused failure must arrive without pressing play");
        match event {
            Event::Failed {
                generation: actual,
                message,
            } => {
                assert_eq!(actual, generation);
                assert!(message.contains("cannot provide MP3"), "{message}");
                break;
            }
            Event::Position { started, .. } => assert!(!started),
            _ => {}
        }
    }
    drop(player);
    drop(backend);
    if root.exists() {
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn inspector_observes_96khz_before_stereo_44100_processing() {
    let mut observed = Vec::new();
    let mut samples = 0;
    decode::decode_observed(
        Box::new(std::io::Cursor::new(wav(96_000, 2))),
        "wav",
        0.0,
        SeekMode::Accurate,
        None,
        |facts| observed.push(facts),
        |block| {
            samples += block.len();
            true
        },
    )
    .unwrap();
    assert_eq!(
        observed.len(),
        1,
        "publish changes, never one event per audio block"
    );
    assert_eq!(observed[0].sample_rate, 96_000);
    assert_eq!(observed[0].channels, 2);
    assert_eq!(observed[0].bit_depth, Some(16));
    assert!(observed[0].codec.contains("pcm"));
    assert!((samples as i64 - i64::from(RATE) * 2).abs() < 200);
}

#[test]
fn downloaded_audio_decodes_and_seeks_without_any_network_or_output_device() {
    use crate::{
        navidrome::downloads::{
            audio_path,
            worker::{Available, Shared},
        },
        settings::ProxyConfig,
    };
    let root =
        std::env::temp_dir().join(format!("odea-local-player-{:016x}", rand::random::<u64>()));
    std::fs::create_dir(&root).unwrap();
    let client = Client::offline("http://127.0.0.1:1", "listener", &ProxyConfig::Off).unwrap();
    let audio = wav(44_100, 2);
    let song = Song {
        id: "downloaded".into(),
        suffix: "wav".into(),
        ..Default::default()
    };
    let path = audio_path(&root, &song.id);
    std::fs::write(&path, &audio).unwrap();
    let available = Shared::default();
    *available.write().unwrap() = Available {
        scope: client.scope.clone(),
        root: root.clone(),
        songs: [song.id.clone()].into(),
    };
    let (requests, mut received) = tokio::sync::mpsc::unbounded_channel();
    let resolver =
        super::super::backend::StreamResolver::new(requests, available.clone(), Default::default());
    let buffers = Buffers::new(super::super::stream::StreamHttp::new(ProxyConfig::Off));
    for offset in [0., 0.1, 0.5] {
        let mut next = track(1, 1);
        let details = Arc::get_mut(&mut next).unwrap();
        details.song = song.clone();
        details.offset = offset;
        let (samples, receive) = mpsc::sync_channel(512);
        let job = DecodeJob {
            chain: 1,
            track: next,
            client: client.clone(),
            samples,
        };
        decode_job(
            &job,
            &buffers,
            &Arc::new(AtomicU64::new(1)),
            &resolver,
            &|_| {},
        )
        .unwrap();
        drop(job);
        let actual: Vec<f32> = receive.into_iter().flat_map(Result::unwrap).collect();
        let expected: Vec<f32> = raw(audio.clone(), "wav", offset)
            .into_iter()
            .flatten()
            .collect();
        assert!(!actual.is_empty());
        assert_eq!(actual, expected);
    }
    assert!(
        !buffers.http.is_initialized(),
        "local audio never builds a blocking HTTP client"
    );
    assert!(
        received.try_recv().is_err(),
        "local audio never asks for a stream"
    );
    // An account mismatch cannot fall through to unauthenticated networking.
    available.write().unwrap().scope = "another-account".into();
    let (samples, _) = mpsc::sync_channel(1);
    let mut next = track(1, 1);
    Arc::get_mut(&mut next).unwrap().song = song;
    let job = DecodeJob {
        chain: 1,
        track: next,
        client,
        samples,
    };
    assert!(
        decode_job(
            &job,
            &buffers,
            &Arc::new(AtomicU64::new(1)),
            &resolver,
            &|_| {}
        )
        .unwrap_err()
        .contains("not downloaded")
    );
    std::fs::remove_dir_all(root).unwrap();
}

/// Runs decoder jobs against one loopback server, without an output device.
struct Decoding {
    client: Client,
    buffers: Buffers,
    resolver: super::super::backend::StreamResolver,
    current: Arc<AtomicU64>,
    song: Song,
    quality: Quality,
}

impl Decoding {
    fn new(server: &str, song: Song) -> Self {
        let proxy = crate::settings::ProxyConfig::Off;
        let (requests, mut plans) = tokio::sync::mpsc::unbounded_channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                while let Some(super::super::backend::Request::StreamingPlan {
                    client,
                    id,
                    quality,
                    position,
                    reply,
                }) = plans.recv().await
                {
                    let _ = reply.send(client.streaming_plan(&id, quality, position).await);
                }
            });
        });
        Self {
            client: Client::new(server, "fixture", "fixture-only".into(), &proxy).unwrap(),
            buffers: Buffers::new(super::super::stream::StreamHttp::new(proxy)),
            resolver: super::super::backend::StreamResolver::new(
                requests,
                Default::default(),
                Default::default(),
            ),
            current: Arc::new(AtomicU64::new(1)),
            song,
            quality: Quality::Original,
        }
    }

    /// Decodes at most `blocks` PCM blocks as a new playback of the song.
    fn play(&self, position: f64, prepared: bool, blocks: usize) -> Result<Vec<f32>, String> {
        let chain = if prepared {
            self.current.load(Ordering::Acquire)
        } else {
            self.current.fetch_add(1, Ordering::AcqRel) + 1
        };
        let mut next = track(chain, chain);
        let details = Arc::get_mut(&mut next).unwrap();
        details.song = self.song.clone();
        details.offset = position;
        details.quality = self.quality;
        details.gate = Arc::new(std::sync::atomic::AtomicU8::new(if prepared {
            1
        } else {
            2
        }));
        let (samples, receive) = mpsc::sync_channel(1);
        let job = DecodeJob {
            chain,
            track: next,
            client: self.client.clone(),
            samples,
        };
        std::thread::scope(|scope| {
            let decoder = scope.spawn(move || {
                decode_job(&job, &self.buffers, &self.current, &self.resolver, &|_| {})
            });
            let mut pcm = Vec::new();
            for block in receive.iter().take(blocks) {
                pcm.extend(block.unwrap());
            }
            drop(receive);
            decoder.join().unwrap().map(|()| pcm)
        })
    }
}

fn long_wav(seconds: u32) -> Vec<u8> {
    let second = &wav(RATE, 2)[44..];
    let mut bytes = wav(RATE, 2)[..44].to_vec();
    bytes.extend(second.repeat(seconds as usize));
    let size = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&(size - 8).to_le_bytes());
    bytes[40..44].copy_from_slice(&(size - 44).to_le_bytes());
    bytes
}

#[test]
fn next_and_seek_decode_from_the_bytes_the_prepared_song_downloaded() {
    let audio = long_wav(60);
    let (server, ranges) = crate::navidrome::test_server::Server::ranges(audio.clone());
    let decoding = Decoding::new(
        &server.url,
        Song {
            id: "next".into(),
            suffix: "wav".into(),
            size: Some(audio.len() as u64),
            duration: 60.0,
            ..Default::default()
        },
    );
    decoding.play(0.0, true, 25).unwrap();
    let started = decoding.play(0.0, false, usize::MAX).unwrap();
    assert_eq!(started.len(), 60 * RATE as usize * 2);
    let requests = ranges.lock().unwrap().clone();
    let mut held = requests.clone();
    held.sort();
    assert!(
        held.windows(2).all(|pair| pair[0].1 <= pair[1].0),
        "no byte is downloaded twice: {requests:?}"
    );
    for position in [59.0, 30.0, 0.5] {
        let sought = decoding.play(position, false, 5).unwrap();
        let start = (position * f64::from(RATE)) as usize * 2;
        assert_eq!(sought, started[start..start + sought.len()]);
    }
    assert_eq!(*ranges.lock().unwrap(), requests);
}

#[test]
fn undecodable_audio_is_downloaded_again_by_the_next_load() {
    let (server, ranges) = crate::navidrome::test_server::Server::ranges(vec![0; 9000]);
    let decoding = Decoding::new(
        &server.url,
        Song {
            id: "damaged".into(),
            suffix: "wav".into(),
            ..Default::default()
        },
    );
    for load in 1..=2 {
        let error = decoding.play(0.0, false, 1).unwrap_err();
        assert!(error.contains("could not be opened"), "{error}");
        assert_eq!(ranges.lock().unwrap().len(), load);
    }
}

#[test]
fn a_download_error_is_reported_with_its_reason_instead_of_a_decoding_error() {
    let audio = long_wav(30);
    let server = crate::navidrome::test_server::Server::spawn(move |request| {
        if request.contains("bytes=0-") {
            let end = 1024 * 1024;
            crate::navidrome::test_server::response(
                "206 Partial Content",
                &format!("Content-Range: bytes 0-{}/{}\r\n", end - 1, audio.len()),
                &audio[..end],
            )
        } else {
            crate::navidrome::test_server::response("503 Service Unavailable", "", b"")
        }
    });
    let decoding = Decoding::new(
        &server.url,
        Song {
            id: "unreachable".into(),
            suffix: "wav".into(),
            ..Default::default()
        },
    );
    assert_eq!(
        decoding.play(20.0, false, 1).unwrap_err(),
        "The server refused audio playback (HTTP 503)."
    );
}

#[test]
fn stopping_the_player_discards_buffered_songs() {
    let (server, ranges) = crate::navidrome::test_server::Server::ranges(vec![7; 9000]);
    let (requests, _) = tokio::sync::mpsc::unbounded_channel();
    let player = Player::spawn(
        crate::settings::ProxyConfig::Off,
        super::super::backend::StreamResolver::new(
            requests,
            Default::default(),
            Default::default(),
        ),
        crate::eq::shared(),
        crate::vis::AudioTap::new(),
        Arc::new(|_| {}),
    );
    let open = || {
        HttpSource::open(
            &player.buffers,
            "song",
            original_request(reqwest::Url::parse(&server.url).unwrap()),
        )
        .unwrap()
    };
    drop(open());
    drop(open());
    assert_eq!(ranges.lock().unwrap().len(), 1);
    player.send(Command::Stop);
    drop(open());
    assert_eq!(ranges.lock().unwrap().len(), 2);
}

/// Silent MPEG-1 Layer III frames at 44.1 kHz stereo, 1152 samples each.
fn mp3_frames(kbps: usize, count: usize) -> Vec<u8> {
    let index = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ]
    .iter()
    .position(|rate| *rate == kbps)
    .unwrap() as u8
        + 1;
    let mut frame = vec![0; 144_000 * kbps / 44_100];
    frame[..4].copy_from_slice(&[0xff, 0xfb, index << 4, 0]);
    frame.repeat(count)
}

fn mp3_seconds(frames: usize) -> f64 {
    frames as f64 * 1152.0 / f64::from(RATE)
}

fn mp3_song(audio: &[u8], frames: usize) -> Song {
    Song {
        id: "mp3".into(),
        suffix: "mp3".into(),
        size: Some(audio.len() as u64),
        duration: mp3_seconds(frames),
        ..Default::default()
    }
}

fn pcm_seconds(samples: usize) -> f64 {
    samples as f64 / (2.0 * f64::from(RATE))
}

#[test]
fn a_far_mp3_seek_skips_the_audio_before_it() {
    let frames = 12_000;
    let audio = mp3_frames(320, frames);
    let (server, ranges) = crate::navidrome::test_server::Server::ranges(audio.clone());
    let decoding = Decoding::new(&server.url, mp3_song(&audio, frames));
    let position = 180.0;
    let target = (audio.len() as f64 * position / decoding.song.duration) as u64;
    let pcm = decoding.play(position, false, usize::MAX).unwrap();
    let left = decoding.song.duration - position;
    assert!((pcm_seconds(pcm.len()) - left).abs() < 0.1);
    let requests = ranges.lock().unwrap().clone();
    let mebibyte = 1024 * 1024;
    assert!(target > 6 * mebibyte);
    for (start, end) in &requests {
        assert!(
            *end <= 6 * mebibyte && *start <= mebibyte || *start >= target - mebibyte,
            "{requests:?}"
        );
    }
    assert!(
        requests
            .iter()
            .any(|(start, _)| *start >= target - mebibyte),
        "{requests:?}"
    );
}

#[test]
fn a_buffered_mp3_seeks_accurately_without_a_request() {
    let frames = 4_000;
    let audio = mp3_frames(320, frames);
    let (server, ranges) = crate::navidrome::test_server::Server::ranges(audio.clone());
    let decoding = Decoding::new(&server.url, mp3_song(&audio, frames));
    decoding.play(0.0, false, usize::MAX).unwrap();
    let requests = ranges.lock().unwrap().len();
    for position in [90.0, 12.5] {
        let pcm = decoding.play(position, false, usize::MAX).unwrap();
        let left = decoding.song.duration - position;
        assert!((pcm_seconds(pcm.len()) - left).abs() < 0.001);
    }
    assert_eq!(ranges.lock().unwrap().len(), requests);
}

#[test]
fn an_estimated_seek_never_cuts_the_end_of_a_variable_bitrate_song() {
    let mut tag = mp3_frames(320, 1);
    tag[36..40].copy_from_slice(b"Xing");
    tag[43] = 1;
    tag[44..48].copy_from_slice(&2000u32.to_be_bytes());
    let mut audio = tag;
    audio.extend(mp3_frames(320, 1000));
    audio.extend(mp3_frames(64, 1000));
    let mut samples = 0;
    decode::decode_observed(
        Box::new(std::io::Cursor::new(audio)),
        "mp3",
        mp3_seconds(1000),
        SeekMode::Coarse,
        None,
        |_| {},
        |block| {
            samples += block.len();
            true
        },
    )
    .unwrap();
    // Half of the bytes hold only 600 of the 2000 frames.
    let expected = mp3_seconds(1400);
    assert!((pcm_seconds(samples) - expected).abs() < 0.2);
}

#[test]
fn an_mp3_seek_falls_back_to_reading_when_it_cannot_be_estimated() {
    struct Unsized(std::io::Cursor<Vec<u8>>);
    impl std::io::Read for Unsized {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            self.0.read(buffer)
        }
    }
    impl std::io::Seek for Unsized {
        fn seek(&mut self, from: std::io::SeekFrom) -> std::io::Result<u64> {
            self.0.seek(from)
        }
    }
    impl MediaSource for Unsized {
        fn is_seekable(&self) -> bool {
            true
        }
        fn byte_len(&self) -> Option<u64> {
            None
        }
    }
    let mut samples = 0;
    decode::decode_observed(
        Box::new(Unsized(std::io::Cursor::new(mp3_frames(128, 1000)))),
        "mp3",
        10.0,
        SeekMode::Coarse,
        None,
        |_| {},
        |block| {
            samples += block.len();
            true
        },
    )
    .unwrap();
    assert!((pcm_seconds(samples) - (mp3_seconds(1000) - 10.0)).abs() < 0.001);
}

/// Converts to silent 128 kbps MP3 from the requested offset. `held` limits how
/// much of the first response arrives before it stalls. Later offsets refuse the
/// decision token `refused`.
fn converting_server(
    frames: usize,
    held: usize,
    refused: &str,
) -> (
    crate::navidrome::test_server::Server,
    Arc<std::sync::Mutex<Vec<String>>>,
) {
    use std::io::{Read, Write};
    let log = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = log.clone();
    let refused = refused.to_owned();
    let server = crate::navidrome::test_server::Server::streaming(move |request, socket| {
        let target = request.split_whitespace().nth(1).unwrap();
        let url = reqwest::Url::parse("http://fixture")
            .unwrap()
            .join(target)
            .unwrap();
        let json = |value: serde_json::Value| {
            crate::navidrome::test_server::response(
                "200 OK",
                "Content-Type: application/json\r\n",
                &serde_json::to_vec(&serde_json::json!({"subsonic-response": value})).unwrap(),
            )
        };
        if url.path().contains("getOpenSubsonicExtensions") {
            let _ = socket.write_all(&json(serde_json::json!({"status":"ok","openSubsonicExtensions":[{"name":"transcoding","versions":[1]}]})));
        } else if url.path().contains("getTranscodeDecision") {
            let token = {
                let mut log = seen.lock().unwrap();
                log.push("decision".to_owned());
                let decisions = log.iter().filter(|entry| *entry == "decision").count();
                format!("token {decisions}")
            };
            let stream = |codec: &str, bitrate: u32| serde_json::json!({"protocol":"http","container":codec,"codec":codec,"audioChannels":2,"audioBitrate":bitrate});
            let _ = socket.write_all(&json(serde_json::json!({"status":"ok","transcodeDecision":{"canTranscode":true,"transcodeParams":token,"sourceStream":stream("flac",900_000),"transcodeStream":stream("mp3",128_000)}})));
        } else {
            let offset: f64 = url
                .query_pairs()
                .find(|(name, _)| name == "offset")
                .unwrap()
                .1
                .parse()
                .unwrap();
            if offset > 0.0
                && url
                    .query_pairs()
                    .any(|(_, value)| value == refused.as_str())
            {
                seen.lock().unwrap().push(format!("refused {offset}"));
                let _ = socket.write_all(&crate::navidrome::test_server::response(
                    "410 Gone", "", b"",
                ));
                return;
            }
            seen.lock().unwrap().push(format!("stream {offset}"));
            let skipped = (offset * f64::from(RATE) / 1152.0) as usize;
            let body = mp3_frames(128, frames - skipped);
            let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            let sent = if offset == 0.0 {
                held.min(body.len())
            } else {
                body.len()
            };
            if socket.write_all(&body[..sent]).is_ok() && sent < body.len() {
                let _ = socket.set_read_timeout(Some(Duration::from_secs(20)));
                let _ = socket.read(&mut [0]);
            }
        }
    });
    (server, log)
}

#[test]
fn seeking_inside_converted_audio_decodes_buffered_bytes_without_a_request() {
    let frames = 4000;
    let (server, requests) = converting_server(frames, usize::MAX, "");
    let mut decoding = Decoding::new(&server.url, mp3_song(&[], frames));
    decoding.quality = Quality::Mp3Standard;
    decoding.play(0.0, true, 5).unwrap();
    let whole = decoding.play(0.0, false, usize::MAX).unwrap();
    assert!((pcm_seconds(whole.len()) - decoding.song.duration).abs() < 0.001);
    for position in [60.0, 59.0, 2.5] {
        let pcm = decoding.play(position, false, usize::MAX).unwrap();
        let left = decoding.song.duration - position;
        assert!((pcm_seconds(pcm.len()) - left).abs() < 0.001, "{position}");
    }
    assert_eq!(*requests.lock().unwrap(), ["decision", "stream 0"]);
}

#[test]
fn seeking_past_converted_audio_asks_the_server_for_a_new_offset() {
    let frames = 4000;
    // The first conversion stalls after about 40 seconds.
    let (server, requests) = converting_server(frames, 640_000, "");
    let mut decoding = Decoding::new(&server.url, mp3_song(&[], frames));
    decoding.quality = Quality::Mp3Standard;
    decoding.play(0.0, false, 1500).unwrap();
    decoding.play(20.0, false, 5).unwrap();
    assert_eq!(requests.lock().unwrap().len(), 2);
    let pcm = decoding.play(80.0, false, usize::MAX).unwrap();
    let left = decoding.song.duration - 80.0;
    assert!((pcm_seconds(pcm.len()) - left).abs() < 0.05);
    decoding.play(90.0, false, 5).unwrap();
    assert_eq!(
        *requests.lock().unwrap(),
        ["decision", "stream 0", "stream 80"],
        "one decision serves every offset"
    );
}

#[test]
fn a_reused_decision_the_server_refuses_is_negotiated_again_once() {
    let frames = 4000;
    let (server, requests) = converting_server(frames, 640_000, "token 1");
    let mut decoding = Decoding::new(&server.url, mp3_song(&[], frames));
    decoding.quality = Quality::Mp3Standard;
    decoding.play(0.0, false, 5).unwrap();
    decoding.play(80.0, false, 5).unwrap();
    assert_eq!(
        *requests.lock().unwrap(),
        [
            "decision",
            "stream 0",
            "refused 80",
            "decision",
            "stream 80"
        ]
    );
}

/// Silent 16-bit stereo frames of 4096 samples, without a seek table.
fn flac_without_seek_table(frames: u32) -> Vec<u8> {
    fn crc(bytes: &[u8], polynomial: u16, width: u32) -> u16 {
        let top = 1 << (width - 1);
        bytes.iter().fold(0, |sum, byte| {
            (0..8).fold(sum ^ (u16::from(*byte) << (width - 8)), |sum, _| {
                let shifted = sum << 1;
                let next = if sum & top != 0 {
                    shifted ^ polynomial
                } else {
                    shifted
                };
                if width == 8 { next & 0xff } else { next }
            })
        })
    }
    let mut file = b"fLaC\x80\0\0\x22".to_vec();
    file.extend_from_slice(&4096u16.to_be_bytes());
    file.extend_from_slice(&4096u16.to_be_bytes());
    file.extend_from_slice(&[0; 6]);
    let facts = u64::from(RATE) << 44 | 1 << 41 | 15 << 36 | (u64::from(frames) * 4096);
    file.extend_from_slice(&facts.to_be_bytes());
    file.extend_from_slice(&[0; 16]);
    for number in 0..frames {
        let mut frame = vec![0xff, 0xf8, 0xc9, 0x18];
        let number = char::from_u32(number).unwrap();
        frame.extend_from_slice(number.encode_utf8(&mut [0; 4]).as_bytes());
        frame.push(crc(&frame, 0x07, 8) as u8);
        for _ in 0..2 {
            frame.push(2);
            frame.resize(frame.len() + 8192, 0);
        }
        let sum = crc(&frame, 0x8005, 16);
        frame.extend_from_slice(&sum.to_be_bytes());
        file.extend_from_slice(&frame);
    }
    file
}

#[test]
fn rewinding_a_flac_without_a_seek_table_requests_nothing_ahead_of_the_buffer() {
    let frames = 2_800;
    let audio = flac_without_seek_table(frames);
    let (server, ranges) = crate::navidrome::test_server::Server::ranges(audio.clone());
    let song = Song {
        id: "flac".into(),
        suffix: "flac".into(),
        size: Some(audio.len() as u64),
        duration: f64::from(frames) * 4096.0 / f64::from(RATE),
        ..Default::default()
    };
    let decoding = Decoding::new(&server.url, song);
    let second = (RATE as usize * 2).div_ceil(PCM_BLOCK_SAMPLES);
    let played = decoding.play(0.0, false, 30 * second).unwrap();
    assert!(pcm_seconds(played.len()) < 40.0);
    decoding.play(10.0, false, 2 * second).unwrap();
    let mut held = 0;
    for (start, end) in ranges.lock().unwrap().iter() {
        assert!(*start <= held, "{start} is past {held}");
        held = held.max(*end);
    }
    let pcm = decoding
        .play(decoding.song.duration - 2.0, false, usize::MAX)
        .unwrap();
    assert!((pcm_seconds(pcm.len()) - 2.0).abs() < 0.001);
}
