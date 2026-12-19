# Card 021: next / previous slide and group transport decision
Milestone: M2 (group-colors: transport math)
Tier: small
Size: large
Crate: presenting-core
Filter: group_colors::tests::next_
Deps: 020 (`FlatDeckSlide`, `build_flat_deck_slides`, test helper `sample_deck`)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\group_colors.rs

## Goal

`compute_next_slide_action` returns the same decision as React `computeNextSlideAction` for every
direction, index and end-of-deck policy.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\group-colors.ts lines 42-46,
  228-317: `TransportDecision`, `resolveEndOfDeckDecision`, `computeNextSlideAction`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\group-colors.test.ts lines
  162-248: the `computeNextSlideAction` tests

## Rust shape (copy exactly; you write only the function body)

Add this import line after the other `use crate::...` lines at the top of group_colors.rs:

    use crate::settings::EndOfDeckAction;

Add above `#[cfg(test)]`:

    /// Direction of a transport step (`'prev' | 'next' | 'next-group' | 'prev-group'` in React).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TransportDirection {
      /// One slide back.
      Prev,
      /// One slide forward.
      Next,
      /// Start of the next section.
      NextGroup,
      /// Start of the current section, else of the previous one.
      PrevGroup,
    }

    /// What a transport step should do (`TransportDecision` in React; in memory only).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TransportDecision {
      /// Show the slide at this flat index.
      Present {
        /// Flat index of the slide to show.
        target_index: usize,
      },
      /// Clear the output (end-of-deck `clear`).
      Clear,
      /// Go to the next service item (end-of-deck `advance`).
      AdvanceItem,
      /// Stay where we are.
      Stop,
    }

    /// Decide the next transport action. `current_index` is the live flat index (`None` = nothing
    /// live). Empty `slides` always gives `Stop`. Going past the end uses `end_of_deck_action`:
    /// `Clear` -> `Clear`, `Advance` -> `AdvanceItem`, `Stop` -> `Stop`.
    #[must_use]
    pub fn compute_next_slide_action(
      slides: &[FlatDeckSlide],
      current_index: Option<i64>,
      direction: TransportDirection,
      end_of_deck_action: EndOfDeckAction,
    ) -> TransportDecision

## Tests

Write first, inside the existing `mod tests` of group_colors.rs. Add these helpers:

    fn step(slides: &[FlatDeckSlide], cur: Option<i64>, dir: &str, end: &str) -> TransportDecision {
      let direction = match dir {
        "prev" => TransportDirection::Prev,
        "next" => TransportDirection::Next,
        "next-group" => TransportDirection::NextGroup,
        _ => TransportDirection::PrevGroup,
      };
      let policy = match end {
        "clear" => EndOfDeckAction::Clear,
        "advance" => EndOfDeckAction::Advance,
        _ => EndOfDeckAction::Stop,
      };
      compute_next_slide_action(slides, cur, direction, policy)
    }
    fn at(target_index: usize) -> TransportDecision { TransportDecision::Present { target_index } }
    fn arranged(names: &[&str]) -> Vec<FlatDeckSlide> {   // sample_deck with this arrangement
      let mut deck = sample_deck();
      deck.arrangement = Some(names.iter().map(|n| n.to_string()).collect());
      build_flat_deck_slides(Some(&deck))
    }

`slides` below = `build_flat_deck_slides(Some(&sample_deck()))` (4 slides, section starts at 0, 2, 3).
Short names: `Stop`, `Clear`, `Adv` = `AdvanceItem`, `at(n)`.

- `next_stop_when_deck_is_empty`: `step(&[], None, "next", "clear")`, `step(&[], Some(0), "prev", "stop")`,
  `step(&[], Some(5), "prev-group", "clear")` all `Stop`
- `next_presents_first_slide_when_nothing_is_live`: `cur = None` with each of the 4 directions and
  `"stop"` -> `at(0)`; `Some(-1)` with `"next","clear"` -> `at(0)`; `Some(-1)` `"next-group","advance"` ->
  `at(0)`; `Some(-1)` `"prev","stop"` -> `Stop`
- `next_prev_and_next_follow_end_of_deck_policy`: (cur, dir, end -> result)
  `(0,prev,clear)` Stop; `(2,prev,stop)` at(1); `(10,prev,stop)` at(3); `(1,next,stop)` at(2);
  `(3,next,stop)` Stop; `(3,next,clear)` Clear; `(3,next,advance)` Adv; `(10,next,clear)` Clear
- `next_group_jumps_to_next_section_start`: `(0,next-group,stop)` at(2); `(2,next-group,stop)` at(3);
  `(3,next-group,clear)` Clear; `(3,next-group,advance)` Adv; `(3,next-group,stop)` Stop;
  `(10,next-group,advance)` Adv
- `next_prev_group_jumps_to_section_starts`: `(3,prev-group)` at(2); `(2,prev-group)` at(0);
  `(1,prev-group)` at(0); `(0,prev-group)` Stop; `(10,prev-group)` at(2); `(4,prev-group)` at(2)
  (all with `"stop"`)
- `next_group_skips_repeats_of_the_same_section_id`: `s = arranged(&["sec-c","sec-c","sec-b"])`
  (3 slides, all section starts): `(s,0,next-group,clear)` at(2); `(s,1,next-group,clear)` at(2);
  `(s,2,next-group,clear)` Clear; `(s,2,prev-group,stop)` at(1); `(s,1,prev-group,stop)` at(0).
  `t = arranged(&["sec-v1","sec-v1"])` (4 slides, starts at 0 and 2): `(t,0,next-group,clear)` Clear;
  `(t,2,next-group,advance)` Adv; `(t,3,prev-group,stop)` at(2); `(t,2,prev-group,stop)` at(0)

Vectors verified: React test file green (`Tests  16 passed (16)`); the extra values (index 10, -1,
repeated sections) computed by bundling group-colors.ts with esbuild and running it on node 26 (script
`...\scratchpad\writerB\next_vec.ts`), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference body passed 6/6.

## Port notes

- `current_index` is `Option<i64>` because React allows negative numbers; convert with
  `usize::try_from(n)` only after checking `n >= 0`.
- Order of checks (do not reorder): empty deck -> `Stop`; `Prev` first (its own null / `<= 0` rules);
  then `None` or negative -> `at(0)`; then `PrevGroup`, `Next`, `NextGroup`.
- `Prev`: target `min(cur - 1, len - 1)`. `PrevGroup`: `cur == 0` -> `Stop`; `safe = min(cur, len - 1)`;
  if `slides[safe]` is not a section start walk back to the nearest start (stop at 0); else walk back
  from `safe - 1` while index > 0 and not a section start.
- `NextGroup`: `cur >= len` -> end decision; first scan forward for a slide with a different
  `section_id` that is a section start; second scan for any slide with a different `section_id`;
  else end decision. Compare ids as strings.
- `EndOfDeckAction` is `crate::settings::EndOfDeckAction` (already exists, `Copy`).

## Edits outside the new code

- None.

## Out of scope

- UI wiring of the transport, `FlatDeckSlide` changes, other group_colors functions.
