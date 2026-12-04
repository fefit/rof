use core::f64;
use std::{
  borrow::Cow,
  cell::{Ref, RefCell, RefMut},
  collections::{btree_map, BTreeMap, HashMap},
  convert::TryFrom,
  fmt::{Debug, Display},
  io::Write,
  ops::{Deref, DerefMut},
  rc::Rc,
  sync::{Arc, OnceLock},
  vec,
};

use chrono::{DateTime, FixedOffset, Local, TimeZone};
use impls::{RofDynValue, StrictEq, StrictNotEq, ToNumber};
use lazy_static::lazy_static;
use serde::Serialize;

use crate::{
  constants::{
    FALSE_BYTES, FUNCTION_TOSTRING_BYTES, GLOBAL_EMPTY_BYTES, NULL_BYTES, OBJECT_TOSTRING_BYTES,
    TRUE_BYTES, UNDEFINED_BYTES,
  },
  context::RofContext,
  escape::{HtmlEscapeWriter, AutoEscape},
  error::RuntimeError,
  expr::{code::{exec_tape, tape_has_include, tape_may_assign, ExprOp}, typed::KeywordType, Expr},
  func::{
    array::array_proto_funcs, date::date_proto_funcs, object::object_proto_funcs,
    registry::bind_custom_func, string::string_proto_funcs, FuncType,
  },
  types::{CodeRange, GenResult},
};

pub mod extend;
pub mod impls;
pub mod rof_str;
pub mod ser;

pub use rof_str::RofStr;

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
  String(RofStr),
  Array(Rc<Vec<RofValue>>),
  Object(BTreeMap<RofStr, RofValue>),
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
      Value::String(s) => Cow::Borrowed(s.as_bytes()),
      Value::Array(arr) => {
        let total = arr.len();
        if total == 0 {
          Cow::Borrowed(&GLOBAL_EMPTY_BYTES)
        } else {
          let mut bytes = arr[0].borrow().deref().as_bytes().to_vec();
          if total > 1 {
            for item in &arr[1..] {
              bytes.push(b',');
              bytes.extend_from_slice(&item.borrow().deref().as_bytes());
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

  pub fn write_raw<W: Write + ?Sized>(&self, writer: &mut W) -> std::io::Result<()> {
    match self {
      Value::Undefined => writer.write_all(UNDEFINED_BYTES),
      Value::Null => writer.write_all(NULL_BYTES),
      Value::Bool(bl) => writer.write_all(if *bl { TRUE_BYTES } else { FALSE_BYTES }),
      Value::Int(num) => write_i64(writer, *num),
      Value::Float(num) => write!(writer, "{}", num),
      Value::String(s) => writer.write_all(s.as_bytes()),
      Value::Array(arr) => {
        if arr.is_empty() {
          return Ok(());
        }
        arr[0].write_raw(writer)?;
        for item in arr.iter().skip(1) {
          writer.write_all(b",")?;
          item.write_raw(writer)?;
        }
        Ok(())
      }
      Value::Object(_) => writer.write_all(OBJECT_TOSTRING_BYTES),
      Value::Function(_) => writer.write_all(FUNCTION_TOSTRING_BYTES),
      Value::Date(dt) => write!(writer, "{}", dt.0),
      Value::Extend(ext_value) => writer.write_all(ext_value.to_string().as_bytes()),
      Value::Keyword(_) => panic!("unexpected keyword token"),
    }
  }
}

impl Display for Value {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Value::Undefined => f.write_str("undefined"),
      Value::Null => f.write_str("null"),
      Value::Bool(bl) => Display::fmt(bl, f),
      Value::Int(num) => Display::fmt(num, f),
      Value::Float(num) => Display::fmt(num, f),
      Value::String(s) => f.write_str(s.as_str()),
      Value::Array(arr) => {
        let total = arr.len();
        if total == 0 {
          Ok(())
        } else if total == 1 {
          Display::fmt(&arr[0], f)
        } else {
          Display::fmt(&arr[0], f)?;
          for item in &arr[1..] {
            f.write_str(",")?;
            Display::fmt(item, f)?;
          }
          Ok(())
        }
      }
      Value::Object(_) => f.write_str("[object Object]"),
      Value::Date(date) => Display::fmt(&date.0, f),
      Value::Function(_) => f.write_str("function(){ [native code] }"),
      Value::Extend(ext_value) => f.write_str(&ext_value.to_string()),
      Value::Keyword(_) => panic!("unexpected keyword token"),
    }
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
      Value::String(v) => serializer.serialize_str(v.as_str()),
      Value::Null => serializer.serialize_unit(),
      Value::Undefined => serializer.serialize_str("undefined"),
      Value::Array(v) => v.as_slice().serialize(serializer),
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
  ) -> GenResult<RofValue>
    + Send
    + Sync,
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

#[derive(Clone, Debug)]
enum InlineValue {
  Undefined,
  Null,
  Bool(bool),
  Int(i64),
  Float(f64),
  String(RofStr),
  Keyword(KeywordType),
}

impl InlineValue {
  fn to_value(&self) -> Value {
    match self {
      InlineValue::Undefined => Value::Undefined,
      InlineValue::Null => Value::Null,
      InlineValue::Bool(v) => Value::Bool(*v),
      InlineValue::Int(v) => Value::Int(*v),
      InlineValue::Float(v) => Value::Float(*v),
      InlineValue::String(v) => Value::String(v.clone()),
      InlineValue::Keyword(v) => Value::Keyword(*v),
    }
  }
}

/// Read-only heap value. The first mutation clones into a `RefCell`.
struct FrozenInner {
  value: Value,
  upgraded: OnceLock<Rc<RefCell<Value>>>,
}

impl FrozenInner {
  fn new(value: Value) -> Rc<Self> {
    Rc::new(Self {
      value,
      upgraded: OnceLock::new(),
    })
  }

  fn upgrade(&self) -> &Rc<RefCell<Value>> {
    self
      .upgraded
      .get_or_init(|| Rc::new(RefCell::new(self.value.clone())))
  }
}

impl Debug for FrozenInner {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    if let Some(rc) = self.upgraded.get() {
      Debug::fmt(rc.borrow().deref(), f)
    } else {
      Debug::fmt(&self.value, f)
    }
  }
}

#[derive(Clone, Debug)]
enum Slot {
  Inline(InlineValue),
  Frozen(Rc<FrozenInner>),
  Shared(Rc<RefCell<Value>>),
}

/// Borrowed view of a value. Inline scalars are copied into a local `Value`;
/// frozen containers expose `&Value` until the first mutation.
pub struct ValueRef<'a> {
  inner: ValueRefInner<'a>,
}

enum ValueRefInner<'a> {
  Guard(Ref<'a, Value>),
  Frozen(&'a Value),
  Local(Value),
}

impl Deref for ValueRef<'_> {
  type Target = Value;
  fn deref(&self) -> &Value {
    match &self.inner {
      ValueRefInner::Guard(g) => g,
      ValueRefInner::Frozen(v) => v,
      ValueRefInner::Local(v) => v,
    }
  }
}

#[derive(Debug, Clone)]
pub struct RofValue {
  pub location: CodeRange,
  slot: Slot,
}

impl Default for RofValue {
  fn default() -> Self {
    RofValue::undefined()
  }
}

pub(crate) fn write_i64<W: Write + ?Sized>(writer: &mut W, n: i64) -> std::io::Result<()> {
  if n == 0 {
    return writer.write_all(b"0");
  }
  let mut buf = [0u8; 20];
  let mut i = 20;
  let neg = n < 0;
  let mut v = n.unsigned_abs();
  while v > 0 {
    i -= 1;
    buf[i] = b'0' + (v % 10) as u8;
    v /= 10;
  }
  if neg {
    i -= 1;
    buf[i] = b'-';
  }
  writer.write_all(&buf[i..])
}

fn shared_ref(value: &RofValue) -> GenResult<Ref<'_, Value>> {
  match &value.slot {
    Slot::Shared(rc) => Ok(rc.borrow()),
    Slot::Frozen(inner) => Ok(inner.upgrade().borrow()),
    Slot::Inline(_) => Err(
      RuntimeError::UnexpectedThis(value.location, String::from("heap value")).into(),
    ),
  }
}

fn write_value_object_path<W: Write + ?Sized>(
  cur: &RofValue,
  keys: &[RofStr],
  writer: &mut W,
  mode: AutoEscape,
  optional: bool,
) -> Option<std::io::Result<()>> {
  if optional && cur.is_nullish() {
    return Some(Ok(()));
  }
  let g = cur.borrow();
  let Value::Object(obj) = g.deref() else {
    return None;
  };
  let (key, rest) = keys.split_first()?;
  let next = obj.get(key.as_str())?;
  if rest.is_empty() {
    return Some(next.write_rendered(writer, mode));
  }
  write_value_object_path(next, rest, writer, mode, optional)
}

fn value_path_is_true(cur: &RofValue, keys: &[RofStr], optional: bool) -> Option<bool> {
  if optional && cur.is_nullish() {
    return Some(false);
  }
  let g = cur.borrow();
  let Value::Object(obj) = g.deref() else {
    return None;
  };
  let (key, rest) = keys.split_first()?;
  let next = obj.get(key.as_str())?;
  if rest.is_empty() {
    return Some(next.is_true());
  }
  value_path_is_true(next, rest, optional)
}

fn own_value_path(cur: &RofValue, keys: &[RofStr], optional: bool) -> Option<RofValue> {
  if optional && cur.is_nullish() {
    return Some(RofValue::undefined());
  }
  let g = cur.borrow();
  let Value::Object(obj) = g.deref() else {
    return None;
  };
  let (key, rest) = keys.split_first()?;
  let next = obj.get(key.as_str())?;
  if rest.is_empty() {
    return Some(next.clone());
  }
  own_value_path(next, rest, optional)
}

pub fn extract_this_string(this: &Option<RofValue>) -> GenResult<RofStr> {
  if let Some(this_value) = this {
    this_value.as_rof_str().ok_or_else(|| {
      RuntimeError::UnexpectedThis(this_value.location, String::from("string")).into()
    })
  } else {
    Err(RuntimeError::UnexpectedThis((0, 0), String::from("string")).into())
  }
}

pub fn extract_this_array(this: &Option<RofValue>) -> GenResult<Ref<'_, [RofValue]>> {
  if let Some(this_value) = this {
    Ref::filter_map(shared_ref(this_value)?, |v| {
      if let Value::Array(arr) = v {
        return Some(arr.as_slice());
      }
      None
    })
    .map_err(|_| RuntimeError::UnexpectedThis(this_value.location, String::from("array")).into())
  } else {
    Err(RuntimeError::UnexpectedThis((0, 0), String::from("array")).into())
  }
}

pub fn extract_this_object(this: &Option<RofValue>) -> GenResult<Ref<'_, BTreeMap<RofStr, RofValue>>> {
  if let Some(this_value) = this {
    Ref::filter_map(shared_ref(this_value)?, |v| {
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

pub fn extract_object_param(param: &RofValue) -> GenResult<Ref<'_, BTreeMap<RofStr, RofValue>>> {
  Ref::filter_map(shared_ref(param)?, |v| {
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

pub fn extract_this_extend(this: &Option<RofValue>) -> GenResult<Ref<'_, Box<dyn RofDynValue>>> {
  if let Some(this_value) = this {
    Ref::filter_map(shared_ref(this_value)?, |v| {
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

pub fn extract_this_date(this: &Option<RofValue>) -> GenResult<Ref<'_, RofDateTime>> {
  if let Some(this_value) = this {
    Ref::filter_map(shared_ref(this_value)?, |v| {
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

impl RofValue {
  pub(crate) fn from_value(value: Value) -> Self {
    let slot = match value {
      Value::Undefined => Slot::Inline(InlineValue::Undefined),
      Value::Null => Slot::Inline(InlineValue::Null),
      Value::Bool(v) => Slot::Inline(InlineValue::Bool(v)),
      Value::Int(v) => Slot::Inline(InlineValue::Int(v)),
      Value::Float(v) => Slot::Inline(InlineValue::Float(v)),
      Value::String(v) => Slot::Inline(InlineValue::String(v)),
      Value::Keyword(v) => Slot::Inline(InlineValue::Keyword(v)),
      other => Slot::Frozen(FrozenInner::new(other)),
    };
    RofValue {
      location: (0, 0),
      slot,
    }
  }
  fn into_value(&self) -> Value {
    match &self.slot {
      Slot::Inline(v) => v.to_value(),
      Slot::Frozen(inner) => {
        if let Some(rc) = inner.upgraded.get() {
          rc.borrow().clone()
        } else {
          inner.value.clone()
        }
      }
      Slot::Shared(rc) => rc.borrow().clone(),
    }
  }
  fn ensure_shared(&self) -> RofValue {
    match &self.slot {
      Slot::Shared(_) => self.clone(),
      Slot::Frozen(inner) => RofValue {
        location: self.location,
        slot: Slot::Shared(inner.upgrade().clone()),
      },
      Slot::Inline(v) => RofValue {
        location: self.location,
        slot: Slot::Shared(Rc::new(RefCell::new(v.to_value()))),
      },
    }
  }
  pub(crate) fn assign_from(&self, rhs: &RofValue) {
    match &self.slot {
      Slot::Shared(rc) => *rc.borrow_mut() = rhs.into_value(),
      Slot::Frozen(_) => *self.borrow_mut() = rhs.into_value(),
      Slot::Inline(_) => {}
    }
  }
  // static methods
  pub fn undefined() -> RofValue {
    RofValue {
      location: (0, 0),
      slot: Slot::Inline(InlineValue::Undefined),
    }
  }
  pub fn null() -> RofValue {
    RofValue {
      location: (0, 0),
      slot: Slot::Inline(InlineValue::Null),
    }
  }
  // borrow value
  pub fn borrow(&self) -> ValueRef<'_> {
    match &self.slot {
      Slot::Shared(rc) => ValueRef {
        inner: ValueRefInner::Guard(rc.borrow()),
      },
      Slot::Frozen(inner) => {
        if let Some(rc) = inner.upgraded.get() {
          ValueRef {
            inner: ValueRefInner::Guard(rc.borrow()),
          }
        } else {
          ValueRef {
            inner: ValueRefInner::Frozen(&inner.value),
          }
        }
      }
      Slot::Inline(v) => ValueRef {
        inner: ValueRefInner::Local(v.to_value()),
      },
    }
  }
  pub fn borrow_mut(&self) -> RefMut<'_, Value> {
    match &self.slot {
      Slot::Shared(rc) => rc.borrow_mut(),
      Slot::Frozen(inner) => inner.upgrade().borrow_mut(),
      Slot::Inline(_) => panic!("borrow_mut on inline scalar"),
    }
  }
  // is methods
  pub fn is_undefined(&self) -> bool {
    matches!(self.borrow().deref(), Value::Undefined)
  }
  pub fn is_safe_output(&self) -> bool {
    match self.borrow().deref() {
      Value::Extend(ext) => ext.as_any().downcast_ref::<extend::SafeOutput>().is_some(),
      _ => false,
    }
  }
  /// Mark this value as trusted HTML/text so auto-escape will not rewrite it.
  pub fn into_safe(self) -> RofValue {
    if self.is_safe_output() {
      return self;
    }
    extend::SafeOutput(self).into()
  }
  pub fn write_raw<W: Write + ?Sized>(&self, writer: &mut W) -> std::io::Result<()> {
    self.borrow().write_raw(writer)
  }
  pub fn append_to(&self, buf: &mut String) {
    match self.borrow().deref() {
      Value::String(s) => buf.push_str(s.as_str()),
      other => {
        use std::fmt::Write;
        let _ = write!(buf, "{}", other);
      }
    }
  }
  pub(crate) fn write_rendered<W: Write + ?Sized>(
    &self,
    writer: &mut W,
    mode: AutoEscape,
  ) -> std::io::Result<()> {
    match mode {
      AutoEscape::None => self.write_raw(writer),
      AutoEscape::Html => self.write_html(writer),
    }
  }

  fn write_html<W: Write + ?Sized>(&self, writer: &mut W) -> std::io::Result<()> {
    {
      let borrowed = self.borrow();
      match borrowed.deref() {
        Value::String(s) => {
          return crate::escape::write_html_escaped(writer, s.as_bytes());
        }
        Value::Int(num) => return write_i64(writer, *num),
        Value::Bool(bl) => {
          return writer.write_all(if *bl { TRUE_BYTES } else { FALSE_BYTES });
        }
        Value::Null => return writer.write_all(NULL_BYTES),
        Value::Undefined => return writer.write_all(UNDEFINED_BYTES),
        Value::Float(num) => return write!(writer, "{}", num),
        Value::Extend(ext) => {
          if let Some(safe) = ext.as_any().downcast_ref::<extend::SafeOutput>() {
            return safe.0.write_raw(writer);
          }
          let text = ext.to_string();
          return crate::escape::write_html_escaped(writer, text.as_bytes());
        }
        _ => {}
      }
    }
    self.write_raw(&mut HtmlEscapeWriter { inner: writer })
  }

  pub(crate) fn write_object_field<W: Write + ?Sized>(
    &self,
    name: &str,
    writer: &mut W,
    mode: AutoEscape,
  ) -> Option<std::io::Result<()>> {
    let g = self.borrow();
    if let Value::Object(obj) = g.deref() {
      return obj.get(name).map(|value| value.write_rendered(writer, mode));
    }
    None
  }

  pub(crate) fn own_field(&self, name: &str) -> Option<RofValue> {
    let g = self.borrow();
    if let Value::Object(obj) = g.deref() {
      return obj.get(name).cloned();
    }
    None
  }

  /// Walk `keys` and clone only the leaf. Intermediate objects stay borrowed.
  pub(crate) fn own_path(&self, keys: &[RofStr], optional: bool) -> Option<RofValue> {
    if keys.is_empty() {
      return Some(self.clone());
    }
    own_value_path(self, keys, optional)
  }

  pub(crate) fn as_i64(&self) -> Option<i64> {
    match &self.slot {
      Slot::Inline(InlineValue::Int(n)) => Some(*n),
      Slot::Inline(InlineValue::Bool(b)) => Some(i64::from(*b)),
      Slot::Frozen(inner) => match inner.upgraded.get() {
        Some(rc) => match rc.borrow().deref() {
          Value::Int(n) => Some(*n),
          Value::Bool(b) => Some(i64::from(*b)),
          _ => None,
        },
        None => match &inner.value {
          Value::Int(n) => Some(*n),
          Value::Bool(b) => Some(i64::from(*b)),
          _ => None,
        },
      },
      Slot::Shared(rc) => match rc.borrow().deref() {
        Value::Int(n) => Some(*n),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
      },
      _ => None,
    }
  }

  pub(crate) fn write_object_path<W: Write + ?Sized>(
    &self,
    keys: &[RofStr],
    writer: &mut W,
    mode: AutoEscape,
    optional: bool,
  ) -> Option<std::io::Result<()>> {
    if keys.is_empty() {
      return Some(self.write_rendered(writer, mode));
    }
    write_value_object_path(self, keys, writer, mode, optional)
  }

  pub(crate) fn path_is_true(&self, keys: &[RofStr], optional: bool) -> Option<bool> {
    if keys.is_empty() {
      return Some(self.is_true());
    }
    value_path_is_true(self, keys, optional)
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
  pub fn is_true(&self) -> bool {
    !self.is_false()
  }
  pub fn is_false(&self) -> bool {
    self.borrow().deref().is_false()
  }
  pub fn is_array(&self) -> bool {
    matches!(self.borrow().deref(), Value::Array(_))
  }
  /// Snapshot an iterable without cloning the whole array vector.
  pub(crate) fn iter_entries(&self) -> Option<RofEntryIter> {
    match self.borrow().deref() {
      Value::Array(arr) => Some(RofEntryIter {
        inner: RofEntryInner::Array {
          items: Rc::clone(arr),
          pos: 0,
        },
        index: 0,
      }),
      Value::Object(obj) => Some(RofEntryIter {
        inner: RofEntryInner::Object(obj.clone().into_iter()),
        index: 0,
      }),
      Value::String(s) => Some(RofEntryIter {
        inner: RofEntryInner::String(s.chars().collect::<Vec<char>>().into_iter()),
        index: 0,
      }),
      Value::Extend(ext_value) => {
        if ext_value.is_iterable() {
          Some(RofEntryIter {
            inner: RofEntryInner::Extend(ext_value.as_iterator().unwrap()),
            index: 0,
          })
        } else {
          None
        }
      }
      _ => None,
    }
  }
  pub fn is_fn(&self) -> bool {
    matches!(self.borrow().deref(), Value::Function(_))
  }
  // as methods
  pub fn as_fn(&self) -> Option<Function> {
    match self.borrow().deref() {
      Value::Function(fn_call) => Some(fn_call.clone()),
      _ => None,
    }
  }
  pub fn as_rof_str(&self) -> Option<RofStr> {
    match self.borrow().deref() {
      Value::String(s) => Some(s.clone()),
      _ => None,
    }
  }
  pub fn as_str(&self) -> Option<RofStr> {
    self.as_rof_str()
  }
  pub fn to_key(&self) -> RofStr {
    match self.borrow().deref() {
      Value::String(s) => s.clone(),
      _ => RofStr::from(self.to_string()),
    }
  }
  pub fn as_f64(&self) -> Option<f64> {
    self.borrow().as_f64()
  }
  pub(crate) fn bump_number(&self, delta: i64) -> (RofValue, RofValue) {
    let n = self.to_number();
    let borrowed = n.borrow();
    match borrowed.deref() {
      Value::Int(a) => {
        let a = *a;
        drop(borrowed);
        (RofValue::from(a), RofValue::from(a + delta))
      }
      Value::Float(a) => {
        let a = *a;
        drop(borrowed);
        (RofValue::from(a), RofValue::from(a + delta as f64))
      }
      _ => unreachable!("to_number must return a number"),
    }
  }
  pub fn get_index(&self, index: i64) -> Option<RofValue> {
    match self.borrow().deref() {
      Value::Array(arr) if index >= 0 => arr.get(index as usize).cloned(),
      _ => None,
    }
  }

  /// Property lookup by interned/string name without boxing a `RofValue` key.
  pub fn get_named(&self, name: &str, ctx: &mut RofContext) -> Option<RofValue> {
    enum Kind {
      Object,
      Array,
      String,
      Date,
      Extend,
    }
    let kind = {
      let borrowed = self.borrow();
      match borrowed.deref() {
        Value::Object(obj) => {
          if let Some(value) = obj.get(name) {
            return Some(value.clone());
          }
          Kind::Object
        }
        Value::Array(arr) => {
          if name == "length" {
            return Some(arr.len().into());
          }
          Kind::Array
        }
        Value::String(s) => {
          if name == "length" {
            return Some(RofValue::from(s.chars().count()));
          }
          Kind::String
        }
        Value::Date(_) => Kind::Date,
        Value::Extend(_) => Kind::Extend,
        Value::Null => return None,
        _ => return None,
      }
    };
    match kind {
      Kind::Object => {
        if let Some(custom) = ctx.get_custom_fn(FuncType::ObjectProto, name) {
          return Some(bind_custom_func(Some(self.clone()), custom));
        }
        object_proto_funcs().get(name).cloned().map(|handle| {
          Value::Function(Function {
            this: Some(self.clone()),
            handle,
          })
          .into()
        })
      }
      Kind::Array => {
        if let Some(custom) = ctx.get_custom_fn(FuncType::ArrayProto, name) {
          return Some(bind_custom_func(Some(self.clone()), custom));
        }
        array_proto_funcs().get(name).cloned().map(|handle| {
          Value::Function(Function {
            this: Some(self.clone()),
            handle,
          })
          .into()
        })
      }
      Kind::String => {
        if let Some(custom) = ctx.get_custom_fn(FuncType::StringProto, name) {
          return Some(bind_custom_func(Some(self.clone()), custom));
        }
        string_proto_funcs().get(name).cloned().map(|handle| {
          Value::Function(Function {
            this: Some(self.clone()),
            handle,
          })
          .into()
        })
      }
      Kind::Date => {
        if let Some(custom) = ctx.get_custom_fn(FuncType::DateProto, name) {
          return Some(bind_custom_func(Some(self.clone()), custom));
        }
        date_proto_funcs().get(name).cloned().map(|handle| {
          Value::Function(Function {
            this: Some(self.clone()),
            handle,
          })
          .into()
        })
      }
      Kind::Extend => {
        let key = RofValue::from(name);
        match self.borrow().deref() {
          Value::Extend(ext) => ext.get(&key, ctx),
          _ => None,
        }
      }
    }
  }

  pub(crate) fn access_prop(
    &self,
    name: &RofStr,
    optional: bool,
    is_assign: bool,
    obj_pos: CodeRange,
    ctx: &mut RofContext,
  ) -> GenResult<RofValue> {
    if optional {
      if self.is_nullish() {
        return Ok(RofValue::undefined());
      }
      return Ok(
        self
          .get_named(name.as_str(), ctx)
          .unwrap_or_else(RofValue::undefined),
      );
    }
    if is_assign {
      if self.is_nullish() {
        return Err(RuntimeError::SetPropertyNullish(obj_pos, self.to_string()).into());
      }
      if let Some(value) = self.get_named(name.as_str(), ctx) {
        if value.is_fn() {
          return Ok(value);
        }
      }
      return self.share_field(name);
    }
    if self.is_nullish() {
      return Err(RuntimeError::GetPropertyNullish(obj_pos, self.to_string()).into());
    }
    Ok(
      self
        .get_named(name.as_str(), ctx)
        .unwrap_or_else(RofValue::undefined),
    )
  }

  fn share_field(&self, name: &RofStr) -> GenResult<RofValue> {
    self.share_object_field(name)
  }

  fn share_object_field(&self, name: &RofStr) -> GenResult<RofValue> {
    match &self.slot {
      Slot::Shared(_) | Slot::Frozen(_) => {
        let mut g = self.borrow_mut();
        match g.deref_mut() {
          Value::Object(obj) => {
            if let Some(cur) = obj.get(name) {
              let shared = cur.ensure_shared();
              obj.insert(name.clone(), shared.clone());
              return Ok(shared);
            }
            let undef = RofValue {
              location: (0, 0),
              slot: Slot::Shared(Rc::new(RefCell::new(Value::Undefined))),
            };
            obj.insert(name.clone(), undef.clone());
            Ok(undef)
          }
          _ => Ok(RofValue::undefined()),
        }
      }
      Slot::Inline(_) => Ok(RofValue::undefined()),
    }
  }

  pub(crate) fn share_property(&self, key: &RofValue) -> GenResult<RofValue> {
    let index = match key.borrow().deref() {
      Value::Int(i) => Some(*i),
      _ => None,
    };
    if index.is_none() {
      return self.share_object_field(&key.to_key());
    }
    match &self.slot {
      Slot::Shared(_) | Slot::Frozen(_) => {
        let mut g = self.borrow_mut();
        match g.deref_mut() {
          Value::Array(arr) => {
            if let Some(index) = index {
              if index >= 0 {
                let i = index as usize;
                let arr = Rc::make_mut(arr);
                if i < arr.len() {
                  let shared = arr[i].ensure_shared();
                  arr[i] = shared.clone();
                  return Ok(shared);
                }
              }
            }
            Ok(RofValue::undefined())
          }
          Value::Object(_) => {
            drop(g);
            self.share_object_field(&key.to_key())
          }
          _ => Ok(RofValue::undefined()),
        }
      }
      Slot::Inline(_) => Ok(RofValue::undefined()),
    }
  }

  pub(crate) fn write_named<W: Write + ?Sized>(
    &self,
    name: &str,
    writer: &mut W,
    mode: AutoEscape,
    ctx: &mut RofContext,
  ) -> GenResult<()> {
    if let Some(written) = self.write_object_field(name, writer, mode) {
      written?;
      return Ok(());
    }
    if let Some(value) = self.get_named(name, ctx) {
      value.write_rendered(writer, mode)?;
    } else {
      Value::Undefined.write_raw(writer)?;
    }
    Ok(())
  }

  // get
  pub fn get(&self, key: &RofValue, ctx: &mut RofContext) -> Option<RofValue> {
    ctx.set_position(key.location);
    if matches!(self.borrow().deref(), Value::Array(_)) {
      match key.borrow().deref() {
        Value::Int(index) => return self.get_index(*index),
        Value::String(name) => return self.get_named(name.as_str(), ctx),
        _ => return None,
      }
    }
    if matches!(self.borrow().deref(), Value::Extend(_)) {
      return match self.borrow().deref() {
        Value::Extend(ext) => ext.get(key, ctx),
        _ => None,
      };
    }
    match key.borrow().deref() {
      Value::String(name) => self.get_named(name.as_str(), ctx),
      _ => self.get_named(key.to_key().as_str(), ctx),
    }
  }
  // unshift
  pub fn unshift(&self, el: RofValue) {
    if let Value::Array(arr) = self.borrow_mut().deref_mut() {
      Rc::make_mut(arr).insert(0, el);
    }
  }
  // set value
  pub fn set_property(&self, prop: &RofValue, value: &RofValue) -> GenResult<()> {
    match self.borrow_mut().deref_mut() {
      Value::Object(obj) => {
        match prop.borrow().deref() {
          Value::String(key) => {
            obj.insert(key.clone(), value.clone());
          }
          _ => {
            obj.insert(RofStr::from(prop.to_string()), value.clone());
          }
        };
      }
      Value::Array(arr) => {
        match prop.borrow().deref() {
          &Value::Int(index) => {
            if index >= 0 {
              let i = index as usize;
              let arr = Rc::make_mut(arr);
              if i < arr.len() {
                arr[i] = value.clone();
              }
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
    let value = match self.borrow().deref() {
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
          match json_value.borrow().deref() {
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
        for item in arr.iter() {
          if !is_first {
            output.push_str(", ");
          } else {
            is_first = false;
          }
          let json_value = item.to_stringify_json()?;
          match json_value.borrow().deref() {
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
  Object(btree_map::IntoIter<RofStr, RofValue>),
  Array { items: Rc<Vec<RofValue>>, pos: usize },
  Extend(Box<dyn Iterator<Item = RofValue>>),
}

/// Loop binding key: array/string index, or object property name.
pub(crate) enum LoopKey {
  Index(usize),
  Name(RofStr),
}

impl LoopKey {
  pub(crate) fn into_value(self) -> RofValue {
    match self {
      LoopKey::Index(i) => RofValue::from(i),
      LoopKey::Name(s) => RofValue::from(s),
    }
  }
}

pub(crate) struct RofEntryIter {
  inner: RofEntryInner,
  index: usize,
}

enum RofEntryInner {
  Array { items: Rc<Vec<RofValue>>, pos: usize },
  Object(btree_map::IntoIter<RofStr, RofValue>),
  String(std::vec::IntoIter<char>),
  Extend(Box<dyn Iterator<Item = RofValue>>),
}

impl Iterator for RofEntryIter {
  type Item = (RofValue, LoopKey, usize);
  fn next(&mut self) -> Option<Self::Item> {
    match &mut self.inner {
      RofEntryInner::Array { items, pos } => {
        if *pos >= items.len() {
          return None;
        }
        let value = items[*pos].clone();
        let i = *pos;
        *pos += 1;
        Some((value, LoopKey::Index(i), i))
      }
      RofEntryInner::Object(iter) => {
        let (key, value) = iter.next()?;
        let i = self.index;
        self.index += 1;
        Some((value, LoopKey::Name(key), i))
      }
      RofEntryInner::String(chars) => {
        let ch = chars.next()?;
        let i = self.index;
        self.index += 1;
        Some((RofValue::from(ch), LoopKey::Index(i), i))
      }
      RofEntryInner::Extend(iter) => {
        let value = iter.next()?;
        let i = self.index;
        self.index += 1;
        Some((value, LoopKey::Index(i), i))
      }
    }
  }
}

impl Iterator for RofValueIntoIter {
  type Item = Vec<RofValue>;
  fn next(&mut self) -> Option<Self::Item> {
    match &mut self.inner {
      RofValueIntoIterInner::Object(obj_iter) => {
        if let Some((key, value)) = obj_iter.next() {
          Some(vec![value, RofValue::from(key)])
        } else {
          None
        }
      }
      RofValueIntoIterInner::Array { items, pos } => {
        if *pos >= items.len() {
          return None;
        }
        let value = items[*pos].clone();
        let cur_index = *pos;
        *pos += 1;
        Some(vec![value, RofValue::from(cur_index)])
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
    let inner = match self.borrow().deref() {
      Value::Array(arr) => RofValueIntoIterInner::Array {
        items: Rc::clone(arr),
        pos: 0,
      },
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

pub type ExecutorHandle = Arc<
  dyn for<'a, 'b> Fn(&'a mut RofContext, &'b mut dyn Write) -> GenResult<RofValue> + Send + Sync,
>;

pub fn exec_handle<F>(f: F) -> ExecutorHandle
where
  F: Fn(&mut RofContext, &mut dyn Write) -> GenResult<RofValue> + Send + Sync + 'static,
{
  Arc::new(f)
}

#[derive(Clone, Debug)]
pub enum ConstValue {
  Undefined,
  Null,
  Bool(bool),
  Int(i64),
  Float(f64),
  String(RofStr),
}

impl ConstValue {
  pub fn is_false(&self) -> bool {
    match self {
      ConstValue::Bool(bl) => !bl,
      ConstValue::Int(a) => *a == 0,
      ConstValue::Float(a) => *a == 0.0 || a.is_nan(),
      ConstValue::Null | ConstValue::Undefined => true,
      ConstValue::String(s) => s.is_empty(),
    }
  }
  pub fn is_true(&self) -> bool {
    !self.is_false()
  }
  pub fn write_raw<W: Write + ?Sized>(&self, writer: &mut W) -> std::io::Result<()> {
    match self {
      ConstValue::Undefined => writer.write_all(UNDEFINED_BYTES),
      ConstValue::Null => writer.write_all(NULL_BYTES),
      ConstValue::Bool(bl) => writer.write_all(if *bl { TRUE_BYTES } else { FALSE_BYTES }),
      ConstValue::Int(num) => write_i64(writer, *num),
      ConstValue::Float(num) => write!(writer, "{}", num),
      ConstValue::String(s) => writer.write_all(s.as_bytes()),
    }
  }
  pub fn write_rendered<W: Write + ?Sized>(
    &self,
    writer: &mut W,
    mode: AutoEscape,
  ) -> std::io::Result<()> {
    match mode {
      AutoEscape::None => self.write_raw(writer),
      AutoEscape::Html => match self {
        ConstValue::String(s) => crate::escape::write_html_escaped(writer, s.as_bytes()),
        ConstValue::Int(num) => write_i64(writer, *num),
        ConstValue::Bool(bl) => {
          writer.write_all(if *bl { TRUE_BYTES } else { FALSE_BYTES })
        }
        ConstValue::Null => writer.write_all(NULL_BYTES),
        ConstValue::Undefined => writer.write_all(UNDEFINED_BYTES),
        ConstValue::Float(num) => write!(writer, "{}", num),
      },
    }
  }
}

impl From<ConstValue> for RofValue {
  fn from(value: ConstValue) -> Self {
    match value {
      ConstValue::Undefined => RofValue::undefined(),
      ConstValue::Null => RofValue::null(),
      ConstValue::Bool(v) => RofValue::from(v),
      ConstValue::Int(v) => RofValue::from(v),
      ConstValue::Float(v) => RofValue::from(v),
      ConstValue::String(v) => RofValue::from(v),
    }
  }
}

impl From<ConstValue> for ContextValue {
  fn from(value: ConstValue) -> Self {
    ContextValue::Const(value)
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastOp {
  Add,
  Sub,
  Mul,
  Div,
  Rem,
  Eq,
  Ne,
  Gt,
  Ge,
  Lt,
  Le,
  StrictEq,
  StrictNe,
}

pub(crate) fn apply_fast_op(op: FastOp, left: RofValue, right: RofValue) -> RofValue {
  match op {
    FastOp::Add => left + right,
    FastOp::Sub => left - right,
    FastOp::Mul => left * right,
    FastOp::Div => left / right,
    FastOp::Rem => left % right,
    FastOp::Eq => (left == right).into(),
    FastOp::Ne => (left != right).into(),
    FastOp::Gt => (left > right).into(),
    FastOp::Ge => (left >= right).into(),
    FastOp::Lt => (left < right).into(),
    FastOp::Le => (left <= right).into(),
    FastOp::StrictEq => left.strict_eq(&right).into(),
    FastOp::StrictNe => left.strict_not_eq(&right).into(),
  }
}

// Compiled expression. Hot paths are variants, not Arc closures.
#[derive(Clone)]
pub enum ContextValue {
  Const(ConstValue),
  Ident(RofStr),
  Root,
  Pipe,
  Keyword(KeywordType),
  Field {
    object: Box<ContextValueExecutor>,
    key: RofStr,
    optional: bool,
    key_range: CodeRange,
  },
  RootField {
    key: RofStr,
    optional: bool,
    key_range: CodeRange,
  },
  ForIn {
    names: Arc<[RofStr]>,
    target: Box<ContextValueExecutor>,
  },
  Bin {
    op: FastOp,
    left: Box<ContextValueExecutor>,
    right: Box<ContextValueExecutor>,
  },
  Tape(Arc<[ExprOp]>),
  Dynamic(ExecutorHandle),
}

#[derive(Clone, Debug)]
pub struct ContextValueExecutor {
  location: CodeRange,
  pub(crate) value: ContextValue,
}

impl From<ExecutorHandle> for ContextValue {
  fn from(handle: ExecutorHandle) -> Self {
    Self::Dynamic(handle)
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
    ContextValue::Const(ConstValue::Undefined)
  }
}

impl Default for ContextValueExecutor {
  fn default() -> Self {
    ContextValueExecutor {
      location: (0, 0),
      value: ContextValue::default(),
    }
  }
}

impl ContextValueExecutor {
  pub(crate) fn exec(&self, ctx: &mut RofContext, output: &mut dyn Write) -> GenResult<RofValue> {
    ctx.set_position(self.location);
    let mut value = match &self.value {
      ContextValue::Const(value) => RofValue::from(value.clone()),
      ContextValue::Ident(name) => {
        if let Some(value) = ctx.get(name.as_str()) {
          value
        } else {
          return Err(
            RuntimeError::UndefinedVariable(self.location, name.to_string()).into(),
          );
        }
      }
      ContextValue::Root => ctx.data.clone(),
      ContextValue::Pipe => ctx.pipe.clone(),
      ContextValue::Keyword(kw) => RofValue::from(Value::Keyword(*kw)),
      ContextValue::Field {
        object,
        key,
        optional,
        key_range,
      } => {
        ctx.set_position(*key_range);
        let obj = object.exec(ctx, output)?;
        let is_assign = ctx.get_assign();
        let obj_pos = object.get_pos();
        obj.access_prop(key, *optional, is_assign, obj_pos, ctx)?
      }
      ContextValue::RootField {
        key,
        optional,
        key_range,
      } => {
        ctx.set_position(*key_range);
        let is_assign = ctx.get_assign();
        let data = ctx.data.clone();
        data.access_prop(key, *optional, is_assign, self.location, ctx)?
      }
      ContextValue::ForIn { names, target } => {
        let mut result: Vec<RofValue> = names.iter().cloned().map(RofValue::from).collect();
        result.push(target.exec(ctx, output)?);
        RofValue::from(result)
      }
      ContextValue::Bin { op, left, right } => {
        let left = left.exec(ctx, output)?;
        let right = right.exec(ctx, output)?;
        apply_fast_op(*op, left, right)
      }
      ContextValue::Tape(ops) => exec_tape(ops, ctx, output)?,
      ContextValue::Dynamic(handle) => handle(ctx, output)?,
    };
    value.location = self.location;
    Ok(value)
  }
  pub(crate) fn write_output<W: Write>(
    &self,
    ctx: &mut RofContext,
    output: &mut W,
    mode: AutoEscape,
  ) -> GenResult<()> {
    match &self.value {
      ContextValue::Const(value) => {
        ctx.set_position(self.location);
        value.write_rendered(output, mode)?;
        Ok(())
      }
      ContextValue::Ident(name) => {
        ctx.set_position(self.location);
        if ctx.write_ident(name.as_str(), output, mode)? {
          Ok(())
        } else {
          Err(RuntimeError::UndefinedVariable(self.location, name.to_string()).into())
        }
      }
      ContextValue::RootField {
        key,
        optional,
        key_range,
      } => {
        ctx.set_position(*key_range);
        if *optional && ctx.data.is_nullish() {
          return Ok(());
        }
        if let Some(written) = ctx.data.write_object_field(key.as_str(), output, mode) {
          written?;
          return Ok(());
        }
        let data = ctx.data.clone();
        data.write_named(key.as_str(), output, mode, ctx)
      }
      ContextValue::Field {
        object,
        key,
        optional,
        key_range,
      } => {
        if let ContextValue::Ident(name) = &object.value {
          if ctx.write_ident_field(name.as_str(), key.as_str(), *optional, output, mode)? {
            return Ok(());
          }
          ctx.set_position(*key_range);
          return Err(
            RuntimeError::UndefinedVariable(*key_range, name.to_string()).into(),
          );
        }
        ctx.set_position(*key_range);
        let w: &mut dyn Write = output;
        let value = self.exec(ctx, w)?;
        value.write_rendered(output, mode)?;
        Ok(())
      }
      _ => {
        let w: &mut dyn Write = output;
        let value = self.exec(ctx, w)?;
        value.write_rendered(output, mode)?;
        Ok(())
      }
    }
  }
  pub(crate) fn is_true(
    &self,
    ctx: &mut RofContext,
    output: &mut dyn Write,
  ) -> GenResult<bool> {
    match &self.value {
      ContextValue::Const(value) => Ok(value.is_true()),
      _ => Ok(self.exec(ctx, output)?.is_true()),
    }
  }
  pub(crate) fn into_for_in(self) -> Result<(Arc<[RofStr]>, ContextValueExecutor), Self> {
    match self.value {
      ContextValue::ForIn { names, target } => Ok((names, *target)),
      _ => Err(self),
    }
  }
  pub(crate) fn may_assign(&self) -> bool {
    match &self.value {
      ContextValue::Tape(ops) => tape_may_assign(ops),
      ContextValue::ForIn { target, .. } => target.may_assign(),
      ContextValue::Field { object, .. } => object.may_assign(),
      ContextValue::Bin { left, right, .. } => left.may_assign() || right.may_assign(),
      ContextValue::Dynamic(_) => true,
      _ => false,
    }
  }
  pub(crate) fn has_include_call(&self) -> bool {
    match &self.value {
      ContextValue::Tape(ops) => tape_has_include(ops),
      ContextValue::ForIn { target, .. } => target.has_include_call(),
      ContextValue::Field { object, .. } => object.has_include_call(),
      ContextValue::Bin { left, right, .. } => {
        left.has_include_call() || right.has_include_call()
      }
      ContextValue::Keyword(KeywordType::Include) => true,
      ContextValue::Dynamic(_) => true,
      _ => false,
    }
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
    Value::String(RofStr::from(value))
  }
}

impl From<&str> for Value {
  fn from(value: &str) -> Self {
    Value::String(RofStr::from(value))
  }
}

impl From<RofStr> for Value {
  fn from(value: RofStr) -> Self {
    Value::String(value)
  }
}

impl From<Arc<str>> for Value {
  fn from(value: Arc<str>) -> Self {
    Value::String(RofStr::from(value))
  }
}

impl From<char> for Value {
  fn from(value: char) -> Self {
    let mut buf = [0u8; 4];
    Value::String(RofStr::from(&*value.encode_utf8(&mut buf)))
  }
}

impl From<&char> for Value {
  fn from(value: &char) -> Self {
    Value::from(*value)
  }
}

// array
impl<T: Into<Value>> From<Vec<T>> for Value {
  fn from(value: Vec<T>) -> Self {
    Value::Array(Rc::new(
      value.into_iter().map(|v| RofValue::from(v)).collect(),
    ))
  }
}

impl<T: Into<Value> + Clone> From<&[T]> for Value {
  fn from(value: &[T]) -> Self {
    Value::Array(Rc::new(
      value.iter().map(|v| RofValue::from(v.clone())).collect(),
    ))
  }
}

impl From<Vec<RofValue>> for Value {
  fn from(arr: Vec<RofValue>) -> Self {
    Value::Array(Rc::new(arr))
  }
}

impl From<Rc<Vec<RofValue>>> for Value {
  fn from(arr: Rc<Vec<RofValue>>) -> Self {
    Value::Array(arr)
  }
}

// object
impl<T: Into<Value>> From<BTreeMap<String, T>> for Value {
  fn from(obj: BTreeMap<String, T>) -> Self {
    Value::Object(
      obj
        .into_iter()
        .map(|(k, v)| (RofStr::from(k), RofValue::from(v)))
        .collect(),
    )
  }
}

impl From<BTreeMap<String, RofValue>> for Value {
  fn from(obj: BTreeMap<String, RofValue>) -> Self {
    Value::Object(
      obj
        .into_iter()
        .map(|(k, v)| (RofStr::from(k), v))
        .collect(),
    )
  }
}

impl From<BTreeMap<RofStr, RofValue>> for Value {
  fn from(obj: BTreeMap<RofStr, RofValue>) -> Self {
    Value::Object(obj)
  }
}

impl<T: Into<Value>> From<BTreeMap<RofStr, T>> for Value {
  fn from(obj: BTreeMap<RofStr, T>) -> Self {
    Value::Object(
      obj
        .into_iter()
        .map(|(k, v)| (k, RofValue::from(v)))
        .collect(),
    )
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn const_string_shares_into_runtime() {
    let s = RofStr::from(
      "this-string-is-longer-than-thirty-two-bytes-so-it-is-not-interned",
    );
    let value = RofValue::from(ConstValue::String(s.clone()));
    let borrowed = value.borrow();
    match borrowed.deref() {
      Value::String(inner) => assert!(Arc::ptr_eq(inner.as_arc(), s.as_arc())),
      other => panic!("expected string, got {:?}", other),
    }
  }

  #[test]
  fn as_bytes_and_display_cover_variants() {
    let _ = Value::Undefined.as_bytes();
    let _ = Value::Null.as_bytes();
    let _ = Value::Bool(true).as_bytes();
    let _ = Value::Bool(false).as_bytes();
    let _ = Value::Int(3).as_bytes();
    let _ = Value::Float(1.5).as_bytes();
    let _ = Value::from("hi").as_bytes();
    let _ = Value::from(Vec::<RofValue>::new()).as_bytes();
    let _ = Value::from(vec![RofValue::from(1i64), RofValue::from(2i64)]).as_bytes();
    let _ = Value::from(BTreeMap::<RofStr, RofValue>::new()).as_bytes();
    let mut buf = vec![];
    Value::Undefined.write_raw(&mut buf).unwrap();
    Value::from(vec![RofValue::from(1i64), RofValue::from(2i64)])
      .write_raw(&mut buf)
      .unwrap();
    assert_eq!(Value::Undefined.to_string(), "undefined");
    assert_eq!(Value::from(Vec::<RofValue>::new()).to_string(), "");
    assert_eq!(
      Value::from(vec![RofValue::from(1i64)]).to_string(),
      "1"
    );
    assert_eq!(
      Value::from(vec![RofValue::from(1i64), RofValue::from(2i64)]).to_string(),
      "1,2"
    );
    assert_eq!(
      Value::from(BTreeMap::<RofStr, RofValue>::new()).to_string(),
      "[object Object]"
    );
    assert!(Value::Int(0).is_false());
    assert!(Value::Float(f64::NAN).is_false());
    assert!(Value::from("").is_false());
    assert!(!Value::from(vec![RofValue::from(1i64)]).is_false());
    assert_eq!(Value::Int(3).as_f64(), Some(3.0));
    let c = ConstValue::String(RofStr::from("ok"));
    assert!(c.is_true());
    assert!(ConstValue::Int(0).is_false());
    assert!(ConstValue::Float(f64::NAN).is_false());
    assert!(ConstValue::Undefined.is_false());
    let mut out = vec![];
    c.write_raw(&mut out).unwrap();
    ConstValue::Bool(true).write_rendered(&mut out, AutoEscape::None).unwrap();
    ConstValue::String(RofStr::from("<")).write_rendered(&mut out, AutoEscape::Html).unwrap();
  }

  #[test]
  fn context_executors_and_fast_ops() {
    use crate::expr::typed::KeywordType;
    let mut ctx = crate::context::RofContext::new();
    let mut out = vec![];
    for op in [
      FastOp::Add,
      FastOp::Sub,
      FastOp::Mul,
      FastOp::Div,
      FastOp::Rem,
      FastOp::Eq,
      FastOp::Ne,
      FastOp::Gt,
      FastOp::Ge,
      FastOp::Lt,
      FastOp::Le,
      FastOp::StrictEq,
      FastOp::StrictNe,
    ] {
      let _ = apply_fast_op(op, RofValue::from(6i64), RofValue::from(2i64));
    }
    let dyn_exec: ContextValueExecutor = (
      ContextValue::from(exec_handle(|_, _| Ok(RofValue::from(11i64)))),
      (0, 0),
    )
      .into();
    assert_eq!(dyn_exec.exec(&mut ctx, &mut out).unwrap().to_string(), "11");
    let _ = format!("{:?}", dyn_exec.value);

    let for_in: ContextValueExecutor = (
      ContextValue::ForIn {
        names: Arc::from(vec![RofStr::from("v")]),
        target: Box::new(ContextValueExecutor::from((
          ContextValue::Const(ConstValue::Int(1)),
          (0, 0),
        ))),
      },
      (0, 0),
    )
      .into();
    assert!(for_in.exec(&mut ctx, &mut out).unwrap().is_array());
    assert!(!for_in.may_assign());
    assert!(!for_in.has_include_call());
    assert!(for_in.is_true(&mut ctx, &mut out).unwrap());

    let ident: ContextValueExecutor =
      (ContextValue::Ident(RofStr::from("nope")), (0, 0)).into();
    assert!(ident.exec(&mut ctx, &mut out).is_err());
    assert!(ident
      .write_output(&mut ctx, &mut out, AutoEscape::None)
      .is_err());

    let kw: ContextValueExecutor =
      (ContextValue::Keyword(KeywordType::If), (0, 0)).into();
    let _ = kw.exec(&mut ctx, &mut out).unwrap();
    ctx.set_pipe(RofValue::from(3i64));
    let pipe: ContextValueExecutor = (ContextValue::Pipe, (0, 0)).into();
    assert_eq!(pipe.exec(&mut ctx, &mut out).unwrap().to_string(), "3");

    let root: ContextValueExecutor = (ContextValue::Root, (0, 0)).into();
    let _ = root.exec(&mut ctx, &mut out).unwrap();
    let _ = root.write_output(&mut ctx, &mut out, AutoEscape::Html);

    for c in [
      ConstValue::Undefined,
      ConstValue::Null,
      ConstValue::Bool(true),
      ConstValue::Bool(false),
      ConstValue::Int(0),
      ConstValue::Int(4),
      ConstValue::Float(0.0),
      ConstValue::Float(f64::NAN),
      ConstValue::String(RofStr::from("")),
      ConstValue::String(RofStr::from("<x>")),
    ] {
      let _ = c.is_false();
      c.write_raw(&mut out).unwrap();
      c.write_rendered(&mut out, AutoEscape::Html).unwrap();
      let _: ContextValue = c.clone().into();
      let exec: ContextValueExecutor =
        (ContextValue::Const(c.clone()), (0, 0)).into();
      let _ = exec.write_output(&mut ctx, &mut out, AutoEscape::Html);
      let _ = exec.is_true(&mut ctx, &mut out);
    }

    let field: ContextValueExecutor = (
      ContextValue::Field {
        object: Box::new((ContextValue::Ident(RofStr::from("missing")), (0, 0)).into()),
        key: RofStr::from("x"),
        optional: false,
        key_range: (0, 0),
      },
      (0, 0),
    )
      .into();
    assert!(field
      .write_output(&mut ctx, &mut out, AutoEscape::None)
      .is_err());
    let _ = field.has_include_call();
    let _ = field.may_assign();

    let root_field: ContextValueExecutor = (
      ContextValue::RootField {
        key: RofStr::from("n"),
        optional: true,
        key_range: (0, 0),
      },
      (0, 0),
    )
      .into();
    ctx.data = RofValue::null();
    let _ = root_field.write_output(&mut ctx, &mut out, AutoEscape::None);
    let _ = root_field.exec(&mut ctx, &mut out);
    let def = ContextValueExecutor::default();
    let _ = def.exec(&mut ctx, &mut out);
  }
}
