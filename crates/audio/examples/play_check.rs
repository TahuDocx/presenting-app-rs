//! Measures the real sound path: start and seek time, then gaps while half of the cores are busy.
//! Run: `play_check <file> [seconds] [volume]`. The sound is so quiet that nobody hears it.
//! It also records what the sound device plays (WASAPI loopback) and looks for silence in it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::StreamConfig;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use presenting_audio::player::FfmpegPlayer;
use presenting_core::audio::AudioPlayer;
use presenting_core::types::{AudioState, AudioStatus};

/// Milliseconds until the position of `player` passes `from`; 5000 when it never does.
fn wait_for_sound(player: &FfmpegPlayer, from: f64) -> f64 {
  let start = Instant::now();
  while player.position_sec() <= from && start.elapsed() < Duration::from_secs(5) {
    thread::sleep(Duration::from_millis(1));
  }
  start.elapsed().as_secs_f64() * 1000.0
}

/// Recorded samples.
type Heard = Arc<Mutex<Vec<f32>>>;

/// Record what the default output device plays, first channel only; also returns its sample rate.
fn record() -> Option<(cpal::Stream, Heard, usize)> {
  let device = cpal::default_host().default_output_device()?;
  let format = device.default_output_config().ok()?;
  let config = StreamConfig::from(format);
  let channels = usize::from(config.channels);
  let rate = config.sample_rate as usize;
  let heard = Arc::new(Mutex::new(Vec::new()));
  let samples = Arc::clone(&heard);
  let stream = device
    .build_input_stream(
      config,
      move |data: &[f32], _| {
        if let Ok(mut samples) = samples.lock() {
          samples.extend(data.iter().step_by(channels));
        }
      },
      |error| eprintln!("recording: {error}"),
      None,
    )
    .map_err(|error| eprintln!("no recording: {error}"))
    .ok()?;
  stream.play().ok()?;
  Some((stream, heard, rate))
}

/// Longest run of samples below `level` in milliseconds, and how many runs of 1 ms or more there are.
fn silence(samples: &[f32], rate: usize, level: f32) -> (f64, usize) {
  let runs = samples.split(|s| s.abs() > level).map(<[f32]>::len);
  let ms = |len: usize| len as f64 * 1000.0 / rate as f64;
  let longest = runs.clone().max().unwrap_or(0);
  (ms(longest), runs.filter(|len| ms(*len) >= 1.0).count())
}

fn main() {
  let mut args = std::env::args().skip(1);
  let Some(file) = args.next() else {
    return eprintln!("play_check <file> [seconds] [volume]");
  };
  let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(60.0);
  let volume: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(0.001);
  let mut player = FfmpegPlayer::new(Box::new(|src| Some(PathBuf::from(src))));
  let state = |status| AudioState {
    src: Some(file.clone()),
    status,
    volume,
    loop_playback: Some(true),
  };
  thread::sleep(Duration::from_secs(3)); // the app has been open for a while

  for round in 1..=5 {
    let call = Instant::now();
    player.apply(&state(AudioStatus::Playing));
    let blocked = call.elapsed().as_secs_f64() * 1000.0;
    let start = wait_for_sound(&player, 0.0);
    let call = Instant::now();
    player.seek(3.0);
    let blocked_seek = call.elapsed().as_secs_f64() * 1000.0;
    let seek = wait_for_sound(&player, 3.0);
    println!(
      "round {round}: start {start:.0} ms, seek {seek:.0} ms, \
       the window waits {blocked:.2} and {blocked_seek:.2} ms; {:?}",
      player.poll()
    );
    player.apply(&state(AudioStatus::Idle));
    thread::sleep(Duration::from_millis(100));
  }

  player.apply(&state(AudioStatus::Playing));
  wait_for_sound(&player, 0.0);
  thread::sleep(Duration::from_millis(300));
  let recording = record();
  let stop = Arc::new(AtomicBool::new(false));
  let cores = thread::available_parallelism().map_or(4, usize::from) / 2;
  let busy: Vec<_> = (0..cores)
    .map(|_| {
      let stop = Arc::clone(&stop);
      thread::spawn(move || while !stop.load(Ordering::Relaxed) {})
    })
    .collect();
  thread::sleep(Duration::from_secs_f64(seconds));
  stop.store(true, Ordering::Relaxed);
  for thread in busy {
    let _ = thread.join();
  }
  println!(
    "{seconds} s with {cores} busy cores: {} frames missed, event {:?}",
    player.missed_frames(),
    player.poll()
  );
  if let Some((stream, heard, rate)) = recording {
    drop(stream);
    let samples = heard.lock().map(|s| s.clone()).unwrap_or_default();
    let peak = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
    let from = samples.iter().position(|s| *s != 0.0).unwrap_or(0);
    let (longest, count) = silence(&samples[from..], rate, peak / 100.0);
    println!(
      "recorded {:.1} s, peak {peak:.6}: longest silence {longest:.2} ms, {count} of 1 ms or more",
      samples.len() as f64 / rate as f64
    );
  }
}
