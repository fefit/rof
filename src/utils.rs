use std::cmp::Ordering;

use crate::types::Byte;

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

