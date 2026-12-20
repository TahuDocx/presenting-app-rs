"""Tests for wire.py: card parsing, queue status, red/green verdicts and output trimming."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wire  # noqa: E402

CARD = """# Card 001: slugify_ascii
Milestone: M3
Crate: presenting-core
Filter: slug::
File: C:\\repo\\crates\\core\\src\\slug.rs (new)
File: C:\\repo\\crates\\core\\src\\lib.rs

## Read
- C:\\react\\src\\shared\\lyrics.ts:98-110
"""

QUEUE = """# Queue

| id | status | milestone | card |
|----|--------|-----------|------|
| 001 | done | M3 | cards/001-slug.md |
| 002 | todo | M3 | cards/002-parse.md |
| 003 | todo | M3 | cards/003-split.md |
"""


class CardTests(unittest.TestCase):
  def test_parse_card_reads_fields_and_files(self):
    c = wire.parse_card(CARD)
    self.assertEqual(c["crate"], "presenting-core")
    self.assertEqual(c["filter"], "slug::")
    self.assertEqual(c["files"], ["C:\\repo\\crates\\core\\src\\slug.rs", "C:\\repo\\crates\\core\\src\\lib.rs"])
    self.assertEqual(c["new"], ["C:\\repo\\crates\\core\\src\\slug.rs"])

  def test_parse_card_rejects_missing_crate(self):
    with self.assertRaises(ValueError):
      wire.parse_card(CARD.replace("Crate: presenting-core\n", ""))

  def test_parse_card_rejects_relative_file(self):
    with self.assertRaises(ValueError):
      wire.parse_card(CARD.replace("C:\\repo\\crates\\core\\src\\lib.rs", "crates/core/src/lib.rs"))


class QueueTests(unittest.TestCase):
  def test_next_card_is_first_todo(self):
    self.assertEqual(wire.next_card(QUEUE), ("002", "cards/002-parse.md"))

  def test_next_card_none_when_no_todo(self):
    self.assertIsNone(wire.next_card(QUEUE.replace("todo", "hold")))

  def test_set_status_changes_only_that_row(self):
    out = wire.set_status(QUEUE, "002", "doing")
    self.assertIn("| 002 | doing | M3 |", out)
    self.assertIn("| 003 | todo | M3 |", out)
    self.assertEqual(len(out), len(QUEUE) + 1)

  def test_set_status_unknown_id_raises(self):
    with self.assertRaises(KeyError):
      wire.set_status(QUEUE, "999", "done")


QUEUE_MIX = """| id | status | milestone | card | row | scope | tier | deps |
|----|--------|-----------|------|-----|-------|------|------|
| 001 | plan | M3 | cards/001-a.md | r | s | t | - |
| 002 | doing | M3 | cards/002-b.md | r | s | t | - |
| 003 | todo | M3 | cards/003-c.md | r | s | t | - |
| 004 | doing | M3 | cards/004-d.md | r | s | t | - |
"""

DEPS = {"ui": ["core"], "app": ["ui", "infra"], "infra": ["core"], "core": []}


class ParallelTests(unittest.TestCase):
  def test_next_card_skips_plan_rows(self):
    self.assertEqual(wire.next_card(QUEUE_MIX), ("003", "cards/003-c.md"))
    self.assertIsNone(wire.next_card(QUEUE_MIX.replace("todo", "plan")))

  def test_doing_cards_lists_only_doing(self):
    self.assertEqual(wire.doing_cards(QUEUE_MIX), ["002", "004"])
    self.assertEqual(wire.doing_cards(QUEUE), [])

  def test_status_of_returns_status_or_raises(self):
    self.assertEqual(wire.status_of(QUEUE_MIX, "001"), "plan")
    with self.assertRaises(KeyError):
      wire.status_of(QUEUE_MIX, "999")

  def test_crates_conflict_same_crate(self):
    self.assertTrue(wire.crates_conflict("core", "core", DEPS))

  def test_crates_conflict_direct_and_transitive_both_directions(self):
    self.assertTrue(wire.crates_conflict("ui", "core", DEPS))
    self.assertTrue(wire.crates_conflict("core", "ui", DEPS))
    self.assertTrue(wire.crates_conflict("app", "core", DEPS))
    self.assertTrue(wire.crates_conflict("core", "app", DEPS))

  def test_crates_conflict_siblings_do_not(self):
    self.assertFalse(wire.crates_conflict("ui", "infra", DEPS))

  def test_crates_conflict_unknown_crate_only_same_name(self):
    self.assertFalse(wire.crates_conflict("x", "ui", DEPS))
    self.assertTrue(wire.crates_conflict("x", "x", DEPS))

  def test_overlapping_cards(self):
    now = "2026-12-18T12:00:00"
    others = [
      ("010", "2026-12-18T09:00:00", "2026-12-18T09:30:00"),  # finished before me
      ("011", "2026-12-18T09:00:00", "2026-12-18T10:30:00"),  # finished after my start
      ("012", "2026-12-18T11:00:00", None),                   # still running
      ("013", "2026-12-18T12:30:00", None),                   # starts after now
    ]
    self.assertEqual(wire.overlapping_cards("2026-12-18T10:00:00", now, others), ["011", "012"])


class ScopeTests(unittest.TestCase):
  def test_outside_files_ignores_old_changes_and_card_files(self):
    before = " M CLAUDE.md\n?? docs/wire/\n"
    after = " M CLAUDE.md\n?? docs/wire/\n M crates/core/src/lib.rs\n?? crates/core/src/slug.rs\n M crates/ui/src/x.rs\n"
    allowed = ["C:\\repo\\crates\\core\\src\\slug.rs", "C:\\repo\\crates\\core\\src\\lib.rs"]
    self.assertEqual(wire.outside_files(before, after, allowed, "C:\\repo"), ["crates/ui/src/x.rs"])

  def test_outside_files_ignores_graph_and_log_output(self):
    after = "?? graphify-out/graph.json\n M docs/wire/QUEUE.md\n?? docs/wire/log/002/red.txt\n"
    self.assertEqual(wire.outside_files("", after, [], "C:\\repo"), [])


class AllowTests(unittest.TestCase):
  def test_per_test_allow_is_flagged_module_allow_is_not(self):
    bad = "mod tests {\n  #[allow(clippy::unwrap_used)]\n  #[test]\n  fn a() {}\n}\n"
    good = "#[cfg(test)]\n#[allow(clippy::unwrap_used, clippy::expect_used)]\nmod tests {\n  #[test]\n  fn a() {}\n}\n"
    self.assertEqual(wire.per_test_allows(bad), [2])
    self.assertEqual(wire.per_test_allows(good), [])


class RestoreTests(unittest.TestCase):
  def test_restore_copy_gets_a_fresh_mtime(self):
    import tempfile
    import time
    with tempfile.TemporaryDirectory() as d:
      src, dst = os.path.join(d, "a.rs"), os.path.join(d, "b.rs")
      with open(src, "w") as f:
        f.write("x")
      os.utime(src, (1_000_000, 1_000_000))
      wire.restore_file(src, dst)
      self.assertEqual(open(dst).read(), "x")
      self.assertGreater(os.path.getmtime(dst), time.time() - 60)


class FormatTests(unittest.TestCase):
  def test_format_rs_files_formats_only_listed_files_not_child_modules(self):
    import tempfile
    with tempfile.TemporaryDirectory() as d:
      lib = os.path.join(d, "lib.rs")
      child = os.path.join(d, "child.rs")
      wire.write(lib, "pub mod child;\npub fn a( ) {}\n")
      wire.write(child, "pub fn b( ) {}\n")
      ok, msg = wire.format_rs_files([lib])
      self.assertTrue(ok, msg)
      self.assertEqual(wire.read(lib), "pub mod child;\npub fn a() {}\n")
      self.assertEqual(wire.read(child), "pub fn b( ) {}\n")

  def test_format_rs_files_reports_syntax_error_and_keeps_file(self):
    import tempfile
    with tempfile.TemporaryDirectory() as d:
      bad = os.path.join(d, "bad.rs")
      wire.write(bad, "pub fn a( {\n")
      ok, msg = wire.format_rs_files([bad])
      self.assertFalse(ok)
      self.assertIn("bad.rs", msg)
      self.assertEqual(wire.read(bad), "pub fn a( {\n")


class DocTests(unittest.TestCase):
  def test_missing_docs_flags_pub_items_without_doc_comment(self):
    src = (
      "/// Documented.\n#[must_use]\npub fn a() {}\n"
      "#[must_use]\npub fn b() {}\n"
      "pub const C: u8 = 1;\n"
      "/// Doc.\npub struct D;\n"
      "pub mod e;\npub use f::G;\n"
      "  pub(crate) fn h() {}\n"
    )
    self.assertEqual(wire.missing_docs(src), [(5, "pub fn b() {}"), (6, "pub const C: u8 = 1;")])

  def test_missing_docs_accepts_doc_above_several_attributes(self):
    self.assertEqual(wire.missing_docs("/// Doc.\n#[derive(Debug)]\n#[serde(x)]\npub enum E {}\n"), [])


class VerdictTests(unittest.TestCase):
  def test_red_on_compile_error(self):
    self.assertTrue(wire.is_red(101, "error[E0425]: cannot find function `slugify_ascii`"))

  def test_red_on_failed_test(self):
    self.assertTrue(wire.is_red(101, "test result: FAILED. 1 passed; 2 failed; 0 ignored"))

  def test_not_red_when_filter_matches_nothing(self):
    self.assertFalse(wire.is_red(0, "running 0 tests\ntest result: ok. 0 passed; 0 failed"))

  def test_not_red_on_other_failure(self):
    self.assertFalse(wire.is_red(1, "error: could not find `Cargo.toml`"))

  def test_green_needs_passed_tests(self):
    out = "running 0 tests\ntest result: ok. 0 passed; 0 failed\nrunning 3 tests\ntest result: ok. 3 passed; 0 failed"
    self.assertTrue(wire.is_green(0, out))
    self.assertFalse(wire.is_green(0, "running 0 tests\ntest result: ok. 0 passed; 0 failed"))
    self.assertFalse(wire.is_green(101, out))

  def test_trim_keeps_errors_and_results_and_caps(self):
    out = "\n".join(["Compiling x"] * 200 + ["error[E0308]: mismatched types", " --> src/a.rs:3:5"]
                    + ["test result: FAILED. 0 passed; 1 failed"])
    got = wire.trim(out, 25)
    self.assertLessEqual(len(got.splitlines()), 25)
    self.assertIn("error[E0308]: mismatched types", got)
    self.assertIn(" --> src/a.rs:3:5", got)
    self.assertIn("test result: FAILED", got)


if __name__ == "__main__":
  unittest.main()
