//! presenting_audio::player -- `AudioPlayer` on a reading thread, `FFmpeg` and the sound device.
//! Layer: audio  Rank: 2 (depends on queue, decoder, output)
//! Invariant: files, `FFmpeg` and the device are touched on the reading thread only.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use presenting_core::audio::{AudioEvent, AudioPlayer};
use presenting_core::types::{AudioState, AudioStatus};

use crate::decoder::Decoder;
use crate::output::{DeviceOutput, Output, SharedQueue, lock};

/// Seconds of sound kept ready; also hides the start of `FFmpeg` when a loop begins again.
const AHEAD_SEC: usize = 2;
/// How often the reading thread looks at a queue that was full.
const REFILL_EVERY: Duration = Duration::from_millis(50);

/// Finds the file behind an `AudioState.src`; runs on the reading thread.
pub type FindFile = Box<dyn Fn(&str) -> Option<PathBuf> + Send>;

/// Opens what plays the queue; runs on the reading thread.
type OpenOutput = Box<dyn Fn(SharedQueue) -> Result<Box<dyn Output>, String> + Send>;

/// A sound to read from `seconds` on, for `session` of the queue.
struct Load {
  src: String,
  seconds: f64,
  session: u64,
}

/// What the reading thread is told.
enum Command {
  Load(Load),
  Unload,
  /// Playing, pause or loop changed in the queue.
  Look,
}

/// Plays one sound at a time on the default device. Dropping it ends the sound.
pub struct FfmpegPlayer {
  queue: SharedQueue,
  commands: Sender<Command>,
  last: Option<AudioState>,
}

impl FfmpegPlayer {
  /// A silent player.
  ///
  /// # Side Effects
  /// Starts the reading thread, which opens the sound device and ends with the player.
  #[must_use]
  pub fn new(find: FindFile) -> Self {
    Self::with_output(
      find,
      Box::new(|queue| Ok(Box::new(DeviceOutput::open(queue)?))),
    )
  }

  fn with_output(find: FindFile, open: OpenOutput) -> Self {
    let queue = SharedQueue::default();
    let (commands, received) = mpsc::channel();
    let shared = Arc::clone(&queue);
    thread::spawn(move || {
      let reader = Reader {
        queue: shared,
        find,
        open,
        output: None,
        is_running: false,
        track: None,
      };
      reader.run(&received);
    });
    Self {
      queue,
      commands,
      last: None,
    }
  }

  /// This player, but stopped, paused and replaced sounds fade out for `seconds` (at most
  /// `AHEAD_SEC`).
  #[must_use]
  pub fn with_fade(self, seconds: f64) -> Self {
    lock(&self.queue).set_fade(seconds);
    self
  }

  fn tell(&self, command: Command) {
    if self.commands.send(command).is_err() {
      tracing::error!("The sound thread has ended");
    }
  }

  /// Frames of silence heard because samples came too late, for measurements.
  #[must_use]
  pub fn missed_frames(&self) -> u64 {
    lock(&self.queue).missed_frames()
  }
}

impl AudioPlayer for FfmpegPlayer {
  fn apply(&mut self, state: &AudioState) {
    if self.last.as_ref() == Some(state) {
      return;
    }
    let old = self.last.replace(state.clone());
    let mut queue = lock(&self.queue);
    queue.set_volume(state.volume);
    queue.set_looping(state.loop_playback.unwrap_or(false));
    let src = state
      .src
      .clone()
      .filter(|_| state.status != AudioStatus::Idle);
    let Some(src) = src else {
      queue.stop();
      drop(queue);
      return self.tell(Command::Unload);
    };
    let playing = state.status == AudioStatus::Playing;
    let loaded = old.is_some_and(|old| {
      let replay = playing && old.status != AudioStatus::Playing && queue.is_over();
      old.status != AudioStatus::Idle && old.src.as_deref() == Some(src.as_str()) && !replay
    });
    let command = if loaded {
      Command::Look
    } else {
      Command::Load(Load {
        src,
        seconds: 0.0,
        session: queue.begin(0.0),
      })
    };
    queue.set_playing(playing);
    drop(queue);
    self.tell(command);
  }

  fn poll(&mut self) -> Option<AudioEvent> {
    lock(&self.queue).take_event()
  }

  fn seek(&mut self, seconds: f64) {
    let loaded = self.last.as_ref().filter(|s| s.status != AudioStatus::Idle);
    if let Some(src) = loaded.and_then(|state| state.src.clone()) {
      let seconds = seconds.max(0.0);
      let session = lock(&self.queue).begin(seconds);
      self.tell(Command::Load(Load {
        src,
        seconds,
        session,
      }));
    }
  }

  fn position_sec(&self) -> f64 {
    lock(&self.queue).position_sec()
  }
}

/// The file being read.
struct Track {
  path: PathBuf,
  session: u64,
  start_sec: f64,
  decoder: Option<Decoder>, // `None` before the first block and after the end of the file
  has_samples: bool,        // since the decoder started
  is_read: bool,            // to the end at least once
}

/// The reading thread.
struct Reader {
  queue: SharedQueue,
  find: FindFile,
  open: OpenOutput,
  output: Option<Box<dyn Output>>, // stays open between sounds: opening can take over a second
  is_running: bool,
  track: Option<Track>,
}

impl Reader {
  /// Follow the commands until the player is gone.
  fn run(mut self, commands: &Receiver<Command>) {
    if let Err(message) = self.open_output() {
      tracing::warn!(%message, "No sound device yet"); // the first sound tries again
    }
    loop {
      let first = if self.wants_samples() {
        match commands.try_recv() {
          Ok(command) => Some(command),
          Err(TryRecvError::Empty) => None,
          Err(TryRecvError::Disconnected) => return,
        }
      } else if self.is_running {
        match commands.recv_timeout(REFILL_EVERY) {
          Ok(command) => Some(command),
          Err(RecvTimeoutError::Timeout) => None,
          Err(RecvTimeoutError::Disconnected) => return,
        }
      } else {
        let Ok(command) = commands.recv() else {
          return;
        };
        Some(command)
      };
      // A dragged slider sends many loads: only the last one counts.
      let last = first.into_iter().chain(commands.try_iter());
      if lock(&self.queue).take_device_lost() {
        (self.output, self.is_running) = (None, false);
      }
      match last.filter(|c| !matches!(c, Command::Look)).last() {
        Some(Command::Load(load)) => self.load(&load),
        Some(_) => self.track = None,
        None => {}
      }
      let (playing, is_over, is_fading) = {
        let queue = lock(&self.queue);
        (queue.is_playing(), queue.is_over(), queue.is_fading())
      };
      if is_over {
        self.track = None;
      }
      let running = (playing && !is_over) || is_fading;
      if let Some(output) = self.output.as_mut().filter(|_| running != self.is_running) {
        output.set_running(running);
        self.is_running = running;
      }
      if self.wants_samples() {
        self.read();
      }
    }
  }

  /// Open the device unless it is open.
  fn open_output(&mut self) -> Result<(), String> {
    if self.output.is_none() {
      let output = (self.open)(Arc::clone(&self.queue))?;
      lock(&self.queue).set_rate(output.rate());
      self.output = Some(output);
    }
    Ok(())
  }

  /// Find the file; the first `read` starts `FFmpeg`.
  fn load(&mut self, load: &Load) {
    self.track = None;
    match self.prepare(load) {
      Ok(track) => self.track = Some(track),
      Err(message) => lock(&self.queue).fail(load.session, message),
    }
  }

  fn prepare(&mut self, load: &Load) -> Result<Track, String> {
    let path = (self.find)(&load.src).filter(|path| path.is_file());
    let path = path.ok_or("The sound file was not found.")?;
    self.open_output()?;
    Ok(Track {
      path,
      session: load.session,
      start_sec: load.seconds,
      decoder: None,
      has_samples: false,
      is_read: false,
    })
  }

  /// Whether the file has more to read and the queue has room for it.
  fn wants_samples(&self) -> bool {
    let (Some(track), Some(output)) = (&self.track, &self.output) else {
      return false;
    };
    let queue = lock(&self.queue);
    let more = track.decoder.is_some() || !track.is_read || queue.is_looping();
    more && !queue.is_over() && queue.waiting_frames() < AHEAD_SEC * output.rate() as usize
  }

  /// Move one block from the file to the queue; at the end of the file the next call starts it again.
  fn read(&mut self) {
    let (Some(track), Some(output)) = (self.track.as_mut(), &self.output) else {
      return;
    };
    let mut decoder = match track.decoder.take() {
      Some(decoder) => decoder,
      None => {
        track.has_samples = false;
        match Decoder::open(&track.path, track.start_sec, output.rate()) {
          Ok(decoder) => decoder,
          Err(message) => return lock(&self.queue).fail(track.session, message),
        }
      }
    };
    if let Some(samples) = decoder.next_block() {
      lock(&self.queue).push(track.session, samples);
      track.has_samples = true;
      track.decoder = Some(decoder);
    } else if track.has_samples || track.start_sec > 0.0 {
      lock(&self.queue).push_end(track.session);
      (track.is_read, track.start_sec) = (true, 0.0);
    } else {
      let message = "The file has no sound that can be played.".to_string();
      lock(&self.queue).fail(track.session, message);
    }
  }
}

// shortcut: `FFmpeg` starts again for every round, so a loop shorter than its start (~0.1 s) has gaps;
// keep the samples of short files if anybody loops one.

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::path::Path;
  use std::process::Command as Process;
  use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
  use std::time::Instant;

  use presenting_infra::media_probe::get_ffmpeg_path;

  use super::*;
  use crate::queue::CHANNELS;

  const RATE: u32 = 8000;

  /// A device that takes samples only when the test asks.
  struct FakeOutput(Arc<AtomicBool>);

  impl Output for FakeOutput {
    fn rate(&self) -> u32 {
      RATE
    }

    fn set_running(&mut self, running: bool) {
      self.0.store(running, Ordering::SeqCst);
    }
  }

  struct Bench {
    player: FfmpegPlayer,
    running: Arc<AtomicBool>,
    opened: Arc<AtomicU32>,
    dir: tempfile::TempDir,
  }

  /// A player on a fake device; a `src` is a file name in `dir`.
  fn bench() -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_path_buf();
    let running = Arc::new(AtomicBool::new(false));
    let opened = Arc::new(AtomicU32::new(0));
    let (flag, count) = (Arc::clone(&running), Arc::clone(&opened));
    let player = FfmpegPlayer::with_output(
      Box::new(move |src| (src != "gone").then(|| folder.join(src))),
      Box::new(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeOutput(Arc::clone(&flag))))
      }),
    );
    Bench {
      player,
      running,
      opened,
      dir,
    }
  }

  impl Bench {
    /// Write a file whose loudness steps from 0.2 to 0.4 at half of `seconds`.
    fn sound(&self, name: &str, seconds: f64) {
      steps(&self.dir.path().join(name), seconds);
    }

    fn apply(&mut self, src: Option<&str>, status: AudioStatus, looping: bool) {
      self.player.apply(&AudioState {
        src: src.map(ToString::to_string),
        status,
        volume: 1.0,
        loop_playback: Some(looping),
      });
    }

    fn waiting(&self) -> usize {
      lock(&self.player.queue).waiting_frames()
    }

    /// The next `seconds` of the left channel, once they were read.
    fn hear(&self, seconds: f64) -> Vec<f32> {
      let frames = (seconds * f64::from(RATE)) as usize;
      wait("samples", || self.waiting() >= frames);
      let mut out = vec![0.0; frames * CHANNELS];
      lock(&self.player.queue).fill(&mut out);
      out.chunks(CHANNELS).map(|frame| frame[0]).collect()
    }

    /// Play on until something happens.
    fn event(&mut self) -> AudioEvent {
      let mut event = None;
      wait("an event", || {
        lock(&self.player.queue).fill(&mut [0.0; 1600]);
        event = self.player.poll();
        event.is_some()
      });
      event.unwrap()
    }
  }

  fn steps(path: &Path, seconds: f64) {
    let level = format!(
      "aevalsrc='if(lt(t,{}),0.2,0.4)':s={RATE}:d={seconds}",
      seconds / 2.0
    );
    let mut command = Process::new(get_ffmpeg_path());
    command.args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", &level]);
    let output = command.arg(path).output().unwrap();
    assert!(output.status.success(), "{output:?}");
  }

  #[track_caller]
  fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
      assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
      thread::sleep(Duration::from_millis(5));
    }
  }

  fn close(samples: &[f32], value: f32) -> bool {
    !samples.is_empty() && samples.iter().all(|s| (s - value).abs() < 0.01)
  }

  use AudioStatus::{Idle, Paused, Playing};

  #[test]
  fn plays_pauses_seeks_and_unloads() {
    let mut b = bench();
    b.sound("a b é.wav", 4.0);
    b.apply(Some("a b é.wav"), Playing, false);
    assert!(close(&b.hear(0.5), 0.2));
    assert!((b.player.position_sec() - 0.5).abs() < 0.01);
    wait("the device", || b.running.load(Ordering::SeqCst));

    b.apply(Some("a b é.wav"), Paused, false);
    wait("the pause", || !b.running.load(Ordering::SeqCst));
    b.player.seek(3.0);
    assert!((b.player.position_sec() - 3.0).abs() < 0.01, "at once");
    b.apply(Some("a b é.wav"), Playing, false);
    assert!(close(&b.hear(0.25), 0.4));
    assert!((b.player.position_sec() - 3.25).abs() < 0.01);
    assert_eq!(b.event(), AudioEvent::Ended);
    assert_eq!(b.player.poll(), None);

    b.apply(Some("a b é.wav"), Idle, false);
    assert_eq!((b.player.position_sec(), b.waiting()), (0.0, 0));
    b.apply(Some("a b é.wav"), Playing, false);
    assert!(close(&b.hear(0.5), 0.2), "from the start again");
  }

  #[test]
  fn the_same_state_twice_changes_nothing() {
    let mut b = bench();
    b.sound("a.wav", 1.0);
    b.apply(Some("a.wav"), Playing, false);
    b.hear(0.5);
    b.apply(Some("a.wav"), Playing, false);
    assert!((b.player.position_sec() - 0.5).abs() < 0.01);
    assert_eq!(b.event(), AudioEvent::Ended);
    b.apply(Some("a.wav"), Playing, false);
    thread::sleep(Duration::from_millis(100));
    assert_eq!(b.waiting(), 0, "ended stays ended until the state changes");
    b.apply(Some("a.wav"), Paused, false);
    b.apply(Some("a.wav"), Playing, false);
    assert!(close(&b.hear(0.25), 0.2), "play after the end starts again");
  }

  #[test]
  fn a_loop_can_be_turned_on_and_off_while_playing() {
    let mut b = bench();
    b.sound("a.wav", 1.0);
    b.apply(Some("a.wav"), Playing, false);
    b.hear(0.25);
    b.apply(Some("a.wav"), Playing, true);
    let rest = b.hear(1.75); // through the end, into the second round
    assert_eq!(b.player.missed_frames(), 0);
    let around = (0.75 * f64::from(RATE)) as usize;
    assert!(close(&rest[around - 80..around - 1], 0.4));
    assert!(close(&rest[around + 1..around + 80], 0.2));
    assert!(b.player.position_sec() <= 1.0);
    b.apply(Some("a.wav"), Playing, false);
    assert_eq!(b.event(), AudioEvent::Ended);
  }

  #[test]
  fn another_sound_replaces_the_first_and_keeps_the_device() {
    let mut b = bench();
    b.sound("a.wav", 4.0);
    b.sound("b.wav", 1.0);
    b.apply(Some("a.wav"), Playing, false);
    b.hear(1.5);
    assert!(close(&b.hear(1.5)[8000..], 0.4));
    b.apply(Some("b.wav"), Playing, false);
    assert!(close(&b.hear(0.25), 0.2));
    assert!((b.player.position_sec() - 0.25).abs() < 0.01);
    assert_eq!(b.opened.load(Ordering::SeqCst), 1);
  }

  #[test]
  fn the_device_opens_before_the_first_sound_and_stays_open() {
    let mut b = bench();
    let opened = Arc::clone(&b.opened);
    let opened = || opened.load(Ordering::SeqCst);
    wait("the device", || opened() == 1); // opening takes over a second with some drivers
    assert!(!b.running.load(Ordering::SeqCst));
    b.sound("a.wav", 0.5);
    for status in [Playing, Idle, Playing] {
      b.apply(Some("a.wav"), status, false);
    }
    assert_eq!(b.event(), AudioEvent::Ended);
    wait("the pause", || !b.running.load(Ordering::SeqCst));
    b.apply(None, Idle, false);
    lock(&b.player.queue).lose_device("gone".into());
    b.apply(Some("a.wav"), Playing, false);
    b.hear(0.25);
    assert_eq!((b.player.poll(), opened()), (None, 2), "opened again");
  }

  #[test]
  fn the_device_runs_until_the_fade_is_over() {
    for status in [Idle, Paused] {
      let mut b = bench();
      lock(&b.player.queue).set_fade(0.5);
      b.sound("a.wav", 4.0);
      b.apply(Some("a.wav"), Playing, false);
      b.hear(0.25);
      wait("the device", || b.running.load(Ordering::SeqCst));
      wait("the rest", || b.waiting() >= RATE as usize);
      b.apply(Some("a.wav"), status, false);
      thread::sleep(Duration::from_millis(150));
      assert!(b.running.load(Ordering::SeqCst), "{status:?}");
      let mut out = vec![0.0; RATE as usize * CHANNELS];
      lock(&b.player.queue).fill(&mut out);
      assert!(out[0] > 0.19 && out[RATE as usize * CHANNELS / 2 - 2] < 0.001);
      wait("silence", || !b.running.load(Ordering::SeqCst));
    }
  }

  #[test]
  fn mp3_and_m4a_play() {
    let mut b = bench();
    for name in ["a.mp3", "a.m4a"] {
      b.sound(name, 1.0);
      b.apply(Some(name), Playing, false);
      let samples = b.hear(0.4);
      assert!(samples.iter().any(|s| s.abs() > 0.05), "{name}");
    }
  }

  #[test]
  fn a_sound_that_cannot_be_played_says_so_once() {
    let mut b = bench();
    std::fs::write(b.dir.path().join("text.mp3"), "not a sound").unwrap();
    for name in ["gone", "missing.mp3", "text.mp3"] {
      b.apply(Some(name), Playing, true);
      assert!(matches!(b.event(), AudioEvent::Failed(_)), "{name}");
      thread::sleep(Duration::from_millis(100));
      assert_eq!(b.player.poll(), None, "{name}");
    }
    b.sound("a.wav", 1.0);
    b.apply(Some("a.wav"), Playing, false);
    assert!(close(&b.hear(0.25), 0.2), "the next sound plays");
  }

  #[test]
  fn without_a_device_the_reason_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    steps(&path, 1.0);
    let mut player = FfmpegPlayer::with_output(
      Box::new(move |_| Some(path.clone())),
      Box::new(|_| Err("No sound device was found.".to_string())),
    );
    player.apply(&AudioState {
      src: Some("a".into()),
      status: Playing,
      volume: 1.0,
      loop_playback: None,
    });
    let mut event = None;
    wait("an event", || {
      event = player.poll();
      event.is_some()
    });
    let reason = "No sound device was found.".to_string();
    assert_eq!(event, Some(AudioEvent::Failed(reason)));
  }
}
