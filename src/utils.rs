use std::{
  ops::Deref,
  path::{Path, PathBuf},
  sync::OnceLock,
};

use path_absolutize::Absolutize;

use crate::{
  constants::RAW_END_BLOCK_BYTES,
  error::TemplateError,
  tmpl::node::{EndBlock, EndBlockType},
  types::{Byte, CodeRange, CodeRegion, GenResult},
  value::{RofValue, Value},
};

pub fn is_identifier_beginning(byte: Byte) -> bool {
  byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

pub fn is_identifier(byte: Byte) -> bool {
  byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

#[inline]
pub fn byte_to_number(byte: Byte) -> u8 {
  match byte {
    b'0'..=b'9' => byte - 48,
    b'a'..=b'f' => byte - 87, // - 97 + 10
    b'A'..=b'F' => byte - 55, // - 65 + 10
    _ => unreachable!("unexpected byte to number"),
  }
}

pub fn digits_to_number(digits: &[Byte], radix: u32) -> (f64, i32) {
  let mut value: f64 = 0.0;
  let mut exp: i32 = 0;
  let radix = radix as f64;
  for &digit_byte in digits.iter().rev() {
    if digit_byte != b'_' {
      value += (byte_to_number(digit_byte) as f64) * f64::powi(radix, exp);
      exp += 1;
    }
  }
  (value, exp)
}

pub fn find_bytes_pos_in(target: &[u8], search: &[u8]) -> Option<usize> {
  if search.is_empty() {
    return Some(0);
  }
  memchr::memmem::find(target, search)
}

pub fn detect_if_endblock(
  code: &[u8],
  get_error_pos: impl Fn() -> CodeRange,
) -> GenResult<Option<EndBlock>> {
  let mut iter = code.iter();
  while let Some(byte) = iter.next() {
    if byte.is_ascii_whitespace() {
      continue;
    }
    if *byte == b'/' {
      if let Some(byte) = iter.next() {
        let end_block = if byte == &b'i' && matches!(iter.next(), Some(&b'f')) {
          EndBlockType::If
        } else if byte == &b'f'
          && matches!(iter.next(), Some(&b'o'))
          && matches!(iter.next(), Some(&b'r'))
        {
          EndBlockType::For
        } else {
          return Err(
            TemplateError::UnkownEndBlock(
              std::str::from_utf8(code).unwrap().to_string(),
              get_error_pos(),
            )
            .into(),
          );
        };
        for next_byte in iter.by_ref() {
          if !next_byte.is_ascii_whitespace() {
            return Err(
              TemplateError::UnkownEndBlock(
                std::str::from_utf8(code).unwrap().to_string(),
                get_error_pos(),
              )
              .into(),
            );
          }
        }
        return Ok(Some(end_block.into()));
      } else {
        break;
      }
    } else {
      return Ok(None);
    }
  }
  Err(
    TemplateError::UnkownEndBlock(
      std::str::from_utf8(code).unwrap().to_string(),
      get_error_pos(),
    )
    .into(),
  )
}

pub fn get_absolute_path<T: Into<PathBuf>>(tmpl_file: T, base_dir: &Path) -> PathBuf {
  let tmpl_file = tmpl_file.into();
  if !tmpl_file.is_absolute() {
    base_dir
      .join(tmpl_file)
      .absolutize()
      .expect("")
      .to_path_buf()
  } else {
    tmpl_file
  }
}

/// Resolve `.` / `..` and as many existing symlink prefixes as possible so
/// macOS `/var` vs `/private/var` compares equal even when the leaf is missing.
fn normalize_path(path: &Path) -> Option<PathBuf> {
  let abs = path.absolutize().ok()?.into_owned();
  let mut prefix = abs.as_path();
  let mut rest = Vec::new();
  loop {
    if let Ok(canon) = prefix.canonicalize() {
      let mut out = canon;
      for part in rest.into_iter().rev() {
        out.push(part);
      }
      return Some(out);
    }
    match prefix.file_name() {
      Some(name) => {
        rest.push(name.to_os_string());
        prefix = prefix.parent()?;
      }
      None => return Some(abs),
    }
  }
}

/// True when `path` stays inside `root` after `..` / symlink resolution.
pub fn path_is_under_root(path: &Path, root: &Path) -> bool {
  match (normalize_path(path), normalize_path(root)) {
    (Some(path), Some(root)) if !root.as_os_str().is_empty() => path.starts_with(&root),
    _ => false,
  }
}

pub fn get_work_dir() -> PathBuf {
  static CWD: OnceLock<PathBuf> = OnceLock::new();
  CWD
    .get_or_init(|| {
      Path::new(".")
        .absolutize()
        .expect(
          "Rof get current work directory failed, you should set an absolute root directory for it.",
        )
        .to_path_buf()
    })
    .clone()
}

fn parse_hex_number(hex: &str, neg: bool) -> RofValue {
  if hex.is_empty() || hex.len() > 256 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
    return <f64>::NAN.into();
  }
  if let Ok(n) = i64::from_str_radix(hex, 16) {
    if neg {
      return n
        .checked_neg()
        .map(RofValue::from)
        .unwrap_or_else(|| (-(n as f64)).into());
    }
    return n.into();
  }
  let mut acc = 0.0f64;
  for b in hex.bytes() {
    let d = match b {
      b'0'..=b'9' => (b - b'0') as f64,
      b'a'..=b'f' => (b - b'a' + 10) as f64,
      b'A'..=b'F' => (b - b'A' + 10) as f64,
      _ => return <f64>::NAN.into(),
    };
    acc = acc.mul_add(16.0, d);
  }
  if neg {
    (-acc).into()
  } else {
    acc.into()
  }
}

pub fn str_to_number_value(cur_str: &str) -> RofValue {
  let s = cur_str.trim();
  if s.is_empty() {
    return 0.into();
  }
  if s == "Infinity" || s == "+Infinity" {
    return f64::INFINITY.into();
  }
  if s == "-Infinity" {
    return (-f64::INFINITY).into();
  }
  let (neg, rest) = if let Some(rest) = s.strip_prefix('+') {
    (false, rest)
  } else if let Some(rest) = s.strip_prefix('-') {
    (true, rest)
  } else {
    (false, s)
  };
  if let Some(hex) = rest
    .strip_prefix("0x")
    .or_else(|| rest.strip_prefix("0X"))
  {
    return parse_hex_number(hex, neg);
  }
  if let Ok(num) = s.parse::<f64>() {
    if num.is_finite() && num % 1.0 == 0.0 && !s.contains('.') {
      (num as i64).into()
    } else {
      num.into()
    }
  } else {
    <f64>::NAN.into()
  }
}

pub fn fix_array_index(index: &RofValue, total: usize) -> usize {
  let total = total as i64;
  let mut cur_index = if let &Value::Int(index) = index.borrow().deref() {
    index
  } else if let &Value::Float(index) = index.borrow().deref() {
    if index.is_nan() {
      0
    } else {
      index as i64
    }
  } else {
    0
  };
  if cur_index < 0 {
    cur_index += total;
  }
  if cur_index < 0 {
    0
  } else if cur_index > total {
    total as usize
  } else {
    cur_index as usize
  }
}

pub fn get_code_line_col(code: &[Byte], start: usize) -> CodeRegion {
  let mut line_no = 1;
  let mut col_no = 1;
  let mut is_r = false;
  for &byte in &code[..start] {
    if byte == b'\r' {
      is_r = true;
      line_no += 1;
      col_no = 1;
    } else if byte == b'\n' {
      if is_r {
        is_r = false;
      } else {
        line_no += 1;
        col_no = 1;
      }
    } else {
      col_no += 1;
    }
  }
  CodeRegion(line_no, col_no)
}

pub fn is_equal_bytes(a: &[Byte], b: &[Byte]) -> bool {
  a.len() == b.len() && a.iter().enumerate().all(|(index, byte)| *byte == b[index])
}

pub fn is_equal_bytes_trimed(bytes: &[Byte], detected: &[Byte]) -> bool {
  let mut cur_bytes = bytes;
  for (index, byte) in bytes.iter().enumerate() {
    if !byte.is_ascii_whitespace() {
      if index != 0 {
        cur_bytes = &bytes[index..];
      }
      break;
    }
  }
  let min_len = detected.len();
  let cur_len = cur_bytes.len();
  (cur_len == min_len && is_equal_bytes(cur_bytes, detected))
    || (cur_len > min_len
      && is_equal_bytes(&cur_bytes[..min_len], detected)
      && cur_bytes[min_len..]
        .iter()
        .all(|byte| byte.is_ascii_whitespace()))
}

pub(crate) fn find_end_raw_block(
  bytes: &[Byte],
  ld: &[Byte],
  rd: &[Byte],
) -> Option<(usize, usize)> {
  let mut start_idx = 0;
  let mut left_code = bytes;
  let count = RAW_END_BLOCK_BYTES.len();
  let rd_last = rd.last().unwrap();
  let ld_first = ld.first().unwrap();
  while let Some(index) = find_bytes_pos_in(left_code, RAW_END_BLOCK_BYTES) {
    let left_side = &left_code[..index];
    let right_side = &left_code[index + count..];
    if let Some(rd_end_idx) = right_side.iter().position(|byte| byte == rd_last) {
      if is_equal_bytes_trimed(&right_side[..rd_end_idx + 1], rd) {
        if let Some(ld_idx) = left_side.iter().rev().position(|byte| byte == ld_first) {
          let ld_start_idx = left_side.len() - ld_idx - 1;
          if is_equal_bytes_trimed(&left_side[ld_start_idx..], ld) {
            let cur_idx = start_idx + index;
            return Some((cur_idx - ld_idx - 1, cur_idx + count + rd_end_idx + 1));
          }
        }
      }
    }
    start_idx += index + count;
    left_code = right_side;
  }
  None
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::value::RofValue;

  #[test]
  fn number_helpers_and_index() {
    assert!(is_identifier_beginning(b'_'));
    assert!(is_identifier(b'9'));
    assert_eq!(byte_to_number(b'a'), 10);
    assert_eq!(byte_to_number(b'A'), 10);
    assert_eq!(digits_to_number(b"1_f", 16).0, 31.0);
    assert_eq!(find_bytes_pos_in(b"abc", b""), Some(0));
    assert_eq!(str_to_number_value("").to_string(), "0");
    assert!(str_to_number_value("Infinity").as_f64().unwrap().is_infinite());
    assert!(str_to_number_value("-Infinity").as_f64().unwrap().is_infinite());
    assert_eq!(str_to_number_value("12").to_string(), "12");
    assert_eq!(str_to_number_value("  12 ").to_string(), "12");
    assert_eq!(str_to_number_value("0x10").to_string(), "16");
    assert_eq!(str_to_number_value("  -0x10  ").to_string(), "-16");
    assert_eq!(str_to_number_value("   ").to_string(), "0");
    assert!(str_to_number_value("0b11").as_f64().unwrap().is_nan());
    assert_eq!(str_to_number_value("1.5").to_string(), "1.5");
    assert!(str_to_number_value("nope").as_f64().unwrap().is_nan());
    assert_eq!(fix_array_index(&RofValue::from(1i64), 4), 1);
    assert_eq!(fix_array_index(&RofValue::from(-1i64), 4), 3);
    assert_eq!(fix_array_index(&RofValue::from(-10i64), 4), 0);
    assert_eq!(fix_array_index(&RofValue::from(99i64), 4), 4);
    assert_eq!(fix_array_index(&RofValue::from(<f64>::NAN), 4), 0);
    assert_eq!(fix_array_index(&RofValue::from(1.9), 4), 1);
    assert_eq!(fix_array_index(&RofValue::from("x"), 4), 0);
    let region = get_code_line_col(b"a\r\nb\nc", 6);
    assert_eq!(format!("{:?}", region), "[line:3,col:2]");
    assert!(is_equal_bytes(b"ab", b"ab"));
    assert!(is_equal_bytes_trimed(b"  raw  ", b"raw"));
    assert!(!is_equal_bytes_trimed(b"rawx", b"raw"));
    let abs = get_absolute_path("/tmp/x", Path::new("/"));
    assert!(abs.is_absolute());
    assert!(path_is_under_root(
      Path::new("/tmp/views/a.rof"),
      Path::new("/tmp/views")
    ));
    assert!(!path_is_under_root(
      Path::new("/tmp/secret.rof"),
      Path::new("/tmp/views")
    ));
    assert!(!path_is_under_root(
      Path::new("/tmp/views-other/a.rof"),
      Path::new("/tmp/views")
    ));
    let _ = get_work_dir();
    let _ = find_end_raw_block(b"xx{% /raw %}yy", b"{%", b"%}");
    let _ = find_end_raw_block(b"{%raw%}keep{% /raw %}", b"{%", b"%}");
    let _ = find_end_raw_block(b"a /raw %} no-ld", b"{%", b"%}");
    let _ = find_end_raw_block(b"{ /raw %}", b"{%", b"%}");
    let _ = find_end_raw_block(b"notld /raw %}", b"{%", b"%}");
    let _ = find_end_raw_block(b"{% /raw %}keep{% /raw %}", b"{%", b"%}");
    let _ = find_end_raw_block(b"xx /raw %}yy{% /raw %}", b"{%", b"%}");
    let _ = find_end_raw_block(b"{% endraw %}no{% /raw %}", b"{%", b"%}");
  }

  #[test]
  #[should_panic(expected = "unexpected byte to number")]
  fn byte_to_number_rejects_letter() {
    let _ = byte_to_number(b'z');
  }
}
