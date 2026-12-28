//! Records what the default sound device plays and prints when a 19 kHz tone begins and ends, in Unix
//! milliseconds. Nobody hears that tone, and nothing else plays it. Run: `hear_tone [seconds] [file]`.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cpal::StreamConfig;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const TONE_HZ: f64 = 19_000.0;

fn now_ms() -> f64 {
  let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
  elapsed.unwrap_or_default().as_secs_f64() * 1000.0
}

/// Loudness of the tone in `samples` (Goertzel). The Hann window keeps music at lower frequencies out.
fn level(samples: &[f32], rate: f64) -> f64 {
  let factor = 2.0 * (std::f64::consts::TAU * TONE_HZ / rate).cos();
  let turn = std::f64::consts::TAU / samples.len() as f64;
  let (mut last, mut before) = (0.0, 0.0);
  for (index, sample) in samples.iter().enumerate() {
    let window = 1.0 - (turn * index as f64).cos();
    let next = f64::from(*sample) * window + factor * last - before;
    (before, last) = (last, next);
  }
  let power = last * last + before * before - factor * last * before;
  power.max(0.0).sqrt() * 2.0 / samples.len() as f64
}

fn main() {
  let seconds: f64 = std::env::args()
    .nth(1)
    .and_then(|text| text.parse().ok())
    .unwrap_or(10.0);
  let device = cpal::default_host().default_output_device();
  let Some((device, format)) =
    device.and_then(|d| Some((d.clone(), d.default_output_config().ok()?)))
  else {
    return eprintln!("no sound device");
  };
  let config = StreamConfig::from(format);
  let (channels, rate) = (usize::from(config.channels), f64::from(config.sample_rate));
  // Blocks with the time at which they came: silence may bring no blocks at all.
  let blocks = Arc::new(Mutex::new(Vec::<(f64, Vec<f32>)>::new()));
  let sink = Arc::clone(&blocks);
  let stream = device.build_input_stream(
    config,
    move |data: &[f32], _| {
      if let Ok(mut blocks) = sink.lock() {
        blocks.push((now_ms(), data.iter().step_by(channels).copied().collect()));
      }
    },
    |error| eprintln!("recording: {error}"),
    None,
  );
  let stream = match stream {
    Ok(stream) => stream,
    Err(error) => return eprintln!("no recording: {error}"),
  };
  if let Err(error) = stream.play() {
    return eprintln!("no recording: {error}");
  }
  println!("recording from {:.0}", now_ms());
  thread::sleep(Duration::from_secs_f64(seconds));
  drop(stream);
  let blocks = blocks.lock().map(|b| b.clone()).unwrap_or_default();
  // One stream of samples with the time of each; a break in the blocks is a break in the stream.
  let step = (rate / 400.0) as usize; // 2.5 ms
  let window = step * 4;
  let mut runs: Vec<(f64, Vec<f32>)> = Vec::new();
  for (came, samples) in blocks {
    let first = came - samples.len() as f64 * 1000.0 / rate;
    match runs.last_mut() {
      Some((start, run)) if first - *start - run.len() as f64 * 1000.0 / rate < 60.0 => {
        run.extend(samples);
      }
      _ => runs.push((first, samples)),
    }
  }
  let mut is_on = false;
  let mut last_on = 0.0;
  let mut began = 0.0;
  let mut loudest = 0.0_f64;
  for (start, run) in runs {
    println!(
      "run from {start:.0} for {:.0} ms",
      run.len() as f64 * 1000.0 / rate
    );
    for index in 0..run.len().saturating_sub(window) / step {
      let part = &run[index * step..index * step + window];
      let at = start + (index * step + window / 2) as f64 * 1000.0 / rate;
      let loud = level(part, rate);
      loudest = loudest.max(loud);
      if loud > 0.008 {
        if !is_on {
          (is_on, began) = (true, at);
        }
        last_on = at;
      } else if is_on && at - last_on > 30.0 {
        is_on = false;
        println!("tone {began:.0} for {:.0} ms", last_on - began);
      }
    }
  }
  println!("loudest {loudest:.4}, still on: {is_on} since {began:.0}");
}
