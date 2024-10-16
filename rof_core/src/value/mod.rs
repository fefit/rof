use core::f64;
use std::{
  borrow::Cow,
  collections::{btree_map, BTreeMap, HashMap},
  convert::TryFrom,
  fmt::{Debug, Display},
  io::Write,
  ops::{Deref, DerefMut},
  sync::{Arc, Mutex},
  vec,
};

use chrono::{DateTime, FixedOffset, Local, TimeZone};
use impls::RofDynValue;
use lazy_static::lazy_static;
use serde::Serialize;

use crate::{
  constants::{
    FALSE_BYTES, FUNCTION_TOSTRING_BYTES, GLOBAL_EMPTY_BYTES, NULL_BYTES, OBJECT_TOSTRING_BYTES,
    TRUE_BYTES, UNDEFINED_BYTES,
  },
  context::RofContext,
  error::RuntimeError,
  expr::{typed::KeywordType, Expr},
  func::{
    array::ARRAY_PROTO_FUNCS, date::DATE_PROTO_FUNCS, object::OBJECT_PROTO_FUNCS,
    string::STRING_PROTO_FUNCS,
  },
  types::{CodeRange, GenResult},
};

pub mod extend;
pub mod impls;
pub mod ser;

lazy_static! {
  static ref JSON_ESCAPE_CHARS: HashMap<u8, Vec<u8>> = HashMap::from([
    (b'\x00', b"\\u0000".to_vec()),
    (b'\x01', b"\\u0001".to_vec()),
    (b'\x02', b"\\u0002".to_vec()),
    (b'\x03', b"\\u0003".to_vec()),
    (b'\x04', b"\\u0004".to_vec()),
    (b'\x05', b"\\u0005".to_vec()),
    (b'\x06', b"\\u0006".to_vec()),
    (b'\x07', b"\\u0007".to_vec()),
    (b'\x08', b"\\b".to_vec()), // backspace
    (b'\x09', b"\\t".to_vec()), // horizontal tab
    (b'\x0a', b"\\n".to_vec()), // new line
    (b'\x0b', b"\\u000b".to_vec()),
    (b'\x0c', b"\\f".to_vec()), // form feed
    (b'\x0d', b"\\r".to_vec()), // carriage return
    (b'\x0e', b"\\u000e".to_vec()),
    (b'\x0f', b"\\u000f".to_vec()),
    (b'\x10', b"\\u0010".to_vec()),
    (b'\x11', b"\\u0011".to_vec()),
    (b'\x12', b"\\u0012".to_vec()),
    (b'\x13', b"\\u0013".to_vec()),
    (b'\x14', b"\\u0014".to_vec()),
    (b'\x15', b"\\u0015".to_vec()),
    (b'\x16', b"\\u0016".to_vec()),
    (b'\x17', b"\\u0017".to_vec()),
    (b'\x18', b"\\u0018".to_vec()),
    (b'\x19', b"\\u0019".to_vec()),
    (b'\x1a', b"\\u001a".to_vec()),
    (b'\x1b', b"\\u001b".to_vec()),
    (b'\x1c', b"\\u001c".to_vec()),
    (b'\x1d', b"\\u001d".to_vec()),
    (b'\x1e', b"\\u001e".to_vec()),
    (b'\x1f', b"\\u001f".to_vec()),
    (b'"', b"\\\"".to_vec()), // double quote
    (b'/', b"\\/".to_vec()), // slash
    (b'\\', b"\\\\".to_vec()), // back slash
  ]);
}

fn escape_str_json(cur_str: &str) -> String {
  let bytes = cur_str.as_bytes();
  let mut start_idx = 0;
  let mut last_bytes = vec![];
  for (idx, cur_byte) in bytes.iter().enumerate() {
    if let Some(escape_bytes) = JSON_ESCAPE_CHARS.get(cur_byte) {
      if idx != start_idx {
        last_bytes.extend_from_slice(&bytes[start_idx..idx]);
      }
      last_bytes.extend_from_slice(escape_bytes);
      start_idx = idx + 1;
    }
  }
  if start_idx == 0 {
    return format!(r#""{}""#, cur_str);
  }
  if start_idx != bytes.len() {
    last_bytes.extend_from_slice(&bytes[start_idx..]);
  }
  format!(r#""{}""#, std::str::from_utf8(&last_bytes).unwrap())
}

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
  Object(BTreeMap<String, RofValue>),
  Date(RofDateTime),
  Keyword(KeywordType),
  Function(Function),
  Extend(Box<dyn RofDynValue>),
}

impl Value {
  pub fn is_false(&self) -> bool {
    match self {
      Value::Bool(bl) => !bl,
      Value::Int(a) => *a == 0,
      Value::Float(a) => *a == 0.0 || a.is_nan(),
      Value::Null | Value::Undefined => true,
      Value::String(str) => str.is_empty(),
      _ => false,
    }
  }
  pub fn as_f64(&self) -> Option<f64> {
    match self {
      Value::Float(num) => Some(*num),
      Value::Int(num) => Some(*num as f64),
      _ => None,
    }
  }
  pub fn as_bytes(&self) -> Cow<'_, [u8]> {
    match self {
      Value::Undefined => Cow::Borrowed(UNDEFINED_BYTES),
      Value::Null => Cow::Borrowed(NULL_BYTES),
      Value::Bool(bl) => Cow::Borrowed(if *bl { TRUE_BYTES } else { FALSE_BYTES }),
      Value::Int(num) => Cow::Owned(num.to_string().as_bytes().to_vec()),
      Value::Float(num) => Cow::Owned(num.to_string().as_bytes().to_vec()),
      Value::String(str) => Cow::Borrowed(str.as_bytes()),
      Value::Array(arr) => {
        let total = arr.len();
        if total == 0 {
          Cow::Borrowed(&GLOBAL_EMPTY_BYTES)
        } else {
          let mut bytes = arr[0]
            .inner_value
            .locak()
            .unwrap()
            .deref()
            .as_bytes()
            .to_vec();
          if total > 1 {
            for item in &arr[1..] {
              bytes.push(b',');
              bytes.extend_from_slice(&item.inner_value.lock().unwrap().deref().as_bytes());
            }
          }
          Cow::Owned(bytes)
        }
      }
      Value::Object(_) => Cow::Borrowed(OBJECT_TOSTRING_BYTES),
      Value::Function(_) => Cow::Borrowed(FUNCTION_TOSTRING_BYTES),
      Value::Date(dt) => Cow::Owned(dt.to_string().as_bytes().to_vec()),
      Value::Extend(ext_value) => Cow::Owned(ext_value.to_string().as_bytes().to_vec()),
      Value::Keyword(_) => panic!("unexpected keyword token"),
    }
  }
}

impl Display for Value {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let display_string = match self {
      Value::Undefined => String::from("undefined"),
      Value::Null => String::from("null"),
      Value::Bool(bl) => bl.to_string(),
      Value::Int(num) => num.to_string(),
      Value::Float(num) => num.to_string(),
      Value::String(str) => str.to_string(),
      Value::Array(arr) => {
        let total = arr.len();
        if total == 0 {
          String::from("")
        } else if total == 1 {
          arr[0].to_string()
        } else {
          let mut res = arr[0].to_string();
          for item in &arr[1..] {
            res.push(',');
            res.push_str(&item.to_string());
          }
          res
        }
      }
      Value::Object(_) => String::from("[object Object]"),
      Value::Date(date) => date.to_string(),
      Value::Function(_) => String::from("function(){ [native code] }"),
      Value::Extend(ext_value) => ext_value.to_string(),
      Value::Keyword(_) => panic!("unexpected keyword token"),
    };
    write!(f, "{}", display_string)
  }
}

impl Serialize for Value {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: serde::Serializer,
  {
    match self {
      Value::Bool(v) => serializer.serialize_bool(*v),
      Value::Int(v) => serializer.serialize_i64(*v),
      Value::Float(v) => serializer.serialize_f64(*v),
      Value::String(v) => serializer.serialize_str(v),
      Value::Null => serializer.serialize_unit(),
      Value::Undefined => serializer.serialize_str("undefined"),
      Value::Array(v) => v.serialize(serializer),
      Value::Object(v) => v.serialize(serializer),
      Value::Keyword(v) => serializer.serialize_str(&v.to_string()),
      Value::Function(_) => serializer.serialize_str(&self.to_string()),
      Value::Extend(v) => serializer.serialize_str(&v.to_string()),
      Value::Date(datetime) => datetime.0.serialize(serializer),
    }
  }
}

pub type FuncHandle = Arc<
  dyn for<'a, 'b, 'c> Fn(
    &'a Option<RofValue>,
    Vec<RofValue>,
    &'b mut RofContext,
    &'c mut dyn Write,
  ) -> GenResult<RofValue>,
>;
#[derive(Clone)]
pub struct Function {
  pub this: Option<RofValue>,
  pub handle: FuncHandle,
}

impl Debug for Function {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "function (){{}}")
  }
}

impl Function {
  pub fn exec(
    &self,
    args: Vec<RofValue>,
    ctx: &mut RofContext,
    output: &mut dyn Write,
  ) -> GenResult<RofValue> {
    let handle = &self.handle;
    handle(&self.this, args, ctx, output)
  }
}

/** datetime */
#[derive(Clone, Debug)]
pub struct RofDateTime(DateTime<FixedOffset>);

impl Default for RofDateTime {
  fn default() -> Self {
    RofDateTime(Local::now().fixed_offset())
  }
}

impl Deref for RofDateTime {
  type Target = DateTime<FixedOffset>;
  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

impl<T: TimeZone> From<DateTime<T>> for RofDateTime {
  fn from(dt: DateTime<T>) -> Self {
    let dt: DateTime<FixedOffset> = dt.fixed_offset();
    Self(dt)
  }
}

pub fn extract_this_string(this: &Option<RofValue>) -> GenResult<Ref<String>> {
  if let Some(this_value) = this {
    Ref::filter_map(this_value.inner_value.lock().unwrap(), |v| {
      if let Value::String(str) = v {
        return Some(str);
      }
      None
    })
    .map_err(|_| RuntimeError::UnexpectedThis(this_value.location, String::from("string")).into())
  } else {
    Err(RuntimeError::UnexpectedThis((0, 0), String::from("string")).into())
  }
}

pub fn extract_this_array(this: &Option<RofValue>) -> GenResult<Ref<Vec<RofValue>>> {
  if let Some(this_value) = this {
    Ref::filter_map(this_value.inner_value.lock().unwrap(), |v| {
      if let Value::Array(arr) = v {
        return Some(arr);
      }
      None
    })
    .map_err(|_| RuntimeError::UnexpectedThis(this_value.location, String::from("array")).into())
  } else {
    Err(RuntimeError::UnexpectedThis((0, 0), String::from("array")).into())
  }
}

pub fn extract_this_object(this: &Option<RofValue>) -> GenResult<Ref<BTreeMap<String, RofValue>>> {
  if let Some(this_value) = this {
    Ref::filter_map(this_value.inner_value.lock().unwrap(), |v| {
      if let Value::Object(obj) = v {
        return Some(obj);
      }
      None
    })
    .map_err(|_| RuntimeError::UnexpectedThis(this_value.location, String::from("object")).into())
  } else {
    Err(RuntimeError::UnexpectedThis((0, 0), String::from("object")).into())
  }
}

pub fn extract_object_param(param: &RofValue) -> GenResult<Ref<BTreeMap<String, RofValue>>> {
  Ref::filter_map(param.inner_value.lock().unwrap(), |v| {
    if let Value::Object(obj) = v {
      return Some(obj);
    }
    None
  })
  .map_err(|_| {
    RuntimeError::InvalidArgument(
      param.location,
      String::from("the argument is not an object"),
    )
    .into()
  })
}

pub fn extract_this_extend(this: &Option<RofValue>) -> GenResult<Ref<Box<dyn RofDynValue>>> {
  if let Some(this_value) = this {
    Ref::filter_map(this_value.inner_value.lock().unwrap(), |v| {
      if let Value::Extend(ext_value) = v {
        return Some(ext_value);
      }
      None
    })
    .map_err(|_| {
      RuntimeError::UnexpectedThis(this_value.location, String::from("dyn value")).into()
    })
  } else {
    Err(RuntimeError::UnexpectedThis((0, 0), String::from("dyn value")).into())
  }
}

pub fn extract_this_date(this: &Option<RofValue>) -> GenResult<Ref<RofDateTime>> {
  if let Some(this_value) = this {
    Ref::filter_map(this_value.inner_value.lock().unwrap(), |v| {
      if let Value::Date(date) = v {
        return Some(date);
      }
      None
    })
    .map_err(|_| {
      RuntimeError::UnexpectedThis(this_value.location, String::from("datetime value")).into()
    })
  } else {
    Err(RuntimeError::UnexpectedThis((0, 0), String::from("datetime value")).into())
  }
}

#[derive(Debug, Default, Clone)]
pub struct RofValue {
  pub location: CodeRange,
  pub(crate) inner_value: Arc<Mutex<Value>>,
}

impl RofValue {
  // static methods
  pub fn undefined() -> RofValue {
    RofValue::from(Value::Undefined)
  }
  pub fn null() -> RofValue {
    RofValue::from(Value::Null)
  }
  // is methods
  pub fn is_undefined(&self) -> bool {
    matches!(self.inner_value.lock().unwrap().deref(), Value::Undefined)
  }
  pub fn is_nullish(&self) -> bool {
    matches!(
      self.inner_value.lock().unwrap().deref(),
      Value::Undefined | Value::Null
    )
  }
  pub fn is_primitive(&self) -> bool {
    matches!(
      self.inner_value.lock().unwrap().deref(),
      Value::Undefined
        | Value::Null
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::String(_)
    )
  }
  pub fn is_true(&self) -> bool {
    !self.is_false()
  }
  pub fn is_false(&self) -> bool {
    self.inner_value.lock().unwrap().deref().is_false()
  }
  pub fn is_array(&self) -> bool {
    matches!(self.inner_value.lock().unwrap().deref(), Value::Array(_))
  }
  pub fn is_fn(&self) -> bool {
    matches!(self.inner_value.lock().unwrap().deref(), Value::Function(_))
  }
  // as methods
  pub fn as_fn(&self) -> Option<Ref<Function>> {
    Ref::filter_map(self.inner_value.lock().unwrap(), |value| {
      if let Value::Function(fn_call) = value {
        return Some(fn_call);
      }
      None
    })
    .ok()
  }
  pub fn as_str(&self) -> Option<Ref<String>> {
    Ref::filter_map(self.inner_value.lock().unwrap(), |value| {
      if let Value::String(str) = value {
        return Some(str);
      }
      None
    })
    .ok()
  }
  pub fn as_f64(&self) -> Option<f64> {
    self.inner_value.lock().unwrap().as_f64()
  }
  // get
  pub fn get(&self, key: &RofValue, ctx: &mut RofContext) -> Option<RofValue> {
    ctx.set_position(key.location);
    let opt_value = match self.inner_value.lock().unwrap().deref() {
      Value::Object(obj) => {
        let key = key.to_string();
        if let Some(value) = obj.get(&key) {
          Some(value.clone())
        } else {
          if let Some(proto_handle) =
            OBJECT_PROTO_FUNCS.with_borrow(|fns| fns.get(key.as_str()).cloned())
          {
            return Some(
              Value::Function(Function {
                this: Some(self.clone()),
                handle: proto_handle,
              })
              .into(),
            );
          }
          None
        }
      }
      Value::Array(arr) => match key.inner_value.lock().unwrap().deref() {
        &Value::Int(index) => {
          if index >= 0 {
            arr.get(index as usize).cloned()
          } else {
            None
          }
        }
        Value::String(name) => {
          // static attributes
          if name == "length" {
            return Some(arr.len().into());
          }
          // prototype methods
          if let Some(proto_handle) =
            ARRAY_PROTO_FUNCS.with_borrow(|fns| fns.get(name.as_str()).cloned())
          {
            return Some(
              Value::Function(Function {
                this: Some(self.clone()),
                handle: proto_handle,
              })
              .into(),
            );
          }
          None
        }
        _ => None,
      },
      Value::String(str) => match key.inner_value.lock().unwrap().deref() {
        Value::String(name) => {
          // static attributes
          if name == "length" {
            let len: usize = str.chars().count();
            return Some(RofValue::from(len));
          }
          // prototype methods
          if let Some(proto_handle) =
            STRING_PROTO_FUNCS.with_borrow(|fns| fns.get(name.as_str()).cloned())
          {
            return Some(
              Value::Function(Function {
                this: Some(self.clone()),
                handle: proto_handle,
              })
              .into(),
            );
          }
          None
        }
        _ => None,
      },
      Value::Date(_) => match key.inner_value.lock().unwrap().deref() {
        Value::String(name) => {
          // prototype methods
          if let Some(proto_handle) =
            DATE_PROTO_FUNCS.with_borrow(|fns| fns.get(name.as_str()).cloned())
          {
            return Some(
              Value::Function(Function {
                this: Some(self.clone()),
                handle: proto_handle,
              })
              .into(),
            );
          }
          None
        }
        _ => None,
      },
      Value::Extend(ext_value) => ext_value.get(key, ctx),
      Value::Null => None,
      _ => None,
    };
    opt_value
  }
  // unshift
  pub fn unshift(&self, el: RofValue) {
    if let Value::Array(arr) = self.inner_value.lock().unwrap().deref() {
      let mut cur_arr = vec![el];
      cur_arr.extend_from_slice(arr);
      (*self.inner_value.lock().unwrap()) = Value::Array(cur_arr);
    }
  }
  // set value
  pub fn set_property(&self, prop: &RofValue, value: &RofValue) -> GenResult<()> {
    match self.inner_value.lock().unwrap().deref_mut() {
      Value::Object(obj) => {
        match prop.inner_value.lock().unwrap().deref() {
          Value::String(key) => {
            obj.insert(key.clone(), value.clone());
          }
          _ => {
            obj.insert(prop.to_string(), value.clone());
          }
        };
      }
      Value::Array(arr) => {
        match prop.inner_value.lock().unwrap().deref() {
          &Value::Int(index) => {
            if index >= 0 {
              arr[index as usize] = value.clone();
            }
          }
          _ => {
            // ignore
          }
        };
      }
      _ => {}
    }
    Ok(())
  }
  // parse from str
  pub fn from_str(code: &str, opt_ctx: Option<&mut RofContext>) -> GenResult<Self> {
    let mut expr = Expr::new();
    expr.parse(code)?;
    let typed_expr = expr.typed()?;
    let executor = ContextValueExecutor::try_from(typed_expr)?;
    let mut output: Vec<_> = vec![];
    let value = if let Some(ctx) = opt_ctx {
      executor.exec(ctx, &mut output)?
    } else {
      let mut ctx = RofContext::new();
      executor.exec(&mut ctx, &mut output)?
    };
    Ok(value)
  }
  // to json stringify value
  pub fn to_stringify_json(&self) -> GenResult<RofValue> {
    let value = match self.inner_value.lock().unwrap().deref() {
      Value::Undefined | Value::Function(_) | Value::Extend(_) => RofValue::undefined(),
      Value::Null => RofValue::from("null"),
      Value::Bool(_) | Value::Int(_) | Value::Date(_) => RofValue::from(self.to_string()),
      Value::Float(num) => {
        if num.is_infinite() || num.is_nan() {
          RofValue::from("null")
        } else {
          RofValue::from(num.to_string())
        }
      }
      Value::String(cur_str) => RofValue::from(escape_str_json(cur_str)),
      Value::Object(obj) => {
        let mut output = String::with_capacity(10);
        let mut is_first = true;
        output.push('{');
        for (key, value) in obj {
          let json_value = value.to_stringify_json()?;
          match json_value.inner_value.lock().unwrap().deref() {
            Value::Undefined => continue,
            Value::String(value_str) => {
              if !is_first {
                output.push_str(", ");
              } else {
                is_first = false;
              }
              output.push_str(&escape_str_json(key));
              output.push(':');
              output.push_str(value_str);
            }
            _ => unreachable!(
              "RofValue's to_stringify_json method must return a string or undefined value."
            ),
          };
        }
        output.push('}');
        RofValue::from(output)
      }
      Value::Array(arr) => {
        let mut output = String::with_capacity(10);
        let mut is_first = true;
        output.push('[');
        for item in arr {
          if !is_first {
            output.push_str(", ");
          } else {
            is_first = false;
          }
          let json_value = item.to_stringify_json()?;
          match json_value.inner_value.lock().unwrap().deref() {
            Value::Undefined => output.push_str("null"),
            Value::String(value_str) => {
              output.push_str(value_str);
            }
            _ => unreachable!(
              "RofValue's to_stringify_json method must return a string or undefined value."
            ),
          };
        }
        output.push(']');
        RofValue::from(output)
      }
      Value::Keyword(kw) => {
        return Err(
          RuntimeError::UnexpectedValue(self.location, format!("unexpected value {}", kw)).into(),
        );
      }
    };
    Ok(value)
  }
}

pub struct RofValueIntoIter {
  pub(crate) index: usize,
  pub(crate) inner: RofValueIntoIterInner,
}
pub enum RofValueIntoIterInner {
  String(std::vec::IntoIter<char>),
  Object(btree_map::IntoIter<String, RofValue>),
  Array(std::vec::IntoIter<RofValue>),
  Extend(Box<dyn Iterator<Item = RofValue>>),
}

impl Iterator for RofValueIntoIter {
  type Item = Vec<RofValue>;
  fn next(&mut self) -> Option<Self::Item> {
    match &mut self.inner {
      RofValueIntoIterInner::Object(obj_iter) => {
        if let Some((key, value)) = obj_iter.next() {
          Some(vec![value.clone(), RofValue::from(key.clone())])
        } else {
          None
        }
      }
      RofValueIntoIterInner::Array(arr_iter) => {
        if let Some(value) = arr_iter.next() {
          let cur_index = self.index;
          self.index += 1;
          Some(vec![value.clone(), RofValue::from(cur_index)])
        } else {
          None
        }
      }
      RofValueIntoIterInner::String(str_iter) => {
        if let Some(ch) = str_iter.next() {
          let cur_index = self.index;
          self.index += 1;
          Some(vec![RofValue::from(ch), RofValue::from(cur_index)])
        } else {
          None
        }
      }
      RofValueIntoIterInner::Extend(ext_iter) => {
        if let Some(value) = ext_iter.next() {
          let cur_index = self.index;
          self.index += 1;
          Some(vec![value.clone(), RofValue::from(cur_index)])
        } else {
          None
        }
      }
    }
  }
}

impl<'a> IntoIterator for &'a RofValue {
  type IntoIter = RofValueIntoIter;
  type Item = Vec<RofValue>;
  fn into_iter(self) -> Self::IntoIter {
    let inner = match self.inner_value.lock().unwrap().deref() {
      Value::Array(arr) => RofValueIntoIterInner::Array(arr.clone().into_iter()),
      Value::Object(obj) => RofValueIntoIterInner::Object(obj.clone().into_iter()),
      Value::String(str) => {
        RofValueIntoIterInner::String(str.chars().collect::<Vec<char>>().into_iter())
      }
      Value::Extend(ext_value) => {
        if ext_value.is_iterable() {
          return RofValueIntoIter {
            index: 0,
            inner: RofValueIntoIterInner::Extend(ext_value.as_iterator().unwrap()),
          };
        }
        panic!("the extend value {:?} is not iterable", ext_value);
      }
      _ => panic!("the value {:?} is not iterable", self),
    };
    RofValueIntoIter { index: 0, inner }
  }
}

pub type ExecutorHandle =
  Box<dyn for<'a, 'b> Fn(&'a mut RofContext, &'b mut dyn Write) -> GenResult<RofValue>>;
// dynamic value
pub enum ContextValue {
  Raw(RofValue),
  Dynamic(ExecutorHandle),
}

#[derive(Debug, Default)]
pub struct ContextValueExecutor {
  location: CodeRange,
  value: ContextValue,
}

impl From<ExecutorHandle> for ContextValue {
  fn from(handle: ExecutorHandle) -> Self {
    Self::Dynamic(handle)
  }
}

impl From<RofValue> for ContextValue {
  fn from(value: RofValue) -> Self {
    Self::Raw(value)
  }
}

impl From<ContextValue> for ContextValueExecutor {
  fn from(value: ContextValue) -> Self {
    ContextValueExecutor {
      location: (0, 0),
      value,
    }
  }
}

impl<T: Into<ContextValue>> From<(T, CodeRange)> for ContextValueExecutor {
  fn from((value, location): (T, CodeRange)) -> Self {
    ContextValueExecutor {
      value: value.into(),
      location,
    }
  }
}

impl Debug for ContextValue {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "")
  }
}

impl Default for ContextValue {
  fn default() -> Self {
    ContextValue::Raw(RofValue::from(Value::Undefined))
  }
}

impl ContextValueExecutor {
  pub(crate) fn exec(&self, ctx: &mut RofContext, output: &mut dyn Write) -> GenResult<RofValue> {
    let mut value = match &self.value {
      ContextValue::Raw(value) => value.clone(),
      ContextValue::Dynamic(handle) => handle(ctx, output)?,
    };
    // clone location
    value.location = self.location;
    // return value
    Ok(value)
  }
  pub(crate) fn get_pos(&self) -> CodeRange {
    self.location
  }
}
// bool
impl From<bool> for Value {
  fn from(value: bool) -> Self {
    Value::Bool(value)
  }
}

// impl int types for value
macro_rules! impl_int_for_value {
  ($($t:ident),*) => {
    $(
      impl From<$t> for Value{
        fn from(v: $t) -> Value {
          Value::Int(v as i64)
        }
      }
    )*
  };
}

// impl float types for value
macro_rules! impl_float_for_value {
  ($($t:ident),*) => {
    $(
      impl From<$t> for Value{
        fn from(v: $t) -> Value {
          Value::Float(v as f64)
        }
      }
    )*
  };
}

// i8,i16,i32,i64,isize
impl_int_for_value!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128, usize);
impl_float_for_value!(f32, f64);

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

impl From<char> for Value {
  fn from(value: char) -> Self {
    Value::from(value.to_string())
  }
}

impl From<&char> for Value {
  fn from(value: &char) -> Self {
    Value::from(value.to_string())
  }
}

// array
impl<T: Into<Value>> From<Vec<T>> for Value {
  fn from(value: Vec<T>) -> Self {
    Value::Array(value.into_iter().map(|v| RofValue::from(v)).collect())
  }
}

impl<T: Into<Value> + Clone> From<&[T]> for Value {
  fn from(value: &[T]) -> Self {
    Value::Array(value.iter().map(|v| RofValue::from(v.clone())).collect())
  }
}

impl From<Vec<RofValue>> for Value {
  fn from(arr: Vec<RofValue>) -> Self {
    Value::Array(arr)
  }
}

// object
impl<T: Into<Value>> From<BTreeMap<String, T>> for Value {
  fn from(obj: BTreeMap<String, T>) -> Self {
    Value::Object(
      obj
        .into_iter()
        .map(|v| (v.0, RofValue::from(v.1)))
        .collect(),
    )
  }
}

impl From<BTreeMap<String, RofValue>> for Value {
  fn from(obj: BTreeMap<String, RofValue>) -> Self {
    Value::Object(obj)
  }
}

// function
impl From<FuncHandle> for Value {
  fn from(func: FuncHandle) -> Self {
    Value::Function(Function {
      this: None,
      handle: func,
    })
  }
}

impl<T: TimeZone> From<DateTime<T>> for Value {
  fn from(dt: DateTime<T>) -> Self {
    Value::Date(RofDateTime::from(dt))
  }
}
