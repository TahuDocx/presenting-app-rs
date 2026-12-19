"""ctx.py: bounded symbol lookups over the graphify code graphs of both repos.

Built for the local Qwen agent (small context): every command prints at most 60 lines.

Usage (paths are fixed; run from anywhere):
  python ctx.py find <text>      symbols whose name contains <text>, both repos, with file:start-end
  python ctx.py show <text>      best match: line range, calls, called by, tests that import its file
  python ctx.py file <relpath>   symbols in one file (React or Rust) with line ranges

Rebuild the graphs after code changes: `graphify update .` in each repo root (AST only, ~10 s).
"""
import json
import os
import sys

MAX_LINES = 60
LIST_MAX = 8
HERE = os.path.dirname(os.path.abspath(__file__))
RS_ROOT = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
REACT_ROOT = os.path.normpath(os.path.join(RS_ROOT, "..", "presenting-app"))


class Graph:
  """One repo's graph: nodes by id, adjacency by relation, and symbol order per file."""

  def __init__(self, name, root, nodes, links):
    self.name = name
    self.root = root
    self.nodes = {n["id"]: n for n in nodes}
    self.out = {}
    self.inc = {}
    for e in links:
      self.out.setdefault(e["source"], []).append((e.get("relation", ""), e["target"]))
      self.inc.setdefault(e["target"], []).append((e.get("relation", ""), e["source"]))
    # Defined symbols: file nodes, and nodes some file/class contains. Other nodes are bare
    # type references (`Vec`, an unresolved `OutputState`) placed at the line that used them.
    self.all = self.nodes
    self.nodes = {i: n for i, n in self.all.items()
                  if is_file_node(n) or any(r in ("contains", "method") for r, _ in self.inc.get(i, []))}
    self.by_file = {}
    for n in self.nodes.values():
      self.by_file.setdefault(n.get("source_file", ""), []).append(n["id"])
    for ids in self.by_file.values():
      ids.sort(key=lambda i: start_line(self.nodes[i]))


def start_line(n):
  """Start line from `source_location` ("L12"), 0 when missing."""
  loc = str(n.get("source_location") or "")
  return int(loc[1:]) if loc.startswith("L") and loc[1:].isdigit() else 0


def is_file_node(n):
  return start_line(n) <= 1 and n.get("label", "") == os.path.basename(n.get("source_file", ""))


def load_graph(name, root):
  """Load `<root>/graphify-out/graph.json`; raise FileNotFoundError with the rebuild hint."""
  path = os.path.join(root, "graphify-out", "graph.json")
  if not os.path.exists(path):
    raise FileNotFoundError("%s missing: run `graphify update .` in %s" % (path, root))
  with open(path, encoding="utf-8") as f:
    data = json.load(f)
  return Graph(name, root, data["nodes"], data.get("links") or data.get("edges") or [])


def file_line_count(g, rel):
  try:
    with open(os.path.join(g.root, rel), encoding="utf-8", errors="replace") as f:
      return sum(1 for _ in f)
  except OSError:
    return 0


def line_range(g, nid):
  """(start, end): end is the line before the next symbol in the same file, else the file end."""
  n = g.nodes[nid]
  start = start_line(n)
  rel = n.get("source_file", "")
  later = [start_line(g.nodes[i]) for i in g.by_file.get(rel, [])
           if start_line(g.nodes[i]) > start and not is_file_node(g.nodes[i])]
  if later:
    return start, min(later) - 1
  return start, max(start, file_line_count(g, rel))


def norm(text):
  """Case- and style-blind name: `parse_lyrics_text()` and `parseLyricsText` both give `parselyricstext`."""
  return text.lower().replace("()", "").replace("_", "").strip()


def is_test_file(rel):
  """True for files in a `tests`/`__tests__` folder or named `*.test.*`, `*.spec.*`, `*_test.*`."""
  parts = rel.replace("\\", "/").lower().split("/")
  name = parts[-1]
  return (any(p in ("tests", "test", "__tests__", "e2e") for p in parts[:-1])
          or ".test." in name or ".spec." in name or "_test." in name)


def ranked(graphs, text):
  """[(score, graph, id)] best first: exact name 0, prefix 1, substring 2."""
  q = norm(text)
  hits = []
  for g in graphs:
    for nid, n in g.nodes.items():
      name = norm(n.get("label", ""))
      if not name or q not in name:
        continue
      score = 0 if name == q else 1 if name.startswith(q) else 2
      hits.append((score, len(name), g, nid))
  hits.sort(key=lambda h: (h[0], h[1], h[2].name, h[3]))
  return [(h[0], h[2], h[3]) for h in hits]


def where(g, nid):
  n = g.nodes[nid]
  s, e = line_range(g, nid)
  return "%s:%d-%d" % (n.get("source_file", "?"), s, e)


def cap(rows, limit=MAX_LINES):
  if len(rows) <= limit:
    return rows
  return rows[:limit - 1] + ["... %d more lines: narrow the query" % (len(rows) - limit + 1)]


def find(graphs, text):
  rows = ["%s  %s  %s" % (g.name, g.nodes[i]["label"], where(g, i)) for _, g, i in ranked(graphs, text)]
  return cap(rows) if rows else ["no match for %r" % text]


def short(g, nid):
  n = g.all.get(nid, {"label": nid})
  return "%s %s:%d" % (n.get("label", nid), n.get("source_file", "?"), start_line(n))


def show(graphs, text):
  """Best match per repo (React source and its Rust counterpart), then up to 5 other matches."""
  hits = ranked(graphs, text)
  if not hits:
    return ["no match for %r" % text]
  rows = []
  shown = set()
  for g in graphs:
    best = next(((s, gg, i) for s, gg, i in hits if gg is g), None)
    if best:
      rows.extend(show_one(g, best[2]))
      shown.add((g.name, best[2]))
  others = [(g, i) for _, g, i in hits if (g.name, i) not in shown][:5]
  if others:
    rows.append("other matches:")
    rows.extend("  %s  %s  %s" % (g.name, g.nodes[i]["label"], where(g, i)) for g, i in others)
  return cap(rows)


def show_one(g, nid):
  n = g.nodes[nid]
  rows = ["[%s] %s  read: %s" % (g.name, n["label"], where(g, nid))]
  calls = [short(g, t) for r, t in g.out.get(nid, []) if r == "calls"]
  callers = [short(g, s) for r, s in g.inc.get(nid, []) if r == "calls"]
  for title, items in (("calls", calls), ("called by", callers)):
    for item in sorted(set(items))[:LIST_MAX]:
      rows.append("  %s: %s" % (title, item))
  file_ids = [i for i in g.by_file.get(n.get("source_file", ""), []) if is_file_node(g.nodes[i])]
  importers = set()
  for fid in file_ids:
    for r, s in g.inc.get(fid, []):
      if r.startswith("imports"):
        importers.add(g.all.get(s, {}).get("source_file", s))
  tests = sorted(f for f in importers if is_test_file(f))
  for t in tests[:LIST_MAX]:
    rows.append("  tests: %s" % t)
  for f in sorted(importers - set(tests))[:LIST_MAX]:
    rows.append("  imported by: %s" % f)
  return rows


def file_symbols(graphs, rel):
  rel = rel.replace("\\", "/")
  for g in graphs:
    ids = g.by_file.get(rel)
    if ids:
      rows = ["[%s] %s" % (g.name, rel)]
      for i in ids:
        if not is_file_node(g.nodes[i]):
          s, e = line_range(g, i)
          rows.append("  %s  %d-%d" % (g.nodes[i]["label"], s, e))
      return cap(rows)
  return ["no file %r in any graph (path is relative to the repo root)" % rel]


def main(argv):
  if len(argv) < 3 or argv[1] not in ("find", "show", "file"):
    print(__doc__)
    return 2
  graphs = [load_graph("react", REACT_ROOT), load_graph("rs", RS_ROOT)]
  text = " ".join(argv[2:])
  fn = {"find": find, "show": show, "file": file_symbols}[argv[1]]
  print("\n".join(fn(graphs, text)))
  return 0


if __name__ == "__main__":
  sys.exit(main(sys.argv))
