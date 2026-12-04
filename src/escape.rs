use std::io::{self, Write};

/// Output escaping applied when printing `{% expr %}` (not static text).
///
/// Engine-wide default is [`AutoEscape::None`]: not every template is HTML.
/// Set [`crate::RofOptions::auto_escape`] or per-template [`TemplateOptions`]
/// to enable HTML escaping.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum AutoEscape {
  #[default]
  None,
  Html,
}

/// Options applied when registering or compiling one template.
///
/// `None` on a field means inherit the engine default.
#[derive(Clone, Debug, Default)]
pub struct TemplateOptions {
  pub auto_escape: Option<AutoEscape>,
}

impl TemplateOptions {
  pub fn new() -> Self {
    Self::default()
  }
  pub fn auto_escape(mut self, mode: AutoEscape) -> Self {
    self.auto_escape = Some(mode);
    self
  }
}

/// Writer adapter so HTML escape shares the same `write_raw` path as unescaped output.
pub(crate) struct HtmlEscapeWriter<'a, W: Write + ?Sized> {
  pub inner: &'a mut W,
}

impl<W: Write + ?Sized> Write for HtmlEscapeWriter<'_, W> {
  fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
    write_html_escaped(self.inner, buf)?;
    Ok(buf.len())
  }
  fn flush(&mut self) -> io::Result<()> {
    self.inner.flush()
  }
}

pub fn write_html_escaped<W: Write + ?Sized>(writer: &mut W, bytes: &[u8]) -> io::Result<()> {
  let mut rest = bytes;
  while !rest.is_empty() {
    let amp = memchr::memchr3(b'&', b'<', b'>', rest);
    let quote = memchr::memchr2(b'"', b'\'', rest);
    let i = match (amp, quote) {
      (Some(a), Some(b)) => a.min(b),
      (Some(a), None) | (None, Some(a)) => a,
      (None, None) => return writer.write_all(rest),
    };
    if i > 0 {
      writer.write_all(&rest[..i])?;
    }
    let escaped: &[u8] = match rest[i] {
      b'&' => b"&amp;",
      b'<' => b"&lt;",
      b'>' => b"&gt;",
      b'"' => b"&quot;",
      _ => b"&#39;",
    };
    writer.write_all(escaped)?;
    rest = &rest[i + 1..];
  }
  Ok(())
}
