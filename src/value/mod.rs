use core::f64;
use std::{
  cell::{Ref, RefCell},
  collections::HashMap,
  fmt::Debug,
  ops::Deref,
  rc::Rc,
  sync::Arc,
};

use crate::{
  context::Context,
  expr::typed::{Keyword, KeywordType, TypedExpr},
  func::string::STRING_PROTO_FUNCS,
};

pub mod operation;

#[derive(Debug, Default, Clone)]
pub enum Value {
  #[default]
  Undefined,
  Null,
  Bool(bool),
  Int(i64),
  Float(f64),
  String(String),
  Array(Vec<RofValue>),
  Object(HashMap<String, RofValue>),
  Keyword(KeywordType),
  Function(Function),
}

pub type FuncHandle = Arc<dyn Fn(&Option<RofValue>, &[RofValue]) -> RofValue + Send + Sync>;
#[derive(Clone)]
pub struct Function {
  pub this: Option<RofValue>,
  pub handle: FuncHandle,
}

impl Debug for Function {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Ok(())
  }
}

impl Function {
  pub fn exec(&self, args: &[RofValue]) -> RofValue {
    let handle = &self.handle;
    handle(&self.this, args)
  }
}

#[derive(Debug, Clone, Default)]
pub struct RofValue {
  value: Rc<RefCell<Value>>,
}

impl From<Value> for RofValue {
  fn from(value: Value) -> Self {
    RofValue {
      value: Rc::new(RefCell::new(value)),
    }
  }
}

impl ToString for RofValue {
  fn to_string(&self) -> String {
    match self.borrow().deref() {
      Value::Undefined => String::from("undefined"),
      Value::Null => String::from("null"),
      Value::Bool(bl) => bl.to_string(),
      Value::Int(num) => num.to_string(),
      Value::Float(num) => num.to_string(),
      Value::String(str) => str.clone(),
      Value::Array(arr) => arr.iter().map(|item| item.to_string()).collect::<String>(),
      Value::Object(obj) => String::from("[object Object]"),
      Value::Keyword(kw) => String::from(""),
      Value::Function(func) => String::from("function"),
    }
  }
}

pub trait ToNumber {
  fn value_of(&self) -> RofValue;
}

impl ToNumber for RofValue {
  fn value_of(&self) -> RofValue {
    match self.borrow().deref() {
      Value::Int(num) => Value::Int(*num).into(),
      Value::Float(num) => Value::Float(*num).into(),
      Value::Undefined => Value::Float(f64::NAN).into(),
      Value::Null => Value::Int(0).into(),
      Value::Bool(bl) => Value::Int(if *bl { 1 } else { 0 }).into(),
      Value::String(str) => Value::String(str.clone()).into(),
      Value::Keyword(kw) => panic!("invalid keyword"),
      _ => self.clone(),
    }
  }
}

pub fn extract_this_string(this: &Option<RofValue>) -> Ref<String> {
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

impl RofValue {
  // borrow value
  pub fn borrow(&self) -> Ref<Value> {
    self.value.borrow()
  }
  // is methods
  pub fn is_undefined(&self) -> bool {
    matches!(self.borrow().deref(), Value::Undefined)
  }
  pub fn is_nullish(&self) -> bool {
    matches!(self.borrow().deref(), Value::Undefined | Value::Null)
  }
  pub fn is_primitive(&self) -> bool {
    matches!(
      self.borrow().deref(),
      Value::Undefined
        | Value::Null
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::String(_)
    )
  }
  // as methods
  pub fn as_fn(&self) -> Option<Ref<Function>> {
    Ref::filter_map(self.borrow(), |value| {
      if let Value::Function(fn_call) = value {
        return Some(fn_call);
      }
      None
    })
    .ok()
  }
  pub fn as_str(&self) -> Option<Ref<String>> {
    Ref::filter_map(self.borrow(), |value| {
      if let Value::String(str) = value {
        return Some(str);
      }
      None
    })
    .ok()
  }
  // get
  pub fn get(&self, key: &RofValue) -> Option<RofValue> {
    match self.borrow().deref() {
      Value::Object(obj) => {
        let key = key.to_string();
        obj.get(&key).cloned()
      }
      Value::Array(arr) => match key.borrow().deref() {
        &Value::Int(index) => {
          if index >= 0 {
            arr.get(index as usize).cloned()
          } else {
            None
          }
        }
        _ => None,
      },
      Value::String(str) => match key.borrow().deref() {
        Value::String(name) => {
          // static attributes
          if name == "length" {
            let len: usize = str.chars().map(|ch| ch.len_utf16()).sum();
            return Some(Value::from(len).into());
          }
          // prototype methods
          if let Some(proto_handle) = STRING_PROTO_FUNCS.get(name.as_str()) {
            return Some(
              Value::Function(Function {
                this: Some(self.clone()),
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
}

// dynamic value
pub type ContextValueExecutor = Box<dyn for<'a> FnMut(&'a mut Context) -> RofValue>;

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
        .map(|v| RofValue::from(v.into()))
        .collect(),
    )
  }
}

impl<T: Into<Value> + Clone> From<&[T]> for Value {
  fn from(value: &[T]) -> Self {
    Value::Array(
      value
        .iter()
        .map(|v| RofValue::from(v.clone().into()))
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
        .map(|v| (v.0, RofValue::from(v.1.into())))
        .collect(),
    )
  }
}
