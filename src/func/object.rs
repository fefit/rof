use crate::{
  context::RofContext,
  error::RuntimeError,
  types::GenResult,
  value::{extend::RegExp, extract_this_object, impls::RofDynValue, FuncHandle, RofValue, Value},
};
use std::{cell::RefCell, collections::HashMap, convert::TryFrom, ops::Deref, rc::Rc};

thread_local! {
  pub static OBJECT_PROTO_FUNCS: RefCell<HashMap<&'static str, FuncHandle>> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // hasOwnProperty
    fns.insert("hasOwnProperty", Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      let obj = extract_this_object(this)?;
      let flag = if let Some(first_arg) = args.first(){
        match first_arg.borrow().deref(){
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
    RefCell::new(fns)
  };
}
