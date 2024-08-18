use crate::{
  context::RofContext,
  error::RuntimeError,
  types::GenResult,
  value::{extract_this_date, FuncHandle, RofValue, Value},
};
use std::{cell::RefCell, collections::HashMap, ops::Deref, rc::Rc};

thread_local! {
  pub static DATE_PROTO_FUNCS: RefCell<HashMap<&'static str, FuncHandle>> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // date object 'format' method
    fns.insert("format", Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      let date = extract_this_date(this)?;
      if let Some(first_arg) = args.first(){
        if let Value::String(fmt) = first_arg.borrow().deref(){
          let fmt_str = format!("{}", date.format(fmt));
          return Ok(RofValue::from(fmt_str));
        }
      }
      Err(RuntimeError::InvalidRegExpContext.into())
    }));
    // date object 'format' method
    fns.insert("now", Rc::new(|this: &Option<RofValue>, _: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      let date = extract_this_date(this)?;
      Ok(RofValue::from(date.timestamp_millis()))
    }));
    RefCell::new(fns)
  };
}
