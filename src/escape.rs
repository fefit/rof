use std::io::{self, Write};

/// Output escaping applied when printing `{% expr %}` (not static text).
///
/// Engine-wide default is [`AutoEscape::None`]: not every template is HTML.
/// Set [`crate::RofOptions::auto_escape`] or per-template [`TemplateOptions`]
/// to enable HTML escaping.
///
/// ```
/// use rof::{escape::{AutoEscape, TemplateOptions}, rof_ctx, Rof};
///
/// let mut rof = Rof::new(Default::default());
/// rof.add_template_with(
///   "t",
///   "{%$.x%}",
///   TemplateOptions::new().auto_escape(AutoEscape::Html),
/// )?;
/// let mut buf = Vec::new();
/// rof.render("t", rof_ctx!({ x: "<em>" }), &mut buf)?;
/// assert_eq!(std::str::from_utf8(&buf)?, "&lt;em&gt;");
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum AutoEscape {
  #[default]
  None,
  Html,
}

/// Options applied when registering or compiling one template.
///
/// `None` on a field means inherit the engine default.
///
/// ```
/// use rof::{escape::{AutoEscape, TemplateOptions}, rof_ctx, Rof};
///
/// let mut rof = Rof::html();
/// rof.add_template_with(
///   "mail.txt",
///   "Hello {%$.user%}",
///   TemplateOptions::new().auto_escape(AutoEscape::None),
/// )?;
/// let mut buf = Vec::new();
/// rof.render("mail.txt", rof_ctx!({ user: "<Ada>" }), &mut buf)?;
/// assert_eq!(std::str::from_utf8(&buf)?, "Hello <Ada>");
/// # Ok::<(), anyhow::Error>(())
/// ```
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

fn find_special(bytes: &[u8]) -> Option<usize> {
  if bytes.len() < 64 {
    return bytes
      .iter()
      .position(|b| matches!(b, b'&' | b'<' | b'>' | b'"' | b'\''));
  }
  let amp = memchr::memchr3(b'&', b'<', b'>', bytes);
  let quote = memchr::memchr2(b'"', b'\'', bytes);
  match (amp, quote) {
    (Some(a), Some(b)) => Some(a.min(b)),
    (Some(a), None) | (None, Some(a)) => Some(a),
    (None, None) => None,
  }
}

fn escaped_for(b: u8) -> &'static [u8] {
  match b {
    b'&' => b"&amp;",
    b'<' => b"&lt;",
    b'>' => b"&gt;",
    b'"' => b"&quot;",
    _ => b"&#39;",
  }
}

fn escape_into(bytes: &[u8], buf: &mut [u8]) -> Option<usize> {
  let mut n = 0usize;
  let mut rest = bytes;
  while !rest.is_empty() {
    match find_special(rest) {
      None => {
        if n + rest.len() > buf.len() {
          return None;
        }
        buf[n..n + rest.len()].copy_from_slice(rest);
        return Some(n + rest.len());
      }
      Some(i) => {
        let escaped = escaped_for(rest[i]);
        if n + i + escaped.len() > buf.len() {
          return None;
        }
        buf[n..n + i].copy_from_slice(&rest[..i]);
        n += i;
        buf[n..n + escaped.len()].copy_from_slice(escaped);
        n += escaped.len();
        rest = &rest[i + 1..];
      }
    }
  }
  Some(n)
}

pub fn write_html_escaped<W: Write + ?Sized>(writer: &mut W, bytes: &[u8]) -> io::Result<()> {
  if bytes.is_empty() {
    return Ok(());
  }
  if find_special(bytes).is_none() {
    return writer.write_all(bytes);
  }
  if bytes.len() <= 96 {
    let mut buf = [0u8; 384];
    if let Some(n) = escape_into(bytes, &mut buf) {
      return writer.write_all(&buf[..n]);
    }
  }
  let mut rest = bytes;
  while !rest.is_empty() {
    match find_special(rest) {
      None => return writer.write_all(rest),
      Some(i) => {
        if i > 0 {
          writer.write_all(&rest[..i])?;
        }
        writer.write_all(escaped_for(rest[i]))?;
        rest = &rest[i + 1..];
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::{self, Write};

  struct FlushSink(Vec<u8>);
  impl Write for FlushSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
      self.0.extend_from_slice(buf);
      Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
      Ok(())
    }
  }

  #[test]
  fn html_escape_memchr_stack_and_stream() {
    let mut out = Vec::new();
    write_html_escaped(&mut out, b"").unwrap();
    write_html_escaped(&mut out, b"plain-text-no-specials").unwrap();

    let clean = vec![b'a'; 80];
    write_html_escaped(&mut out, &clean).unwrap();

    let mut amp_only = vec![b'x'; 70];
    amp_only[60] = b'&';
    write_html_escaped(&mut out, &amp_only).unwrap();

    let mut quote_only = vec![b'x'; 70];
    quote_only[60] = b'"';
    write_html_escaped(&mut out, &quote_only).unwrap();

    let mut both = vec![b'x'; 70];
    both[10] = b'<';
    both[50] = b'\'';
    write_html_escaped(&mut out, &both).unwrap();

    let stacked = vec![b'&'; 90];
    write_html_escaped(&mut out, &stacked).unwrap();

    let streamed = vec![b'<'; 120];
    write_html_escaped(&mut out, &streamed).unwrap();

    let mixed_tail = {
      let mut v = vec![b'z'; 80];
      v.extend_from_slice(br#"&<>"'x"#);
      v.extend_from_slice(&[b'y'; 40]);
      v
    };
    write_html_escaped(&mut out, &mixed_tail).unwrap();

    let mut sink = FlushSink(Vec::new());
    {
      let mut esc = HtmlEscapeWriter { inner: &mut sink };
      esc.write_all(b"a&b").unwrap();
      esc.flush().unwrap();
    }
    assert!(std::str::from_utf8(&sink.0).unwrap().contains("&amp;"));
    assert!(!out.is_empty());

    let mut overflow = vec![b'&'; 76];
    overflow.extend_from_slice(&[b'a'; 20]);
    write_html_escaped(&mut out, &overflow).unwrap();
  }
}
