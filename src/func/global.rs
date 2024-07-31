use std::{collections::HashMap, sync::Arc};

use lazy_static::lazy_static;

use crate::value::{extract_this_string, FuncHandle, RofValue, Value};

lazy_static! {
  pub static ref ROF_GLOBAL_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    fns
  };
}
