use crate::{
  func::global::ROF_GLOBAL_FUNCS,
  types::{CodeRange, GenResult, SyncStringList},
  value::{RofValue, Value},
  RofOptions,
};
use serde::Serialize;
use std::{collections::HashMap, path::PathBuf, sync::Arc};

#[derive(Debug)]
pub struct RofContext {
  pub(crate) is_assign: bool,
  pub(crate) data: RofValue,
  pub(crate) pipe: RofValue,
  pub(crate) scopes: Vec<HashMap<String, RofValue>>,
  pub(crate) template_path: PathBuf,
  pub(crate) rof_options: Arc<RofOptions>,
  pub(crate) position: CodeRange,
  pub(crate) template_names: SyncStringList,
}

impl Default for RofContext {
  fn default() -> Self {
    Self::new()
  }
}

impl From<RofValue> for RofContext {
  fn from(data: RofValue) -> Self {
    Self {
      data,
      ..Default::default()
    }
  }
}

impl RofContext {
  pub fn new() -> Self {
    Self {
      is_assign: false,
      data: RofValue::from(Value::Undefined),
      pipe: RofValue::from(Value::Undefined),
      scopes: vec![HashMap::new()],
      rof_options: Default::default(),
      template_path: Default::default(),
      position: Default::default(),
      template_names: Default::default(),
    }
  }
  /// from value impl serialize
  pub fn from_ser<T>(value: &T) -> GenResult<Self>
  where
    T: Serialize + ?Sized,
  {
    Ok(Self {
      data: RofValue::from_ser(value)?,
      ..Default::default()
    })
  }
  /// from string
  pub fn from_str(code: &str, opt_ctx: Option<&mut RofContext>) -> GenResult<Self> {
    let data = RofValue::from_str(code, opt_ctx)?;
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
  pub(crate) fn set_assign(&mut self, value: bool) {
    self.is_assign = value;
  }
  pub(crate) fn get_assign(&self) -> bool {
    self.is_assign
  }
  pub(crate) fn set_position(&mut self, position: CodeRange) {
    self.position = position;
  }
  pub fn get_position(&self) -> &CodeRange {
    &self.position
  }
  pub(crate) fn get(&self, name: &str) -> Option<RofValue> {
    // root data
    if name == "$" {
      return Some(self.data.clone());
    }
    // global constants
    if name == "ROF_LD" {
      return Some(RofValue::from(self.rof_options.left_delimiter.clone()));
    }
    if name == "ROF_RD" {
      return Some(RofValue::from(self.rof_options.right_delimiter.clone()));
    }
    // get from template scope first
    for scope in self.scopes.iter().rev() {
      if let Some(value) = scope.get(name) {
        return Some(value.clone());
      }
    }
    // if not found in user defined data
    // check if is global function
    println!("try to get_global {name}");
    if let Some(func) = ROF_GLOBAL_FUNCS.read().get(name) {
      return Some(RofValue::from(func.clone()));
    }
    None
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
  pub(crate) fn set_rof_options(&mut self, rof_options: Arc<RofOptions>) {
    self.rof_options = rof_options;
  }
  // get rof options
  pub(crate) fn get_rof_options(&mut self) -> &Arc<RofOptions> {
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
  pub(crate) fn set_template_names(&mut self, template_names: SyncStringList) {
    self.template_names = template_names
  }
  pub(crate) fn get_template_names(&self) -> &SyncStringList {
    &self.template_names
  }
}

#[macro_export]
macro_rules! rof_value {
  // array
  ([$($tt: tt)*]) => {
    {
      $crate::rof_value_array!(@arr [] $($tt)*)
    }
  };
  // object
  ({ $($tt: tt)* }) => {
    {
      $crate::rof_value_object_key!(@obj [] $($tt)*)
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
  // string,number,char,expr
  ($expr: expr) => {
    $crate::value::RofValue::from($expr)
  };
  // empty
  () => {
    $crate::value::RofValue::undefined()
  };
}

#[macro_export]
macro_rules! rof_value_array {
  // all items extracted
  (@arr [$($expr: expr,)*]) => {{
    $crate::value::RofValue::from(vec![$($expr,)*])
  }};
  // 'null' element
  (@arr [$($expr: expr,)*] null $($rest: tt)*) => {{
    $crate::rof_value_array_comma!(@arr [$($expr,)* $crate::value::RofValue::null(),] $($rest)*)
  }};
  // 'true' element
  (@arr [$($expr: expr,)*] true $($rest: tt)*) => {{
    $crate::rof_value_array_comma!(@arr [$($expr,)* $crate::value::RofValue::from(true),] $($rest)*)
  }};
  // 'false' element
  (@arr [$($expr: expr,)*] false $($rest: tt)*) => {{
    $crate::rof_value_array_comma!(@arr [$($expr,)* $crate::value::RofValue::from(false),] $($rest)*)
  }};
  // 'ident' element
  (@arr [$($expr: expr,)*] $item: ident $($rest: tt)*) => {{
    $crate::rof_value_array_comma!(@arr [$($expr,)* $crate::value::RofValue::from_ser(&$item).unwrap(),] $($rest)*)
  }};
  // nest array element
  (@arr [$($expr: expr,)*] [$($nest_arr: tt)*] $($rest: tt)*) => {{
    $crate::rof_value_array_comma!(@arr [$($expr,)* $crate::rof_value_array!(@arr [] $($nest_arr)*),] $($rest)*)
  }};
  // object element
  (@arr [$($expr: expr,)*] {$($obj: tt)*} $($rest: tt)*) => {{
    $crate::rof_value_array_comma!(@arr [$($expr,)* $crate::rof_value_object_key!(@obj [] $($obj)*),] $($rest)*)
  }};
  // expr element followed a comma
  (@arr [$($expr: expr,)*] $item: expr, $($rest: tt)*) => {{
    $crate::rof_value_array!(@arr [$($expr,)* $crate::value::RofValue::from($item),] $($rest)*)
  }};
  // expr element no comma followed
  (@arr [$($expr: expr,)*] $last: expr) => {{
    $crate::rof_value_array!(@arr [$($expr,)* $crate::value::RofValue::from($last),])
  }};
}

#[macro_export]
macro_rules! rof_value_array_comma {
  // must have a comma after array element
  (@arr [$($expr:expr,)*] , $($rest: tt)*) => {
    $crate::rof_value_array!(@arr [$($expr,)*] $($rest)*)
  };
  // the end of the array
  (@arr [$($expr:expr,)*]) => {
    $crate::rof_value_array!(@arr [$($expr,)*])
  };
  // not a comma
  (@arr [$($expr:expr,)*] $unexpeced_array_item_end: tt) => {
    $crate::rof_value_unexpected!($unexpeced_array_item_end);
  };
}

#[macro_export]
macro_rules! rof_value_object_key {
  // end of the object
  (@obj [$($expr:expr,)*] ) => {{
    let mut kvs = vec![$($expr,)*];
    let count = kvs.len() / 2;
    let mut object = ::std::collections::BTreeMap::new();
    for _ in 0..count{
      let key = kvs.remove(0).to_string();
      let value = kvs.remove(0);
      object.insert(key, value);
    }
    $crate::value::RofValue::from(object)
  }};
  // an identifier key
  (@obj [$($expr:expr,)*] $key:ident : $($rest:tt)*) => {
    $crate::rof_value_object_value!(@obj [$($expr,)* $crate::value::RofValue::from(::std::stringify!($key)),] $($rest)*)
  };
  // a literal key
  (@obj [$($expr:expr,)*] $key:literal : $($rest:tt)*) => {
    $crate::rof_value_object_value!(@obj [$($expr,)* $crate::value::RofValue::from(::std::stringify!($key)),] $($rest)*)
  };
  // unexpected object key
  (@obj [$($expr:expr,)*] $unexpected_key:tt) => {
    $crate::rof_value_unexpected!($unexpected_key);
  };
}

#[macro_export]
macro_rules! rof_value_object_comma {
  // must have a comma after key value pair in object
  (@obj [$($expr:expr,)*] , $($rest: tt)*) => {
    $crate::rof_value_object_key!(@obj [$($expr,)*] $($rest)*)
  };
  // the end of the object
  (@obj [$($expr:expr,)*]) => {
    $crate::rof_value_object_key!(@obj [$($expr,)*])
  };
  // not a comma
  (@obj [$($expr:expr,)*] $unexpeced_object_item_end: tt) => {
    $crate::rof_value_unexpected!($unexpeced_object_item_end);
  };
}

#[macro_export]
macro_rules! rof_value_object_value {
  // 'null' element
  (@obj [$($expr: expr,)*] null $($rest: tt)*) => {{
    $crate::rof_value_object_comma!(@obj [$($expr,)* $crate::value::RofValue::null(),] $($rest)*)
  }};
  // 'true' element
  (@obj [$($expr: expr,)*] true $($rest: tt)*) => {{
    $crate::rof_value_object_comma!(@obj [$($expr,)* $crate::value::RofValue::from(true),] $($rest)*)
  }};
  // 'false' element
  (@obj [$($expr: expr,)*] false $($rest: tt)*) => {{
    $crate::rof_value_object_comma!(@obj [$($expr,)* $crate::value::RofValue::from(false),] $($rest)*)
  }};
  // 'ident' element
  (@obj [$($expr: expr,)*] $item: ident $($rest: tt)*) => {{
    $crate::rof_value_object_comma!(@obj [$($expr,)* $crate::value::RofValue::from_ser(&$item).unwrap(),] $($rest)*)
  }};
  // nest array element
  (@obj [$($expr: expr,)*] [$($nest_arr: tt)*] $($rest: tt)*) => {{
    $crate::rof_value_object_comma!(@obj [$($expr,)* $crate::rof_value_array!(@arr [] $($nest_arr)*),] $($rest)*)
  }};
  // object element
  (@obj [$($expr: expr,)*] {$($obj: tt)*} $($rest: tt)*) => {{
    $crate::rof_value_object_comma!(@obj [$($expr,)* $crate::rof_value_object_key!(@obj [] $($obj)*),] $($rest)*)
  }};
  // expr element followed a comma
  (@obj [$($expr: expr,)*] $item: expr, $($rest: tt)*) => {{
    $crate::rof_value_object_key!(@obj [$($expr,)* $crate::value::RofValue::from($item),] $($rest)*)
  }};
  // expr element no comma followed
  (@obj [$($expr: expr,)*] $last: expr) => {{
    $crate::rof_value_object_key!(@obj [$($expr,)* $crate::value::RofValue::from($last),])
  }};
}

#[macro_export]
macro_rules! rof_value_unexpected {
  ($unexpected:tt) => {};
}

#[macro_export]
macro_rules! rof_ctx {
  ($($tt: tt)*) => {
    {
      let data = $crate::rof_value!($($tt)*);
      $crate::context::RofContext::from(data)
    }
  };
}
