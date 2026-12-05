use serde::ser::{Serialize, SerializeMap, Serializer};
use std::{collections::BTreeMap, iter::FromIterator};

use super::{RofStr, RofValue};

/// Insertion-order object, like JS string keys (`Object.keys` / `for...in`
/// without the ES2015 integer-index pass). Updating an existing key keeps its
/// position; a new key is appended.
#[derive(Debug, Clone, Default)]
pub struct RofObject {
  pairs: Vec<(RofStr, RofValue)>,
}

impl FromIterator<(RofStr, RofValue)> for RofObject {
  fn from_iter<I: IntoIterator<Item = (RofStr, RofValue)>>(iter: I) -> Self {
    RofObject::from_pairs(iter)
  }
}

impl RofObject {
  pub fn with_capacity(n: usize) -> Self {
    RofObject {
      pairs: Vec::with_capacity(n),
    }
  }

  /// `BTreeMap` has no insertion order; the converted object uses sorted keys
  /// as its insertion sequence.
  pub fn from_btree(map: BTreeMap<RofStr, RofValue>) -> Self {
    RofObject {
      pairs: map.into_iter().collect(),
    }
  }

  pub fn from_vec(v: Vec<(RofStr, RofValue)>) -> Self {
    RofObject { pairs: v }
  }

  pub fn from_pairs<I: IntoIterator<Item = (RofStr, RofValue)>>(pairs: I) -> Self {
    Self::from_vec(pairs.into_iter().collect())
  }

  #[inline]
  pub fn pairs(&self) -> &[(RofStr, RofValue)] {
    &self.pairs
  }

  #[inline]
  pub fn get(&self, name: &str) -> Option<&RofValue> {
    self
      .pairs
      .iter()
      .find(|(k, _)| k.as_str() == name)
      .map(|(_, v)| v)
  }

  pub fn contains_key(&self, name: &str) -> bool {
    self.get(name).is_some()
  }

  pub fn insert(&mut self, key: RofStr, value: RofValue) {
    if let Some((_, slot)) = self
      .pairs
      .iter_mut()
      .find(|(k, _)| k.as_str() == key.as_str())
    {
      *slot = value;
      return;
    }
    self.pairs.push((key, value));
  }

  pub fn keys(&self) -> Vec<RofStr> {
    self.pairs.iter().map(|(k, _)| k.clone()).collect()
  }

  pub fn values(&self) -> Vec<RofValue> {
    self.pairs.iter().map(|(_, val)| val.clone()).collect()
  }

  /// Owned snapshot in insertion order for `for-in`.
  pub fn snapshot_pairs(&self) -> Vec<(RofStr, RofValue)> {
    self.pairs.clone()
  }
}

impl Serialize for RofObject {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: Serializer,
  {
    let mut map = serializer.serialize_map(Some(self.pairs.len()))?;
    for (k, val) in &self.pairs {
      map.serialize_entry(k.as_str(), val)?;
    }
    map.end()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn insert_keeps_order_and_updates_in_place() {
    let mut obj = RofObject::with_capacity(2);
    obj.insert(RofStr::from("b"), RofValue::from(2i64));
    obj.insert(RofStr::from("a"), RofValue::from(1i64));
    obj.insert(RofStr::from("a"), RofValue::from(3i64));
    assert!(obj.contains_key("a"));
    assert_eq!(obj.get("b").unwrap().to_string(), "2");
    let keys = obj.keys();
    assert_eq!(keys[0].as_str(), "b");
    assert_eq!(keys[1].as_str(), "a");
    assert_eq!(obj.get("a").unwrap().to_string(), "3");
    let pairs = obj.snapshot_pairs();
    assert_eq!(pairs[0].0.as_str(), "b");
    assert_eq!(obj.values().len(), 2);
    let _ = RofObject::default();
    let _ = RofObject::from_btree(BTreeMap::new());
  }

  #[test]
  fn large_object_and_btree_convert() {
    let mut obj = RofObject::with_capacity(32);
    for i in 0..20 {
      obj.insert(RofStr::from(format!("k{i:02}")), RofValue::from(i as i64));
    }
    assert!(obj.contains_key("k03"));
    assert_eq!(obj.get("k03").unwrap().to_string(), "3");
    assert_eq!(obj.keys().len(), 20);
    assert_eq!(obj.values().len(), 20);
    assert_eq!(obj.snapshot_pairs().len(), 20);
    assert_eq!(obj.keys()[0].as_str(), "k00");
    obj.insert(RofStr::from("k03"), RofValue::from(99i64));
    assert_eq!(obj.get("k03").unwrap().to_string(), "99");

    let mut map = BTreeMap::new();
    for i in 0..18 {
      map.insert(RofStr::from(format!("t{i:02}")), RofValue::from(i as i64));
    }
    let from_tree = RofObject::from_btree(map);
    assert_eq!(from_tree.keys().len(), 18);
    assert_eq!(from_tree.keys()[0].as_str(), "t00");

    let pairs: Vec<_> = (0..17)
      .map(|i| (RofStr::from(format!("p{i:02}")), RofValue::from(i as i64)))
      .collect();
    let from_pairs = RofObject::from_pairs(pairs);
    assert_eq!(from_pairs.keys().len(), 17);
    let from_vec = RofObject::from_vec(vec![
      (RofStr::from("b"), RofValue::from(2i64)),
      (RofStr::from("a"), RofValue::from(1i64)),
    ]);
    assert_eq!(from_vec.keys()[0].as_str(), "b");
    assert_eq!(from_vec.get("a").unwrap().to_string(), "1");
    let collected: RofObject = (0..18)
      .map(|i| (RofStr::from(format!("c{i:02}")), RofValue::from(i as i64)))
      .collect();
    assert_eq!(collected.keys().len(), 18);

    let mut growing = RofObject::with_capacity(2);
    for i in 0..17 {
      growing.insert(RofStr::from(format!("s{i:02}")), RofValue::from(i as i64));
    }
    assert!(growing.contains_key("s16"));
    assert_eq!(growing.keys().len(), 17);
    assert_eq!(growing.keys()[0].as_str(), "s00");

    let wrapped = RofValue::from(from_tree);
    let _ = RofValue::from_ser(&wrapped).unwrap();
    let encoded = wrapped.to_stringify_json().unwrap();
    assert!(encoded.to_string().contains("t00"));
  }
}
