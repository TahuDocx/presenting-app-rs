"""Tests for ctx.py: small, bounded lookups over graphify graph.json files of both repos."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ctx  # noqa: E402


def node(nid, label, src, line):
  return {"id": nid, "label": label, "source_file": src, "source_location": "L%d" % line,
          "norm_label": label.lower()}


def edge(a, b, rel):
  return {"source": a, "target": b, "relation": rel}


def make_repo(root, nodes, links, files):
  os.makedirs(os.path.join(root, "graphify-out"))
  with open(os.path.join(root, "graphify-out", "graph.json"), "w", encoding="utf-8") as f:
    json.dump({"directed": False, "nodes": nodes, "links": links}, f)
  for rel, n_lines in files.items():
    path = os.path.join(root, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
      f.write("x\n" * n_lines)


class CtxTests(unittest.TestCase):
  def setUp(self):
    self.tmp = tempfile.TemporaryDirectory()
    root = os.path.join(self.tmp.name, "react")
    nodes = [
      node("lyrics_ts", "lyrics.ts", "src/shared/lyrics.ts", 1),
      node("parse", "parseLyricsText()", "src/shared/lyrics.ts", 10),
      node("slug", "slugifyAscii()", "src/shared/lyrics.ts", 40),
      node("split", "splitSection()", "src/shared/lyrics.ts", 25),
      node("tab", "SongsTab()", "src/renderer/SongsTab.tsx", 5),
      node("parse_test", "lyrics.test.ts", "tests/lyrics.test.ts", 1),
      node("vec_ref", "Vec", "src/shared/lyrics.ts", 10),
    ]
    links = [
      edge("lyrics_ts", "parse", "contains"),
      edge("lyrics_ts", "slug", "contains"),
      edge("lyrics_ts", "split", "contains"),
      edge("parse", "vec_ref", "references"),
      edge("parse", "split", "calls"),
      edge("tab", "parse", "calls"),
      edge("parse_test", "lyrics_ts", "imports_from"),
    ]
    make_repo(root, nodes, links, {"src/shared/lyrics.ts": 60})
    self.g = ctx.load_graph("react", root)

  def tearDown(self):
    self.tmp.cleanup()

  def test_line_range_ends_before_next_symbol_in_same_file(self):
    self.assertEqual(ctx.line_range(self.g, "parse"), (10, 24))

  def test_line_range_of_last_symbol_ends_at_file_end(self):
    self.assertEqual(ctx.line_range(self.g, "slug"), (40, 60))

  def test_find_ranks_exact_match_before_substring(self):
    rows = ctx.find([self.g], "splitsection")
    self.assertTrue(rows[0].startswith("react  splitSection()  src/shared/lyrics.ts:25-39"))

  def test_find_is_case_insensitive_and_ignores_parens(self):
    self.assertEqual(len(ctx.find([self.g], "PARSELYRICSTEXT()")), 1)

  def test_show_lists_calls_and_callers(self):
    out = "\n".join(ctx.show([self.g], "parseLyricsText"))
    self.assertIn("src/shared/lyrics.ts:10-24", out)
    self.assertIn("calls: splitSection() src/shared/lyrics.ts:25", out)
    self.assertIn("called by: SongsTab() src/renderer/SongsTab.tsx:5", out)

  def test_show_lists_test_files_that_import_the_symbol_file(self):
    out = "\n".join(ctx.show([self.g], "parseLyricsText"))
    self.assertIn("tests: tests/lyrics.test.ts", out)

  def test_file_lists_symbols_with_ranges_in_line_order(self):
    rows = ctx.file_symbols([self.g], "src/shared/lyrics.ts")
    self.assertEqual(rows[1:], [
      "  parseLyricsText()  10-24",
      "  splitSection()  25-39",
      "  slugifyAscii()  40-60",
    ])

  def test_is_test_file_uses_path_parts_not_substrings(self):
    self.assertTrue(ctx.is_test_file("tests/main/config.test.ts"))
    self.assertTrue(ctx.is_test_file("src/x.spec.tsx"))
    self.assertTrue(ctx.is_test_file("crates/ui/tests/resize.rs"))
    self.assertFalse(ctx.is_test_file("src/renderer/views/control/TemplatesTab.tsx"))

  def test_show_prints_best_match_of_each_repo(self):
    root = os.path.join(self.tmp.name, "rs")
    make_repo(root, [node("lib_rs", "lyrics.rs", "crates/core/src/lyrics.rs", 1),
                     node("p", "parse_lyrics_text()", "crates/core/src/lyrics.rs", 3)],
              [edge("lib_rs", "p", "contains")], {"crates/core/src/lyrics.rs": 9})
    rs = ctx.load_graph("rs", root)
    out = "\n".join(ctx.show([self.g, rs], "parse_lyrics"))
    self.assertIn("[rs] parse_lyrics_text()  read: crates/core/src/lyrics.rs:3-9", out)
    out = "\n".join(ctx.show([self.g, rs], "parselyrics"))
    self.assertIn("[react] parseLyricsText()", out)

  def test_type_reference_nodes_are_not_symbols_of_the_file(self):
    rows = ctx.file_symbols([self.g], "src/shared/lyrics.ts")
    self.assertNotIn("  Vec  10-24", rows)
    self.assertEqual(ctx.find([self.g], "vec"), ["no match for 'vec'"])

  def test_output_is_capped(self):
    rows = ctx.cap(["r%d" % i for i in range(100)], 60)
    self.assertEqual(len(rows), 60)
    self.assertIn("more", rows[-1])

  def test_unknown_symbol_says_so(self):
    self.assertEqual(ctx.show([self.g], "nothing_here"), ["no match for 'nothing_here'"])


if __name__ == "__main__":
  unittest.main()
