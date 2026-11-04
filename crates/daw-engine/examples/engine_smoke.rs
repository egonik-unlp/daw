//! Runs the real engine on the real audio server for a few seconds and prints what it reports.
//! Everything plays at −60 dB, so it can run at any time without being heard.
//! `cargo run --release -p daw-engine --example engine_smoke`

use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use daw_engine::{Command, Engine, prepare_process};
use daw_model::registry::index;
use daw_model::time::TICKS_PER_BEAT;
use daw_model::{Note, NoteId, Song, Track, TrackId, TrackKind};

fn song(notes: u64) -> Song {
    let mut track = Track::new(TrackId(1), "Quiet", TrackKind::Instrument);
    track.params.set(index::TRACK_LEVEL, -60.0);
    for i in 0..notes {
        track.notes.push(Note {
            id: NoteId(i + 1),
            pitch: 48 + (i % 24) as u8,
            start: i * TICKS_PER_BEAT / 2,
            len: TICKS_PER_BEAT / 2,
            strength: 0.8,
        });
    }
    Song { tracks: vec![Arc::new(track)], ..Song::default() }
}

fn main() {
    prepare_process();
    let mut engine = match Engine::start(&song(64)) {
        Ok(e) => e,
        Err(message) => {
            eprintln!("{}", message.render(daw_model::Language::English));
            std::process::exit(1);
        }
    };
    sleep(Duration::from_millis(300));
    engine.housekeeping();
    println!("started: {:?}", engine.status());

    assert!(!engine.is_playing());
    assert!(engine.send(Command::SetMetronome(false)));
    assert!(engine.send(Command::PreviewOn { key: 1, track: TrackId(1), pitch: 60, strength: 0.8 }));
    sleep(Duration::from_millis(100));
    assert!(engine.send(Command::PreviewOff { key: 1 }));

    assert!(engine.send(Command::PlayFrom(0)));
    let mut last = 0;
    for second in 1..=3 {
        // A live edit every 100 ms, as a drag in the UI would cause.
        for edit in 0..10 {
            sleep(Duration::from_millis(100));
            assert!(engine.install_song(&song(64 + edit)));
            engine.housekeeping();
        }
        let position = engine.position();
        println!("after {second} s: position {position}, advanced {}", position - last);
        assert!(position > last, "the song isn't advancing");
        last = position;
    }
    assert!(engine.is_playing());
    assert!(engine.send(Command::Stop));
    sleep(Duration::from_millis(300));
    assert!(!engine.is_playing());
    let stopped_at = engine.position();
    sleep(Duration::from_millis(100));
    assert_eq!(engine.position(), stopped_at, "a stopped song holds its position");
    engine.housekeeping();
    let status = engine.status();
    println!("finished: {status:?}");
    assert!(!status.server_gone);
    std::process::exit(if status.dropouts == 0 { 0 } else { 3 });
}
