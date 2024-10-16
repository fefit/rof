use std::{
  ops::Deref,
  path::{Path, PathBuf},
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
  let first_byte = &search[0];
  let next_search_bytes = &search[1..];
  let next_search_len = next_search_bytes.len();
  if next_search_len == 0 {
    for (index, byte) in target.iter().enumerate() {
      if byte == first_byte {
        return Some(index);
      }
    }
  } else {
    let total = target.len();
    for (index, byte) in target.iter().enumerate() {
      if byte == first_byte {
        let next_index = index + 1;
        let end_index = next_index + next_search_len;
        if end_index <= total && next_search_bytes == &target[next_index..end_index] {
          return Some(index);
        }
      }
    }
  }
  None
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

pub fn get_work_dir() -> PathBuf {
  Path::new(".")
    .absolutize()
    .expect(
      "Rof get current work directory failed, you should set an absolute root directory for it.",
    )
    .to_path_buf()
}

pub fn str_to_number_value(cur_str: &str) -> RofValue {
  if cur_str.is_empty() {
    0.into()
  } else if cur_str == "Infinity" {
    f64::INFINITY.into()
  } else if cur_str == "-Infinity" {
    (-f64::INFINITY).into()
  } else if let Ok(num) = cur_str.parse::<f64>() {
    if num % 1.0 == 0.0 && !cur_str.contains('.') {
      (num as i64).into()
    } else {
      num.into()
    }
  } else {
    f64::NAN.into()
  }
}

pub fn fix_array_index(index: &RofValue, total: usize) -> usize {
  let total = total as i64;
  let index = index.inner_value.lock().unwrap();
  let mut cur_index = if let &Value::Int(index) = index.deref() {
    index
  } else if let &Value::Float(index) = index.deref() {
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
