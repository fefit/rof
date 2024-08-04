use std::{collections::HashMap, ops::Deref, rc::Rc};

use crate::{
  error::CallProtoFn,
  types::GenResult,
  value::{extend::RegExp, extract_this_string, FuncHandle, RofValue, Value},
};

thread_local! {
  pub static STRING_PROTO_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // slice method
    fns.insert(
      "match",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(value) = args.first(){
          if let Value::Extend(ext_value) = value.borrow().deref(){
            if let Some(exp) = ext_value.as_any().downcast_ref::<RegExp>(){
              return Ok(exp.r#match(cur_str.as_str()));
            }
          }
        }
        Err(CallProtoFn::StringProtoThisArg.into())
      }),
    );
    // includes method
    fns.insert(
      "includes",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(value) = args.first() {
          if let Some(search) = value.as_str() {
            return Ok(RofValue::from(cur_str.contains(search.as_str())));
          }
        }
        Ok(RofValue::from(false))
      }),
    );
    fns
  };
}
