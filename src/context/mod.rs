use std::{
  cell::{Ref, RefCell},
  ops::Deref,
  rc::Rc,
};

use crate::value::{RofValue, Value};

#[derive(Debug, Default)]
pub struct Context {
  pub local: RofValue,
}
impl Context {
  pub fn set_local(&mut self, value: Value) {
    self.local = value.into();
  }
  pub fn get(&self, name: &str) -> Option<RofValue> {
    match &self.local.borrow().deref() {
      Value::Object(obj) => obj.get(name).cloned(),
      _ => None,
    }
  }
}
