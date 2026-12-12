//! Reads DOCX and EPUB books into a script: paragraphs, with each heading on its own paragraph
//! and kept as a chapter (Phase 20). Text only; images, notes and tables of contents are left out.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::Reader;
use quick_xml::events::Event;
use serde::Serialize;

/// Larger files are refused before they are opened.
pub const MAX_BYTES: usize = 100 * 1024 * 1024;
/// No part of a book is read past this size once unpacked, so a crafted file cannot fill memory.
const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DocumentError {
  /// Not a DOCX or EPUB the app can read.
  Unreadable,
  /// No text was found.
  Empty,
  TooLarge,
}

/// A book as a script, with its chapter headings in order.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
  pub script: String,
  pub headings: Vec<String>,
}

type Archive = zip::ZipArchive<Cursor<Vec<u8>>>;

fn part(archive: &mut Archive, name: &str) -> Result<String, DocumentError> {
  let file = archive.by_name(name).map_err(|_| DocumentError::Unreadable)?;
  let mut text = String::new();
  file.take(MAX_PART_BYTES).read_to_string(&mut text).map_err(|_| DocumentError::Unreadable)?;
  Ok(text)
}

/// One paragraph of a book, and whether it heads a chapter.
#[derive(Debug, Default)]
struct Block {
  text: String,
  heading: bool,
}

fn push(blocks: &mut Vec<Block>, block: Block) {
  let text = block.text.split_whitespace().collect::<Vec<_>>().join(" ");
  if !text.is_empty() {
    blocks.push(Block { text, heading: block.heading });
  }
}

fn finish(blocks: Vec<Block>) -> Result<Document, DocumentError> {
  if blocks.is_empty() {
    return Err(DocumentError::Empty);
  }
  let headings = blocks.iter().filter(|block| block.heading).map(|block| block.text.clone()).collect();
  let script = blocks.into_iter().map(|block| block.text).collect::<Vec<_>>().join("\n\n");
  Ok(Document { script, headings })
}

/// The value of an attribute, by its name without a prefix.
fn attribute(element: &quick_xml::events::BytesStart<'_>, name: &[u8]) -> Option<String> {
  element.attributes().flatten().find(|item| item.key.local_name().as_ref() == name).map(|item| {
    item.unescape_value().map(|value| value.into_owned()).unwrap_or_else(|_| String::from_utf8_lossy(&item.value).into_owned())
  })
}

/// Text inside an element, with XML entities read and any unknown one, such as `&nbsp;`, as a space.
fn text_of(raw: &[u8]) -> String {
  let text = String::from_utf8_lossy(raw);
  match quick_xml::escape::unescape(&text) {
    Ok(value) => value.into_owned(),
    Err(_) => {
      let mut out = String::new();
      let mut rest = text.as_ref();
      while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let end = rest[start..].find(';').map_or(rest.len(), |end| start + end + 1);
        let entity = &rest[start..end];
        out.push_str(&quick_xml::escape::unescape(entity).map_or_else(|_| " ".to_string(), |value| value.into_owned()));
        rest = &rest[end..];
      }
      out.push_str(rest);
      out
    }
  }
}

/// Paragraph styles that head a chapter, by style id: Title and Heading 1 to 3, in any language
/// the style names are kept in.
fn heading_styles(styles: &str) -> Vec<String> {
  let mut reader = Reader::from_str(styles);
  let mut found = Vec::new();
  let mut current: Option<String> = None;
  loop {
    match reader.read_event() {
      Ok(Event::Start(element)) | Ok(Event::Empty(element)) => match element.local_name().as_ref() {
        b"style" => current = attribute(&element, b"styleId"),
        b"name" => {
          let name = attribute(&element, b"val").unwrap_or_default().to_lowercase();
          let heading = name == "title" || ["heading 1", "heading 2", "heading 3"].contains(&name.as_str());
          if let (true, Some(id)) = (heading, current.clone()) {
            found.push(id);
          }
        }
        _ => {}
      },
      Ok(Event::Eof) | Err(_) => break,
      _ => {}
    }
  }
  found
}

fn read_docx(archive: &mut Archive) -> Result<Document, DocumentError> {
  let body = part(archive, "word/document.xml")?;
  let headings = part(archive, "word/styles.xml").map(|styles| heading_styles(&styles)).unwrap_or_default();
  let is_heading = |style: &str| {
    headings.iter().any(|id| id == style) || {
      let lower = style.to_lowercase();
      lower == "title" || ["heading1", "heading2", "heading3"].contains(&lower.as_str())
    }
  };
  let mut reader = Reader::from_str(&body);
  let mut blocks = Vec::new();
  let mut block = Block::default();
  let mut in_text = false;
  // Footnote and comment references, deleted text and field codes are not read aloud.
  let mut skipping = 0usize;
  loop {
    match reader.read_event() {
      Ok(Event::Start(element)) => match element.local_name().as_ref() {
        b"t" if skipping == 0 => in_text = true,
        b"del" | b"instrText" | b"footnoteReference" | b"endnoteReference" => skipping += 1,
        _ => {}
      },
      Ok(Event::Empty(element)) => match element.local_name().as_ref() {
        b"pStyle" => block.heading = attribute(&element, b"val").is_some_and(|style| is_heading(&style)),
        b"outlineLvl" => block.heading |= attribute(&element, b"val").is_some_and(|level| level.parse::<u8>().is_ok_and(|level| level < 3)),
        b"tab" | b"br" | b"cr" if skipping == 0 => block.text.push(' '),
        _ => {}
      },
      Ok(Event::Text(text)) if in_text => block.text.push_str(&text_of(&text)),
      Ok(Event::End(element)) => match element.local_name().as_ref() {
        b"t" => in_text = false,
        b"del" | b"instrText" | b"footnoteReference" | b"endnoteReference" => skipping = skipping.saturating_sub(1),
        b"p" => push(&mut blocks, std::mem::take(&mut block)),
        _ => {}
      },
      Ok(Event::Eof) => break,
      Err(_) => return Err(DocumentError::Unreadable),
      _ => {}
    }
  }
  finish(blocks)
}

/// A path inside the book, from one relative to `base`'s folder.
fn resolve(base: &str, href: &str) -> String {
  let href = href.split('#').next().unwrap_or_default();
  let href = percent_decode(href);
  let mut parts: Vec<&str> = base.rsplit_once('/').map_or_else(Vec::new, |(folder, _)| folder.split('/').collect());
  for piece in href.split('/') {
    match piece {
      "" | "." => {}
      ".." => {
        parts.pop();
      }
      _ => parts.push(piece),
    }
  }
  parts.join("/")
}

fn percent_decode(text: &str) -> String {
  let bytes = text.as_bytes();
  let mut out = Vec::with_capacity(bytes.len());
  let mut index = 0;
  while index < bytes.len() {
    if bytes[index] == b'%'
      && let Some(value) = text.get(index + 1..index + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok())
    {
      out.push(value);
      index += 3;
      continue;
    }
    out.push(bytes[index]);
    index += 1;
  }
  String::from_utf8_lossy(&out).into_owned()
}

/// The book's reading order: the package file's spine, as paths in the archive.
fn spine(archive: &mut Archive) -> Result<Vec<String>, DocumentError> {
  let container = part(archive, "META-INF/container.xml")?;
  let mut reader = Reader::from_str(&container);
  let mut package = None;
  loop {
    match reader.read_event() {
      Ok(Event::Start(element)) | Ok(Event::Empty(element)) if element.local_name().as_ref() == b"rootfile" => {
        package = attribute(&element, b"full-path");
        break;
      }
      Ok(Event::Eof) | Err(_) => break,
      _ => {}
    }
  }
  let package = package.ok_or(DocumentError::Unreadable)?;
  let opf = part(archive, &package)?;
  let mut reader = Reader::from_str(&opf);
  let mut items: HashMap<String, String> = HashMap::new();
  let mut order = Vec::new();
  loop {
    match reader.read_event() {
      Ok(Event::Start(element)) | Ok(Event::Empty(element)) => match element.local_name().as_ref() {
        b"item" => {
          if let (Some(id), Some(href)) = (attribute(&element, b"id"), attribute(&element, b"href")) {
            items.insert(id, href);
          }
        }
        b"itemref" => {
          // Pages marked as not part of the reading order, such as a cover, are skipped.
          if attribute(&element, b"linear").as_deref() != Some("no")
            && let Some(id) = attribute(&element, b"idref")
          {
            order.push(id);
          }
        }
        _ => {}
      },
      Ok(Event::Eof) => break,
      Err(_) => return Err(DocumentError::Unreadable),
      _ => {}
    }
  }
  Ok(order.iter().filter_map(|id| items.get(id)).map(|href| resolve(&package, href)).collect())
}

/// Elements whose text is a paragraph of its own.
const BLOCKS: [&[u8]; 13] =
  [b"p", b"div", b"li", b"blockquote", b"h1", b"h2", b"h3", b"h4", b"h5", b"h6", b"dd", b"dt", b"td"];
/// Elements whose text is never read aloud.
const HIDDEN: [&[u8]; 5] = [b"script", b"style", b"head", b"aside", b"rt"];

fn read_page(page: &str, blocks: &mut Vec<Block>) {
  let mut reader = Reader::from_str(page);
  let mut block = Block::default();
  let mut hidden = 0usize;
  loop {
    match reader.read_event() {
      Ok(Event::Start(element)) => {
        let name = element.local_name();
        let name = name.as_ref().to_ascii_lowercase();
        if HIDDEN.contains(&name.as_slice()) {
          hidden += 1;
        } else if BLOCKS.contains(&name.as_slice()) {
          push(blocks, std::mem::take(&mut block));
          block.heading = matches!(name.as_slice(), b"h1" | b"h2" | b"h3");
        }
      }
      Ok(Event::Empty(element)) if element.local_name().as_ref().eq_ignore_ascii_case(b"br") => block.text.push(' '),
      Ok(Event::Text(text)) if hidden == 0 => block.text.push_str(&text_of(&text)),
      Ok(Event::CData(text)) if hidden == 0 => block.text.push_str(&String::from_utf8_lossy(&text)),
      Ok(Event::End(element)) => {
        let name = element.local_name();
        let name = name.as_ref().to_ascii_lowercase();
        if HIDDEN.contains(&name.as_slice()) {
          hidden = hidden.saturating_sub(1);
        } else if BLOCKS.contains(&name.as_slice()) {
          push(blocks, std::mem::take(&mut block));
        }
      }
      // A page that is not well-formed keeps what was read up to the fault.
      Ok(Event::Eof) | Err(_) => break,
      _ => {}
    }
  }
  push(blocks, block);
}

fn read_epub(archive: &mut Archive) -> Result<Document, DocumentError> {
  let mut blocks = Vec::new();
  for path in spine(archive)? {
    if let Ok(page) = part(archive, &path) {
      read_page(&page, &mut blocks);
    }
  }
  finish(blocks)
}

/// Reads a DOCX or EPUB file, chosen by its name.
pub fn read(name: &str, data: Vec<u8>) -> Result<Document, DocumentError> {
  if data.len() > MAX_BYTES {
    return Err(DocumentError::TooLarge);
  }
  let extension = name.rsplit('.').next().unwrap_or_default().to_lowercase();
  let mut archive = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| DocumentError::Unreadable)?;
  match extension.as_str() {
    "docx" => read_docx(&mut archive),
    "epub" => read_epub(&mut archive),
    _ => Err(DocumentError::Unreadable),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::Write;

  fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    let mut writer = zip::ZipWriter::new(&mut data);
    for (name, text) in files {
      writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
      writer.write_all(text.as_bytes()).unwrap();
    }
    writer.finish().unwrap();
    data.into_inner()
  }

  #[test]
  fn reads_a_docx_with_headings() {
    let document = r#"<w:document xmlns:w="w"><w:body>
      <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Chapter One</w:t></w:r></w:p>
      <w:p><w:r><w:t xml:space="preserve">It was </w:t></w:r><w:r><w:t>a dark night.</w:t></w:r><w:r><w:footnoteReference w:id="1"/></w:r></w:p>
      <w:p><w:r><w:del><w:t>gone</w:t></w:del><w:t>Rain &amp; wind.</w:t></w:r></w:p>
      <w:p><w:pPr><w:pStyle w:val="Kapitel"/></w:pPr><w:r><w:t>Chapter Two</w:t></w:r></w:p>
      <w:p><w:r><w:t>Morning came.</w:t></w:r></w:p>
    </w:body></w:document>"#;
    let styles = r#"<w:styles xmlns:w="w"><w:style w:styleId="Kapitel"><w:name w:val="heading 1"/></w:style></w:styles>"#;
    let data = archive(&[("word/document.xml", document), ("word/styles.xml", styles)]);
    let read = read("Book.DOCX", data).unwrap();
    assert_eq!(read.headings, ["Chapter One", "Chapter Two"]);
    assert_eq!(read.script, "Chapter One\n\nIt was a dark night.\n\nRain & wind.\n\nChapter Two\n\nMorning came.");
  }

  #[test]
  fn reads_an_epub_in_spine_order() {
    let container = r#"<container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#;
    let opf = r#"<package><manifest>
      <item id="cover" href="cover.xhtml"/><item id="c1" href="text/one.xhtml"/><item id="c2" href="text/two%20b.xhtml"/>
    </manifest><spine><itemref idref="cover" linear="no"/><itemref idref="c2"/><itemref idref="c1"/></spine></package>"#;
    let one = r#"<html><head><title>x</title><style>p{}</style></head><body><h1>Chapter One</h1><p>First&nbsp;line.</p><p>Second <i>line</i>.</p></body></html>"#;
    let two = r#"<html><body><h2>Prologue</h2><div><p>Before it all.</p></div></body></html>"#;
    let data = archive(&[
      ("META-INF/container.xml", container),
      ("OEBPS/content.opf", opf),
      ("OEBPS/cover.xhtml", "<html><body><p>Cover</p></body></html>"),
      ("OEBPS/text/one.xhtml", one),
      ("OEBPS/text/two b.xhtml", two),
    ]);
    let read = read("book.epub", data).unwrap();
    assert_eq!(read.headings, ["Prologue", "Chapter One"]);
    assert_eq!(read.script, "Prologue\n\nBefore it all.\n\nChapter One\n\nFirst line.\n\nSecond line.");
  }

  #[test]
  fn refuses_what_it_cannot_read() {
    assert_eq!(read("a.epub", b"not a zip".to_vec()), Err(DocumentError::Unreadable));
    assert_eq!(read("a.docx", archive(&[("word/document.xml", "<w:document/>")])), Err(DocumentError::Empty));
    assert_eq!(read("a.pdf", archive(&[("x", "y")])), Err(DocumentError::Unreadable));
  }
}
