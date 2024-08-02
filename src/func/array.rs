use std::{collections::HashMap, ops::Deref, rc::Rc, sync::Arc};

use crate::{
  context::Context,
  error::ExprExecError,
  value::{extract_this_array, extract_this_string, FuncHandle, RofValue, Value},
};

thread_local! {
  pub static ARRAY_PROTO_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // map method
    fns.insert(
      "map",
      Rc::new(|this: &Option<RofValue>, params: Vec<RofValue>, ctx: &mut Context| {
        if params.is_empty() {
          panic!("");
        }
        if let Value::Function(fn_handle) = params[0].borrow().deref(){
          let arr = extract_this_array(this);
          return RofValue::from(arr.iter().enumerate().map(|(index, value)|{
            let args = vec![
              value.clone(),
              RofValue::from(index),
              RofValue::from(arr.clone())
            ];
            fn_handle.exec(args, ctx)
          }).collect::<Vec<RofValue>>());
        } else {
          panic!("map not a function")
        }
      }),
    );
    // includes method
    fns.insert(
      "includes",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| {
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
