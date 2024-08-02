use std::{collections::HashMap, sync::Arc};

use crate::value::{extract_this_string, FuncHandle, RofValue, Value};

thread_local! {
  pub static  ROF_GLOBAL_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    fns
  };
}
