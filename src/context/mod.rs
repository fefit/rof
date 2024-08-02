use std::{
  cell::{Ref, RefCell},
  collections::HashMap,
  ops::Deref,
  path::PathBuf,
  rc::Rc,
};

use crate::{
  func::global::ROF_GLOBAL_FUNCS,
  tmpl::Template,
  value::{RofValue, Value},
  RofOptions,
};
pub mod scope;
#[derive(Debug)]
pub struct Context {
  pub data: RofValue,
  pub(crate) pipe: RofValue,
  pub(crate) scopes: Vec<HashMap<String, RofValue>>,
  pub(crate) rof_options: RofOptions,
}

impl Default for Context {
  fn default() -> Self {
    Context::new()
  }
}

impl Context {
  pub fn new() -> Self {
    Self {
      data: RofValue::from(Value::Undefined),
      pipe: RofValue::from(Value::Undefined),
      scopes: vec![HashMap::new()],
      rof_options: Default::default(),
    }
  }
  pub fn set_data(&mut self, data: RofValue) {
    self.data = data;
  }
  pub fn set_pipe(&mut self, value: RofValue) {
    self.pipe = value;
  }
  pub fn get(&self, name: &str) -> Option<RofValue> {
    // get from template scope first
    for scope in self.scopes.iter().rev() {
      if let Some(value) = scope.get(name) {
        return Some(value.clone());
      }
    }
    // check if user defined
    let data = match &self.data.borrow().deref() {
      Value::Object(obj) => obj.get(name).cloned(),
      _ => None,
    };
    // if not found in user defined data
    // check if global function
    if data.is_none() {
      if let Some(func) = ROF_GLOBAL_FUNCS.with(|fns| fns.get(name).cloned()) {
        return Some(RofValue::from(func));
      }
    }
    data
  }
  // add new scope
  pub fn push_scope(&mut self) {
    self.scopes.push(HashMap::new());
  }
  // remove scope
  pub fn pop_scope(&mut self) {
    self.scopes.pop();
  }
  // set scope value
  pub fn set(&mut self, name: &str, value: RofValue) {
    let last_scope = self.scopes.last_mut().expect("the root scope must exist");
    last_scope.insert(String::from(name), value);
  }
  //
  pub(crate) fn set_rof_options(&mut self, rof_options: RofOptions) {
    self.rof_options = rof_options;
  }
  // get template dir
  pub(crate) fn get_rof_options(&mut self) -> &RofOptions {
    &self.rof_options
  }
}
