//! Import of Zefania, OSIS and USFX Bibles into `bibles/<id>.sqlite` (M16).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::bible::BibleTranslationInfo;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::bible::{
  get_bible_books, get_bible_chapter, list_bible_translations, lookup_bible_reference, search_bible,
};
use presenting_services::bible_import::import_bible_xml;

const ZEFANIA: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- a comment -->
<XMLBIBLE biblename="Contoh Alkitab" type="x-bible">
  <INFORMATION><title>Contoh Alkitab</title><identifier>CTH</identifier><language>IND</language></INFORMATION>
  <BIBLEBOOK bnumber="1" bname="Kejadian" bsname="Kej">
    <CHAPTER cnumber="1">
      <CAPTION vref="1">Judul</CAPTION>
      <VERS vnumber="1">Pada mulanya <STYLE css="x">Allah</STYLE><NOTE>catatan <b>dalam</b></NOTE> menciptakan langit &amp; bumi&#46;</VERS>
      <VERS vnumber="2">Bumi<BR/>belum   berbentuk
        dan kosong</VERS>
      <VERS vnumber="3"> </VERS>
    </CHAPTER>
  </BIBLEBOOK>
  <BIBLEBOOK bnumber="43" bname="Yohanes" bsname="Yoh">
    <CHAPTER cnumber="3"><VERS vnumber="16">Karena begitu besar kasih Allah</VERS></CHAPTER>
  </BIBLEBOOK>
</XMLBIBLE>"#;

const OSIS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<osis xmlns="http://www.bibletechnologies.net/2003/OSIS/namespace">
 <osisText osisIDWork="Bible.TST" xml:lang="en">
  <header>
   <work osisWork="Bible.TST"><title>Test Version</title><language type="IETF">en</language></work>
   <work osisWork="strong"><title>Strongs</title></work>
  </header>
  <div type="book" osisID="Gen">
   <title type="main">THE FIRST BOOK</title>
   <chapter osisID="Gen.1">
    <verse osisID="Gen.1.1">In the <w lemma="strong:H7225">beginning</w><note>or: start</note>.</verse>
    <verse osisID="Gen.1.2!a">First half</verse><verse osisID="Gen.1.2!b">second half</verse>
   </chapter>
  </div>
  <div type="book" osisID="1John">
   <chapter sID="1John.1" osisID="1John.1"/>
    <p><verse sID="1John.1.1" osisID="1John.1.1"/>That which was</p><p>from the <q>beginning</q><verse eID="1John.1.1"/></p>
    <title>Heading</title>
    <verse sID="1John.1.2" osisID="1John.1.2 1John.1.3"></verse>Joined verses<verse eID="1John.1.2"></verse>
    outside
   <chapter eID="1John.1"/>
  </div>
  <div type="book" osisID="Tob"><chapter osisID="Tob.1"><verse osisID="Tob.1.1">Tobit text</verse></chapter></div>
 </osisText>
</osis>"#;

const USFX: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<usfx xmlns:ns0="http://www.w3.org/2001/XMLSchema-instance">
 <languageCode>eng</languageCode>
 <book id="FRT"><p>Preface</p></book>
 <book id="GEN"><id id="GEN">file id</id><h>Genesis</h><toc level="1">The First Book of Moses</toc><toc level="3">Gen</toc>
  <p sfm="mt">Genesis</p>
  <c id="1"/><s>Creation</s>
  <p><v id="1" bcv="GEN.1.1"/>In the beginning<f caller="+">note</f>, God<x>ref</x> made <w s="H1">heaven</w>.<ve/></p>
  <p><v id="2-3" bcv="GEN.1.2"/>Two verses</p>
  <c id="2"/><p><v id="1"/>Next <q level="1">chapter</q><q level="2">poem</q><ve/></p>
 </book>
</usfx>"#;

struct Library {
  dir: tempfile::TempDir,
  paths: DataPaths,
}

impl Library {
  fn new() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let paths = resolve_data_paths(&dir.path().join("app"), None).unwrap();
    Self { dir, paths }
  }

  fn import(&self, name: &str, content: impl AsRef<[u8]>) -> AppResult<BibleTranslationInfo> {
    let file = self.dir.path().join(name);
    fs::write(&file, content).unwrap();
    import_bible_xml(&self.paths, &file, &mut |_| {})
  }

  fn refuse(&self, name: &str, content: impl AsRef<[u8]>) -> AppError {
    let error = self.import(name, content).unwrap_err();
    assert_eq!(self.files(), [""; 0], "{name} left files");
    error
  }

  /// Everything in the Bibles folder.
  fn files(&self) -> Vec<String> {
    let entries = fs::read_dir(&self.paths.bibles_dir).into_iter().flatten();
    let mut names: Vec<String> = entries
      .map(|entry| entry.unwrap().file_name().into_string().unwrap())
      .collect();
    names.sort();
    names
  }

  fn chapter(&self, id: &str, book: u32, chapter: u32) -> Vec<(u32, String)> {
    let verses = get_bible_chapter(&self.paths, id, book, chapter).unwrap();
    verses.into_iter().map(|v| (v.verse, v.text)).collect()
  }
}

fn verses(rows: &[(u32, &str)]) -> Vec<(u32, String)> {
  rows
    .iter()
    .map(|(n, text)| (*n, (*text).to_string()))
    .collect()
}

#[test]
fn bible_import_zefania_keeps_native_book_names() {
  let library = Library::new();
  let info = library.import("contoh.xml", ZEFANIA).unwrap();
  assert_eq!(
    (
      info.id.as_str(),
      info.name.as_str(),
      info.abbreviation.as_str()
    ),
    ("cth", "Contoh Alkitab", "CTH")
  );
  assert_eq!((info.language.as_str(), info.book_count), ("ind", 2));
  assert_eq!(list_bible_translations(&library.paths).unwrap(), [info]);
  assert_eq!(library.files(), ["cth.sqlite"]);
  assert_eq!(
    library.chapter("cth", 1, 1),
    verses(&[
      (1, "Pada mulanya Allah menciptakan langit & bumi."),
      (2, "Bumi belum berbentuk dan kosong"),
    ])
  );
  // The native name, its short form and the English short form all find the book.
  for reference in ["Yohanes 3:16", "yoh 3:16", "John 3:16", "jn 3:16"] {
    let found = lookup_bible_reference(&library.paths, "cth", reference).unwrap();
    assert_eq!(
      found.reference.normalized_ref, "Yohanes 3:16",
      "{reference}"
    );
  }
  let found = search_bible(&library.paths, "cth", "kasih allah").unwrap();
  assert_eq!((found.total, found.verses[0].book_id), (1, 43));
}

#[test]
fn bible_import_osis_reads_both_verse_forms() {
  let library = Library::new();
  let info = library.import("some file.xml", OSIS).unwrap();
  assert_eq!(
    (info.id.as_str(), info.name.as_str()),
    ("tst", "Test Version")
  );
  assert_eq!(
    library.chapter("tst", 1, 1),
    verses(&[(1, "In the beginning."), (2, "First half second half")])
  );
  assert_eq!(
    library.chapter("tst", 62, 1),
    verses(&[
      (1, "That which was from the beginning"),
      (2, "Joined verses")
    ])
  );
  let books = get_bible_books(&library.paths, "tst").unwrap();
  let names: Vec<(u32, &str)> = books.iter().map(|b| (b.id, b.name.as_str())).collect();
  // A book outside the 66 follows them.
  assert_eq!(names, [(1, "Genesis"), (62, "1 John"), (67, "Tob")]);
}

#[test]
fn bible_import_osis_takes_book_names_of_another_language() {
  let library = Library::new();
  let indonesian = OSIS
    .replace("Bible.TST", "IDN")
    .replace("xml:lang=\"en\"", "xml:lang=\"id\"")
    .replace("THE FIRST BOOK", "Kejadian");
  let info = library.import("id.xml", indonesian).unwrap();
  let books = get_bible_books(&library.paths, &info.id).unwrap();
  assert_eq!(
    (info.id.as_str(), books[0].name.as_str()),
    ("idn", "Kejadian")
  );
}

#[test]
fn bible_import_usfx_skips_notes_and_headings() {
  let library = Library::new();
  let info = library.import("engtest_usfx.xml", USFX).unwrap();
  assert_eq!(info.id, "engtest_usfx".replace('_', "-"));
  assert_eq!(info.name, "engtest_usfx");
  assert_eq!((info.language.as_str(), info.book_count), ("eng", 1));
  assert_eq!(
    library.chapter(&info.id, 1, 1),
    verses(&[(1, "In the beginning, God made heaven."), (2, "Two verses")])
  );
  assert_eq!(
    library.chapter(&info.id, 1, 2),
    verses(&[(1, "Next chapter poem")])
  );
  let book = &get_bible_books(&library.paths, &info.id).unwrap()[0];
  assert_eq!(
    (book.name.as_str(), book.short_name.as_str()),
    ("Genesis", "Gen")
  );
}

#[test]
fn bible_import_reads_utf16_and_a_utf8_mark() {
  let library = Library::new();
  let wide = ZEFANIA.replace("utf-8", "utf-16").replace("CTH", "WIDE");
  let bytes: Vec<u8> = std::iter::once(0xfeff)
    .chain(wide.encode_utf16())
    .flat_map(u16::to_le_bytes)
    .collect();
  assert_eq!(library.import("wide.xml", bytes).unwrap().id, "wide");
  let marked = format!("\u{feff}{ZEFANIA}");
  assert_eq!(library.import("marked.xml", marked).unwrap().id, "cth");
}

#[test]
fn bible_import_never_replaces_a_bible() {
  let library = Library::new();
  library.import("a.xml", ZEFANIA).unwrap();
  let before = fs::read(library.paths.bibles_dir.join("cth.sqlite")).unwrap();
  let again = library.import("a.xml", ZEFANIA).unwrap_err();
  assert_eq!(again.code, AppErrorCode::InvalidInput);
  assert_eq!(again.message, "\"Contoh Alkitab\" is already installed.");
  // Another Bible with the same short name gets its own.
  let other = ZEFANIA.replace("Contoh Alkitab", "Lain");
  let info = library.import("b.xml", other).unwrap();
  assert_eq!(
    (info.id.as_str(), info.abbreviation.as_str()),
    ("cth-2", "CTH-2")
  );
  assert_eq!(library.files(), ["cth-2.sqlite", "cth.sqlite"]);
  let after = fs::read(library.paths.bibles_dir.join("cth.sqlite")).unwrap();
  assert!(before == after);
}

#[test]
fn bible_import_refuses_what_is_no_whole_bible() {
  let library = Library::new();
  let half = &ZEFANIA[..ZEFANIA.find("</BIBLEBOOK>").unwrap()];
  let wrong_end = ZEFANIA.replace("</CHAPTER>", "</OTHER>");
  let latin = b"<?xml version=\"1.0\" encoding=\"iso-8859-1\"?><XMLBIBLE biblename=\"\xe9\"/>";
  let cases: [(&str, &[u8]); 8] = [
    ("cut.xml", half.as_bytes()),
    ("end.xml", wrong_end.as_bytes()),
    ("latin.xml", latin),
    ("empty.xml", b""),
    ("text.xml", b"Genesis 1:1 In the beginning"),
    ("html.xml", b"<html><body>no</body></html>"),
    ("none.xml", b"<XMLBIBLE biblename=\"x\"></XMLBIBLE>"),
    ("entity.xml", b"<!DOCTYPE x [<!ENTITY a \"aaaa\">]><XMLBIBLE><BIBLEBOOK bnumber=\"1\"><CHAPTER cnumber=\"1\"><VERS vnumber=\"1\">&a;</VERS></CHAPTER></BIBLEBOOK></XMLBIBLE>"),
  ];
  for (name, content) in cases {
    let error = library.refuse(name, content);
    assert_eq!(error.code, AppErrorCode::InvalidInput, "{name}: {error:?}");
  }
  let missing = library.dir.path().join("missing.xml");
  let error = import_bible_xml(&library.paths, &missing, &mut |_| {}).unwrap_err();
  assert_eq!(error.code, AppErrorCode::NotFound);
}

#[test]
fn bible_import_names_a_bible_without_a_short_name() {
  let library = Library::new();
  let named = ZEFANIA
    .replace("<identifier>CTH</identifier>", "")
    .replace("Contoh Alkitab", "King James Version 1769");
  let info = library.import("SF_2009-01-20_ENG_KJV.xml", named).unwrap();
  assert_eq!(
    (info.abbreviation.as_str(), info.id.as_str()),
    ("KJV1769", "kjv1769")
  );
  // Nothing in Latin letters: the id still has to be a safe file name.
  let greek = ZEFANIA
    .replace("<identifier>CTH</identifier>", "")
    .replace("Contoh Alkitab", "Αγία Γραφή");
  let info = library.import("βίβλος.xml", greek).unwrap();
  assert_eq!(
    (info.name.as_str(), info.id.as_str()),
    ("Αγία Γραφή", "bible")
  );
}

#[test]
fn bible_import_progress_only_grows_to_100() {
  let library = Library::new();
  let file = library.dir.path().join("a.xml");
  fs::write(&file, ZEFANIA).unwrap();
  let mut seen = Vec::new();
  import_bible_xml(&library.paths, &file, &mut |percent| seen.push(percent)).unwrap();
  assert!(seen.len() > 2, "{seen:?}");
  assert!(seen.windows(2).all(|pair| pair[0] < pair[1]), "{seen:?}");
  assert_eq!(seen.last(), Some(&100));
}
