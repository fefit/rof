use crate::{
  context::RofContext,
  error::RuntimeError,
  types::GenResult,
  value::{extend::RegExp, extract_this_object, impls::RofDynValue, FuncHandle, RofValue, Value},
};
use anyhow::Error;
use chrono::{DateTime, Local, TimeZone};
use std::{cell::RefCell, collections::HashMap, convert::TryFrom, ops::Deref, rc::Rc};

thread_local! {
  pub static ROF_GLOBAL_FUNCS: RefCell<HashMap<&'static str, FuncHandle>> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // global 're' method: creating a Regex instance
    fns.insert("re", Rc::new(|_: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first(){
        if let Value::String(rule) = first_arg.borrow().deref(){
          let re = RegExp::try_from(rule.as_str())?;
          return Ok(RofValue::from(Box::new(re) as Box<dyn RofDynValue>))
        }
      }
      Err(RuntimeError::InvalidRegExpContext.into())
    }));
    // global 'date' method: creating a DateTime instance
    fns.insert("date", Rc::new(|_: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first(){
        let maybe_format = if let Some(second_arg) = args.get(1){
          if let Value::String(format) = second_arg.borrow().deref(){
            Some(format.to_string())
          } else {
            return Err(RuntimeError::InvalidArgument("'date' method's second argument should be a timezon or a format string".to_string()).into());
          }
        } else {
          None
        };
        return match first_arg.borrow().deref(){
          Value::Int(timestamp) => {
            if let Some(format) = maybe_format{
              if format == "local"{
                // the default value
              } else if format == "utc"{
                let dt = DateTime::from_timestamp_millis(*timestamp).ok_or(Error::from(RuntimeError::InvalidArgument(format!("invalid timestamp {}", timestamp))))?;
                return Ok(RofValue::from(dt));
              } else {
                return Err(RuntimeError::InvalidArgument(format!("unexpecte argument '{}' is not a valid timezone for timestamp", format)).into())
              }
            }
            let local_dt = Local.timestamp_millis_opt(*timestamp).single().ok_or(Error::from(RuntimeError::InvalidArgument(format!("invalid timestamp {}", timestamp))))?;
            Ok(RofValue::from(local_dt))
          },
          Value::String(dt_str) => {
            let result = if let Some(fmt) = maybe_format{
              DateTime::parse_from_str(dt_str, &fmt)
            } else {
              let ret = DateTime::parse_from_rfc2822(dt_str);
              if ret.is_ok(){
                ret
              } else {
                DateTime::parse_from_rfc3339(dt_str)
              }
            };
            result.map(RofValue::from).map_err(|e|{
              RuntimeError::InvalidArgument(format!("invalid argument {:?}", e)).into()
            })
          },
          _ => {
            return Err(RuntimeError::InvalidArgument(format!("invalid date argument '{:?}'", first_arg)).into())
          }
        };
      };
      Ok(RofValue::from(Local::now()))
    }));
    // object keys
    fns.insert("object_keys", Rc::new(|_: &Option<RofValue>,mut args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      if !args.is_empty(){
        let this = Some(args.remove(0));
        let obj = extract_this_object(&this)?;
        let keys = obj.keys().map(|key|RofValue::from(String::from(key))).collect::<Vec<RofValue>>();
        Ok(RofValue::from(keys))
      } else {
        Err(RuntimeError::InvalidArgument(String::from("call 'object_keys' method need an object argument", )).into())
      }
    }));
    // object values
    fns.insert("object_values", Rc::new(|_: &Option<RofValue>, mut args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      if !args.is_empty(){
        let this = Some(args.remove(0));
        let obj = extract_this_object(&this)?;
        let values = obj.values().cloned().collect::<Vec<RofValue>>();
        Ok(RofValue::from(values))
      } else {
        Err(RuntimeError::InvalidArgument(String::from("call 'object_values' method need an object argument")).into())
      }
    }));
    // return fns
    RefCell::new(fns)
  };
}
