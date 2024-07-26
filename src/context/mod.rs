use std::{
  cell::{Ref, RefCell},
  ops::Deref,
  rc::Rc,
};

use crate::value::{RofValue, Value};

#[derive(Debug, Default)]
pub struct Context {
  pub local: RofValue,
  pub pipe: RofValue,
  pub lazy_postfix: Vec<(bool, RofValue)>,
}
impl Context {
  pub fn set_local(&mut self, value: RofValue) {
    self.local = value;
  }
  pub fn set_pipe(&mut self, value: RofValue) {
    self.pipe = value;
  }
  pub fn get(&self, name: &str) -> Option<RofValue> {
    match &self.local.borrow().deref() {
      Value::Object(obj) => obj.get(name).cloned(),
      _ => None,
    }
  }
}
