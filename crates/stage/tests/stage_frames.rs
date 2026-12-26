//! Whole frames: background pictures, fades, Black and Logo, shapes. Time comes from the test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presenting_core::stage_host::{StageFrame, StageRenderHost};
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundSpec, OutputState, ShowState,
};
use presenting_stage::media::PictureSource;
use presenting_stage::renderer::StageRenderer;
use serde_json::Value;
use skia_safe::{Color, EncodedImageFormat, surfaces};

const WIDTH: u32 = 480;

/// What the loader was asked for.
type Asked = Arc<Mutex<Vec<(String, PictureSource)>>>;

/// PNG of one colour.
fn png(color: Color, width: i32, height: i32) -> Vec<u8> {
  let mut surface = surfaces::raster_n32_premul((width, height)).unwrap();
  surface.canvas().clear(color);
  let image = surface.image_snapshot();
  let data = image.encode(None, EncodedImageFormat::PNG, None).unwrap();
  data.as_bytes().to_vec()
}

/// A renderer whose pictures are named by their colour: `red`, `green`, `blue` (tall), `clip`
/// (a white still of a video), `webp` (only readable as a still), anything else is missing.
fn renderer() -> (StageRenderer, Asked) {
  let asked = Asked::default();
  let log = Arc::clone(&asked);
  let renderer = StageRenderer::with_loader(Arc::new(move |src, source| {
    log.lock().unwrap().push((src.to_string(), source));
    match (src, source) {
      ("red", _) => Some(png(Color::RED, 192, 108)),
      ("green", _) => Some(png(Color::GREEN, 4000, 2250)),
      ("blue", _) => Some(png(Color::BLUE, 50, 100)),
      ("clip" | "webp", PictureSource::Still) => Some(png(Color::WHITE, 192, 108)),
      ("webp", PictureSource::File) => Some(b"not a picture Skia knows".to_vec()),
      _ => None,
    }
  }));
  (renderer, asked)
}

fn picture(kind: BackgroundKind, src: &str) -> BackgroundSpec {
  BackgroundSpec {
    kind,
    src: src.to_string(),
    fit: None,
    muted: None,
    loop_playback: None,
  }
}

/// The scene `name` of the text fixture with a 300 ms fade and the background `src`.
fn scene(name: &str, src: Option<&str>) -> OutputState {
  let scenes: Vec<Value> = serde_json::from_str(include_str!("fixtures/text_scenes.json")).unwrap();
  let mut state = scenes.iter().find(|scene| scene["name"] == name).unwrap()["state"].clone();
  state["template"]["transition"] = serde_json::json!({ "type": "fade", "durationMs": 300 });
  let mut state: OutputState = serde_json::from_value(state).unwrap();
  state.background = src.map(|src| picture(BackgroundKind::Image, src));
  state
}

/// Red, green and blue at a share of the frame's width and height; the frame is opaque there.
fn pixel(frame: &StageFrame, x: f64, y: f64) -> [u8; 3] {
  let column = (f64::from(frame.width) * x) as u32;
  let row = (f64::from(frame.height) * y) as u32;
  let at = ((row * frame.width + column) * 4) as usize;
  assert_eq!(frame.rgba[at + 3], 255, "the frame is opaque");
  [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

/// A corner without text.
fn corner(frame: &StageFrame) -> [u8; 3] {
  pixel(frame, 0.02, 0.03)
}

/// Shows `state` at `now` and waits until its pictures are loaded; the fades have not started.
fn load(renderer: &mut StageRenderer, state: &OutputState) {
  renderer.set_state(state);
  let limit = Instant::now() + Duration::from_secs(10);
  while renderer.is_loading() {
    assert!(Instant::now() < limit, "a picture was never loaded");
    std::thread::sleep(Duration::from_millis(2));
  }
}

/// Brightest value of the middle of the frame: 255 where the white text is solid.
fn text_brightness(frame: &StageFrame) -> u8 {
  let rows = frame.rgba.chunks_exact(frame.width as usize * 4);
  let middle = rows.skip(frame.height as usize * 2 / 5);
  let middle = middle.take(frame.height as usize / 5);
  middle
    .flat_map(|row| row.chunks_exact(4).map(|px| px[0]))
    .max()
    .unwrap()
}

#[test]
fn stage_frames_fade_a_new_picture_in_over_the_old_one() {
  let (mut stage, asked) = renderer();
  load(&mut stage, &scene("song", Some("red")));
  let first = stage.render(0, WIDTH);
  assert_eq!(corner(&first), [255, 0, 0], "the first state shows at once");
  assert_eq!(text_brightness(&first), 255);

  load(&mut stage, &scene("song", Some("green")));
  assert_eq!(corner(&stage.render(1000, WIDTH)), [255, 0, 0]);
  let [red, green, _] = corner(&stage.render(1100, WIDTH));
  assert!(green > 60 && red > 60, "{red} {green}");
  // The old picture stays solid below: no dark dip.
  assert!(i32::from(red) + i32::from(green) >= 253, "{red} {green}");
  assert_eq!(corner(&stage.render(1400, WIDTH)), [0, 255, 0]);
  assert!(!stage.needs_frame(1400));
  let asked = asked.lock().unwrap();
  assert_eq!(asked.len(), 2, "each picture is read once: {asked:?}");

  drop(asked);
  load(&mut stage, &scene("song", None));
  stage.render(2000, WIDTH);
  let [_, green, _] = corner(&stage.render(2100, WIDTH));
  assert!((60..200).contains(&green), "fades to black: {green}");
  assert_eq!(corner(&stage.render(2400, WIDTH)), [0, 0, 0]);
}

#[test]
fn stage_frames_dissolve_the_text() {
  let (mut stage, _) = renderer();
  load(&mut stage, &scene("song", None));
  stage.render(0, WIDTH);
  let mut cleared = scene("song", None);
  cleared.show_state = ShowState::Clear;
  stage.set_state(&cleared);
  assert_eq!(text_brightness(&stage.render(1000, WIDTH)), 255);
  let half = text_brightness(&stage.render(1100, WIDTH));
  assert!((60..200).contains(&half), "{half}");
  assert!(stage.needs_frame(1100), "still fading");
  assert_eq!(text_brightness(&stage.render(1400, WIDTH)), 0);
  assert!(!stage.needs_frame(1400));
}

#[test]
fn stage_frames_missing_and_unknown_pictures() {
  let (mut stage, asked) = renderer();
  load(&mut stage, &scene("song", Some("gone")));
  let frame = stage.render(0, WIDTH);
  assert_eq!(corner(&frame), [0, 0, 0]);
  assert_eq!(text_brightness(&frame), 255, "the lyrics still show");

  load(&mut stage, &scene("song", Some("webp")));
  stage.render(1000, WIDTH);
  assert_eq!(corner(&stage.render(1400, WIDTH)), [255, 255, 255]);
  load(&mut stage, &scene("song", Some("webp")));
  let gone = ("gone".to_string(), PictureSource::File);
  let count = asked.lock().unwrap().iter().filter(|a| **a == gone).count();
  assert_eq!(
    count, 1,
    "a missing picture that fades out is not read again"
  );

  let mut video = scene("song", None);
  video.background = Some(picture(BackgroundKind::Video, "clip"));
  asked.lock().unwrap().clear();
  load(&mut stage, &video);
  stage.render(2000, WIDTH);
  assert_eq!(corner(&stage.render(2400, WIDTH)), [255, 255, 255]);
  let asked = asked.lock().unwrap().clone();
  assert_eq!(asked, [("clip".to_string(), PictureSource::Still)]);

  video.background = Some(picture(BackgroundKind::Video, "broken"));
  load(&mut stage, &video);
  stage.render(3000, WIDTH);
  assert_eq!(corner(&stage.render(3400, WIDTH)), [0x14, 0x12, 0x0F]);
}

#[test]
fn stage_frames_late_picture_asks_for_a_new_frame() {
  let (gate, wait) = std::sync::mpsc::channel::<()>();
  let wait = Mutex::new(wait);
  let mut stage = StageRenderer::with_loader(Arc::new(move |_, _| {
    wait.lock().unwrap().recv().unwrap();
    Some(png(Color::RED, 192, 108))
  }));
  stage.set_state(&scene("song", Some("slow")));
  assert_eq!(corner(&stage.render(0, WIDTH)), [0, 0, 0]);
  assert!(!stage.needs_frame(0), "nothing to draw while it loads");
  gate.send(()).unwrap();
  while stage.is_loading() {
    std::thread::sleep(Duration::from_millis(2));
  }
  assert!(stage.needs_frame(10));
  assert_eq!(corner(&stage.render(10, WIDTH)), [255, 0, 0]);
}

#[test]
fn stage_frames_fit() {
  let (mut stage, _) = renderer();
  let mut state = scene("song", Some("blue"));
  load(&mut stage, &state);
  assert_eq!(corner(&stage.render(0, WIDTH)), [0, 0, 255], "cover");
  if let Some(background) = &mut state.background {
    background.fit = Some(BackgroundFit::Contain);
  }
  load(&mut stage, &state);
  stage.render(1000, WIDTH);
  let frame = stage.render(1400, WIDTH);
  assert_eq!(corner(&frame), [0, 0, 0], "contain leaves the sides black");
  assert_eq!(pixel(&frame, 0.5, 0.1), [0, 0, 255]);
}

#[test]
fn stage_frames_black_and_logo_fade_over_the_stage() {
  let (mut stage, _) = renderer();
  let mut state = scene("song", Some("red"));
  load(&mut stage, &state);
  stage.render(0, WIDTH);
  state.show_state = ShowState::Black;
  load(&mut stage, &state);
  stage.render(1000, WIDTH);
  let [red, ..] = corner(&stage.render(1100, WIDTH));
  assert!((60..200).contains(&red), "{red}");
  let black = stage.render(1400, WIDTH);
  assert_eq!(corner(&black), [0, 0, 0]);
  assert_eq!(text_brightness(&black), 0);

  // Back: the stage is there at once below the cover that fades out.
  state.show_state = ShowState::Program;
  load(&mut stage, &state);
  stage.render(2000, WIDTH);
  let [red, ..] = corner(&stage.render(2100, WIDTH));
  assert!((60..200).contains(&red), "{red}");
  assert_eq!(corner(&stage.render(2400, WIDTH)), [255, 0, 0]);

  // The built-in card: React `#0D0B08` around `#1E1B15`.
  state.show_state = ShowState::Logo;
  load(&mut stage, &state);
  stage.render(3000, WIDTH);
  let logo = stage.render(3400, WIDTH);
  assert_eq!(corner(&logo), [0x0D, 0x0B, 0x08]);
  assert_eq!(pixel(&logo, 0.5, 0.468), [0x1E, 0x1B, 0x15]);

  // The user's picture, whole and centred.
  state.logo_media = Some(Some(picture(BackgroundKind::Image, "blue")));
  load(&mut stage, &state);
  let own = stage.render(4000, WIDTH);
  assert_eq!(corner(&own), [0x0D, 0x0B, 0x08]);
  assert_eq!(pixel(&own, 0.5, 0.5), [0, 0, 255]);
}

#[test]
fn stage_frames_draw_shapes_and_slide_pictures() {
  let (mut stage, _) = renderer();
  // The lower third has a dark card with a thin light border behind its text.
  let mut state = scene("lower", Some("red"));
  load(&mut stage, &state);
  let frame = stage.render(0, WIDTH);
  let card = pixel(&frame, 0.5, 0.95 - 0.02);
  assert!(card[0] < 100, "the card covers the red: {card:?}");
  assert_eq!(corner(&frame), [255, 0, 0]);

  // A slide's own background picture shows below its text, without a fade.
  let card = &mut state.template.elements[0];
  card.element_type = presenting_core::types::LayoutElementType::Image;
  card.is_background = Some(true);
  card.src = Some("green".to_string());
  card.stroke = None;
  state.background = None;
  load(&mut stage, &state);
  stage.render(1000, WIDTH);
  assert_eq!(pixel(&stage.render(1400, WIDTH), 0.9, 0.85), [0, 255, 0]);
}

#[test]
fn stage_frames_thumbnail_has_no_fade_and_leaves_the_live_picture_alone() {
  let (mut stage, _) = renderer();
  load(&mut stage, &scene("song", Some("red")));
  stage.render(0, WIDTH);
  load(&mut stage, &scene("song", Some("green")));
  stage.render(1000, WIDTH);
  stage.render(1400, WIDTH);
  let small = thumbnail(&mut stage, &scene("song", Some("red")), 160);
  assert_eq!((small.width, corner(&small)), (160, [255, 0, 0]));
  assert!(!stage.needs_frame(1500));
  assert_eq!(corner(&stage.render(1500, WIDTH)), [0, 255, 0]);
}

/// The thumbnail of `state` once its pictures are loaded.
fn thumbnail(stage: &mut StageRenderer, state: &OutputState, width: u32) -> StageFrame {
  let limit = Instant::now() + Duration::from_secs(10);
  loop {
    let thumbnail = stage.render_thumbnail(state, width);
    if thumbnail.is_complete {
      return thumbnail.frame;
    }
    while !stage.thumbnails_changed() {
      assert!(Instant::now() < limit, "a picture was never loaded");
      std::thread::sleep(Duration::from_millis(2));
    }
  }
}

#[test]
fn stage_frames_thumbnail_equals_the_live_picture() {
  for (name, src) in [
    ("song", None),
    ("song", Some("green")),
    ("verse", None),
    ("verses", Some("blue")),
    ("lower", Some("red")),
  ] {
    let (mut stage, _) = renderer();
    let state = scene(name, src);
    load(&mut stage, &state);
    let live = stage.render(0, 254);
    let card = thumbnail(&mut stage, &state, 254);
    assert_eq!((card.width, card.height), (live.width, live.height));
    let worst = live.rgba.iter().zip(&card.rgba);
    let worst = worst.map(|(a, b)| a.abs_diff(*b)).max();
    assert!(worst <= Some(3), "{name} {src:?}: differs by {worst:?}");
  }
}

#[test]
fn stage_frames_thumbnail_tells_when_its_picture_is_missing() {
  let (mut stage, _) = renderer();
  assert!(
    stage
      .render_thumbnail(&scene("song", None), 160)
      .is_complete
  );
  assert!(!stage.thumbnails_changed());
  let state = scene("song", Some("red"));
  let first = stage.render_thumbnail(&state, 160);
  assert!(!first.is_complete);
  assert_eq!(corner(&first.frame), [0, 0, 0]);
  assert_eq!(corner(&thumbnail(&mut stage, &state, 160)), [255, 0, 0]);
  // A picture that cannot be read needs no more waiting.
  thumbnail(&mut stage, &scene("song", Some("gone")), 160);
}

#[test]
fn stage_frames_read_only_a_few_pictures_at_the_same_time() {
  let reading = Arc::new(Mutex::new((0, 0))); // now, most
  let count = Arc::clone(&reading);
  let mut stage = StageRenderer::with_loader(Arc::new(move |_, _| {
    let mut now = count.lock().unwrap();
    now.0 += 1;
    now.1 = now.1.max(now.0);
    drop(now);
    std::thread::sleep(Duration::from_millis(5));
    count.lock().unwrap().0 -= 1;
    Some(png(Color::RED, 16, 9))
  }));
  let names: Vec<String> = (0..20).map(|i| format!("p{i}")).collect();
  for name in &names {
    stage.render_thumbnail(&scene("song", Some(name)), 160);
  }
  for name in &names {
    let card = thumbnail(&mut stage, &scene("song", Some(name)), 160);
    assert_eq!(corner(&card), [255, 0, 0]);
  }
  let most = reading.lock().unwrap().1;
  assert!((2..=3).contains(&most), "{most} at the same time");
}
