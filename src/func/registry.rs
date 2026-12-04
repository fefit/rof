use std::{
  collections::HashMap,
  fmt::Debug,
  io::Write,
  sync::{Arc, OnceLock},
};

use crate::{
  context::RofContext,
  error::RuntimeError,
  types::GenResult,
  value::{Function, RofStr, RofValue, Value, FuncHandle},
};

use super::FuncType;

/// User-registered or inventoried function. Frozen into the engine snapshot.
pub type CustomFunc = FuncHandle;

/// Process-wide function submitted by `#[rof::function]` / `#[rof::method]`.
pub struct RegisteredFn {
  pub ty: FuncType,
  pub name: &'static str,
  pub ptr: fn(
    &Option<RofValue>,
    Vec<RofValue>,
    &mut RofContext,
    &mut dyn Write,
  ) -> GenResult<RofValue>,
}

inventory::collect!(RegisteredFn);

#[derive(Clone, Default)]
struct FuncTables {
  global: HashMap<RofStr, FuncHandle>,
  string: HashMap<RofStr, FuncHandle>,
  array: HashMap<RofStr, FuncHandle>,
  object: HashMap<RofStr, FuncHandle>,
  date: HashMap<RofStr, FuncHandle>,
}

impl FuncTables {
  fn table(&self, ty: FuncType) -> &HashMap<RofStr, FuncHandle> {
    match ty {
      FuncType::Global => &self.global,
      FuncType::StringProto => &self.string,
      FuncType::ArrayProto => &self.array,
      FuncType::ObjectProto => &self.object,
      FuncType::DateProto => &self.date,
    }
  }
  fn table_mut(&mut self, ty: FuncType) -> &mut HashMap<RofStr, FuncHandle> {
    match ty {
      FuncType::Global => &mut self.global,
      FuncType::StringProto => &mut self.string,
      FuncType::ArrayProto => &mut self.array,
      FuncType::ObjectProto => &mut self.object,
      FuncType::DateProto => &mut self.date,
    }
  }
}

/// Per-engine custom function table. Cloning shares the same frozen tables until
/// the next `&mut self` registration, which copy-on-writes.
#[derive(Clone, Default)]
pub struct FuncRegistry {
  inner: Arc<FuncTables>,
}

impl Debug for FuncRegistry {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("FuncRegistry").finish_non_exhaustive()
  }
}

impl FuncRegistry {
  pub fn insert(&mut self, ty: FuncType, name: String, func: FuncHandle) {
    Arc::make_mut(&mut self.inner)
      .table_mut(ty)
      .insert(RofStr::from(name), func);
  }
  pub fn get(&self, ty: FuncType, name: &str) -> Option<FuncHandle> {
    self.inner.table(ty).get(name).cloned()
  }
  pub fn with_inventory() -> Self {
    static TABLES: OnceLock<Arc<FuncTables>> = OnceLock::new();
    Self {
      inner: TABLES
        .get_or_init(|| {
          let mut registry = FuncRegistry::default();
          registry.discover();
          registry.inner.clone()
        })
        .clone(),
    }
  }
  pub fn discover(&mut self) {
    for item in inventory::iter::<RegisteredFn> {
      self.insert(item.ty, item.name.to_string(), Arc::new(item.ptr));
    }
  }
}

pub fn bind_custom_func(this: Option<RofValue>, func: FuncHandle) -> RofValue {
  RofValue::from(Value::Function(Function {
    this,
    handle: func,
  }))
}

pub fn wrap_global<F>(func: F) -> FuncHandle
where
  F: Fn(&[RofValue], &mut RofContext) -> GenResult<RofValue> + Send + Sync + 'static,
{
  Arc::new(move |_, args, ctx, _| func(&args, ctx))
}

pub fn wrap_method<F>(func: F) -> FuncHandle
where
  F: Fn(&RofValue, &[RofValue], &mut RofContext) -> GenResult<RofValue> + Send + Sync + 'static,
{
  Arc::new(move |this, args, ctx, _| match this {
    Some(this_val) => func(this_val, &args, ctx),
    None => Err(RuntimeError::UnexpectedThis((0, 0), String::from("missing method target")).into()),
  })
}
