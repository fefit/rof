use std::{collections::HashMap, sync::Arc};

use lazy_static::lazy_static;

use crate::context::value::{extract_this_string, FuncHandle, RcRefValue, Value};

lazy_static! {
  pub static ref STRING_PROTO_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // slice method
    fns.insert(
      "slice",
      Arc::new(|this: &Option<RcRefValue>, args: &[RcRefValue]| {
        println!("this:{:?}", this);
        Value::from("great").into()
      }),
    );
    // contains method
    fns.insert(
      "contains",
      Arc::new(|this: &Option<RcRefValue>, args: &[RcRefValue]| {
        let dst = extract_this_string(this);
        if let Some(value) = args.first() {
          if let Some(search) = value.borrow().as_str() {
            return Value::from(dst.contains(search)).into();
          }
        }
        Value::from(false).into()
      }),
    );
    fns
  };
}
