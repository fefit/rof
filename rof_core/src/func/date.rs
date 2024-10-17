use lazy_static::lazy_static;
use parking_lot::{Mutex, RwLock};

use crate::{
  context::RofContext,
  error::RuntimeError,
  types::{GenResult, SyncFuncs},
  value::{extract_this_date, FuncHandle, RofValue, Value},
};
use std::{cell::RefCell, collections::HashMap, ops::Deref, sync::Arc};

lazy_static! {
  pub static ref DATE_PROTO_FUNCS: SyncFuncs = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // date object 'format' method
    fns.insert("format", Arc::new(|this, args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      let date = extract_this_date(this)?;
      let (location, reason) = if let Some(first_arg) = args.first(){
        if let Value::String(fmt) = first_arg.inner_value.lock().deref(){
          let fmt_str = format!("{}", date.format(fmt));
          return Ok(RofValue::from(fmt_str));
        }
        (first_arg.location, format!("expected a format string, but got {}", first_arg))
      } else {
        (*ctx.get_position(), String::from("the format method need a string parameter"))
      };
      Err(RuntimeError::InvalidArgument(location, reason).into())
    }));
    // date object 'format' method
    fns.insert("now", Arc::new(|this, _, _: &mut RofContext, _| -> GenResult<RofValue> {
      let date = extract_this_date(this)?;
      Ok(RofValue::from(date.timestamp_millis()))
    }));
    Arc::new(RwLock::new(fns))
  };
}
