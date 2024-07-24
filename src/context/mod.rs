use std::{
  cell::{Ref, RefCell},
  ops::Deref,
  rc::Rc,
};

use value::{RcRefValue, Value};

pub mod value;
#[derive(Debug, Default)]
pub struct Context {
  pub local: RcRefValue,
}
impl Context {
  pub fn set_local(&mut self, value: Value) {
    self.local = value.into();
  }
  pub fn get(&self, name: &str) -> Option<RcRefValue> {
    match &self.local.borrow().deref() {
      Value::Object(obj) => obj.get(name).cloned(),
      _ => None,
    }
  }
}
