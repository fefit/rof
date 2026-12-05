use crate::{
  escape::AutoEscape,
  error::RuntimeError,
  func::{
    global::global_funcs,
    registry::{bind_custom_func, FuncRegistry},
    FuncType,
  },
  tmpl::Template,
  types::{CodeRange, GenResult},
  utils::get_absolute_path,
  value::{FuncHandle, RofEntryIter, RofStr, RofValue, Value},
  Rof, RofOptions, TmplKey,
};
use serde::Serialize;
use std::{
  cell::RefCell,
  collections::HashMap,
  fmt::Debug,
  mem,
  sync::Arc,
};

pub(crate) struct LoopState {
  pub names: Arc<[RofStr]>,
  pub iter: RofEntryIter,
  pub value: RofValue,
  pub key: RofValue,
  pub index_val: RofValue,
}

pub struct RofContext {
  pub(crate) is_assign: bool,
  pub(crate) data: RofValue,
  pub(crate) pipe: RofValue,
  pub(crate) scopes: Vec<HashMap<RofStr, RofValue>>,
  pub(crate) tmpl_key: TmplKey,
  pub(crate) engine: Rof,
  pub(crate) local_tmpls: RefCell<HashMap<TmplKey, Arc<Template>>>,
  pub(crate) include_stack: Vec<TmplKey>,
  pub(crate) funcs: FuncRegistry,
  pub(crate) rof_options: Arc<RofOptions>,
  pub(crate) position: CodeRange,
  pub(crate) auto_escape: AutoEscape,
  pub(crate) delim_ld: RofStr,
  pub(crate) delim_rd: RofStr,
  pub(crate) loop_stack: Vec<LoopState>,
}

impl Debug for RofContext {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("RofContext").finish_non_exhaustive()
  }
}

impl Clone for RofContext {
  fn clone(&self) -> Self {
    Self {
      is_assign: false,
      data: self.data.clone(),
      pipe: RofValue::undefined(),
      scopes: self.scopes.clone(),
      tmpl_key: self.tmpl_key.clone(),
      engine: self.engine.clone(),
      local_tmpls: RefCell::new(HashMap::new()),
      include_stack: Vec::new(),
      funcs: self.funcs.clone(),
      rof_options: self.rof_options.clone(),
      position: self.position,
      auto_escape: self.auto_escape,
      delim_ld: self.delim_ld.clone(),
      delim_rd: self.delim_rd.clone(),
      loop_stack: Vec::new(),
    }
  }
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
      ..Self::new()
    }
  }
}

impl RofContext {
  pub fn new() -> Self {
    let engine = Rof::empty();
    Self {
      is_assign: false,
      data: RofValue::undefined(),
      pipe: RofValue::undefined(),
      scopes: Vec::new(),
      rof_options: engine.options.clone(),
      tmpl_key: TmplKey::Ident(RofStr::empty()),
      delim_ld: engine.delim_ld.clone(),
      delim_rd: engine.delim_rd.clone(),
      funcs: engine.funcs.clone(),
      engine,
      local_tmpls: RefCell::new(HashMap::new()),
      include_stack: Vec::new(),
      position: Default::default(),
      auto_escape: AutoEscape::None,
      loop_stack: Vec::new(),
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
  #[inline]
  pub(crate) fn loop_slot_ref(&self, depth: u8, slot: u8) -> Option<&RofValue> {
    let i = self.loop_stack.len().checked_sub(1 + depth as usize)?;
    let st = self.loop_stack.get(i)?;
    Some(match slot {
      0 => &st.value,
      1 => &st.key,
      _ => &st.index_val,
    })
  }

  pub(crate) fn loop_slot_i64(
    &self,
    depth: u8,
    slot: u8,
    key: Option<&RofStr>,
    optional: bool,
  ) -> Option<i64> {
    let obj = self.loop_slot_ref(depth, slot)?;
    match key {
      None => obj.as_i64(),
      Some(k) => {
        if optional && obj.is_nullish() {
          return None;
        }
        obj.field_as_i64(k.as_str())
      }
    }
  }

  pub(crate) fn loop_slot_load(
    &self,
    depth: u8,
    slot: u8,
    key: Option<&RofStr>,
    optional: bool,
  ) -> RofValue {
    let Some(obj) = self.loop_slot_ref(depth, slot) else {
      return RofValue::undefined();
    };
    match key {
      None => obj.clone(),
      Some(k) => {
        if optional && obj.is_nullish() {
          return RofValue::undefined();
        }
        obj
          .own_field(k.as_str())
          .unwrap_or_else(RofValue::undefined)
      }
    }
  }

  pub(crate) fn ident_value(&self, name: &str) -> Option<&RofValue> {
    for scope in self.scopes.iter().rev() {
      if let Some(value) = scope.get(name) {
        return Some(value);
      }
    }
    for st in self.loop_stack.iter().rev() {
      let names = st.names.as_ref();
      if names.first().map(|n| n.as_str() == name).unwrap_or(false) {
        return Some(&st.value);
      }
      if names.get(1).map(|n| n.as_str() == name).unwrap_or(false) {
        return Some(&st.key);
      }
      if names.get(2).map(|n| n.as_str() == name).unwrap_or(false) {
        return Some(&st.index_val);
      }
    }
    if name == "$" {
      return Some(&self.data);
    }
    None
  }
  /// Root `$` value. Clone is a cheap `Rc` bump.
  pub fn data(&self) -> &RofValue {
    &self.data
  }
  pub(crate) fn get(&self, name: &str) -> Option<RofValue> {
    // root data
    if name == "$" {
      return Some(self.data.clone());
    }
    // global constants (materialized RofValue, interned RofStr)
    if name == "ROF_LD" {
      return Some(RofValue::from(self.delim_ld.clone()));
    }
    if name == "ROF_RD" {
      return Some(RofValue::from(self.delim_rd.clone()));
    }
    if name == "Infinity" {
      return Some(RofValue::from(f64::INFINITY));
    }
    if name == "NaN" {
      return Some(RofValue::from(<f64>::NAN));
    }
    for scope in self.scopes.iter().rev() {
      if let Some(value) = scope.get(name) {
        return Some(value.clone());
      }
    }
    for st in self.loop_stack.iter().rev() {
      let names = st.names.as_ref();
      if names.first().map(|n| n.as_str() == name).unwrap_or(false) {
        return Some(st.value.clone());
      }
      if names.get(1).map(|n| n.as_str() == name).unwrap_or(false) {
        return Some(st.key.clone());
      }
      if names.get(2).map(|n| n.as_str() == name).unwrap_or(false) {
        return Some(st.index_val.clone());
      }
    }
    // if not found in user defined data
    // instance-level custom global functions first, then builtins
    if let Some(func) = self.funcs.get(FuncType::Global, name) {
      return Some(bind_custom_func(None, func));
    }
    if let Some(func) = global_funcs().get(name).cloned() {
      return Some(RofValue::from(func));
    }
    None
  }
  pub(crate) fn write_ident_field<W: std::io::Write>(
    &mut self,
    name: &str,
    key: &str,
    optional: bool,
    writer: &mut W,
    mode: crate::escape::AutoEscape,
  ) -> GenResult<bool> {
    for i in (0..self.scopes.len()).rev() {
      if let Some(value) = self.scopes[i].get(name) {
        if optional && value.is_nullish() {
          return Ok(true);
        }
        if let Some(written) = value.write_object_field(key, writer, mode) {
          written?;
          return Ok(true);
        }
        let value = value.clone();
        value.write_named(key, writer, mode, self)?;
        return Ok(true);
      }
    }
    for i in (0..self.loop_stack.len()).rev() {
      let slot = {
        let names = self.loop_stack[i].names.as_ref();
        if names.first().map(|n| n.as_str() == name).unwrap_or(false) {
          0u8
        } else if names.get(1).map(|n| n.as_str() == name).unwrap_or(false) {
          1
        } else if names.get(2).map(|n| n.as_str() == name).unwrap_or(false) {
          2
        } else {
          continue;
        }
      };
      let obj = match slot {
        0 => &self.loop_stack[i].value,
        1 => &self.loop_stack[i].key,
        _ => &self.loop_stack[i].index_val,
      };
      if optional && obj.is_nullish() {
        return Ok(true);
      }
      if let Some(written) = obj.write_object_field(key, writer, mode) {
        written?;
        return Ok(true);
      }
      let obj = obj.clone();
      obj.write_named(key, writer, mode, self)?;
      return Ok(true);
    }
    if name == "$" {
      if optional && self.data.is_nullish() {
        return Ok(true);
      }
      if let Some(written) = self.data.write_object_field(key, writer, mode) {
        written?;
        return Ok(true);
      }
      let data = self.data.clone();
      data.write_named(key, writer, mode, self)?;
      return Ok(true);
    }
    Ok(false)
  }
  pub(crate) fn write_ident<W: std::io::Write + ?Sized>(
    &self,
    name: &str,
    writer: &mut W,
    mode: crate::escape::AutoEscape,
  ) -> GenResult<bool> {
    for scope in self.scopes.iter().rev() {
      if let Some(value) = scope.get(name) {
        value.write_rendered(writer, mode)?;
        return Ok(true);
      }
    }
    for st in self.loop_stack.iter().rev() {
      let names = st.names.as_ref();
      if names.first().map(|n| n.as_str() == name).unwrap_or(false) {
        st.value.write_rendered(writer, mode)?;
        return Ok(true);
      }
      if names.get(1).map(|n| n.as_str() == name).unwrap_or(false) {
        st.key.write_rendered(writer, mode)?;
        return Ok(true);
      }
      if names.get(2).map(|n| n.as_str() == name).unwrap_or(false) {
        st.index_val.write_rendered(writer, mode)?;
        return Ok(true);
      }
    }
    if name == "$" {
      self.data.write_rendered(writer, mode)?;
      return Ok(true);
    }
    if name == "ROF_LD" {
      Value::String(self.delim_ld.clone()).write_raw(writer)?;
      return Ok(true);
    }
    if name == "ROF_RD" {
      Value::String(self.delim_rd.clone()).write_raw(writer)?;
      return Ok(true);
    }
    if name == "Infinity" {
      RofValue::from(f64::INFINITY).write_rendered(writer, mode)?;
      return Ok(true);
    }
    if name == "NaN" {
      RofValue::from(<f64>::NAN).write_rendered(writer, mode)?;
      return Ok(true);
    }
    if let Some(func) = self.funcs.get(FuncType::Global, name) {
      bind_custom_func(None, func).write_rendered(writer, mode)?;
      return Ok(true);
    }
    if let Some(func) = global_funcs().get(name).cloned() {
      RofValue::from(func).write_rendered(writer, mode)?;
      return Ok(true);
    }
    Ok(false)
  }
  // add new scope
  pub fn push_scope(&mut self) {
    self.scopes.push(HashMap::with_capacity(4));
  }
  // remove scope
  pub fn pop_scope(&mut self) {
    self.scopes.pop();
  }
  // set scope value
  pub fn set(&mut self, name: impl AsRef<str>, value: RofValue) {
    self.set_key(RofStr::from(name.as_ref()), value);
  }
  pub fn set_key(&mut self, name: RofStr, value: RofValue) {
    if self.scopes.is_empty() {
      self.scopes.push(HashMap::with_capacity(4));
    }
    self.scopes.last_mut().unwrap().insert(name, value);
  }
  // set template path
  pub(crate) fn set_tmpl_key(&mut self, tmpl_key: TmplKey) {
    self.tmpl_key = tmpl_key;
  }
  pub(crate) fn get_custom_fn(&self, ty: FuncType, name: &str) -> Option<FuncHandle> {
    self.funcs.get(ty, name)
  }
  pub(crate) fn attach_render(&mut self, rof: &Rof, needs_engine: bool) {
    self.funcs = rof.funcs.clone();
    self.delim_ld = rof.delim_ld.clone();
    self.delim_rd = rof.delim_rd.clone();
    self.include_stack.clear();
    self.loop_stack.clear();
    if needs_engine {
      self.engine = rof.clone();
      self.rof_options = rof.options.clone();
    }
  }
  /// Run an included template on this context without cloning engine/funcs.
  /// Parent `$`, scopes, pipe, assign flag and escape mode are restored after.
  pub(crate) fn run_isolated<R>(
    &mut self,
    tmpl_key: TmplKey,
    data: Option<RofValue>,
    f: impl FnOnce(&mut Self) -> GenResult<R>,
  ) -> GenResult<R> {
    let saved_data = data.map(|d| mem::replace(&mut self.data, d));
    let saved_pipe = std::mem::take(&mut self.pipe);
    let saved_scopes = mem::take(&mut self.scopes);
    let saved_key = mem::replace(&mut self.tmpl_key, tmpl_key);
    let saved_assign = self.is_assign;
    let saved_escape = self.auto_escape;
    let saved_loops = mem::take(&mut self.loop_stack);
    self.is_assign = false;
    let result = f(self);
    if let Some(data) = saved_data {
      self.data = data;
    }
    self.pipe = saved_pipe;
    self.scopes = saved_scopes;
    self.tmpl_key = saved_key;
    self.is_assign = saved_assign;
    self.auto_escape = saved_escape;
    self.loop_stack = saved_loops;
    result
  }
  pub(crate) fn enter_template(
    &mut self,
    key: TmplKey,
    pos: CodeRange,
  ) -> GenResult<()> {
    if self.include_stack.iter().any(|k| k == &key) {
      let mut circles: Vec<String> = self.include_stack.iter().map(|k| k.to_string()).collect();
      circles.push(key.to_string());
      return Err(RuntimeError::CircleInclude(pos, circles).into());
    }
    if self.include_stack.len() >= 64 {
      return Err(
        RuntimeError::InvalidArgument(pos, String::from("include nested too deeply")).into(),
      );
    }
    self.include_stack.push(key);
    Ok(())
  }
  pub(crate) fn leave_template(&mut self) {
    self.include_stack.pop();
  }
  pub(crate) fn include_tmpl_key(&self, name: &str) -> TmplKey {
    if self.engine.has_named_template(name) {
      TmplKey::Ident(RofStr::from(name))
    } else {
      let inc_file_path = match &self.tmpl_key {
        TmplKey::Path(parent_tmpl_path) => {
          let parent = parent_tmpl_path
            .parent()
            .unwrap_or_else(|| parent_tmpl_path.as_path());
          get_absolute_path(name, parent)
        }
        TmplKey::Ident(_) => get_absolute_path(name, &self.rof_options.template_dir),
      };
      TmplKey::from(inc_file_path)
    }
  }
  pub(crate) fn checked_include_key(&self, name: &str, loc: CodeRange) -> GenResult<TmplKey> {
    let key = self.include_tmpl_key(name);
    if let TmplKey::Path(path) = &key {
      if !crate::utils::path_is_under_root(path, &self.rof_options.template_dir) {
        return Err(
          RuntimeError::IncludeOutsideRoot(loc, path.display().to_string()).into(),
        );
      }
    }
    Ok(key)
  }
  pub(crate) fn render_include<W: std::io::Write>(
    &mut self,
    name: &str,
    data: Option<RofValue>,
    location: CodeRange,
    writer: &mut W,
  ) -> GenResult<()> {
    let cur_tmpl_key = self.checked_include_key(name, location)?;
    self.enter_template(cur_tmpl_key.clone(), location)?;
    let cur_template = match self.resolve_template(cur_tmpl_key.clone()) {
      Ok(template) => template,
      Err(mut e) => {
        self.leave_template();
        if let Some(RuntimeError::OpenTemplateFail(code_range, _)) =
          e.downcast_mut::<RuntimeError>()
        {
          *code_range = location;
        }
        return Err(e);
      }
    };
    let result = self.run_isolated(cur_tmpl_key, data, |child| {
      cur_template.render(child, writer)
    });
    self.leave_template();
    result
  }

  pub(crate) fn render_include_tmpl<W: std::io::Write>(
    &mut self,
    name: &RofStr,
    template: &Template,
    data: Option<RofValue>,
    location: CodeRange,
    writer: &mut W,
  ) -> GenResult<()> {
    let key = TmplKey::Ident(name.clone());
    self.enter_template(key.clone(), location)?;
    let result = self.run_isolated(key, data, |child| template.render(child, writer));
    self.leave_template();
    result
  }
  pub(crate) fn resolve_template(&self, key: TmplKey) -> GenResult<Arc<Template>> {
    if let Some(template) = self.engine.get_named_template(&key) {
      return Ok(template);
    }
    if let Some(template) = self.local_tmpls.borrow().get(&key).cloned() {
      return Ok(template);
    }
    let template = self.engine.get_or_compile_file(&key)?;
    self
      .local_tmpls
      .borrow_mut()
      .insert(key, template.clone());
    Ok(template)
  }
}

/// Build a [`RofValue`] from a JS-like literal. Prefer [`crate::rof_ctx`] when you
/// need a render context.
///
/// ```
/// let v = rof::rof_value!({ n: 1, items: ["a", "b"] });
/// assert_eq!(v.to_string(), "[object Object]");
/// ```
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
    $crate::value::RofValue::from($crate::value::RofObject::default())
  };
}

#[doc(hidden)]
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

#[doc(hidden)]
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

#[doc(hidden)]
#[macro_export]
macro_rules! rof_value_object_key {
  // end of the object
  (@obj [$($expr:expr,)*] ) => {{
    let kvs = vec![$($expr,)*];
    let mut object = $crate::value::RofObject::with_capacity(kvs.len() / 2);
    let mut iter = kvs.into_iter();
    while let (Some(key), Some(value)) = (iter.next(), iter.next()) {
      object.insert(key.to_key(), value);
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

#[doc(hidden)]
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

#[doc(hidden)]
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

#[doc(hidden)]
#[macro_export]
macro_rules! rof_value_unexpected {
  ($unexpected:tt) => {};
}

/// Build a [`RofContext`] from a JS-like literal. `rof_ctx!()` is an empty object.
///
/// Accepts numbers, strings, booleans, `null`, arrays, objects, and identifiers
/// that implement [`serde::Serialize`].
///
/// ```
/// use rof::{rof_ctx, Rof};
///
/// let rof = Rof::new(Default::default());
/// let mut buf = Vec::new();
/// rof.render_code("{%$.n + 1%} {%$.title%}", rof_ctx!({ title: "ROF", n: 2 }), &mut buf)?;
/// assert_eq!(std::str::from_utf8(&buf)?, "3 ROF");
/// # Ok::<(), anyhow::Error>(())
/// ```
#[macro_export]
macro_rules! rof_ctx {
  ($($tt: tt)*) => {
    {
      let data = $crate::rof_value!($($tt)*);
      $crate::context::RofContext::from(data)
    }
  };
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::escape::AutoEscape;

  #[test]
  fn ident_and_loop_lookups() {
    let mut ctx = RofContext::from(RofValue::from_str("{n:1, name:'Ada'}", None).unwrap());
    ctx.set("local", RofValue::from(9i64));
    assert!(ctx.ident_value("local").is_some());
    assert!(ctx.ident_value("$").is_some());
    assert!(ctx.get("ROF_LD").is_some());
    assert!(ctx.get("ROF_RD").is_some());
    assert!(ctx.get("$").is_some());
    let mut buf = vec![];
    assert!(ctx.write_ident("local", &mut buf, AutoEscape::None).unwrap());
    assert!(ctx.write_ident("$", &mut buf, AutoEscape::None).unwrap());
    assert!(ctx.write_ident("ROF_LD", &mut buf, AutoEscape::None).unwrap());
    assert!(ctx.write_ident("ROF_RD", &mut buf, AutoEscape::None).unwrap());
    assert!(ctx
      .write_ident_field("local", "x", true, &mut buf, AutoEscape::None)
      .unwrap());
    assert!(ctx
      .write_ident_field("$", "name", false, &mut buf, AutoEscape::Html)
      .unwrap());
    ctx.data = RofValue::null();
    assert!(ctx
      .write_ident_field("$", "name", true, &mut buf, AutoEscape::None)
      .unwrap());

    let item = RofValue::from_str("{name:'Ada'}", None).unwrap();
    ctx.loop_stack.push(LoopState {
      names: Arc::from(vec![
        RofStr::from("v"),
        RofStr::from("k"),
        RofStr::from("i"),
      ]),
      iter: item.iter_entries().unwrap(),
      value: item.clone(),
      key: RofValue::from("0"),
      index_val: RofValue::from(0i64),
    });
    assert!(ctx.ident_value("v").is_some());
    assert!(ctx.ident_value("k").is_some());
    assert!(ctx.ident_value("i").is_some());
    assert!(ctx.get("v").is_some());
    assert!(ctx.get("k").is_some());
    assert!(ctx.get("i").is_some());
    assert!(ctx.write_ident("v", &mut buf, AutoEscape::None).unwrap());
    assert!(ctx.write_ident("k", &mut buf, AutoEscape::None).unwrap());
    assert!(ctx.write_ident("i", &mut buf, AutoEscape::None).unwrap());
    assert!(ctx
      .write_ident_field("v", "name", false, &mut buf, AutoEscape::None)
      .unwrap());
    let _ = ctx.write_ident_field("k", "x", true, &mut buf, AutoEscape::None);
    let _ = ctx.write_ident("now", &mut buf, AutoEscape::None);
    ctx.set_position((1, 2));
    assert_eq!(ctx.get_position(), &(1, 2));

    assert!(ctx.loop_slot_load(9, 0, None, false).is_undefined());
    assert_eq!(ctx.loop_slot_load(0, 0, None, false).to_string(), item.to_string());
    let name = RofStr::from("name");
    assert_eq!(
      ctx.loop_slot_load(0, 0, Some(&name), false).to_string(),
      "Ada"
    );
    ctx.loop_stack[0].value = RofValue::null();
    assert!(ctx
      .loop_slot_load(0, 0, Some(&name), true)
      .is_undefined());
    assert!(ctx.loop_slot_i64(0, 0, Some(&name), true).is_none());
    ctx.loop_stack[0].value = RofValue::from(7i64);
    assert_eq!(ctx.loop_slot_i64(0, 0, None, false), Some(7));
    assert!(ctx.write_ident_field("v", "name", true, &mut buf, AutoEscape::None).unwrap());
    ctx.loop_stack[0].index_val = RofValue::from_str("{n:4}", None).unwrap();
    assert!(ctx
      .write_ident_field("i", "n", false, &mut buf, AutoEscape::None)
      .unwrap());
    assert!(ctx.write_ident("date", &mut buf, AutoEscape::None).unwrap());
    ctx.set("gone", RofValue::null());
    assert!(ctx
      .write_ident_field("gone", "x", true, &mut buf, AutoEscape::None)
      .unwrap());
    assert!(ctx
      .write_ident_field("local", "x", false, &mut buf, AutoEscape::None)
      .unwrap());
    ctx.data = RofValue::from(vec![RofValue::from(1i64)]);
    assert!(ctx
      .write_ident_field("$", "length", false, &mut buf, AutoEscape::None)
      .unwrap());
    ctx.loop_stack[0].key = RofValue::from_str("{n:1}", None).unwrap();
    assert!(ctx
      .write_ident_field("k", "n", false, &mut buf, AutoEscape::None)
      .unwrap());
    ctx.loop_stack[0].value = RofValue::null();
    assert!(ctx
      .write_ident_field("v", "n", true, &mut buf, AutoEscape::None)
      .unwrap());
  }
}
