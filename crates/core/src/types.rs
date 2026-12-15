//! core::types -- OutputState and referenced domain structs (camelCase JSON contract).
//! Layer: core  Rank: 0 (workspace leaf; serde and serde_json only)
//! Invariant: Field names serialize camelCase exactly as presenting-app shared/types.ts; TS `T | null`
//! fields that must emit `null` stay plain `Option<T>` (no skip), absent-or-null fields use `double_option`.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::collections::BTreeSet;

  use serde_json::{Value, json};

  use super::*;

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
}
