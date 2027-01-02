//! presenting_services::bible_xml -- Reads Zefania, OSIS and USFX Bibles into books and verses (M16).
//! Layer: services  Rank: 1  (imports presenting_core, quick-xml; no files, no SQLite)
//! Invariant: only the words of a verse are kept: notes, headings and cross references are left out;
//! a file that is damaged or ends early is refused, never read in part.

use std::borrow::Cow;
use std::collections::BTreeMap;

use presenting_core::{AppError, AppErrorCode, AppResult};
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

/// Short name (also the OSIS code), USFM code, English name and aliases of a common book.
type KnownBook = (&'static str, &'static str, &'static str, &'static str);

/// The 66 books in order, named as in the bundled Bibles.
#[rustfmt::skip] // one line per book
const BOOKS: [KnownBook; 66] = [
  ("Gen", "GEN", "Genesis", "ge,gn,gen,genesis"),
  ("Exod", "EXO", "Exodus", "ex,exo,exod,exodus"),
  ("Lev", "LEV", "Leviticus", "le,lv,lev,leviticus"),
  ("Num", "NUM", "Numbers", "nu,nm,nb,num,numbers"),
  ("Deut", "DEU", "Deuteronomy", "dt,deu,deut,deuteronomy"),
  ("Josh", "JOS", "Joshua", "jos,josh,joshua"),
  ("Judg", "JDG", "Judges", "jdg,jg,jdgs,judg,judges"),
  ("Ruth", "RUT", "Ruth", "ru,rth,ruth"),
  ("1Sam", "1SA", "1 Samuel", "1sa,1sam,1 sm,i samuel,first samuel"),
  ("2Sam", "2SA", "2 Samuel", "2sa,2sam,2 sm,ii samuel,second samuel"),
  ("1Kgs", "1KI", "1 Kings", "1ki,1kgs,1 kg,i kings,first kings"),
  ("2Kgs", "2KI", "2 Kings", "2ki,2kgs,2 kg,ii kings,second kings"),
  ("1Chr", "1CH", "1 Chronicles", "1ch,1chr,i chronicles,first chronicles"),
  ("2Chr", "2CH", "2 Chronicles", "2ch,2chr,ii chronicles,second chronicles"),
  ("Ezra", "EZR", "Ezra", "ezr,ezra"),
  ("Neh", "NEH", "Nehemiah", "ne,neh,nehemiah"),
  ("Esth", "EST", "Esther", "es,est,esth,esther"),
  ("Job", "JOB", "Job", "jb,job"),
  ("Ps", "PSA", "Psalms", "ps,psa,psm,psalm,psalms"),
  ("Prov", "PRO", "Proverbs", "pr,pro,prv,prov,proverbs"),
  ("Eccl", "ECC", "Ecclesiastes", "ec,ecc,eccl,eccles,ecclesiastes"),
  ("Song", "SNG", "Song of Solomon", "sos,cant,song,song of songs,song of solomon,canticles"),
  ("Isa", "ISA", "Isaiah", "is,isa,isaiah"),
  ("Jer", "JER", "Jeremiah", "je,jer,jeremiah"),
  ("Lam", "LAM", "Lamentations", "la,lam,lamentations"),
  ("Ezek", "EZK", "Ezekiel", "ez,eze,ezk,ezek,ezekiel"),
  ("Dan", "DAN", "Daniel", "da,dn,dan,daniel"),
  ("Hos", "HOS", "Hosea", "ho,hos,hosea"),
  ("Joel", "JOL", "Joel", "jl,joe,joel"),
  ("Amos", "AMO", "Amos", "am,amo,amos"),
  ("Obad", "OBA", "Obadiah", "ob,oba,obad,obadiah"),
  ("Jonah", "JON", "Jonah", "jnh,jon,jonah"),
  ("Mic", "MIC", "Micah", "mi,mic,micah"),
  ("Nah", "NAM", "Nahum", "na,nah,nahum"),
  ("Hab", "HAB", "Habakkuk", "hb,hab,habakkuk"),
  ("Zeph", "ZEP", "Zephaniah", "zep,zeph,zephaniah"),
  ("Hag", "HAG", "Haggai", "hg,hag,haggai"),
  ("Zech", "ZEC", "Zechariah", "zec,zech,zechariah"),
  ("Mal", "MAL", "Malachi", "ml,mal,malachi"),
  ("Matt", "MAT", "Matthew", "mt,mat,matt,matthew"),
  ("Mark", "MRK", "Mark", "mk,mr,mrk,mark"),
  ("Luke", "LUK", "Luke", "lk,lu,luk,luke"),
  ("John", "JHN", "John", "jn,joh,jhn,john"),
  ("Acts", "ACT", "Acts", "ac,act,acts"),
  ("Rom", "ROM", "Romans", "ro,rm,rom,romans"),
  ("1Cor", "1CO", "1 Corinthians", "1co,1cor,i corinthians,first corinthians"),
  ("2Cor", "2CO", "2 Corinthians", "2co,2cor,ii corinthians,second corinthians"),
  ("Gal", "GAL", "Galatians", "ga,gal,galatians"),
  ("Eph", "EPH", "Ephesians", "ep,eph,ephesians"),
  ("Phil", "PHP", "Philippians", "php,phl,phil,philippians"),
  ("Col", "COL", "Colossians", "co,col,colossians"),
  ("1Thess", "1TH", "1 Thessalonians", "1th,1thes,1thess,i thessalonians,first thessalonians"),
  ("2Thess", "2TH", "2 Thessalonians", "2th,2thes,2thess,ii thessalonians,second thessalonians"),
  ("1Tim", "1TI", "1 Timothy", "1ti,1tm,1tim,i timothy,first timothy"),
  ("2Tim", "2TI", "2 Timothy", "2ti,2tm,2tim,ii timothy,second timothy"),
  ("Titus", "TIT", "Titus", "ti,tit,titus"),
  ("Phlm", "PHM", "Philemon", "phm,phlm,philemon"),
  ("Heb", "HEB", "Hebrews", "he,heb,hebrews"),
  ("Jas", "JAS", "James", "ja,jas,jm,james"),
  ("1Pet", "1PE", "1 Peter", "1pe,1pt,1pet,i peter,first peter"),
  ("2Pet", "2PE", "2 Peter", "2pe,2pt,2pet,ii peter,second peter"),
  ("1John", "1JN", "1 John", "1jn,1jo,1john,1 jn,i john,first john"),
  ("2John", "2JN", "2 John", "2jn,2jo,2john,2 jn,ii john,second john"),
  ("3John", "3JN", "3 John", "3jn,3jo,3john,3 jn,iii john,third john"),
  ("Jude", "JUD", "Jude", "jd,jud,jude"),
  ("Rev", "REV", "Revelation", "re,rv,rev,revelation,revelations,revelation of john"),
];

/// One book as read from the file.
#[derive(Debug, Default)]
pub(crate) struct XmlBook {
  /// 1 to 66 for the common books; the others follow from 67.
  pub(crate) id: u32,
  /// Name in the language of the Bible when the file has one, else the English name.
  pub(crate) name: String,
  /// Short form of the name.
  pub(crate) short_name: String,
  /// Comma-separated English short forms; empty for a book outside the 66.
  pub(crate) aliases: &'static str,
  /// Text by chapter and verse.
  pub(crate) verses: BTreeMap<(u32, u32), String>,
  /// The code in the file, to find the book again.
  code: String,
}

/// A Bible as read from the file; facts that the file does not tell are empty.
#[derive(Debug, Default)]
pub(crate) struct XmlBible {
  /// Full name.
  pub(crate) title: String,
  /// Short name or code.
  pub(crate) identifier: String,
  /// Language code.
  pub(crate) language: String,
  /// Books with at least one verse, by id.
  pub(crate) books: Vec<XmlBook>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
  Zefania,
  Osis,
  Usfx,
}

/// What the text of an element tells about the Bible or a book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fact {
  Title,
  Identifier,
  Language,
  BookName,
  BookShortName,
}

fn invalid(message: &str) -> AppError {
  AppError::new(AppErrorCode::InvalidInput, message)
}

/// Error for XML that cannot be read; `place` is a byte position.
fn damaged(reason: impl std::fmt::Display, place: u64) -> AppError {
  invalid("The Bible file is damaged or incomplete.")
    .with_detail(format!("{reason} (byte {place})"))
}

/// Text of the file: UTF-8, or UTF-16 with a byte order mark.
// ponytail: no other encodings, add `encoding_rs` when a real Bible file needs one
fn decode(bytes: &[u8]) -> AppResult<Cow<'_, str>> {
  let wide = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
    let units = bytes.as_chunks().0.iter().map(|pair| unit(*pair));
    char::decode_utf16(units)
      .collect::<Result<String, _>>()
      .ok()
  };
  let text = match bytes {
    [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes).map(Cow::Owned),
    [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes).map(Cow::Owned),
    [0xef, 0xbb, 0xbf, rest @ ..] | rest => std::str::from_utf8(rest).ok().map(Cow::Borrowed),
  };
  text.ok_or_else(|| invalid("The Bible file is not UTF-8 text. Save it as UTF-8 and try again."))
}

/// The number at the start of `text` ("3", "3-4", "3a").
fn leading_number(text: &str) -> Option<u32> {
  let text = text.trim();
  let end = text
    .find(|c: char| !c.is_ascii_digit())
    .unwrap_or(text.len());
  text[..end].parse().ok().filter(|number| *number > 0)
}

/// Book, chapter and verse of the first reference in an OSIS id ("KJV:Gen.1.2!a Gen.1.3").
fn parse_osis_id(id: &str) -> Option<(&str, u32, u32)> {
  let first = id.split_whitespace().next()?;
  let mut parts = first.rsplit(':').next()?.split('.');
  let book = parts.next().filter(|book| !book.is_empty())?;
  let chapter = leading_number(parts.next()?)?;
  Some((book, chapter, leading_number(parts.next()?)?))
}

/// Words with one space between them.
fn collapse(text: &str) -> String {
  text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Zefania files use upper and lower case.
fn lower(name: &[u8]) -> String {
  String::from_utf8_lossy(name).to_ascii_lowercase()
}

/// Value of the attribute `key` (lower case, without a prefix).
fn attribute(element: &BytesStart<'_>, key: &str) -> Option<String> {
  let mut attributes = element.attributes().flatten();
  let found = attributes.find(|a| lower(a.key.local_name().as_ref()) == key)?;
  let value = found.normalized_value(XmlVersion::Implicit1_0).ok()?;
  Some(value.into_owned())
}

/// Number of one of the 66 books.
fn number_of(is_it: impl Fn(&KnownBook) -> bool) -> Option<u32> {
  let index = BOOKS.iter().position(is_it)?;
  u32::try_from(index + 1).ok()
}

/// Names of one of the 66 books.
fn known_book(id: u32) -> Option<&'static KnownBook> {
  BOOKS.get(usize::try_from(id).ok()?.checked_sub(1)?)
}

/// What the reader knows at one place in the file.
struct Walk {
  format: Format,
  bible: XmlBible,
  /// Index in `bible.books`.
  book: Option<usize>,
  chapter: u32,
  /// Verse that gets the text now.
  verse: Option<u32>,
  /// The open OSIS verse ends with its own element, not with an end mark.
  is_verse_element: bool,
  text: String,
  /// Open elements inside one that is left out, that one included.
  skipped: usize,
  fact: Option<(Fact, String)>,
  /// OSIS: the work that is the Bible itself; the header can name others.
  main_work: String,
  is_main_work: bool,
}

impl Walk {
  /// `None` when the root element belongs to another kind of file.
  fn new(root: &BytesStart<'_>) -> Option<Self> {
    let format = match lower(root.local_name().as_ref()).as_str() {
      "xmlbible" => Format::Zefania,
      "osis" => Format::Osis,
      "usfx" => Format::Usfx,
      _ => return None,
    };
    Some(Self {
      format,
      bible: XmlBible {
        title: collapse(&attribute(root, "biblename").unwrap_or_default()),
        ..XmlBible::default()
      },
      book: None,
      chapter: 0,
      verse: None,
      is_verse_element: false,
      text: String::new(),
      skipped: 0,
      fact: None,
      main_work: String::new(),
      is_main_work: true,
    })
  }

  fn current_book(&mut self) -> Option<&mut XmlBook> {
    self.bible.books.get_mut(self.book?)
  }

  /// Go to the book `code` with the number `id`, or the next free one over 66.
  fn open_book(&mut self, code: &str, id: Option<u32>) {
    self.close_verse();
    let books = &mut self.bible.books;
    let found = books.iter().position(|book| book.code == code);
    self.book = Some(found.unwrap_or_else(|| {
      let last = books.iter().map(|book| book.id).max().unwrap_or(0);
      let id = id.unwrap_or_else(|| last.max(66) + 1);
      books.push(XmlBook {
        id,
        aliases: known_book(id).map_or("", |known| known.3),
        code: code.to_string(),
        ..XmlBook::default()
      });
      books.len() - 1
    }));
  }

  fn open_verse(&mut self, chapter: u32, verse: Option<u32>, is_element: bool) {
    self.close_verse();
    self.chapter = chapter;
    self.verse = verse;
    self.is_verse_element = is_element;
  }

  /// Save the text of the open verse; the parts of a split verse are joined.
  fn close_verse(&mut self) {
    let text = collapse(&std::mem::take(&mut self.text));
    let chapter = self.chapter;
    let (Some(verse), Some(book)) = (self.verse.take(), self.current_book()) else {
      return;
    };
    if text.is_empty() || chapter == 0 {
      return;
    }
    let saved = book.verses.entry((chapter, verse)).or_default();
    if !saved.is_empty() {
      saved.push(' ');
    }
    saved.push_str(&text);
  }

  fn add_text(&mut self, text: &str) {
    if self.skipped > 0 {
      return;
    }
    if let Some((_, fact)) = &mut self.fact {
      fact.push_str(text);
    } else if self.verse.is_some() {
      self.text.push_str(text);
    }
  }

  /// Words in two lines or paragraphs never run together.
  fn add_break(&mut self, name: &str) {
    let is_break = match self.format {
      Format::Zefania => name == "br",
      Format::Osis => matches!(name, "p" | "l" | "lg" | "lb" | "item" | "cell"),
      Format::Usfx => matches!(
        name,
        "p" | "q" | "b" | "tr" | "tc" | "tcr" | "optionallinebreak"
      ),
    };
    if is_break {
      self.add_text(" ");
    }
  }

  /// True when `name` and everything in it is no part of a verse.
  fn is_left_out(&self, name: &str, element: &BytesStart<'_>) -> bool {
    match self.format {
      Format::Zefania => matches!(name, "note" | "xref" | "remark" | "caption" | "prolog"),
      Format::Osis => matches!(name, "note" | "title" | "rdg" | "figure"),
      Format::Usfx if name == "p" => attribute(element, "sfm").is_some_and(|sfm| {
        ["mt", "ms", "mr"]
          .iter()
          .any(|title| sfm.starts_with(title))
      }),
      Format::Usfx => matches!(
        name,
        "f"
          | "fe"
          | "x"
          | "s"
          | "d"
          | "r"
          | "h"
          | "toc"
          | "id"
          | "ide"
          | "rem"
          | "cl"
          | "cp"
          | "ca"
          | "va"
          | "vp"
          | "fig"
      ),
    }
  }

  /// What the text of this element tells, when that is still missing.
  fn fact_of(&self, name: &str, element: &BytesStart<'_>) -> Option<Fact> {
    if self.verse.is_some() || !self.is_main_work {
      return None;
    }
    let bible = &self.bible;
    let book = self.book.and_then(|index| bible.books.get(index));
    let (fact, known) = match (self.format, name, book) {
      (Format::Zefania | Format::Osis, "title", None) => (Fact::Title, &bible.title),
      (Format::Zefania, "identifier", None) => (Fact::Identifier, &bible.identifier),
      (Format::Zefania | Format::Osis, "language", None) | (Format::Usfx, "languagecode", _) => {
        (Fact::Language, &bible.language)
      }
      // English files call Genesis "The First Book of Moses"; the usual names are better there.
      (Format::Osis, "title", Some(book))
        if book.verses.is_empty()
          && !bible.language.to_lowercase().starts_with("en")
          && attribute(element, "type").as_deref() == Some("main") =>
      {
        (Fact::BookName, &book.name)
      }
      (Format::Usfx, "h", Some(book)) => (Fact::BookName, &book.name),
      (Format::Usfx, "toc", Some(book)) => match attribute(element, "level")?.as_str() {
        "2" => (Fact::BookName, &book.name),
        "3" => (Fact::BookShortName, &book.short_name),
        _ => return None,
      },
      _ => return None,
    };
    known.is_empty().then_some(fact)
  }

  fn close_fact(&mut self, fact: Fact, text: &str) {
    let text = collapse(text);
    match fact {
      Fact::Title => self.bible.title = text,
      Fact::Identifier => self.bible.identifier = text,
      Fact::Language => self.bible.language = text,
      Fact::BookName => {
        if let Some(book) = self.current_book() {
          book.name = text;
        }
      }
      Fact::BookShortName => {
        if let Some(book) = self.current_book() {
          book.short_name = text;
        }
      }
    }
  }

  fn start(&mut self, element: &BytesStart<'_>, is_empty: bool) {
    if self.skipped > 0 {
      self.skipped += usize::from(!is_empty);
      return;
    }
    let name = lower(element.local_name().as_ref());
    if let Some(fact) = self.fact_of(&name, element).filter(|_| !is_empty) {
      self.fact = Some((fact, String::new()));
      return;
    }
    if self.is_left_out(&name, element) {
      self.skipped = usize::from(!is_empty);
      return;
    }
    let text = |key: &str| attribute(element, key).unwrap_or_default();
    let number = |key: &str| leading_number(&text(key));
    match (self.format, name.as_str()) {
      (Format::Zefania, "biblebook") => {
        let id = number("bnumber");
        let code = id.map_or_else(|| text("bname"), |id| id.to_string());
        self.open_book(&code, id);
        if let Some(book) = self.current_book() {
          book.name = collapse(&text("bname"));
          book.short_name = collapse(&text("bsname"));
        }
      }
      (Format::Zefania, "chapter") => self.open_verse(number("cnumber").unwrap_or(0), None, false),
      (Format::Zefania, "vers") => self.open_verse(self.chapter, number("vnumber"), true),
      (Format::Osis, "osistext") => {
        self.main_work = text("osisidwork");
        self.bible.language = text("lang");
        // "Bible.en.KJV" -> "KJV"
        let short = self.main_work.rsplit('.').next().unwrap_or_default();
        self.bible.identifier = short.to_string();
      }
      (Format::Osis, "work") => self.is_main_work = text("osiswork") == self.main_work,
      (Format::Osis, "div") if text("type") == "book" => {
        self.is_main_work = true;
        let code = text("osisid");
        self.open_book(&code, number_of(|known| known.0 == code));
      }
      (Format::Osis, "verse") => {
        if attribute(element, "eid").is_some() {
          self.close_verse();
          return;
        }
        let id = attribute(element, "osisid").unwrap_or_else(|| text("sid"));
        if let Some((code, chapter, verse)) = parse_osis_id(&id) {
          self.open_book(code, number_of(|known| known.0 == code));
          let is_element = attribute(element, "sid").is_none();
          self.open_verse(chapter, Some(verse), is_element);
        }
      }
      (Format::Usfx, "book") => {
        let code = text("id");
        self.open_book(&code, number_of(|known| known.1 == code));
      }
      (Format::Usfx, "c") => self.open_verse(number("id").unwrap_or(0), None, false),
      (Format::Usfx, "v") => self.open_verse(self.chapter, number("id"), false),
      (Format::Usfx, "ve") => self.close_verse(),
      _ => self.add_break(&name),
    }
  }

  fn end(&mut self, name: &str) {
    if self.skipped > 0 {
      self.skipped -= 1;
      return;
    }
    if let Some((fact, text)) = self.fact.take() {
      self.close_fact(fact, &text);
      return;
    }
    match (self.format, name) {
      (Format::Zefania, "vers") | (Format::Usfx, "book") => self.close_verse(),
      (Format::Osis, "verse") if self.is_verse_element => self.close_verse(),
      _ => self.add_break(name),
    }
  }

  /// The Bible without empty books, each with a name.
  fn finish(mut self) -> AppResult<XmlBible> {
    self.close_verse();
    let mut bible = self.bible;
    bible.books.retain(|book| !book.verses.is_empty());
    if bible.books.is_empty() {
      return Err(invalid("The file has no Bible verses."));
    }
    bible.books.sort_by_key(|book| book.id);
    for book in &mut bible.books {
      let known = known_book(book.id);
      if book.name.is_empty() {
        book.name = known
          .map_or(book.code.as_str(), |known| known.2)
          .to_string();
      }
      if book.short_name.is_empty() {
        let short = known.map_or(book.name.as_str(), |known| known.0);
        book.short_name = short.to_string();
      }
    }
    Ok(bible)
  }
}

/// Character behind `&amp;` or `&#46;`; names that a file defines itself are refused.
fn resolve(entity: &BytesRef<'_>) -> Option<String> {
  if let Ok(Some(character)) = entity.resolve_char_ref() {
    return Some(character.to_string());
  }
  resolve_predefined_entity(&entity.decode().ok()?).map(str::to_string)
}

/// Read a Zefania, OSIS or USFX Bible; `on_progress` gets the percentage that is read.
///
/// # Errors
/// Returns `InvalidInput` when the text has another format, is damaged or incomplete, or has no verses.
pub(crate) fn parse_bible_xml(
  bytes: &[u8],
  on_progress: &mut dyn FnMut(u64),
) -> AppResult<XmlBible> {
  let other_format = || invalid("This is not a Zefania, OSIS or USFX Bible file.");
  let text = decode(bytes)?;
  let size = u64::try_from(text.len()).unwrap_or(u64::MAX).max(1);
  let mut reader = Reader::from_str(&text);
  let mut walk: Option<Walk> = None;
  let mut depth = 0_usize;
  loop {
    let event = reader
      .read_event()
      .map_err(|err| damaged(err, reader.error_position()))?;
    let place = reader.buffer_position();
    on_progress(place * 100 / size);
    let is_empty = matches!(event, Event::Empty(_));
    match (event, walk.as_mut()) {
      (Event::Start(root) | Event::Empty(root), None) => {
        walk = Some(Walk::new(&root).ok_or_else(other_format)?);
        depth += usize::from(!is_empty);
      }
      (Event::Start(element) | Event::Empty(element), Some(walk)) => {
        walk.start(&element, is_empty);
        depth += usize::from(!is_empty);
      }
      (Event::End(element), Some(walk)) => {
        walk.end(&lower(element.local_name().as_ref()));
        depth = depth.saturating_sub(1);
      }
      (Event::Text(part), Some(walk)) => {
        walk.add_text(&part.decode().map_err(|err| damaged(err, place))?);
      }
      (Event::CData(part), Some(walk)) => {
        walk.add_text(&part.decode().map_err(|err| damaged(err, place))?);
      }
      (Event::GeneralRef(entity), Some(walk)) => {
        let character = resolve(&entity).ok_or_else(|| damaged("unknown entity", place))?;
        walk.add_text(&character);
      }
      (Event::Eof, _) if depth > 0 => {
        // The reader itself accepts a file that stops in the middle.
        return Err(damaged("the file ends too early", place));
      }
      (Event::Eof, _) => break,
      _ => {}
    }
  }
  walk.ok_or_else(other_format)?.finish()
}
