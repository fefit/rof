use std::sync::{Arc, OnceLock};
use crate::{
  types::GenResult,
  value::{extract_this_object, FuncHandle, RofValue, Value},
};
use std::{collections::HashMap, ops::Deref, };

pub fn object_proto_funcs() -> &'static HashMap<&'static str, FuncHandle> {
  static FUNCS: OnceLock<HashMap<&'static str, FuncHandle>> = OnceLock::new();
  FUNCS.get_or_init(|| {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // hasOwnProperty
    fns.insert("hasOwnProperty", Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      let obj = extract_this_object(this)?;
      let flag = if let Some(first_arg) = args.first(){
        match first_arg.borrow().deref(){
          Value::String(key) => {
            obj.contains_key(key.as_str())
          }
          Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            let key = first_arg.to_string();
            obj.contains_key(key.as_str())
          }
          _ => false
        }
      } else {
        false
      };
      Ok(RofValue::from(flag))
    }));
    // return fns
    fns
  })
}
