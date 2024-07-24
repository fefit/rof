use std::{
  cell::{Ref, RefCell},
  collections::HashMap,
  fmt::Debug,
  ops::Deref,
  rc::Rc,
  sync::Arc,
};

use crate::{
  expr::typed::{Keyword, KeywordType, TypedExpr},
  func::string::STRING_PROTO_FUNCS,
};

use super::Context;

#[derive(Debug, Default, Clone)]
pub enum Value {
  #[default]
  Undefined,
  Null,
  Bool(bool),
  Int(i64),
  Float(f64),
  String(String),
  Array(Vec<Rc<RefCell<Value>>>),
  Object(HashMap<String, Rc<RefCell<Value>>>),
  Keyword(KeywordType),
  Function(Function),
}

pub type FuncHandle = Arc<dyn Fn(&Option<RcRefValue>, &[RcRefValue]) -> RcRefValue + Send + Sync>;
#[derive(Clone)]
pub struct Function {
  pub this: Option<RcRefValue>,
  pub handle: FuncHandle,
}

impl Debug for Function {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Ok(())
  }
}

impl Function {
  pub fn exec(&self, args: &[RcRefValue]) -> RcRefValue {
    let handle = &self.handle;
    handle(&self.this, args)
  }
}

pub type RcRefValue = Rc<RefCell<Value>>;

impl From<Value> for RcRefValue {
  fn from(value: Value) -> Self {
    Rc::new(RefCell::new(value))
  }
}

impl ToString for Value {
  fn to_string(&self) -> String {
    match self {
      Value::Undefined => String::from("undefined"),
      Value::Null => String::from("null"),
      Value::Bool(bl) => bl.to_string(),
      Value::Int(num) => num.to_string(),
      Value::Float(num) => num.to_string(),
      Value::String(str) => str.clone(),
      Value::Array(arr) => arr
        .iter()
        .map(|item| item.borrow().to_string())
        .collect::<String>(),
      Value::Object(obj) => String::from("[object Object]"),
      Value::Keyword(kw) => String::from(""),
      Value::Function(func) => String::from("function"),
    }
  }
}

// helper methods
pub fn get_obj_property(obj: &RcRefValue, key: &Value) -> Option<Rc<RefCell<Value>>> {
  match obj.borrow().deref() {
    Value::Object(obj) => {
      let key = key.to_string();
      obj.get(&key).cloned()
    }
    Value::Array(arr) => match key {
      &Value::Int(index) => {
        if index >= 0 {
          arr.get(index as usize).cloned()
        } else {
          None
        }
      }
      _ => None,
    },
    Value::String(str) => match key {
      Value::String(name) => {
        if name == "length" {
          let len: usize = str.chars().map(|ch| ch.len_utf16()).sum();
          return Some(Value::from(len).into());
        } else if let Some(proto_handle) = STRING_PROTO_FUNCS.get(name.as_str()) {
          return Some(
            Value::Function(Function {
              this: Some(obj.clone()),
              handle: proto_handle.clone(),
            })
            .into(),
          );
        }
        None
      }
      _ => None,
    },
    Value::Null => None,
    _ => None,
  }
}

pub fn extract_this_string(this: &Option<RcRefValue>) -> Ref<String> {
  if let Some(this_value) = this {
    return Ref::map(this_value.borrow(), |v| {
      if let Value::String(str) = v {
        return str;
      }
      panic!("");
    });
  }
  panic!("can't call prototype method");
}

impl Value {
  pub fn is_undefined(&self) -> bool {
    matches!(self, Value::Undefined)
  }
  pub fn is_nullish(&self) -> bool {
    matches!(self, Value::Undefined | Value::Null)
  }
  pub fn as_fn(&self) -> Option<&Function> {
    if let Value::Function(fn_call) = self {
      Some(fn_call)
    } else {
      None
    }
  }
  pub fn as_str(&self) -> Option<&str> {
    if let Value::String(str) = self {
      return Some(str);
    }
    None
  }
}

// dynamic value
pub type ContextValueExecutor = Box<dyn for<'a> FnMut(&'a mut Context) -> Rc<RefCell<Value>>>;

// bool
impl From<bool> for Value {
  fn from(value: bool) -> Self {
    Value::Bool(value)
  }
}

// i8,i16,i32,i64,isize
impl From<i8> for Value {
  fn from(val: i8) -> Self {
    Value::Int(val as i64)
  }
}

impl From<i16> for Value {
  fn from(val: i16) -> Self {
    Value::Int(val as i64)
  }
}

impl From<i32> for Value {
  fn from(val: i32) -> Self {
    Value::Int(val as i64)
  }
}

impl From<i64> for Value {
  fn from(val: i64) -> Self {
    Value::Int(val)
  }
}

impl From<isize> for Value {
  fn from(val: isize) -> Self {
    Value::Int(val as i64)
  }
}

// u8,u16,u32,u64,usize
impl From<u8> for Value {
  fn from(val: u8) -> Self {
    Value::Int(val as i64)
  }
}

impl From<u16> for Value {
  fn from(val: u16) -> Self {
    Value::Int(val as i64)
  }
}

impl From<u32> for Value {
  fn from(val: u32) -> Self {
    Value::Int(val as i64)
  }
}

impl From<u64> for Value {
  fn from(val: u64) -> Self {
    Value::Int(val as i64)
  }
}

impl From<usize> for Value {
  fn from(val: usize) -> Self {
    Value::Int(val as i64)
  }
}

// string
impl From<String> for Value {
  fn from(value: String) -> Self {
    Value::String(value)
  }
}

impl From<&str> for Value {
  fn from(value: &str) -> Self {
    Value::String(value.to_string())
  }
}

// array
impl<T: Into<Value>> From<Vec<T>> for Value {
  fn from(value: Vec<T>) -> Self {
    Value::Array(
      value
        .into_iter()
        .map(|v| RcRefValue::from(v.into()))
        .collect(),
    )
  }
}

impl<T: Into<Value> + Clone> From<&[T]> for Value {
  fn from(value: &[T]) -> Self {
    Value::Array(
      value
        .iter()
        .map(|v| RcRefValue::from(v.clone().into()))
        .collect(),
    )
  }
}

// object
impl<T: Into<Value>> From<HashMap<String, T>> for Value {
  fn from(value: HashMap<String, T>) -> Self {
    Value::Object(
      value
        .into_iter()
        .map(|v| (v.0, RcRefValue::from(v.1.into())))
        .collect(),
    )
  }
}
