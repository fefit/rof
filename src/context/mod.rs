use std::{collections::HashMap, ops::Deref, path::PathBuf};

use crate::{
  func::global::ROF_GLOBAL_FUNCS,
  types::Byte,
  value::{RofValue, Value},
  RofOptions,
};
pub mod scope;
#[derive(Debug)]
pub struct RofContext {
  pub data: RofValue,
  pub(crate) pipe: RofValue,
  pub(crate) scopes: Vec<HashMap<String, RofValue>>,
  pub(crate) template_path: PathBuf,
  pub(crate) rof_options: RofOptions,
  pub(crate) include_data: Vec<Byte>,
}

impl Default for RofContext {
  fn default() -> Self {
    RofContext::new()
  }
}

impl RofContext {
  pub fn new() -> Self {
    Self {
      data: RofValue::from(Value::Undefined),
      pipe: RofValue::from(Value::Undefined),
      scopes: vec![HashMap::new()],
      rof_options: Default::default(),
      template_path: Default::default(),
      include_data: vec![],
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
  // set rof options
  pub(crate) fn set_rof_options(&mut self, rof_options: RofOptions) {
    self.rof_options = rof_options;
  }
  // get rof options
  pub(crate) fn get_rof_options(&mut self) -> &RofOptions {
    &self.rof_options
  }
  // set template path
  pub(crate) fn set_template_path(&mut self, template_path: PathBuf) {
    self.template_path = template_path;
  }
  // get template path
  pub(crate) fn get_template_path(&mut self) -> &PathBuf {
    &self.template_path
  }
  // include data
  pub(crate) fn set_include_data(&mut self, include_data: Vec<Byte>) {
    self.include_data = include_data;
  }
  pub(crate) fn get_include_data(&mut self) -> Vec<Byte> {
    std::mem::take(&mut self.include_data)
  }
}
