use std::{collections::HashMap, fmt::Debug};

use crate::expr::typed::{Keyword, KeywordType, TypedExpr};

use super::Context;

#[derive(Debug, Default)]
pub enum Value {
  #[default]
  Undefined,
  Null,
  Bool(bool),
  Int(i64),
  UnInt(u64),
  Float(f64),
  String(String),
  Array(Vec<Value>),
  Object(HashMap<String, Value>),
  Keyword(KeywordType),
  Identifier(DynValueGetter),
  FuncCall(DynFuncCall),
}

// dynamic value
pub struct DynValueGetter(Box<dyn for<'a> FnMut(&'a mut Context) -> &'a mut Value>);

impl Debug for DynValueGetter {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "fn")
  }
}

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
    Value::UnInt(val as u64)
  }
}

impl From<u16> for Value {
  fn from(val: u16) -> Self {
    Value::UnInt(val as u64)
  }
}

impl From<u32> for Value {
  fn from(val: u32) -> Self {
    Value::UnInt(val as u64)
  }
}

impl From<u64> for Value {
  fn from(val: u64) -> Self {
    Value::UnInt(val)
  }
}

impl From<usize> for Value {
  fn from(val: usize) -> Self {
    Value::UnInt(val as u64)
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
    Value::Array(value.into_iter().map(|v| v.into()).collect())
  }
}

impl<T: Into<Value> + Clone> From<&[T]> for Value {
  fn from(value: &[T]) -> Self {
    Value::Array(value.iter().map(|v| v.clone().into()).collect())
  }
}

// object
impl<T: Into<Value>> From<HashMap<String, T>> for Value {
  fn from(value: HashMap<String, T>) -> Self {
    Value::Object(value.into_iter().map(|v| (v.0, v.1.into())).collect())
  }
}
