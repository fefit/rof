use std::{
  collections::HashMap,
  convert::{TryFrom, TryInto},
  path::PathBuf,
};

use anyhow::Error;
use serde::Serialize;

use crate::{
  error::SyntaxError,
  expr::{typed::TypedExpr, Expr},
  func::global::ROF_GLOBAL_FUNCS,
  types::{Byte, GenResult},
  value::{ContextValue, ContextValueExecutor, RofValue, Value},
  RofOptions,
};

#[derive(Debug)]
pub struct RofContext {
  pub(crate) data: RofValue,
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
  /// from value impl serialize
  pub fn from_ser<T>(value: &T) -> GenResult<Self>
  where
    T: Serialize + ?Sized,
  {
    Ok(RofContext {
      data: RofValue::from_ser(value)?,
      ..Default::default()
    })
  }
  /// from string
  pub fn from_str(value: &str, ctx: Option<&mut RofContext>) -> GenResult<Self> {
    let mut expr = Expr::new();
    expr.parse(value)?;
    let typed_expr = expr.typed()?;
    let executor = ContextValueExecutor::try_from(typed_expr)?;
    let data = if let Some(ctx) = ctx {
      executor.exec(ctx)?
    } else {
      let mut ctx = RofContext::new();
      executor.exec(&mut ctx)?
    };
    Ok(RofContext {
      data,
      ..Default::default()
    })
  }
  pub(crate) fn set_data(&mut self, data: RofValue) {
    self.data = data;
  }
  pub(crate) fn set_pipe(&mut self, value: RofValue) {
    self.pipe = value;
  }
  pub(crate) fn get(&self, name: &str) -> Option<RofValue> {
    if name == "$" {
      return Some(self.data.clone());
    }
    // get from template scope first
    for scope in self.scopes.iter().rev() {
      if let Some(value) = scope.get(name) {
        return Some(value.clone());
      }
    }
    // if not found in user defined data
    // check if is global function
    if let Some(func) = ROF_GLOBAL_FUNCS.with(|fns| fns.get(name).cloned()) {
      return Some(RofValue::from(func));
    }
    None
  }
  // add new scope
  pub(crate) fn push_scope(&mut self) {
    self.scopes.push(HashMap::new());
  }
  // remove scope
  pub(crate) fn pop_scope(&mut self) {
    self.scopes.pop();
  }
  // set scope value
  pub(crate) fn set(&mut self, name: &str, value: RofValue) {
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

#[macro_export]
macro_rules! rof_value {
  // array
  ([]) => {
    {
      let mut arr:Vec<$crate::value::RofValue> = vec![];
      $crate::value::RofValue::from(arr)
    }
  };
  ([ $expr: expr ]) => {
    {
      let mut arr:Vec<$crate::value::RofValue> = vec![];
      $crate::value::RofValue::from(arr)
    }
  };
  ([ $expr: expr, $($next_expr: expr),* ]) => {
    {
      let mut arr:Vec<$crate::value::RofValue> = vec![];
      $crate::value::RofValue::from(arr)
    }
  };
  // object
  ({ $($key: tt : $value: expr),* }) => {
    {
      let mut obj: ::std::collections::BTreeMap<String, $crate::value::RofValue> = ::std::collections::BTreeMap::new();
      $(
        let (key, value) = $crate::rof_value_obj_kv!($key : $value);
        obj.insert(key, value);
      )*
      $crate::value::RofValue::from(obj)
    }
  };

  // null
  (null) => {
    $crate::value::RofValue::null()
  };
  // boolean true
  (true) => {
    $crate::value::RofValue::from(true)
  };
  // boolean false
  (false) => {
    $crate::value::RofValue::from(false)
  };
  // ident
  ($var: ident) => {
    $crate::value::RofValue::from_ser(&$var).unwrap()
  };
  // string,number,char
  ($lit:literal) => {
    $crate::value::RofValue::from($lit)
  };
  // expr
  ($expr: expr) => {
    $crate::value::RofValue::from($expr)
  };
}

#[macro_export]
macro_rules! rof_value_obj_kv {
  ($key: ident : $value: expr) => {
    (
      ::std::stringify!($key).to_string(),
      $crate::rof_value!($value),
    )
  };
  ($key: literal : $value: expr) => {
    (($key).to_string(), $crate::rof_value!($value))
  };
}
