use std::{collections::HashMap, sync::Arc};

use lazy_static::lazy_static;

use crate::value::{extract_this_string, FuncHandle, RofValue, Value};

lazy_static! {
  pub static ref ROF_BUILTIN_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    let ifelse_fn = Arc::new(|_: &Option<RofValue>, args: Vec<RofValue>|{
      if let Some(last_arg) = args.last(){
        return RofValue::from(last_arg.is_true());
      }
      RofValue::from(false)
    });
    // if method
    fns.insert(
      "if",
      ifelse_fn.clone(),
    );
    // elseif method
    fns.insert(
      "elseif",
      ifelse_fn.clone(),
    );
    // else
    fns.insert(
      "else",
      Arc::new(|_: &Option<RofValue>, _: Vec<RofValue>|{
        RofValue::from(true)
      }),
    );
    // for
    fns.insert("for", Arc::new(|_: &Option<RofValue>, mut args: Vec<RofValue>|{
      args.remove(0)
    }));
    fns
  };
}
