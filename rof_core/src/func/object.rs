use lazy_static::lazy_static;
use parking_lot::{Mutex, RwLock};

use crate::{
  types::{GenResult, SyncFuncs},
  value::{extract_this_object, FuncHandle, RofValue, Value},
};
use std::{cell::RefCell, collections::HashMap, ops::Deref, sync::Arc};

lazy_static! {
  pub static ref OBJECT_PROTO_FUNCS: SyncFuncs = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // hasOwnProperty
    fns.insert("hasOwnProperty", Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      let obj = extract_this_object(this)?;
      let flag = if let Some(first_arg) = args.first(){
        match first_arg.inner_value.lock().deref(){
          Value::String(key) => {
            obj.contains_key(key)
          }
          Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            let key = first_arg.to_string();
            obj.contains_key(&key)
          }
          _ => false
        }
      } else {
        false
      };
      Ok(RofValue::from(flag))
    }));
    // return fns
    Arc::new(RwLock::new(fns))
  };
}
