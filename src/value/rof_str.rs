use serde::Serialize;
use std::{
  borrow::Borrow,
  cell::RefCell,
  cmp::Ordering,
  collections::HashMap,
  fmt::{self, Display},
  hash::{Hash, Hasher},
  ops::Deref,
  sync::{Arc, OnceLock},
};

const SHORT_INTERN_MAX: usize = 32;
const SHORT_INTERN_LIMIT: usize = 4096;

thread_local! {
  static SHORT_STRINGS: RefCell<HashMap<Box<str>, Arc<str>>> =
    RefCell::new(HashMap::new());
  static STATIC_KEYS: RefCell<HashMap<usize, Arc<str>>> =
    RefCell::new(HashMap::new());
}

/// Shared immutable string used by template values and object keys.
///
/// Clone only bumps an `Arc`. Short strings and the empty string are interned
/// so repeated property names and literals do not allocate new buffers.
#[derive(Clone, Debug)]
pub struct RofStr(Arc<str>);

impl RofStr {
  pub fn empty() -> Self {
    static EMPTY: OnceLock<Arc<str>> = OnceLock::new();
    RofStr(EMPTY.get_or_init(|| Arc::from("")).clone())
  }

  pub fn as_str(&self) -> &str {
    &self.0
  }

  /// Intern a `'static` key (serde struct fields) by pointer identity so
  /// repeated `serialize_field("name", …)` does not hash the bytes.
  pub fn from_static(s: &'static str) -> Self {
    if s.is_empty() {
      return RofStr::empty();
    }
    STATIC_KEYS.with(|cache| {
      let mut cache = cache.borrow_mut();
      let key = s.as_ptr() as usize;
      if let Some(existing) = cache.get(&key) {
        return RofStr(existing.clone());
      }
      let arc: Arc<str> = Arc::from(s);
      cache.insert(key, arc.clone());
      RofStr(arc)
    })
  }

  pub fn as_arc(&self) -> &Arc<str> {
    &self.0
  }

  /// Bind a runtime string without intern lookup. Keys still use `from` /
  /// `from_static`; unique serde values should not grow the intern table.
  pub fn from_uninterned(s: &str) -> Self {
    if s.is_empty() {
      return RofStr::empty();
    }
    RofStr(Arc::from(s))
  }

  pub fn concat(&self, other: &str) -> Self {
    if other.is_empty() {
      return self.clone();
    }
    if self.0.is_empty() {
      return RofStr::from(other);
    }
    let mut buf = String::with_capacity(self.0.len() + other.len());
    buf.push_str(&self.0);
    buf.push_str(other);
    RofStr::from(buf)
  }
}

fn intern_short(s: &str) -> RofStr {
  SHORT_STRINGS.with(|cache| {
    let mut cache = cache.borrow_mut();
    if let Some(existing) = cache.get(s) {
      return RofStr(existing.clone());
    }
    let arc: Arc<str> = Arc::from(s);
    if cache.len() < SHORT_INTERN_LIMIT {
      cache.insert(Box::from(s), arc.clone());
    }
    RofStr(arc)
  })
}

impl Default for RofStr {
  fn default() -> Self {
    RofStr::empty()
  }
}

impl Deref for RofStr {
  type Target = str;
  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

impl AsRef<str> for RofStr {
  fn as_ref(&self) -> &str {
    &self.0
  }
}

impl Borrow<str> for RofStr {
  fn borrow(&self) -> &str {
    &self.0
  }
}

impl From<&str> for RofStr {
  fn from(value: &str) -> Self {
    if value.is_empty() {
      return RofStr::empty();
    }
    if value.len() <= SHORT_INTERN_MAX {
      intern_short(value)
    } else {
      RofStr(Arc::from(value))
    }
  }
}

impl From<String> for RofStr {
  fn from(value: String) -> Self {
    if value.is_empty() {
      return RofStr::empty();
    }
    if value.len() <= SHORT_INTERN_MAX {
      intern_owned(value)
    } else {
      RofStr(Arc::from(value))
    }
  }
}

fn intern_owned(s: String) -> RofStr {
  SHORT_STRINGS.with(|cache| {
    let mut cache = cache.borrow_mut();
    if let Some(existing) = cache.get(s.as_str()) {
      return RofStr(existing.clone());
    }
    let arc: Arc<str> = Arc::from(s.as_str());
    if cache.len() < SHORT_INTERN_LIMIT {
      cache.insert(s.into_boxed_str(), arc.clone());
    }
    RofStr(arc)
  })
}

impl From<&String> for RofStr {
  fn from(value: &String) -> Self {
    RofStr::from(value.as_str())
  }
}

impl From<&RofStr> for RofStr {
  fn from(value: &RofStr) -> Self {
    value.clone()
  }
}

impl From<Arc<str>> for RofStr {
  fn from(value: Arc<str>) -> Self {
    if value.is_empty() {
      return RofStr::empty();
    }
    if value.len() <= SHORT_INTERN_MAX {
      intern_short(&value)
    } else {
      RofStr(value)
    }
  }
}

impl From<RofStr> for String {
  fn from(value: RofStr) -> Self {
    value.0.to_string()
  }
}

impl From<RofStr> for Arc<str> {
  fn from(value: RofStr) -> Self {
    value.0
  }
}

impl PartialEq for RofStr {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
  }
}

impl Eq for RofStr {}

impl PartialEq<str> for RofStr {
  fn eq(&self, other: &str) -> bool {
    self.as_str() == other
  }
}

impl PartialEq<&str> for RofStr {
  fn eq(&self, other: &&str) -> bool {
    self.as_str() == *other
  }
}

impl PartialOrd for RofStr {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl Ord for RofStr {
  fn cmp(&self, other: &Self) -> Ordering {
    self.as_str().cmp(other.as_str())
  }
}

impl Hash for RofStr {
  fn hash<H: Hasher>(&self, state: &mut H) {
    self.as_str().hash(state);
  }
}

impl Display for RofStr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.as_str())
  }
}

impl Serialize for RofStr {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: serde::Serializer,
  {
    serializer.serialize_str(self.as_str())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn from_static_reuses_the_same_literal() {
    let a = RofStr::from_static("title");
    let b = RofStr::from_static("title");
    assert!(Arc::ptr_eq(a.as_arc(), b.as_arc()));
    assert!(RofStr::from_static("").is_empty());
  }

  #[test]
  fn intern_reuses_short_buffers() {
    let a = RofStr::from("hello");
    let b = RofStr::from(String::from("hello"));
    assert!(Arc::ptr_eq(a.as_arc(), b.as_arc()));
    assert!(Arc::ptr_eq(
      RofStr::empty().as_arc(),
      RofStr::from("").as_arc()
    ));
  }

  #[test]
  fn concat_skips_empty_copy() {
    let a = RofStr::from("hello");
    let b = a.concat("");
    assert!(Arc::ptr_eq(a.as_arc(), b.as_arc()));
    let c = RofStr::empty().concat("world");
    assert_eq!(c.as_str(), "world");
    assert!(RofStr::from_uninterned("").is_empty());
    assert_eq!(RofStr::from_uninterned("unique-runtime").as_str(), "unique-runtime");
    let _ = crate::value::RofValue::from_ser(&RofStr::from("ser")).unwrap();
  }

  #[test]
  fn clone_shares_long_buffers() {
    let a = RofStr::from(
      "this-string-is-longer-than-thirty-two-bytes-so-it-is-not-interned",
    );
    let b = a.clone();
    assert!(Arc::ptr_eq(a.as_arc(), b.as_arc()));
  }
}
