use std::{
  borrow::Cow,
  collections::HashMap,
  fmt::Debug,
  ops::{Add, Range},
  sync::{Arc, Mutex},
};

use anyhow::Result as AnyhowResult;
use chrono::{DateTime, Local};
pub type Byte = u8;
pub type ByteList = Vec<Byte>;
pub type RefByteList<'a> = &'a [Byte];
pub type CowByteList<'a> = Cow<'a, [Byte]>;
pub type Vec2Indexs = (usize, usize);
pub type GenResult<T> = AnyhowResult<T>;
pub type CodeRange = (usize, usize);
pub type SyncMut<T> = Arc<Mutex<T>>;
pub type SyncNamedTmpl = SyncMut<HashMap<String, ByteList>>;
pub type LocalDateTime = DateTime<Local>;

pub fn into_range(code_range: &CodeRange) -> Range<usize> {
  code_range.0..code_range.1
}
#[derive(Clone)]
pub struct CodeRegion(pub usize, pub usize);

impl Add for CodeRegion {
  type Output = Self;
  fn add(self, rhs: Self) -> Self::Output {
    CodeRegion(self.0 + rhs.0, self.1 + rhs.1)
  }
}

impl Debug for CodeRegion {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "[line:{},col:{}]", self.0, self.1)
  }
}

impl From<&CodeRange> for CodeRegion {
  fn from(range: &CodeRange) -> Self {
    CodeRegion(range.0, range.1)
  }
}
