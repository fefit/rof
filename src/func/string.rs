use std::{collections::HashMap, rc::Rc};

use crate::{
  types::GenResult,
  value::{extract_this_string, FuncHandle, RofValue},
};

thread_local! {
  pub static STRING_PROTO_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // slice method
    fns.insert(
      "slice",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        Ok(RofValue::from("great"))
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
