use std::{collections::HashMap, convert::TryFrom, ops::Deref, rc::Rc};

use crate::{
  context::RofContext,
  error::RuntimeError,
  types::GenResult,
  value::{extend::RegExp, impls::RofDynValue, FuncHandle, RofValue, Value},
};

thread_local! {
  pub static ROF_GLOBAL_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    fns.insert("re", Rc::new(|_: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first(){
        if let Value::String(rule) = first_arg.borrow().deref(){
          let re = RegExp::try_from(rule.as_str())?;
          return Ok(RofValue::from(Box::new(re) as Box<dyn RofDynValue>))
        }
      }
      Err(RuntimeError::InvalidRegExpContext.into())
    }));
    fns
  };
}
