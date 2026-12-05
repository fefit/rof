use std::{
  collections::{HashMap, HashSet},
  hash::{Hash, Hasher},
  path::{Path, PathBuf},
  sync::{Arc, RwLock},
};

use crate::{escape::AutoEscape, tmpl::Template, TmplKey};

const CODE_CACHE_LIMIT: usize = 256;

/// File-template snapshot plus code-string cache.
///
/// Readers clone an `Arc<HashMap>` so compile/insert only copy-on-writes when
/// another snapshot is still held. Watch events mark paths stale instead of
/// dropping the whole table.
#[derive(Default)]
pub(crate) struct TemplateStore {
  files: RwLock<Arc<HashMap<TmplKey, Arc<Template>>>>,
  stale: RwLock<HashSet<PathBuf>>,
  code: RwLock<HashMap<u64, Arc<Template>>>,
}

impl TemplateStore {
  pub(crate) fn get_file(&self, key: &TmplKey) -> Option<Arc<Template>> {
    if let TmplKey::Path(path) = key {
      if self.is_stale(path.as_path()) {
        return None;
      }
    }
    self.files.read().unwrap().get(key).cloned()
  }

  pub(crate) fn insert_file(&self, key: TmplKey, template: Arc<Template>) {
    if let TmplKey::Path(path) = &key {
      self.stale.write().unwrap().remove(path.as_path());
    }
    let mut guard = self.files.write().unwrap();
    Arc::make_mut(&mut *guard).insert(key, template);
  }

  pub(crate) fn remove_file(&self, key: &TmplKey) {
    if let TmplKey::Path(path) = key {
      self.stale.write().unwrap().remove(path.as_path());
    }
    let mut guard = self.files.write().unwrap();
    Arc::make_mut(&mut *guard).remove(key);
  }

  pub(crate) fn clear_files(&self) {
    *self.files.write().unwrap() = Arc::new(HashMap::new());
    self.stale.write().unwrap().clear();
  }

  #[cfg(any(test, feature = "dev"))]
  pub(crate) fn invalidate_path(&self, path: PathBuf, is_dir: bool) {
    if is_dir {
      let snap = self.files.read().unwrap().clone();
      let mut stale = self.stale.write().unwrap();
      for key in snap.keys() {
        if let TmplKey::Path(p) = key {
          if p.starts_with(&path) {
            stale.insert((**p).clone());
          }
        }
      }
    } else {
      self.stale.write().unwrap().insert(path);
    }
  }

  pub(crate) fn hash_code(source: &[u8], escape: AutoEscape) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    escape.hash(&mut hasher);
    hasher.finish()
  }

  pub(crate) fn get_code(&self, hash: u64) -> Option<Arc<Template>> {
    self.code.read().unwrap().get(&hash).cloned()
  }

  pub(crate) fn insert_code(&self, hash: u64, template: Arc<Template>) {
    let mut cache = self.code.write().unwrap();
    if cache.len() >= CODE_CACHE_LIMIT {
      cache.clear();
    }
    cache.insert(hash, template);
  }

  fn is_stale(&self, path: &Path) -> bool {
    self.stale.read().unwrap().contains(path)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn file_key(path: &str) -> TmplKey {
    TmplKey::from(PathBuf::from(path))
  }

  #[test]
  fn file_invalidation_is_per_path() {
    let store = TemplateStore::default();
    let a = file_key("/tmpl/a.rof");
    let b = file_key("/tmpl/b.rof");
    store.insert_file(a.clone(), Arc::new(Template::default()));
    store.insert_file(b.clone(), Arc::new(Template::default()));
    store.invalidate_path(PathBuf::from("/tmpl/a.rof"), false);
    assert!(store.get_file(&a).is_none());
    assert!(store.get_file(&b).is_some());
    store.insert_file(a.clone(), Arc::new(Template::default()));
    assert!(store.get_file(&a).is_some());
  }

  #[test]
  fn directory_invalidation_marks_nested_files() {
    let store = TemplateStore::default();
    let nested = file_key("/tmpl/inc/nav.rof");
    let other = file_key("/other/page.rof");
    store.insert_file(nested.clone(), Arc::new(Template::default()));
    store.insert_file(other.clone(), Arc::new(Template::default()));
    store.invalidate_path(PathBuf::from("/tmpl"), true);
    assert!(store.get_file(&nested).is_none());
    assert!(store.get_file(&other).is_some());
  }

  #[test]
  fn code_cache_keys_include_escape_mode() {
    let store = TemplateStore::default();
    let src = b"{% x %}";
    let none = TemplateStore::hash_code(src, AutoEscape::None);
    let html = TemplateStore::hash_code(src, AutoEscape::Html);
    assert_ne!(none, html);
    store.insert_code(none, Arc::new(Template::default()));
    assert!(store.get_code(none).is_some());
    assert!(store.get_code(html).is_none());
    for i in 0..260u64 {
      store.insert_code(i, Arc::new(Template::default()));
    }
    assert!(store.get_code(259).is_some());
    let ident = TmplKey::Ident(crate::value::RofStr::from("named"));
    store.insert_file(ident.clone(), Arc::new(Template::default()));
    assert!(store.get_file(&ident).is_some());
    store.remove_file(&ident);
    store.clear_files();
  }
}
