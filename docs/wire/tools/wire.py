"""wire.py: the mechanical stages of one logic-wiring card for any executor agent.

Usage (python = python.org 3.13; paths fixed, run from anywhere):
  python wire.py start [NNN]      start card NNN (must be `todo`), or the first `todo` card when no id;
                                  refuses when another `doing` card is in the same crate or a crate
                                  linked to it by a (transitive) workspace dependency; then gate
                                  (crate tests green), back up its files, mark it `doing`; prints the
                                  card path
  python wire.py red <id>         run the card's tests; pass = they FAIL (compile error or failed test)
  python wire.py green <id>       run the card's tests; pass = they all pass (at least one test ran)
  python wire.py check <id>       rustfmt the card's .rs files, clippy -D warnings, all crate tests
  python wire.py done <id>        needs red+green+check ok and no file touched outside the card;
                                  marks `done`, refreshes the Rust code graph, prints git diff --stat
  python wire.py restore <id>     put every card file back as it was at start (new files removed),
                                  mark the card `blocked`
Every stage ends with one line `<stage>: ok ...` or `<stage>: FAILED ...` and exit code 0 or 1.
"""
import datetime
import json
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
WIRE_DIR = os.path.normpath(os.path.join(HERE, ".."))
RS_ROOT = os.path.normpath(os.path.join(WIRE_DIR, "..", ".."))
QUEUE_PATH = os.path.join(WIRE_DIR, "QUEUE.md")
LOG_DIR = os.path.join(WIRE_DIR, "log")
TRIM_LINES = 30
ROW_RE = re.compile(r"^\|\s*(\d{3})\s*\|\s*(\w+)\s*\|(.*)$")
KEEP_RE = re.compile(r"(^error|^warning: unused|^\s*-->|test result:|panicked|^---- |assert|left:|right:|^failures:)")


# === PURE LOGIC (tested in test_wire.py) ===

def parse_card(text):
  """Card fields: `Crate:`, `Filter:`, `File:` lines (absolute paths, `(new)` marks new files).

  # Errors
  ValueError when Crate, Filter or any File is missing, or a File path is not absolute.
  """
  card = {"crate": None, "filter": None, "files": [], "new": []}
  for line in text.splitlines():
    m = re.match(r"^(Crate|Filter|File):\s*(.+?)\s*$", line)
    if not m:
      continue
    key, val = m.group(1), m.group(2)
    if key == "File":
      is_new = val.endswith("(new)")
      path = val[:-5].strip() if is_new else val
      if not re.match(r"^[A-Za-z]:\\", path):
        raise ValueError("File path must be absolute: %s" % path)
      card["files"].append(path)
      if is_new:
        card["new"].append(path)
    else:
      card[key.lower()] = val
  if not card["crate"] or not card["filter"] or not card["files"]:
    raise ValueError("card needs Crate:, Filter: and at least one File: line")
  return card


def next_card(queue_text):
  """(id, card path) of the first `todo` row, or None."""
  for line in queue_text.splitlines():
    m = ROW_RE.match(line)
    if m and m.group(2) == "todo":
      cells = [c.strip() for c in m.group(3).split("|")]
      return m.group(1), cells[1]
  return None


def status_of(queue_text, card_id):
  """Status cell of row `card_id`. KeyError if the row is missing."""
  for line in queue_text.splitlines():
    m = ROW_RE.match(line)
    if m and m.group(1) == card_id:
      return m.group(2)
  raise KeyError(card_id)


def doing_cards(queue_text):
  """Ids of every row whose status is `doing`, in queue order."""
  out = []
  for line in queue_text.splitlines():
    m = ROW_RE.match(line)
    if m and m.group(2) == "doing":
      out.append(m.group(1))
  return out


def _reach(crate, deps):
  """`crate` plus every workspace crate it depends on, directly or transitively."""
  seen, stack = set(), [crate]
  while stack:
    c = stack.pop()
    if c in seen:
      continue
    seen.add(c)
    stack.extend(deps.get(c, []))
  return seen


def crates_conflict(a, b, deps):
  """True when `a` and `b` are the same crate or one depends (transitively) on the other.

  `deps` maps crate name -> list of its direct workspace dependencies.
  """
  return a == b or b in _reach(a, deps) or a in _reach(b, deps)


def overlapping_cards(me_start, now, others):
  """Ids of cards whose run overlaps [me_start, now).

  `others` is a list of (card_id, start_iso, finish_iso_or_None); ISO strings of one format
  compare in time order. Overlap = other started before `now` and (no finish or finish > me_start).
  """
  return [cid for cid, start, finish in others
          if start < now and (finish is None or finish > me_start)]


def set_status(queue_text, card_id, status):
  """Queue text with the status cell of row `card_id` replaced. KeyError if the row is missing."""
  out, found = [], False
  for line in queue_text.split("\n"):
    m = ROW_RE.match(line)
    if m and m.group(1) == card_id:
      line = "| %s | %s |%s" % (card_id, status, m.group(3))
      found = True
    out.append(line)
  if not found:
    raise KeyError(card_id)
  return "\n".join(out)


def card_path_of(queue_text, card_id):
  for line in queue_text.splitlines():
    m = ROW_RE.match(line)
    if m and m.group(1) == card_id:
      return [c.strip() for c in m.group(3).split("|")][1]
  raise KeyError(card_id)


def is_red(code, output):
  """Red = cargo failed because of a compile error or a failing test (not a broken command)."""
  if code == 0:
    return False
  return bool(re.search(r"error\[E\d+\]|test result: FAILED|panicked at", output))


def is_green(code, output):
  """Green = exit 0 and the summed `N passed` over all test binaries is above 0."""
  if code != 0:
    return False
  return sum(int(n) for n in re.findall(r"test result: ok\. (\d+) passed", output)) > 0


def trim(output, limit=TRIM_LINES):
  """Lines that matter (errors with their `-->` line, panics, results), then the tail, max `limit`."""
  lines = output.splitlines()
  keep = [ln for ln in lines if KEEP_RE.search(ln)]
  if len(keep) >= limit:
    return "\n".join(keep[:limit - 1] + ["... (%d more matching lines)" % (len(keep) - limit + 1)])
  tail = [ln for ln in lines[-(limit - len(keep)):] if ln not in keep]
  return "\n".join(keep + tail)


PUB_ITEM_RE = re.compile(r"^\s*pub\s+(?:async\s+)?(fn|struct|enum|const|static|trait|type)\b")


def missing_docs(source):
  """[(line number, line)] of `pub` items with no `///` above them (attributes may sit between)."""
  lines = source.splitlines()
  bad = []
  for i, line in enumerate(lines):
    if not PUB_ITEM_RE.match(line):
      continue
    j = i - 1
    while j >= 0 and lines[j].strip().startswith("#["):
      j -= 1
    if j < 0 or not lines[j].strip().startswith("///"):
      bad.append((i + 1, line.strip()))
  return bad


def per_test_allows(source):
  """Line numbers of `#[allow(clippy...)]` sitting directly above a `#[test]` (must be on `mod tests`)."""
  lines = source.splitlines()
  return [i + 1 for i in range(len(lines) - 1)
          if lines[i].strip().startswith("#[allow(clippy") and lines[i + 1].strip() == "#[test]"]


def porcelain_paths(text):
  return {ln[3:].strip().strip('"') for ln in text.splitlines() if len(ln) > 3}


def outside_files(before, after, allowed, root):
  """Paths changed since `before` that are not card files, graph output or wire bookkeeping."""
  rel_allowed = {os.path.relpath(p, root).replace("\\", "/").lower() for p in allowed}
  new = porcelain_paths(after) - porcelain_paths(before)
  bad = []
  for p in sorted(new):
    low = p.lower()
    if low in rel_allowed or low.startswith("graphify-out/") or low.startswith("docs/wire/"):
      continue
    bad.append(p)
  return bad


# === SIDE EFFECTS ===

def run(cmd):
  """Run in the repo root; return (exit code, stdout+stderr)."""
  p = subprocess.run(cmd, cwd=RS_ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
  return p.returncode, (p.stdout or "") + (p.stderr or "")


def format_rs_files(paths):
  """rustfmt each file through stdin, so `mod x;` children (files outside the card) are not touched.

  Plain `rustfmt lib.rs` also rewrites every module the file declares. Config (rustfmt.toml) is
  found from RS_ROOT, the cwd. Returns (ok, message); a file with a syntax error is left as is.
  """
  for path in paths:
    if not os.path.exists(path):
      continue
    text = read(path)
    p = subprocess.run(["rustfmt", "--edition", "2024", "--emit", "stdout"], cwd=RS_ROOT, input=text,
                       capture_output=True, text=True, encoding="utf-8", errors="replace")
    if p.returncode != 0:
      return False, "%s:\n%s" % (os.path.basename(path), p.stderr or p.stdout)
    if p.stdout != text:
      write(path, p.stdout)
  return True, ""


def read(path):
  with open(path, encoding="utf-8") as f:
    return f.read()


def write(path, text):
  with open(path, "w", encoding="utf-8", newline="") as f:
    f.write(text)


def workspace_deps():
  """{workspace crate: [direct workspace deps]} from `cargo metadata`; normal and build deps only.

  # Errors
  RuntimeError when cargo metadata fails.
  """
  code, out = run(["cargo", "metadata", "--format-version", "1", "--no-deps"])
  if code != 0:
    raise RuntimeError("cargo metadata failed")
  pkgs = json.loads(out[out.index("{"):])["packages"]
  names = {p["name"] for p in pkgs}
  return {p["name"]: [d["name"] for d in p["dependencies"]
                      if d["name"] in names and d.get("kind") in (None, "build")]
          for p in pkgs}


def now_iso():
  return datetime.datetime.now().isoformat(timespec="seconds")


def other_card_runs():
  """[(card_id, start_iso, finish_iso_or_None)] from log/*/started.txt and finished.txt."""
  runs = []
  if not os.path.isdir(LOG_DIR):
    return runs
  for cid in sorted(os.listdir(LOG_DIR)):
    s = os.path.join(LOG_DIR, cid, "started.txt")
    f = os.path.join(LOG_DIR, cid, "finished.txt")
    if os.path.exists(s):
      runs.append((cid, read(s).strip(), read(f).strip() if os.path.exists(f) else None))
  return runs


def load_card(card_id):
  rel = card_path_of(read(QUEUE_PATH), card_id)
  path = os.path.join(WIRE_DIR, rel.replace("/", os.sep))
  return path, parse_card(read(path))


def log_dir(card_id):
  d = os.path.join(LOG_DIR, card_id)
  os.makedirs(d, exist_ok=True)
  return d


def mark(card_id, step):
  with open(os.path.join(log_dir(card_id), "steps.txt"), "a", encoding="utf-8") as f:
    f.write("%s ok %s\n" % (step, datetime.datetime.now().isoformat(timespec="seconds")))


def marked(card_id):
  path = os.path.join(log_dir(card_id), "steps.txt")
  return {ln.split()[0] for ln in read(path).splitlines() if ln.strip()} if os.path.exists(path) else set()


def finish(stage, ok, msg="", body=""):
  if body:
    print(body)
  print("%s: %s%s" % (stage, "ok" if ok else "FAILED", (" " + msg) if msg else ""))
  return 0 if ok else 1


def test_cmd(card):
  return ["cargo", "test", "-p", card["crate"], "--", card["filter"]]


def stage_start(card_id=None):
  queue = read(QUEUE_PATH)
  if card_id is None:
    nxt = next_card(queue)
    if not nxt:
      return finish("start", False, "no todo card in QUEUE.md: ask the reviewer for cards")
    card_id = nxt[0]
  try:
    status = status_of(queue, card_id)
  except KeyError:
    return finish("start", False, "card %s is not in QUEUE.md" % card_id)
  if status != "todo":
    return finish("start", False, "card %s has status `%s`; only `todo` cards can start" % (card_id, status))
  path, card = load_card(card_id)
  others = [c for c in doing_cards(queue) if c != card_id]
  if others:
    deps = workspace_deps()
    for other in others:
      try:
        other_crate = load_card(other)[1]["crate"]
      except (KeyError, ValueError, OSError):
        continue
      if crates_conflict(card["crate"], other_crate, deps):
        return finish("start", False, "crate conflict: card %s (doing) works in %s, which is the same "
                      "crate or a dependency link of %s; wait for it to finish" % (other, other_crate, card["crate"]))
  # Claim the card before the slow gate, so a second `start` sees it as `doing` and refuses.
  write(QUEUE_PATH, set_status(read(QUEUE_PATH), card_id, "doing"))
  result = _start_claimed(card_id, path, card)
  if result != 0:
    write(QUEUE_PATH, set_status(read(QUEUE_PATH), card_id, "todo"))
  return result


def _start_claimed(card_id, path, card):
  """Gate, backup and stamps for a card already marked `doing`; non-zero means start failed."""
  code, out = run(["cargo", "test", "-p", card["crate"]])
  if not is_green(code, out):
    return finish("start", False, "gate: crate tests are not green before any edit", trim(out))
  d = log_dir(card_id)
  if os.path.exists(os.path.join(d, "steps.txt")):
    os.remove(os.path.join(d, "steps.txt"))
  backup = os.path.join(d, "backup")
  os.makedirs(backup, exist_ok=True)
  for i, f in enumerate(card["files"]):
    if f in card["new"]:
      if os.path.exists(f):
        return finish("start", False, "file marked (new) already exists: %s" % f)
      continue
    if not os.path.exists(f):
      return finish("start", False, "card file missing (mark it (new)?): %s" % f)
    shutil.copy2(f, os.path.join(backup, "%02d_%s" % (i, os.path.basename(f))))
  write(os.path.join(d, "git_before.txt"), run(["git", "status", "--porcelain"])[1])
  write(os.path.join(d, "started.txt"), now_iso())
  fin = os.path.join(d, "finished.txt")
  if os.path.exists(fin):
    os.remove(fin)
  return finish("start", True, "card=%s path=%s" % (card_id, path))


def stage_red(card_id):
  _, card = load_card(card_id)
  code, out = run(test_cmd(card))
  if is_red(code, out):
    mark(card_id, "red")
    return finish("red", True, "tests fail as expected; now implement", trim(out, 15))
  why = "tests already pass or no test matched the filter" if code == 0 else "cargo failed for another reason"
  return finish("red", False, why, trim(out))


def stage_green(card_id):
  _, card = load_card(card_id)
  code, out = run(test_cmd(card))
  if is_green(code, out):
    mark(card_id, "green")
    return finish("green", True, "", "\n".join(re.findall(r".*test result:.*", out)))
  return finish("green", False, "fix the code (not the test) and run green again", trim(out))


def stage_check(card_id):
  _, card = load_card(card_id)
  rs_files = [f for f in card["files"] if f.endswith(".rs")]
  if rs_files:
    ok, out = format_rs_files(rs_files)
    if not ok:
      return finish("check", False, "rustfmt failed (syntax error?)", trim(out))
  undocumented = ["%s:%d: %s" % (os.path.basename(f), n, ln)
                  for f in rs_files if os.path.exists(f) for n, ln in missing_docs(read(f))]
  if undocumented:
    return finish("check", False, "add a `///` doc line above each of these pub items",
                  "\n".join(undocumented[:TRIM_LINES]))
  misplaced = ["%s:%d: move this #[allow] onto `mod tests` once" % (os.path.basename(f), n)
               for f in rs_files if os.path.exists(f) for n in per_test_allows(read(f))]
  if misplaced:
    return finish("check", False, "one #[allow(clippy::unwrap_used, clippy::expect_used)] on mod tests",
                  "\n".join(misplaced[:TRIM_LINES]))
  code, out = run(["cargo", "clippy", "-p", card["crate"], "--all-targets", "--", "-D", "warnings"])
  if code != 0:
    return finish("check", False, "clippy: fix these warnings in the card files", trim(out))
  code, out = run(["cargo", "test", "-p", card["crate"]])
  if not is_green(code, out):
    return finish("check", False, "a crate test broke", trim(out))
  mark(card_id, "check")
  return finish("check", True)


def stage_done(card_id):
  _, card = load_card(card_id)
  missing = {"red", "green", "check"} - marked(card_id)
  if missing:
    return finish("done", False, "steps not passed yet: %s" % ", ".join(sorted(missing)))
  before_path = os.path.join(log_dir(card_id), "git_before.txt")
  allowed = list(card["files"])
  started = os.path.join(log_dir(card_id), "started.txt")
  if os.path.exists(started):
    peers = [(c, s, f) for c, s, f in other_card_runs() if c != card_id]
    for other in overlapping_cards(read(started).strip(), now_iso(), peers):
      try:
        allowed += load_card(other)[1]["files"]
      except (KeyError, ValueError, OSError):
        continue
  bad = outside_files(read(before_path), run(["git", "status", "--porcelain"])[1], allowed, RS_ROOT)
  if bad:
    return finish("done", False, "files changed outside the card: %s (run restore)" % ", ".join(bad))
  mark(card_id, "done")
  write(os.path.join(log_dir(card_id), "finished.txt"), now_iso())
  write(QUEUE_PATH, set_status(read(QUEUE_PATH), card_id, "done"))
  run(["graphify", "update", "."])
  stat = run(["git", "diff", "--stat", "--"] + card["files"])[1]
  new = "\n".join("new: %s" % f for f in card["new"])
  return finish("done", True, "card %s; STOP and report" % card_id, (stat + new).strip())


def restore_file(src, dst):
  """Copy `src` over `dst` with a fresh mtime: cargo rebuilds only when a file looks newer."""
  shutil.copyfile(src, dst)
  os.utime(dst, None)


def stage_restore(card_id):
  _, card = load_card(card_id)
  backup = os.path.join(log_dir(card_id), "backup")
  for i, f in enumerate(card["files"]):
    if f in card["new"]:
      if os.path.exists(f):
        os.remove(f)
      continue
    src = os.path.join(backup, "%02d_%s" % (i, os.path.basename(f)))
    if not os.path.exists(src):
      return finish("restore", False, "no backup for %s" % f)
    restore_file(src, f)
  write(QUEUE_PATH, set_status(read(QUEUE_PATH), card_id, "blocked"))
  return finish("restore", True, "card %s files restored, marked blocked" % card_id)


def main(argv):
  stages = {"red": stage_red, "green": stage_green, "check": stage_check, "done": stage_done,
            "restore": stage_restore}
  if len(argv) == 2 and argv[1] == "start":
    return stage_start()
  if len(argv) == 3 and argv[1] == "start" and re.match(r"^\d{3}$", argv[2]):
    try:
      return stage_start(argv[2])
    except (KeyError, ValueError, OSError, RuntimeError) as e:
      return finish("start", False, "%s: %s" % (type(e).__name__, e))
  if len(argv) == 3 and argv[1] in stages and re.match(r"^\d{3}$", argv[2]):
    try:
      return stages[argv[1]](argv[2])
    except (KeyError, ValueError, OSError) as e:
      return finish(argv[1], False, "%s: %s" % (type(e).__name__, e))
  print(__doc__)
  return 2


if __name__ == "__main__":
  sys.exit(main(sys.argv))
