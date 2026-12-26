//! presenting_ui::state::history -- Bounded command-pattern Undo/Redo stack (M33 foundation).
//! Layer: ui  Rank: 3 (pure state; no Slint, services, or std::fs)
//! Invariant: Bounded to `DEFAULT_MAX_HISTORY` entries; pushing clears redo; re-entrant pushes while applying are ignored.

/// Default maximum number of entries retained in the undo history stack.
pub const DEFAULT_MAX_HISTORY: usize = 100;

/// A single reversible command stored in `HistoryState`.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryCommand<C> {
  /// Unique identifier for the command.
  pub id: String,
  /// Human-readable label shown for undo/redo actions.
  pub label: String,
  /// Optional scope tag used for selective history clearing.
  pub scope: Option<String>,
  /// Payload applied when undoing this command.
  pub undo: C,
  /// Payload applied when redoing this command.
  pub redo: C,
}

/// Bounded undo/redo stack using a two-step start/finish apply protocol.
#[derive(Debug)]
pub struct HistoryState<C> {
  /// Commands that can be undone, ordered oldest to newest.
  pub past: Vec<HistoryCommand<C>>,
  /// Commands that can be redone, ordered oldest to newest.
  pub future: Vec<HistoryCommand<C>>,
  /// Maximum number of commands kept in `past`.
  pub max_entries: usize,
  pending: Option<bool>,
}

impl<C: Clone> HistoryState<C> {
  /// Creates an empty `HistoryState` with `DEFAULT_MAX_HISTORY` capacity.
  #[must_use]
  pub fn new() -> Self {
    Self {
      past: Vec::new(),
      future: Vec::new(),
      max_entries: DEFAULT_MAX_HISTORY,
      pending: None,
    }
  }

  /// Pushes a command onto the undo stack and clears redo, unless currently applying.
  pub fn push(&mut self, command: HistoryCommand<C>) {
    if self.is_applying() {
      return;
    }
    self.past.push(command);
    if self.past.len() > self.max_entries {
      let overflow = self.past.len() - self.max_entries;
      self.past.drain(0..overflow);
    }
    self.future.clear();
  }

  /// Begins an undo operation and returns its undo payload, or `None` if applying or empty.
  pub fn start_undo(&mut self) -> Option<C> {
    if self.is_applying() {
      return None;
    }
    let payload = self.past.last()?.undo.clone();
    self.pending = Some(true);
    Some(payload)
  }

  /// Begins a redo operation and returns its redo payload, or `None` if applying or empty.
  pub fn start_redo(&mut self) -> Option<C> {
    if self.is_applying() {
      return None;
    }
    let payload = self.future.last()?.redo.clone();
    self.pending = Some(false);
    Some(payload)
  }

  /// Completes a pending undo/redo operation; moves stacks only when `ok` is `true`.
  pub fn finish(&mut self, ok: bool) -> bool {
    let Some(is_undo) = self.pending.take() else {
      return false;
    };
    if !ok {
      return false;
    }
    if is_undo {
      if let Some(command) = self.past.pop() {
        self.future.push(command);
      }
    } else if let Some(command) = self.future.pop() {
      self.past.push(command);
    }
    true
  }

  /// Returns `true` while an undo or redo operation is in flight.
  #[must_use]
  pub fn is_applying(&self) -> bool {
    self.pending.is_some()
  }

  /// Returns `true` if there is at least one command to undo.
  #[must_use]
  pub fn can_undo(&self) -> bool {
    !self.past.is_empty()
  }

  /// Returns `true` if there is at least one command to redo.
  #[must_use]
  pub fn can_redo(&self) -> bool {
    !self.future.is_empty()
  }

  /// Returns the label of the next command to undo, if any.
  #[must_use]
  pub fn undo_label(&self) -> Option<&str> {
    self.past.last().map(|cmd| cmd.label.as_str())
  }

  /// Returns the label of the next command to redo, if any.
  #[must_use]
  pub fn redo_label(&self) -> Option<&str> {
    self.future.last().map(|cmd| cmd.label.as_str())
  }

  /// Removes all undo and redo commands matching `scope`.
  pub fn clear_scope(&mut self, scope: &str) {
    self.past.retain(|cmd| cmd.scope.as_deref() != Some(scope));
    self
      .future
      .retain(|cmd| cmd.scope.as_deref() != Some(scope));
  }

  /// Clears both undo and redo stacks without resetting `max_entries`.
  pub fn clear(&mut self) {
    self.past.clear();
    self.future.clear();
  }

  /// Resets stacks, `max_entries` to `DEFAULT_MAX_HISTORY`, and applying state.
  pub fn reset(&mut self) {
    self.past.clear();
    self.future.clear();
    self.max_entries = DEFAULT_MAX_HISTORY;
    self.pending = None;
  }
}

impl<C: Clone> Default for HistoryState<C> {
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn make_add(delta: i64, label: &str, value: i64) -> HistoryCommand<i64> {
    HistoryCommand {
      id: format!("add-{delta}-{value}"),
      label: label.to_owned(),
      scope: None,
      undo: -delta,
      redo: delta,
    }
  }

  #[test]
  fn state_history_push_undo_redo() {
    let mut state = HistoryState::<i64>::new();
    let mut value: i64 = 0;

    assert!(!state.can_undo());
    assert!(!state.can_redo());

    let cmd1 = make_add(1, "Add 1", value);
    value += 1;
    state.push(cmd1);

    let cmd2 = make_add(2, "Add 2", value);
    value += 2;
    state.push(cmd2);

    assert_eq!(value, 3);
    assert!(state.can_undo());
    assert_eq!(state.undo_label(), Some("Add 2"));

    let delta = state.start_undo();
    assert_eq!(delta, Some(-2));
    value += delta.unwrap();
    assert!(state.finish(true));

    assert_eq!(value, 1);
    assert!(state.can_redo());
    assert_eq!(state.redo_label(), Some("Add 2"));

    let delta = state.start_redo();
    assert_eq!(delta, Some(2));
    value += delta.unwrap();
    assert!(state.finish(true));

    assert_eq!(value, 3);
    assert!(!state.can_redo());

    // Undo once then push a new command -> redo branch is cleared
    let delta = state.start_undo().unwrap();
    value += delta;
    assert!(state.finish(true));
    assert!(state.can_redo());

    let cmd5 = make_add(5, "Add 5", value);
    value += 5;
    state.push(cmd5);
    assert_eq!(value, 6);
    assert!(!state.can_redo());
    assert_eq!(state.undo_label(), Some("Add 5"));
  }

  #[test]
  fn state_history_cap_and_reentrant() {
    let mut state = HistoryState::<i64>::new();
    for i in 0..(DEFAULT_MAX_HISTORY + 10) {
      state.push(HistoryCommand {
        id: format!("cmd-{i}"),
        label: format!("Step {i}"),
        scope: None,
        undo: -1,
        redo: 1,
      });
    }

    assert_eq!(state.past.len(), DEFAULT_MAX_HISTORY);
    assert_eq!(state.undo_label(), Some("Step 109"));

    assert!(state.start_undo().is_some());
    state.push(HistoryCommand {
      id: "nested".to_owned(),
      label: "Nested".to_owned(),
      scope: None,
      undo: 0,
      redo: 0,
    });
    assert!(state.finish(true));

    assert_eq!(state.past.len(), DEFAULT_MAX_HISTORY - 1);
    assert_eq!(state.future.len(), 1);
  }

  #[test]
  fn state_history_failed_apply_and_scope() {
    let mut state = HistoryState::<i64>::new();
    state.push(HistoryCommand {
      id: "c1".to_owned(),
      label: "Song 1".to_owned(),
      scope: Some("song".to_owned()),
      undo: -1,
      redo: 1,
    });
    state.push(HistoryCommand {
      id: "c2".to_owned(),
      label: "Global".to_owned(),
      scope: None,
      undo: -2,
      redo: 2,
    });
    state.push(HistoryCommand {
      id: "c3".to_owned(),
      label: "Song 2".to_owned(),
      scope: Some("song".to_owned()),
      undo: -3,
      redo: 3,
    });
    state.push(HistoryCommand {
      id: "c4".to_owned(),
      label: "Media 1".to_owned(),
      scope: Some("media".to_owned()),
      undo: -4,
      redo: 4,
    });

    assert_eq!(state.start_undo(), Some(-4));
    assert!(state.finish(true));
    assert_eq!(state.past.len(), 3);
    assert_eq!(state.future.len(), 1);

    // finish without pending op returns false and changes nothing
    assert!(!state.finish(false));
    assert!(!state.is_applying());
    assert_eq!(state.past.len(), 3);
    assert_eq!(state.future.len(), 1);

    // start_undo then finish(false) leaves stacks unchanged and clears is_applying
    assert_eq!(state.start_undo(), Some(-3));
    assert!(state.is_applying());
    assert_eq!(state.start_undo(), None);
    assert_eq!(state.start_redo(), None);
    assert!(!state.finish(false));
    assert!(!state.is_applying());
    assert_eq!(state.past.len(), 3);
    assert_eq!(state.future.len(), 1);
    assert_eq!(state.undo_label(), Some("Song 2"));
    assert_eq!(state.redo_label(), Some("Media 1"));

    // Move c3 ("song") to future, then clear_scope("song")
    assert_eq!(state.start_undo(), Some(-3));
    assert!(state.finish(true));
    state.clear_scope("song");
    assert_eq!(state.past.len(), 1);
    assert_eq!(state.undo_label(), Some("Global"));
    assert_eq!(state.future.len(), 1);
    assert_eq!(state.redo_label(), Some("Media 1"));
  }
}
