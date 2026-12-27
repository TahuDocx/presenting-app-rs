//! core::types -- OutputState and referenced domain structs (camelCase JSON contract).
//! Layer: core  Rank: 0 (workspace leaf; serde and serde_json only)
//! Invariant: Field names serialize camelCase exactly as presenting-app shared/types.ts; TS `T | null`
//! fields that must emit `null` stay plain `Option<T>` (no skip), absent-or-null fields use `double_option`.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::media::MediaKind;

/// Output window show state (`ShowState` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShowState {
  /// Live slide content is shown.
  Program,
  /// Logo screen is shown.
  Logo,
  /// Pure black is shown.
  Black,
  /// Nothing is shown.
  Clear,
}

/// Which background wins when slide and media backgrounds compete (D22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackgroundPriority {
  /// Slide-owned backgrounds win.
  Slide,
  /// Media Bin backgrounds win over slide-owned backgrounds.
  Media,
}

/// Origin of the active `OutputState.background` (D21).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackgroundSource {
  /// Promoted from a slide-owned `is_background` element.
  Slide,
  /// Chosen from the Media Bin.
  Media,
}

/// Startup/idle output mode (`InitialOutputMode` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InitialOutputMode {
  /// Pure black idle screen.
  Black,
  /// Logo idle screen.
  Logo,
}

/// Media kind of a background (`BackgroundSpec.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackgroundKind {
  /// Still image.
  Image,
  /// Video.
  Video,
}

/// Object fit for a background (`BackgroundSpec.fit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackgroundFit {
  /// Fill and crop.
  Cover,
  /// Fit inside, letterboxed.
  Contain,
}

/// A background image or video rendered behind the foreground layers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundSpec {
  /// Image or video.
  pub kind: BackgroundKind,
  /// Media source URL or path.
  pub src: String,
  /// Optional object fit.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub fit: Option<BackgroundFit>,
  /// Optional mute flag for video.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub muted: Option<bool>,
  /// Optional loop flag (JSON key `loop`).
  #[serde(default, rename = "loop", skip_serializing_if = "Option::is_none")]
  pub loop_playback: Option<bool>,
}

/// Slide transition kind (JSON key `type` on `TransitionSpec`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransitionKind {
  /// No transition.
  None,
  /// Cross-fade.
  Fade,
}

/// Transition applied when a template changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionSpec {
  /// Transition kind (JSON key `type`).
  #[serde(rename = "type")]
  pub transition_type: TransitionKind,
  /// Transition duration in milliseconds.
  pub duration_ms: f64,
}

/// Horizontal text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
  /// Left aligned.
  Left,
  /// Centered.
  Center,
  /// Right aligned.
  Right,
}

/// Font weight: a numeric weight (e.g. 600) or a keyword (e.g. "bold") as in TS `number | string`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FontWeight {
  /// Numeric weight.
  Number(serde_json::Number),
  /// Keyword weight.
  Text(String),
}

/// Typography and effects for a layout element (`TextStyle` in TS). Every field is optional.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
  /// CSS font family.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub font_family: Option<String>,
  /// Font size in output pixels.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub font_size: Option<f64>,
  /// Numeric or keyword weight.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub font_weight: Option<FontWeight>,
  /// CSS colour.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub color: Option<String>,
  /// Horizontal alignment.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub align: Option<TextAlign>,
  /// Line-height multiplier.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub line_height: Option<f64>,
  /// CSS text shadow.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub shadow: Option<String>,
  /// CSS text stroke.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stroke: Option<String>,
  /// Render text in upper case.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub uppercase: Option<bool>,
  /// Inner padding in output pixels.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub padding: Option<f64>,
  /// Shrink text to fit the element.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub auto_shrink: Option<bool>,
  /// Smallest font size auto-shrink may reach.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub min_size: Option<f64>,
}

/// Kind of a template layout element (JSON key `type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayoutElementType {
  /// Lyric or slide content box.
  Content,
  /// Free text.
  Text,
  /// Copyright line.
  Copyright,
  /// Still image.
  Image,
  /// Vector shape.
  Shape,
  /// Video or audio media.
  Media,
  /// Timer readout.
  Timer,
}

/// One positioned element of a template or slide (`LayoutElement` in TS). Geometry is normalized 0..1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutElement {
  /// Stable element id.
  pub id: String,
  /// Element kind (JSON key `type`).
  #[serde(rename = "type")]
  pub element_type: LayoutElementType,
  /// Left edge, normalized.
  pub x: f64,
  /// Top edge, normalized.
  pub y: f64,
  /// Width, normalized.
  pub w: f64,
  /// Height, normalized.
  pub h: f64,
  /// Stacking order.
  pub z: f64,
  /// Rotation in degrees.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub rotation: Option<f64>,
  /// Opacity 0..1.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub opacity: Option<f64>,
  /// Fill colour.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub fill: Option<String>,
  /// Stroke colour.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stroke: Option<String>,
  /// CSS shadow.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub shadow: Option<String>,
  /// Corner radius.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub radius: Option<f64>,
  /// Media source for image or media elements.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub src: Option<String>,
  /// True when this element is a slide-owned background (D21/D22).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub is_background: Option<bool>,
  /// True when the element cannot be edited.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub locked: Option<bool>,
  /// True when the element is not rendered.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub hidden: Option<bool>,
  /// Typography and effects.
  pub style: TextStyle,
  /// Static text for text elements.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub text: Option<String>,
}

/// A presentation template (`Template` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Stable template id.
  pub id: String,
  /// Display name.
  pub name: String,
  /// Free tags.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tags: Option<Vec<String>>,
  /// Optional category.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub category: Option<String>,
  /// Transition used when the template changes.
  pub transition: TransitionSpec,
  /// Whether verse numbers are shown.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub show_verse_numbers: Option<bool>,
  /// Positioned elements.
  pub elements: Vec<LayoutElement>,
}

/// One verse span inside a slide (`VerseSpan` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerseSpan {
  /// Verse number, when the span is a numbered verse.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub verse_number: Option<u32>,
  /// Verse text.
  pub text: String,
}

/// Content of the slide currently on output (`SlideContent` in TS).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideContent {
  /// Stable slide id.
  pub id: String,
  /// Slide title.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  /// Owning song slug.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub song_key: Option<String>,
  /// Section label.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub section_label: Option<String>,
  /// Section type id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub section_type: Option<String>,
  /// 1-based slide number.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub slide_number: Option<u32>,
  /// Total slides in the deck.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub total_slides: Option<u32>,
  /// Lyric or body lines.
  pub lines: Vec<String>,
  /// Speaker notes.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub notes: Option<String>,
  /// Copyright line.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub copyright: Option<String>,
  /// Slide-owned element overrides.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub elements: Option<Vec<LayoutElement>>,
  /// Slide-owned background.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub background: Option<BackgroundSpec>,
  /// Verse spans.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub verse_spans: Option<Vec<VerseSpan>>,
  /// Scripture reference.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reference: Option<String>,
  /// True when this slide is only a next-item preview.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub is_next_item_preview: Option<bool>,
}

/// Stage Display item kind (`StageItemKind` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StageItemKind {
  /// Current slide.
  Current,
  /// Next slide.
  Next,
  /// Wall clock.
  Clock,
  /// Countdown readout.
  Countdown,
  /// Elapsed timer readout.
  Timer,
  /// Speaker cue message.
  Message,
  /// Free text.
  Text,
}

/// One positioned Stage Display item (`StageItem` in TS). Geometry is normalized 0..1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageItem {
  /// Stable item id.
  pub id: String,
  /// Item kind.
  pub kind: StageItemKind,
  /// Left edge, normalized.
  pub x: f64,
  /// Top edge, normalized.
  pub y: f64,
  /// Width, normalized.
  pub w: f64,
  /// Height, normalized.
  pub h: f64,
  /// Caption label.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub label: Option<String>,
  /// Static text.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub text: Option<String>,
  /// Fill colour.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub fill: Option<String>,
  /// Border colour.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub border_color: Option<String>,
  /// Corner radius.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub radius: Option<f64>,
  /// Typography.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub style: Option<TextStyle>,
}

/// Stage Display layout (`StageLayout` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageLayout {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Stable layout id.
  pub id: String,
  /// Display name.
  pub name: String,
  /// Positioned items.
  pub items: Vec<StageItem>,
}

/// Audio layer playback state (`AudioState` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioState {
  /// Audio source, or null when nothing is loaded.
  pub src: Option<String>,
  /// Playback status.
  pub status: AudioStatus,
  /// Volume 0..1.
  pub volume: f64,
  /// Loop flag (JSON key `loop`).
  #[serde(default, rename = "loop", skip_serializing_if = "Option::is_none")]
  pub loop_playback: Option<bool>,
}

/// Audio playback status (`AudioState.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioStatus {
  /// Nothing playing.
  Idle,
  /// Playing.
  Playing,
  /// Paused.
  Paused,
}

/// Timer kind (`TimerKind` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimerKind {
  /// Counts down from a duration.
  Countdown,
  /// Counts down to a wall-clock time.
  CountdownTo,
  /// Counts up from zero.
  Elapsed,
  /// Wall clock.
  Clock,
}

/// Timer status (`TimerStatus` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimerStatus {
  /// Not started.
  Idle,
  /// Running.
  Running,
  /// Paused.
  Paused,
  /// Finished.
  Done,
}

/// Timer overlay corner (`TimerOverlayPosition` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TimerOverlayPosition {
  /// Top right corner.
  TopRight,
  /// Top left corner.
  TopLeft,
  /// Bottom right corner.
  BottomRight,
  /// Bottom left corner.
  BottomLeft,
}

/// Clock format for clock timers (`ClockFormat` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockFormat {
  /// Follow the OS locale.
  #[serde(rename = "auto")]
  Auto,
  /// 12-hour clock.
  #[serde(rename = "12h")]
  H12,
  /// 24-hour clock.
  #[serde(rename = "24h")]
  H24,
}

/// One timer shown on output and/or stage (`TimerState` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerState {
  /// Stable timer id.
  pub id: String,
  /// Operator label.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub label: Option<String>,
  /// Timer kind.
  pub kind: TimerKind,
  /// Timer status.
  pub status: TimerStatus,
  /// Wall-clock start time in epoch milliseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub started_at_epoch_ms: Option<i64>,
  /// Wall-clock target time in epoch milliseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub target_epoch_ms: Option<i64>,
  /// Target wall-clock text `HH:MM` for `countdownTo` timers.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub target_time_text: Option<String>,
  /// Duration in milliseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub duration_ms: Option<f64>,
  /// Remaining milliseconds while paused.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub paused_remaining_ms: Option<f64>,
  /// Shown on the output window.
  pub show_on_output: bool,
  /// Shown on the stage display.
  pub show_on_stage: bool,
  /// Allow the countdown to go past zero.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub allow_overrun: Option<bool>,
  /// Elapsed threshold in milliseconds that turns the timer red.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub elapsed_threshold_ms: Option<f64>,
  /// Clock format override.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub clock_format: Option<ClockFormat>,
  /// Overlay corner.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub position: Option<TimerOverlayPosition>,
  /// Message shown when the timer finishes.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub end_message: Option<String>,
}

/// Ticker edge (`TickerState.position`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TickerPosition {
  /// Top edge.
  Top,
  /// Bottom edge.
  Bottom,
}

/// Ticker mode (`TickerState.mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TickerMode {
  /// Scrolling text.
  Scroll,
  /// Static text.
  Static,
}

/// Scrolling or static message strip (`TickerState` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TickerState {
  /// Message text.
  pub text: String,
  /// Edge the strip sits on.
  pub position: TickerPosition,
  /// Scroll or static.
  pub mode: TickerMode,
  /// Scroll speed in pixels per second.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub speed_px_per_sec: Option<f64>,
  /// Whether the strip is visible.
  pub visible: bool,
}

/// Temporary alert banner (`AlertState` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertState {
  /// Alert text.
  pub text: String,
  /// Whether the alert is visible.
  pub visible: bool,
  /// Auto-hide time in epoch milliseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub expires_at_epoch_ms: Option<i64>,
}

/// One prop shown on output (`PropItem` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropItem {
  /// Stable prop id.
  pub id: String,
  /// Operator label.
  pub label: String,
  /// Image source.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub src: Option<String>,
  /// Text content.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub text: Option<String>,
  /// Whether the prop is visible.
  pub visible: bool,
}

/// Per-screen template and background override (`ScreenOverride` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenOverride {
  /// Template for this screen.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub template: Option<Template>,
  /// Background for this screen: absent keeps the default, null forces none.
  #[serde(
    default,
    deserialize_with = "double_option",
    skip_serializing_if = "Option::is_none"
  )]
  pub background: Option<Option<BackgroundSpec>>,
  /// Title-safe inset percentage.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub safe_area_pct: Option<f64>,
}

/// Per-layer clear hold flags (`LayerClearedFlags` in TS).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerClearedFlags {
  /// Background layer cleared.
  pub bg: bool,
  /// Content layer cleared.
  pub content: bool,
  /// Message layer cleared.
  pub message: bool,
  /// Overlay layer cleared.
  pub overlay: bool,
  /// Audio layer cleared.
  pub audio: bool,
}

/// One clearable output layer (`keyof LayerClearedFlags`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputLayer {
  /// Background layer.
  Bg,
  /// Content layer.
  Content,
  /// Message layer.
  Message,
  /// Overlay layer.
  Overlay,
  /// Audio layer.
  Audio,
}

/// One deck section jump target for wireless remotes (`OutputDeckSection` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputDeckSection {
  /// Section index in the deck.
  pub index: u32,
  /// Section label.
  pub label: String,
  /// Section type id (JSON key `type`).
  #[serde(rename = "type")]
  pub section_type: String,
  /// Precomputed CSS colour.
  pub color_css: String,
  /// True for the section currently live.
  pub active: bool,
}

/// One canonical song section available to arrange (`OutputArrangementSection` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputArrangementSection {
  /// Section label.
  pub label: String,
  /// Section type id (JSON key `type`).
  #[serde(rename = "type")]
  pub section_type: String,
  /// Precomputed CSS colour.
  pub color_css: String,
}

/// Active song arrangement metadata for wireless remotes (`OutputDeckArrangement` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputDeckArrangement {
  /// Song slug.
  pub song_slug: String,
  /// Song title.
  pub song_title: String,
  /// Canonical sections available to add or repeat.
  pub available_sections: Vec<OutputArrangementSection>,
  /// Current playback sequence.
  pub order: Vec<String>,
  /// True when a custom arrangement is saved.
  pub has_custom_arrangement: bool,
  /// True when the library lock is read-only.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub read_only: Option<bool>,
}

/// Full output-window state broadcast to every output surface (`OutputState` in TS).
///
/// Nullable-on-the-wire fields are either plain `Option<T>` (always emitted, `null` when `None`)
/// or `Option<Option<T>>` via `double_option` when TS allows both absent and `null`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputState {
  /// Current show state.
  pub show_state: ShowState,
  /// Independent Clear hold flag.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub clear_held: Option<bool>,
  /// Idle startup screen (null once live).
  #[serde(
    default,
    deserialize_with = "double_option",
    skip_serializing_if = "Option::is_none"
  )]
  pub idle_output: Option<Option<InitialOutputMode>>,
  /// Active background (D21). `None` serializes as `null`.
  pub background: Option<BackgroundSpec>,
  /// Origin of `background` (D21). `None` serializes as `null`.
  pub background_source: Option<BackgroundSource>,
  /// Resolved empty-background fallback (D23). `None` serializes as `null`.
  pub empty_background: Option<BackgroundSpec>,
  /// Resolved logo media for the logo show state.
  #[serde(
    default,
    deserialize_with = "double_option",
    skip_serializing_if = "Option::is_none"
  )]
  pub logo_media: Option<Option<BackgroundSpec>>,
  /// Background priority (D22).
  pub background_priority: BackgroundPriority,
  /// Slide on output.
  pub content: SlideContent,
  /// Audio layer state.
  pub audio: AudioState,
  /// Live service video; `Some(None)` = explicit JSON `null` (stopped).
  #[serde(
    default,
    deserialize_with = "double_option",
    skip_serializing_if = "Option::is_none"
  )]
  pub video_playback: Option<Option<VideoPlaybackState>>,
  /// Active template.
  pub template: Template,
  /// Active Stage Display layout.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stage_layout: Option<StageLayout>,
  /// Next slide preview.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub next_preview: Option<SlideContent>,
  /// Title of the upcoming service item.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub next_item_title: Option<String>,
  /// Deck section jump targets.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub deck_sections: Option<Vec<OutputDeckSection>>,
  /// Song arrangement metadata.
  #[serde(
    default,
    deserialize_with = "double_option",
    skip_serializing_if = "Option::is_none"
  )]
  pub deck_arrangement: Option<Option<OutputDeckArrangement>>,
  /// Active timers.
  pub timers: Vec<TimerState>,
  /// Message strip.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub message: Option<TickerState>,
  /// Alert banner.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub alert: Option<AlertState>,
  /// Props on output.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub props: Option<Vec<PropItem>>,
  /// Freeze flag.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub freeze: Option<bool>,
  /// Title-safe inset percentage (0..15).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub safe_area_pct: Option<f64>,
  /// Per-screen overrides keyed by screen id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub screen_overrides: Option<BTreeMap<String, ScreenOverride>>,
  /// Per-layer clear flags.
  pub cleared: LayerClearedFlags,
  /// Monotonic revision counter.
  pub rev: u64,
}

/// Deserialize a TS `T | null` optional field so JSON `null` stays distinct from an absent key.
///
/// # Errors
/// Returns the inner `T` deserializer error when the value is present but not a valid `T`.
fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
  T: Deserialize<'de>,
  D: Deserializer<'de>,
{
  Option::<T>::deserialize(deserializer).map(Some)
}

/// Build the default template (`DEFAULT_TEMPLATE` in TS): one centred content element, 300 ms fade.
pub fn default_template() -> Template {
  Template {
    schema_version: 1,
    id: "default-song".to_string(),
    name: "Default Center".to_string(),
    tags: None,
    category: None,
    transition: TransitionSpec {
      transition_type: TransitionKind::Fade,
      duration_ms: 300.0,
    },
    show_verse_numbers: None,
    elements: vec![LayoutElement {
      id: "el-content".to_string(),
      element_type: LayoutElementType::Content,
      x: 0.08,
      y: 0.14,
      w: 0.84,
      h: 0.72,
      z: 1.0,
      rotation: None,
      opacity: None,
      fill: None,
      stroke: None,
      shadow: None,
      radius: None,
      src: None,
      is_background: None,
      locked: None,
      hidden: None,
      style: TextStyle {
        font_family: Some("Inter, sans-serif".to_string()),
        font_size: Some(64.0),
        font_weight: Some(FontWeight::Number(serde_json::Number::from(600))),
        color: Some("#FFFFFF".to_string()),
        align: Some(TextAlign::Center),
        line_height: Some(1.25),
        shadow: Some("0 4px 20px rgba(0, 0, 0, 0.75)".to_string()),
        stroke: None,
        uppercase: None,
        padding: None,
        auto_shrink: Some(true),
        min_size: Some(16.0),
      },
      text: None,
    }],
  }
}

/// Build the initial `OutputState` (`createInitialOutputState` in TS): program show state, `background` None.
///
/// # Side Effects
/// None; pure constructor.
pub fn create_initial_output_state(
  background_priority: BackgroundPriority,
  empty_background: Option<BackgroundSpec>,
  logo_media: Option<BackgroundSpec>,
  idle_output: Option<InitialOutputMode>,
  safe_area_pct: f64,
) -> OutputState {
  OutputState {
    show_state: ShowState::Program,
    clear_held: Some(false),
    idle_output: Some(idle_output),
    background: None,
    background_source: None,
    empty_background,
    logo_media: Some(logo_media),
    background_priority,
    content: SlideContent {
      id: "empty".to_string(),
      lines: Vec::new(),
      ..SlideContent::default()
    },
    audio: AudioState {
      src: None,
      status: AudioStatus::Idle,
      volume: 1.0,
      loop_playback: None,
    },
    video_playback: None,
    template: default_template(),
    stage_layout: None,
    next_preview: None,
    next_item_title: None,
    deck_sections: None,
    deck_arrangement: None,
    timers: Vec::new(),
    message: None,
    alert: None,
    props: None,
    freeze: None,
    safe_area_pct: Some(safe_area_pct),
    screen_overrides: None,
    cleared: LayerClearedFlags::default(),
    rev: 0,
  }
}

/// Effective loop setting of a media item: video loops unless `loop_pref` is `Some(false)`; audio
/// loops only when `loop_pref` is `Some(true)`; an image never loops.
#[must_use]
pub fn resolve_media_loop(kind: MediaKind, loop_pref: Option<bool>) -> bool {
  match kind {
    MediaKind::Video => loop_pref != Some(false),
    MediaKind::Audio => loop_pref == Some(true),
    MediaKind::Image => false,
  }
}

/// True when the text before the first `?` and then the first `#`, lower-cased, ends with `.mp4`,
/// `.webm`, `.mov`, `.mkv`, `.avi` or `.m4v`.
fn is_video_media_src(media_src: &str) -> bool {
  const VIDEO_EXTENSIONS: [&str; 6] = [".mp4", ".webm", ".mov", ".mkv", ".avi", ".m4v"];
  let before_query = media_src.split('?').next().unwrap_or_default();
  let clean_src = before_query
    .split('#')
    .next()
    .unwrap_or_default()
    .to_lowercase();
  VIDEO_EXTENSIONS.iter().any(|ext| clean_src.ends_with(ext))
}

/// Background for the logo screen: `None` for a missing or blank value, else `kind` video or image
/// by `is_video_media_src`, `src` = the trimmed value, `fit` contain, `muted` true, `loop_playback` true.
#[must_use]
pub fn resolve_logo_media(logo_media: Option<&str>) -> Option<BackgroundSpec> {
  let trimmed = crate::js_text::js_trim(logo_media?);
  if trimmed.is_empty() {
    return None;
  }
  let kind = if is_video_media_src(trimmed) {
    BackgroundKind::Video
  } else {
    BackgroundKind::Image
  };
  Some(BackgroundSpec {
    kind,
    src: trimmed.to_string(),
    fit: Some(BackgroundFit::Contain),
    muted: Some(true),
    loop_playback: Some(true),
  })
}

/// Render-ready empty background: `Black` -> `None`; `Logo` -> `resolve_logo_media(logo_media)`;
/// `Media` -> its `media` JSON read as a `BackgroundSpec` (`None` when it is not one).
#[must_use]
pub fn resolve_empty_background(
  spec: &crate::settings::EmptyBackground,
  logo_media: Option<&str>,
) -> Option<BackgroundSpec> {
  match spec {
    crate::settings::EmptyBackground::Black => None,
    crate::settings::EmptyBackground::Logo => resolve_logo_media(logo_media),
    crate::settings::EmptyBackground::Media { media } => serde_json::from_value(media.clone()).ok(),
  }
}

/// Primary slide-owned or template-owned background as a `BackgroundSpec`.
/// 1. `content.background` with a non-empty `src` wins and is returned as it is.
/// 2. Else take `content.elements` (when `Some`, even empty) or `template.elements`, keep elements with
///    `is_background == Some(true)`, `hidden != Some(true)`, type image or media and a non-empty `src`,
///    and pick the one with the highest `z` (the first one on a tie).
/// 3. A media element gives video / cover / muted true / loop true; an image gives image / cover
///    (`muted` and `loop_playback` `None`). No candidate gives `None`.
#[must_use]
pub fn extract_slide_background(
  content: &SlideContent,
  template: &Template,
) -> Option<BackgroundSpec> {
  if let Some(bg) = content.background.as_ref().filter(|bg| !bg.src.is_empty()) {
    return Some(bg.clone());
  }
  let elements = content.elements.as_ref().unwrap_or(&template.elements);
  let mut best: Option<(&LayoutElement, &str)> = None;
  for el in elements {
    let Some(src) = el.src.as_deref().filter(|s| !s.is_empty()) else {
      continue;
    };
    if el.is_background != Some(true) || el.hidden == Some(true) {
      continue;
    }
    if !matches!(
      el.element_type,
      LayoutElementType::Image | LayoutElementType::Media
    ) {
      continue;
    }
    if best.is_none_or(|(current, _)| el.z > current.z) {
      best = Some((el, src));
    }
  }
  let (primary, src) = best?;
  if matches!(primary.element_type, LayoutElementType::Media) {
    return Some(BackgroundSpec {
      kind: BackgroundKind::Video,
      src: src.to_string(),
      fit: Some(BackgroundFit::Cover),
      muted: Some(true),
      loop_playback: Some(true),
    });
  }
  Some(BackgroundSpec {
    kind: BackgroundKind::Image,
    src: src.to_string(),
    fit: Some(BackgroundFit::Cover),
    muted: None,
    loop_playback: None,
  })
}

/// Confidence Display layout (`ConfidenceLayout` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfidenceLayout {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Stable layout id.
  pub id: String,
  /// Display name.
  pub name: String,
  /// CSS background colour.
  pub background_color: String,
  /// Show the header row.
  pub show_header: bool,
  /// Show song title and key.
  pub show_song_meta: bool,
  /// Show the slide counter.
  pub show_slide_counter: bool,
  /// Show the timer.
  pub show_timer: bool,
  /// Show the next-slide preview.
  pub show_next: bool,
  /// Font size of the current slide, in pixels.
  pub current_font_size: f64,
  /// Font size of the next slide, in pixels.
  pub next_font_size: f64,
  /// Reserved for ChordPro chords above lyrics.
  pub show_chords: bool,
}

// ---- card 176: VideoPlaybackState (append to core::types) ----

/// Video transport status (`VideoPlaybackState.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoPlaybackStatus {
  /// Playing.
  Playing,
  /// Paused.
  Paused,
  /// Reached the end.
  Ended,
}

/// Foreground service-video playback published by Control (`VideoPlaybackState`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoPlaybackState {
  /// Media URL.
  pub src: String,
  /// Transport status.
  pub status: VideoPlaybackStatus,
  /// Position in seconds, valid at `sent_at`.
  pub position_sec: f64,
  /// Epoch ms when `position_sec` was sampled.
  pub sent_at: f64,
  /// Duration in seconds (0 until metadata).
  pub duration_sec: f64,
  /// Loop playback (`loop` in JSON, like `AudioState.loop_playback`).
  #[serde(rename = "loop")]
  pub loop_playback: bool,
  /// Volume 0..1.
  pub volume: f64,
  /// Muted.
  pub muted: bool,
  /// Increments only on seek/restart.
  pub seek_rev: u64,
}

/// Default Stage Display layout (`DEFAULT_STAGE_LAYOUT`): id `default-stage`, name `Default Stage`,
/// schema version 1, 6 items in the order current, next, clock, countdown, timer, message; every
/// optional `StageItem` field not in the test JSON is `None`.
#[must_use]
pub fn default_stage_layout() -> StageLayout {
  let item =
    |id: &str, kind: StageItemKind, x: f64, y: f64, w: f64, h: f64, label: Option<&str>| {
      StageItem {
        id: id.to_string(),
        kind,
        x,
        y,
        w,
        h,
        label: label.map(str::to_string),
        text: None,
        fill: None,
        border_color: None,
        radius: None,
        style: None,
      }
    };
  StageLayout {
    schema_version: 1,
    id: "default-stage".to_string(),
    name: "Default Stage".to_string(),
    items: vec![
      item(
        "stage-current",
        StageItemKind::Current,
        0.025,
        0.037,
        0.608,
        0.563,
        None,
      ),
      item(
        "stage-next",
        StageItemKind::Next,
        0.654,
        0.037,
        0.321,
        0.563,
        None,
      ),
      item(
        "stage-clock",
        StageItemKind::Clock,
        0.025,
        0.637,
        0.296,
        0.193,
        Some("CLOCK"),
      ),
      item(
        "stage-countdown",
        StageItemKind::Countdown,
        0.342,
        0.637,
        0.291,
        0.193,
        Some("COUNTDOWN"),
      ),
      item(
        "stage-timer",
        StageItemKind::Timer,
        0.654,
        0.637,
        0.321,
        0.193,
        Some("ELAPSED TIMER"),
      ),
      item(
        "stage-message",
        StageItemKind::Message,
        0.025,
        0.863,
        0.95,
        0.1,
        Some("SPEAKER CUE"),
      ),
    ],
  }
}

/// Default Confidence Display layout (`DEFAULT_CONFIDENCE_LAYOUT`), values as in the test JSON.
#[must_use]
pub fn default_confidence_layout() -> ConfidenceLayout {
  ConfidenceLayout {
    schema_version: 1,
    id: "default".to_string(),
    name: "Default Confidence".to_string(),
    background_color: "#000000".to_string(),
    show_header: true,
    show_song_meta: true,
    show_slide_counter: true,
    show_timer: true,
    show_next: true,
    current_font_size: 96.0,
    next_font_size: 48.0,
    show_chords: false,
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::collections::BTreeSet;

  use serde_json::{Value, json};

  use super::*;

  #[test]
  fn defaults_stage_layout_matches_react() {
    let want: StageLayout = serde_json::from_str(
      r##"{"schemaVersion":1,"id":"default-stage","name":"Default Stage","items":[{"id":"stage-current","kind":"current","x":0.025,"y":0.037,"w":0.608,"h":0.563},{"id":"stage-next","kind":"next","x":0.654,"y":0.037,"w":0.321,"h":0.563},{"id":"stage-clock","kind":"clock","x":0.025,"y":0.637,"w":0.296,"h":0.193,"label":"CLOCK"},{"id":"stage-countdown","kind":"countdown","x":0.342,"y":0.637,"w":0.291,"h":0.193,"label":"COUNTDOWN"},{"id":"stage-timer","kind":"timer","x":0.654,"y":0.637,"w":0.321,"h":0.193,"label":"ELAPSED TIMER"},{"id":"stage-message","kind":"message","x":0.025,"y":0.863,"w":0.95,"h":0.1,"label":"SPEAKER CUE"}]}"##,
    )
    .expect("stage json");
    let got = default_stage_layout();
    assert_eq!(got, want);
    assert_eq!(got.items.len(), 6);
    let value = serde_json::to_value(&got).expect("serialize stage");
    assert_eq!(value["items"][0]["kind"], "current");
    assert!(value["items"][0].get("label").is_none());
    assert_eq!(value["items"][5]["label"], "SPEAKER CUE");
  }

  #[test]
  fn defaults_confidence_layout_matches_react() {
    let want: ConfidenceLayout = serde_json::from_str(
      r##"{"schemaVersion":1,"id":"default","name":"Default Confidence","backgroundColor":"#000000","showHeader":true,"showSongMeta":true,"showSlideCounter":true,"showTimer":true,"showNext":true,"currentFontSize":96,"nextFontSize":48,"showChords":false}"##,
    )
    .expect("confidence json");
    assert_eq!(default_confidence_layout(), want);
    let value = serde_json::to_value(default_confidence_layout()).expect("serialize confidence");
    assert_eq!(value["backgroundColor"], "#000000");
    assert_eq!(value["currentFontSize"], 96.0);
    assert_eq!(value["showChords"], false);
  }

  /// Collect every object key path (`a.b`, `a.items[].c`) so key sets can be compared.
  fn key_paths(value: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match value {
      Value::Object(map) => {
        for (key, child) in map {
          let path = format!("{prefix}.{key}");
          out.insert(path.clone());
          key_paths(child, &path, out);
        }
      }
      Value::Array(items) => {
        for item in items {
          key_paths(item, &format!("{prefix}[]"), out);
        }
      }
      _ => {}
    }
  }

  /// Key paths of a JSON value, used to compare the camelCase key set before and after a round trip.
  fn keys_of(value: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    key_paths(value, "", &mut out);
    out
  }

  /// Sample `OutputState` JSON using every field shape the TS app writes.
  fn sample_output_json() -> Value {
    json!({
      "showState": "program",
      "clearHeld": false,
      "idleOutput": "black",
      "background": null,
      "backgroundSource": null,
      "emptyBackground": null,
      "logoMedia": null,
      "backgroundPriority": "slide",
      "content": {
        "id": "verse-1",
        "lines": ["Amazing grace"],
        "sectionLabel": "Verse 1",
        "slideNumber": 1,
        "verseSpans": [{ "verseNumber": 1, "text": "Amazing grace" }]
      },
      "audio": { "src": null, "status": "idle", "volume": 1.0 },
      "template": {
        "schemaVersion": 1,
        "id": "default-song",
        "name": "Default Center",
        "transition": { "type": "fade", "durationMs": 300.0 },
        "elements": [{
          "id": "el-content",
          "type": "content",
          "x": 0.08, "y": 0.14, "w": 0.84, "h": 0.72, "z": 1.0,
          "style": { "fontSize": 64.0, "fontWeight": 600, "align": "center", "autoShrink": true }
        }]
      },
      "timers": [{
        "id": "t1",
        "kind": "countdownTo",
        "status": "running",
        "targetEpochMs": 1700000000000i64,
        "targetTimeText": "19:30",
        "showOnOutput": true,
        "showOnStage": false,
        "position": "top-right",
        "clockFormat": "12h"
      }],
      "message": { "text": "Nursery", "position": "top", "mode": "scroll", "speedPxPerSec": 40.0, "visible": true },
      "alert": { "text": "Check mic", "visible": false, "expiresAtEpochMs": 1700000000000i64 },
      "props": [{ "id": "p1", "label": "Cross", "src": "media://cross.png", "visible": true }],
      "cleared": { "bg": false, "content": false, "message": false, "overlay": false, "audio": false },
      "rev": 3
    })
  }

  #[test]
  fn background_starts_none_as_d21_requires() {
    let state = create_initial_output_state(
      BackgroundPriority::Slide,
      None,
      None,
      Some(InitialOutputMode::Black),
      0.0,
    );
    assert!(state.background.is_none());
    assert!(state.background_source.is_none());
  }

  #[test]
  fn output_state_json_keeps_camel_case_keys_on_round_trip() {
    let sample = sample_output_json();
    let state: OutputState = serde_json::from_value(sample.clone()).expect("sample deserializes");
    let back = serde_json::to_value(&state).expect("state serializes");
    assert_eq!(keys_of(&sample), keys_of(&back));
  }

  #[test]
  fn background_serializes_as_explicit_null_when_none() {
    let state = create_initial_output_state(
      BackgroundPriority::Slide,
      None,
      None,
      Some(InitialOutputMode::Black),
      0.0,
    );
    let json = serde_json::to_value(&state).expect("state serializes");
    assert_eq!(json["background"], Value::Null);
    assert_eq!(json["backgroundSource"], Value::Null);
    assert_eq!(json["emptyBackground"], Value::Null);
    assert_eq!(json["showState"], "program");
  }

  #[test]
  fn loop_and_type_keys_use_ts_spelling() {
    let spec: BackgroundSpec =
      serde_json::from_value(json!({ "kind": "video", "src": "media://a.mp4", "loop": true }))
        .expect("spec deserializes");
    assert_eq!(spec.loop_playback, Some(true));
    let back = serde_json::to_value(&spec).expect("spec serializes");
    assert_eq!(back["loop"], true);
    assert!(back.get("fit").is_none());
  }

  fn as_json(spec: &Option<BackgroundSpec>) -> Value {
    serde_json::to_value(spec).unwrap()
  }

  fn logo_json(kind: &str, src: &str) -> Value {
    json!({ "kind": kind, "src": src, "fit": "contain", "muted": true, "loop": true })
  }

  fn image_json(src: &str) -> Value {
    json!({ "kind": "image", "src": src, "fit": "cover" })
  }

  fn el(id: &str, ty: &str, z: f64, extra: Value) -> LayoutElement {
    let mut v =
      json!({ "id": id, "type": ty, "x": 0, "y": 0, "w": 1, "h": 1, "z": z, "style": {} });
    v.as_object_mut()
      .unwrap()
      .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(v).unwrap()
  }

  fn content(extra: Value) -> SlideContent {
    let mut v = json!({ "id": "s", "lines": [] });
    v.as_object_mut()
      .unwrap()
      .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(v).unwrap()
  }

  fn template_with_bg() -> Template {
    let mut template = default_template();
    template.elements = vec![
      el("c", "content", 1.0, json!({})),
      el(
        "i1",
        "image",
        0.0,
        json!({ "isBackground": true, "src": "media:///t1.png" }),
      ),
    ];
    template
  }

  #[test]
  fn media_loop_defaults_per_kind() {
    assert!(resolve_media_loop(MediaKind::Video, None));
    assert!(resolve_media_loop(MediaKind::Video, Some(true)));
    assert!(!resolve_media_loop(MediaKind::Video, Some(false)));
    assert!(!resolve_media_loop(MediaKind::Audio, None));
    assert!(resolve_media_loop(MediaKind::Audio, Some(true)));
    assert!(!resolve_media_loop(MediaKind::Audio, Some(false)));
    assert!(!resolve_media_loop(MediaKind::Image, Some(true)));
    assert!(!resolve_media_loop(MediaKind::Image, None));
  }

  #[test]
  fn media_logo_picks_video_or_image_by_extension() {
    let cases = [
      ("media:///logo.png", "media:///logo.png", "image"),
      ("media:///intro.MP4", "media:///intro.MP4", "video"),
      ("  media:///clip.webm  ", "media:///clip.webm", "video"),
      ("media:///a.mov?x=1", "media:///a.mov?x=1", "video"),
      ("media:///a.mkv#t=5", "media:///a.mkv#t=5", "video"),
      ("media:///a.mp4.png", "media:///a.mp4.png", "image"),
      ("media:///a.avi?y.png", "media:///a.avi?y.png", "video"),
      ("media:///a.m4v", "media:///a.m4v", "video"),
      ("media:///song.mp3", "media:///song.mp3", "image"),
      ("x.mp4?a#b", "x.mp4?a#b", "video"),
    ];
    for (input, src, kind) in cases {
      assert_eq!(
        as_json(&resolve_logo_media(Some(input))),
        logo_json(kind, src),
        "input {input}"
      );
    }
  }

  #[test]
  fn media_logo_blank_or_missing_is_none() {
    assert_eq!(as_json(&resolve_logo_media(None)), Value::Null);
    assert_eq!(as_json(&resolve_logo_media(Some(""))), Value::Null);
    assert_eq!(as_json(&resolve_logo_media(Some("   "))), Value::Null);
  }

  #[test]
  fn media_empty_background_by_mode() {
    let logo = Some("media:///logo.png");
    assert_eq!(
      as_json(&resolve_empty_background(
        &crate::settings::EmptyBackground::Black,
        logo
      )),
      Value::Null
    );
    assert_eq!(
      as_json(&resolve_empty_background(
        &crate::settings::EmptyBackground::Logo,
        logo
      )),
      logo_json("image", "media:///logo.png")
    );
    assert_eq!(
      as_json(&resolve_empty_background(
        &crate::settings::EmptyBackground::Logo,
        None
      )),
      Value::Null
    );
    let media = json!({ "kind": "image", "src": "media:///bg.png", "fit": "cover" });
    let media_bg = crate::settings::EmptyBackground::Media {
      media: media.clone(),
    };
    assert_eq!(as_json(&resolve_empty_background(&media_bg, None)), media);
    let not_a_spec = json!({ "nope": 1 });
    assert_eq!(
      as_json(&resolve_empty_background(
        &crate::settings::EmptyBackground::Media { media: not_a_spec },
        None
      )),
      Value::Null
    );
  }

  #[test]
  fn media_extract_prefers_slide_background_then_template() {
    let template = template_with_bg();
    let bg = json!({ "kind": "image", "src": "media:///bg.png", "fit": "cover" });
    let with_bg = content(json!({ "background": bg.clone() }));
    assert_eq!(as_json(&extract_slide_background(&with_bg, &template)), bg);
    let empty_src =
      content(json!({ "background": { "kind": "image", "src": "", "fit": "cover" } }));
    assert_eq!(
      as_json(&extract_slide_background(&empty_src, &template)),
      image_json("media:///t1.png")
    );
    assert_eq!(
      as_json(&extract_slide_background(&content(json!({})), &template)),
      image_json("media:///t1.png")
    );
  }

  #[test]
  fn media_extract_picks_highest_z_visible_background_element() {
    let template = default_template();

    let mut highest = content(json!({}));
    highest.elements = Some(vec![
      el(
        "a",
        "image",
        1.0,
        json!({ "isBackground": true, "src": "media:///a.png" }),
      ),
      el(
        "b",
        "image",
        3.0,
        json!({ "isBackground": true, "src": "media:///b.png" }),
      ),
      el(
        "c",
        "image",
        2.0,
        json!({ "isBackground": true, "src": "media:///c.png" }),
      ),
    ]);
    assert_eq!(
      as_json(&extract_slide_background(&highest, &template)),
      image_json("media:///b.png")
    );

    let mut tie = content(json!({}));
    tie.elements = Some(vec![
      el(
        "a",
        "image",
        2.0,
        json!({ "isBackground": true, "src": "media:///a.png" }),
      ),
      el(
        "b",
        "image",
        2.0,
        json!({ "isBackground": true, "src": "media:///b.png" }),
      ),
    ]);
    assert_eq!(
      as_json(&extract_slide_background(&tie, &template)),
      image_json("media:///a.png")
    );

    let mut hidden = content(json!({}));
    hidden.elements = Some(vec![
      el(
        "a",
        "image",
        9.0,
        json!({ "isBackground": true, "hidden": true, "src": "media:///a.png" }),
      ),
      el(
        "b",
        "image",
        1.0,
        json!({ "isBackground": true, "hidden": false, "src": "media:///b.png" }),
      ),
    ]);
    assert_eq!(
      as_json(&extract_slide_background(&hidden, &template)),
      image_json("media:///b.png")
    );

    let mut video = content(json!({}));
    video.elements = Some(vec![el(
      "v",
      "media",
      0.0,
      json!({ "isBackground": true, "src": "media:///v.mp4" }),
    )]);
    assert_eq!(
      as_json(&extract_slide_background(&video, &template)),
      json!({ "kind": "video", "src": "media:///v.mp4", "fit": "cover", "muted": true, "loop": true })
    );
  }

  #[test]
  fn media_extract_none_without_a_usable_element() {
    let template = default_template();

    let mut no_flag = content(json!({}));
    no_flag.elements = Some(vec![el(
      "a",
      "image",
      1.0,
      json!({ "src": "media:///a.png" }),
    )]);
    assert_eq!(
      as_json(&extract_slide_background(&no_flag, &template)),
      Value::Null
    );

    let mut shape = content(json!({}));
    shape.elements = Some(vec![el(
      "s",
      "shape",
      1.0,
      json!({ "isBackground": true, "src": "media:///s.png" }),
    )]);
    assert_eq!(
      as_json(&extract_slide_background(&shape, &template)),
      Value::Null
    );

    let mut no_src = content(json!({}));
    no_src.elements = Some(vec![el("a", "image", 1.0, json!({ "isBackground": true }))]);
    assert_eq!(
      as_json(&extract_slide_background(&no_src, &template)),
      Value::Null
    );

    let mut empty_src = content(json!({}));
    empty_src.elements = Some(vec![el(
      "a",
      "image",
      1.0,
      json!({ "isBackground": true, "src": "" }),
    )]);
    assert_eq!(
      as_json(&extract_slide_background(&empty_src, &template)),
      Value::Null
    );

    let with_template_bg = template_with_bg();
    let explicit_empty = content(json!({ "elements": [] }));
    assert_eq!(
      as_json(&extract_slide_background(
        &explicit_empty,
        &with_template_bg
      )),
      Value::Null
    );

    let mut no_elements = default_template();
    no_elements.elements = Vec::new();
    assert_eq!(
      as_json(&extract_slide_background(&content(json!({})), &no_elements)),
      Value::Null
    );
  }

  #[test]
  fn video_playback_type_json() {
    let raw = r#"{"src":"media://local/C:/v.mp4","status":"playing","positionSec":1.5,"sentAt":1766200000000,"durationSec":0,"loop":false,"volume":1,"muted":false,"seekRev":0}"#;
    let state: VideoPlaybackState = serde_json::from_str(raw).unwrap();
    assert_eq!(state.status, VideoPlaybackStatus::Playing);
    assert!(!state.loop_playback);
    assert!((state.position_sec - 1.5).abs() < f64::EPSILON);
    assert_eq!(serde_json::to_value(&state).unwrap()["loop"], json!(false));
    let ended: VideoPlaybackStatus = serde_json::from_value(json!("ended")).unwrap();
    assert_eq!(ended, VideoPlaybackStatus::Ended);
  }

  #[test]
  fn video_playback_type_output_field() {
    let mut out = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
    assert_eq!(out.video_playback, None);
    let initial_json = serde_json::to_value(&out).unwrap();
    assert!(initial_json.get("videoPlayback").is_none());

    out.video_playback = Some(None);
    let null_json = serde_json::to_value(&out).unwrap();
    assert_eq!(null_json.get("videoPlayback"), Some(&Value::Null));
    let parsed: OutputState = serde_json::from_value(null_json).unwrap();
    assert_eq!(parsed.video_playback, Some(None));
  }

  #[test]
  fn trim231_logo_media_like_js() {
    let logo = |src: &str| as_json(&resolve_logo_media(Some(src)));
    assert_eq!(
      logo("\u{feff}media:///logo.png\u{feff}"),
      logo_json("image", "media:///logo.png")
    );
    assert_eq!(logo("\u{feff}"), Value::Null);
    assert_eq!(logo("\u{85}"), logo_json("image", "\u{85}"));
  }
}
