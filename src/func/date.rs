use std::sync::{Arc, OnceLock};
use crate::{
  context::RofContext,
  error::RuntimeError,
  types::GenResult,
  value::{extract_this_date, FuncHandle, RofValue, Value},
};
use std::{collections::HashMap, ops::Deref, };

pub fn date_proto_funcs() -> &'static HashMap<&'static str, FuncHandle> {
  static FUNCS: OnceLock<HashMap<&'static str, FuncHandle>> = OnceLock::new();
  FUNCS.get_or_init(|| {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // date object 'format' method
    fns.insert("format", Arc::new(|this, args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      let date = extract_this_date(this)?;
      let (location, reason) = if let Some(first_arg) = args.first(){
        if let Value::String(fmt) = first_arg.borrow().deref(){
          let fmt_str = format!("{}", date.format(fmt.as_str()));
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
    fns
  })
}
