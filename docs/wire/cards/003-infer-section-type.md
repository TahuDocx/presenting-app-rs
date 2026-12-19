# Card 003: guess the section type from a section label
Milestone: M3 (section-type auto-recognition; English and Indonesian labels)
Crate: presenting-core
Filter: lyrics::tests::infer
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lyrics.rs

Needs card 002 done (it creates lyrics.rs). Do not change anything card 002 wrote.

## Goal

`infer_section_type_from_label("Bait 1")` gives `"verse"`, `"Reff"` gives `"chorus"`, and so on, exactly
like React.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 43-93:
  `SECTION_TYPE_RULES`, `inferSectionTypeFromLabel`

## Rust shape (copy exactly; you write only the function body)

Add to the `use` lines at the top of lyrics.rs:

    use unicode_normalization::UnicodeNormalization;

Add after `MULTI_SPACE_RE`, before `strip_inline_chords`:

    /// Section type id and label pattern, in React's order (first match wins).
    /// `(?-u:\b)` and `[0-9]` keep JS's ASCII-only `\b` and `\d`.
    const SECTION_TYPE_PATTERNS: [(&str, &str); 7] = [
      ("pre-chorus", r"^(?:pre[\s-]?chorus|pre[\s-]?ch|pre[\s-]?reff?|pra[\s-]?reff?|pra[\s-]?korus|pre[\s-]?korus|lift)(?:(?-u:\b)|[0-9])"),
      ("verse", r"^(?:(?:verse|bait|stanza|ayat|kuplet)(?-u:\b)|v(?:[0-9]|(?-u:\b)))"),
      ("chorus", r"^(?:(?:chorus|refrein|refrain|reff?|korus|koor)(?-u:\b)|ch(?:[0-9]|(?-u:\b)))"),
      ("bridge", r"^(?:(?:bridge|jembatan)(?-u:\b)|br(?:[0-9]|(?-u:\b)))"),
      ("intro", r"^(?:intro|introduction|pembukaan|awal|prelude)(?-u:\b)"),
      ("outro", r"^(?:outro|ending|penutup|akhir|coda|postlude)(?-u:\b)"),
      ("tag", r"^(?:tag|vamp|hook|ulangan)(?-u:\b)"),
    ];

    /// Compiled `SECTION_TYPE_PATTERNS`.
    static SECTION_TYPE_RULES: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
      SECTION_TYPE_PATTERNS
        .iter()
        .filter_map(|(id, pattern)| Regex::new(pattern).ok().map(|re| (*id, re)))
        .collect()
    });

    /// Whitespace runs inside a label.
    static WHITESPACE_RE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\s+").ok());

    /// Built-in section type id for a label (English or Indonesian), or `"other"`.
    #[must_use]
    pub fn infer_section_type_from_label(label: &str) -> &'static str

## Tests

Write first, inside the existing `mod tests` of lyrics.rs (do not touch the `strip_` tests).
Every test name starts with `infer_`. Write `\u{a0}` and `\u{663}` as Rust escapes.

- `infer_english_labels`: `"Verse"` verse; `"verse 2"` verse; `"V1"` verse; `"v"` verse; `"v.2"` verse;
  `"Chorus"` chorus; `"CH2"` chorus; `"ch"` chorus; `"Bridge"` bridge; `"Br"` bridge; `"Intro"` intro;
  `"Outro"` outro; `"Ending"` outro; `"Coda"` outro; `"Postlude"` outro; `"Tag"` tag; `"Vamp"` tag; `"Hook"` tag
- `infer_indonesian_labels`: `"Bait 1"` verse; `"Ayat 3"` verse; `"Stanza"` verse; `"Reff"` chorus;
  `"Reff A"` chorus; `"Refrein"` chorus; `"Korus 2"` chorus; `"KOOR"` chorus; `"Jembatan"` bridge;
  `"Pembukaan"` intro; `"Akhir"` outro; `"Ulangan"` tag
- `infer_pre_chorus_before_chorus`: `"Pre-Chorus"`, `"PreChorus"`, `"pre chorus"`, `"Pre  Chorus"`,
  `"Pra-Reff"`, `"Prareff"`, `"Pre-ch1"`, `"Lift"`, `"Lift2"`: all pre-chorus
- `infer_unknown_is_other`: `"Interlude"`, `""`, `"  "`, `"verses"`, `"chorusline"`, `"brx"`, `"Ñ"`,
  `"chorus_2"`, `"Verseé"`: all other
- `infer_folds_accents_and_unicode`: `"Vérse"` verse; `"Chorus\u{a0}2"` chorus; `"verseø"` verse;
  `"v\u{663}"` verse; `"verse-2"` verse; `"Reff:"` chorus; `"BRIDGE 2"` bridge

Vectors verified: React `inferSectionTypeFromLabel` bundled with esbuild and run on node 26, 2026-12-18.
The test `"verseø"` MUST expect `"verse"` (React gives `verse`; the label only has to START with a
section word). Do not change this expectation. Do not read React or any other file to "check" it.

## Port notes

- `.normalize('NFKD').replace(/[\u0300-\u036f]/g, '')` ->
  `label.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>()`.
- then `.trim()`, then `.toLowerCase()` -> `.to_lowercase()`, then `.replace(/\s+/g, ' ')` ->
  `WHITESPACE_RE` `replace_all(&lower, " ")` (if `WHITESPACE_RE.as_ref()` is `None`, use `lower` as is).
- Empty after that -> `"other"`. Else the id of the first rule whose regex `is_match`, else `"other"`.

## Edits outside the new code

- None (the `use` line and statics above are part of this card's code).

## Out of scope

- `parseLyricsText`, `sectionTypes` overrides from song.json, group colours, Cargo.toml.
