use std::{
  cell::{Ref, RefCell},
  ops::Deref,
  rc::Rc,
};

use value::Value;

pub mod value;
#[derive(Debug, Default)]
pub struct Context {
  pub local: Rc<RefCell<Value>>,
}
impl Context {
  pub fn set_local(&mut self, value: Value) {
    self.local = Rc::new(RefCell::new(value));
  }
  pub fn get(&self, name: &str) -> Option<Rc<RefCell<Value>>> {
    match &self.local.borrow().deref() {
      Value::Object(obj) => obj.get(name).cloned(),
      _ => None,
    }
  }
}
