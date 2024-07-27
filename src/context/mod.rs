use std::{
  cell::{Ref, RefCell},
  ops::Deref,
  rc::Rc,
};

use crate::value::{RofValue, Value};
pub mod scope;
#[derive(Debug, Default)]
pub struct Context {
  pub data: RofValue,
  pub(crate) pipe: RofValue,
}
impl Context {
  pub fn set_data(&mut self, data: RofValue) {
    self.data = data;
  }
  pub fn set_pipe(&mut self, value: RofValue) {
    self.pipe = value;
  }
  pub fn get(&self, name: &str) -> Option<RofValue> {
    match &self.data.borrow().deref() {
      Value::Object(obj) => obj.get(name).cloned(),
      _ => None,
    }
  }
}
