use std::{collections::HashMap, sync::Arc};

use lazy_static::lazy_static;

use crate::value::{extract_this_string, FuncHandle, RofValue, Value};

lazy_static! {
  pub static ref STRING_PROTO_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // slice method
    fns.insert(
      "slice",
      Arc::new(|this: &Option<RofValue>, args: &[RofValue]| {
        println!("this:{:?}", this);
        Value::from("great").into()
      }),
    );
    // includes method
    fns.insert(
      "includes",
      Arc::new(|this: &Option<RofValue>, args: &[RofValue]| {
        let dst = extract_this_string(this);
        if let Some(value) = args.first() {
          if let Some(search) = value.as_str() {
            return Value::from(dst.contains(search.as_str())).into();
          }
        }
        Value::from(false).into()
      }),
    );
    fns
  };
}
