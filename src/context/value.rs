use std::{cell::RefCell, collections::HashMap, fmt::Debug, rc::Rc};

use crate::expr::typed::{Keyword, KeywordType, TypedExpr};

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
  Function(DynamicFunction),
}

pub struct DynamicFunction {
  pub handle: Box<dyn FnMut(&[RcRefValue]) -> RcRefValue>,
}

impl Debug for DynamicFunction {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {}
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
    }
  }
}

impl Value {
  pub fn get(&self, key: &Value) -> Option<Rc<RefCell<Value>>> {
    match self {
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
      Value::Null => None,
      _ => None,
    }
  }
  pub fn is_undefined(&self) -> bool {
    matches!(self, Value::Undefined)
  }
  pub fn is_nullish(&self) -> bool {
    matches!(self, Value::Undefined | Value::Null)
  }
}

// dynamic value
pub type ContextValueExecutor = Box<dyn for<'a> FnMut(&'a mut Context) -> Rc<RefCell<Value>>>;

pub struct DynFuncCall(Box<dyn for<'a> FnMut(&'a [&Value]) -> &'a mut Value>);

impl Debug for DynFuncCall {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "func call")
  }
}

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
