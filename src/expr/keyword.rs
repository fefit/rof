use lazy_static::lazy_static;

use crate::types::Byte;

lazy_static! {
  pub static ref JS_KEYWORDS: Vec<Vec<Byte>> =
    b"if|else|for|in|switch|case|default|do|while|try|catch|finally|throw|var|let|const|delete|void|typeof|instanceof|new|function|return|throws|package|import|export|class|abstract|interface|implements|extends|public|private|protected|super|static|enum|byte|char|short|int|long|double|float|native|goto|synchronized|transient|volatile"
      .split(|&bt| bt == b'|')
      .map(|v| v.to_vec())
      .collect();
}

// match a js keyword
pub fn match_js_keyword(bytes: &[Byte]) -> Option<&'static Vec<Byte>> {
  let bytes_len = bytes.len();
  for kw in JS_KEYWORDS.iter() {
    if bytes_len == kw.len() && bytes == kw {
      return Some(kw);
    }
  }
  None
}
