use std::sync::{Arc, OnceLock};
use crate::{
  error::RuntimeError,
  types::GenResult,
  value::{
    extend::ForRange, extend::RegExp, extract_object_param, impls::RofDynValue, impls::TypeOf,
    FuncHandle, RofValue, Value,
  },
};
use anyhow::Error;
use chrono::{DateTime, FixedOffset, Local, TimeZone};
use std::{
  collections::HashMap, convert::TryFrom, ops::Deref, str::FromStr,
};

pub fn global_funcs() -> &'static HashMap<&'static str, FuncHandle> {
  static FUNCS: OnceLock<HashMap<&'static str, FuncHandle>> = OnceLock::new();
  FUNCS.get_or_init(|| {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // global 'typeof' method: get the type of the argument
    fns.insert("typeof", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first(){
        return Ok(RofValue::from(first_arg.type_of()));
      }
      Ok(RofValue::from("undefined"))
    }));
    // global 're' method: creating a Regex instance
    fns.insert("re", Arc::new(|_, args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      let (location, reason) = if let Some(first_arg) = args.first() {
        if let Value::String(rule) = first_arg.borrow().deref(){
          let re = RegExp::try_from(rule.as_str())?;
          return Ok(RofValue::from(Box::new(re) as Box<dyn RofDynValue>))
        }
        (first_arg.location, format!("expected a regexp context string, but go {}", first_arg))
      } else {
        (*ctx.get_position(), String::from("the 're' function need a regexp context string parameter"))
      };
      Err(RuntimeError::InvalidArgument(location, reason).into())
    }));
    // global 'range' method: creating a for range loop
    fns.insert("range", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      if let (Some(first_arg), Some(second_arg)) = (args.first(), args.get(1)){
        let opt_step = if let Some(third_arg) = args.get(2){
          match third_arg.borrow().deref(){
            Value::Int(step) => Some(*step as f64),
            Value::Float(step) => Some(*step),
            _ => None
          }
        } else {
          Some(1.0)
        };
        if let Some(step) = opt_step{
          let cur_range = match (first_arg.borrow().deref(), second_arg.borrow().deref()){
            (&Value::Int(from), &Value::Int(to)) => {
              (from as f64, to as f64, step)
            }
            (&Value::Int(from), &Value::Float(to)) => {
              (from as f64, to, step)
            }
            (&Value::Float(from), &Value::Int(to)) => {
              (from, to as f64, step)
            }
            (&Value::Float(from), &Value::Float(to)) => {
              (from, to , step)
            }
            _ => {
              return Ok(RofValue::from(ForRange::default()));
            }
          };
          return Ok(RofValue::from(ForRange::new(cur_range)));
        }
      }
      Ok(RofValue::from(ForRange::default()))
    }));
    // global 'date' method: creating a DateTime instance
    fns.insert("date", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first(){
        let (opt_format, opt_second_location) = if let Some(second_arg) = args.get(1){
          if let Value::String(format) = second_arg.borrow().deref(){
            (Some(format.to_string()), Some(second_arg.location))
          } else {
            return Err(RuntimeError::InvalidArgument(second_arg.location, "'date' method's second argument should be a timezon or a format string".to_string()).into());
          }
        } else {
          (None, None)
        };
        return match first_arg.borrow().deref() {
          Value::Int(timestamp) => {
            if let Some(format) = opt_format{
              if format == "local"{
                // the default value
              } else if format == "utc"{
                let dt = DateTime::from_timestamp_millis(*timestamp).ok_or(Error::from(RuntimeError::InvalidArgument(first_arg.location, format!("invalid timestamp {}", timestamp))))?;
                return Ok(RofValue::from(dt));
              } else {
                let fixed_offset = FixedOffset::from_str(&format).map_err(|e|{
                  RuntimeError::InvalidArgument(opt_second_location.unwrap(), format!("wrong timezone argument: {}, '{}' is not a valid timezone for timestamp", e, format))
                })?;
                let fixed_dt = fixed_offset.timestamp_millis_opt(*timestamp).single().ok_or(Error::from(RuntimeError::InvalidArgument(first_arg.location, format!("invalid timestamp {}", timestamp))))?;
                return Ok(RofValue::from(fixed_dt));
              }
            }
            let local_dt = Local.timestamp_millis_opt(*timestamp).single().ok_or(Error::from(RuntimeError::InvalidArgument(first_arg.location, format!("invalid timestamp {}", timestamp))))?;
            Ok(RofValue::from(local_dt))
          },
          Value::String(dt_str) => {
            let result = if let Some(fmt) = opt_format {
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
              RuntimeError::InvalidArgument(first_arg.location, format!("invalid argument {:?}", e)).into()
            })
          },
          _ => {
            return Err(RuntimeError::InvalidArgument(first_arg.location, format!("invalid date argument '{:?}'", first_arg)).into())
          }
        };
      };
      Ok(RofValue::from(Local::now()))
    }));
    // object keys
    fns.insert("object_keys", Arc::new(|_,mut args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      if !args.is_empty() {
        let param = args.remove(0);
        let obj = extract_object_param(&param)?;
        let keys = obj.keys().cloned().map(RofValue::from).collect::<Vec<RofValue>>();
        Ok(RofValue::from(keys))
      } else {
        Err(RuntimeError::InvalidArgument(*ctx.get_position(), String::from("the 'object_keys' method need an object argument", )).into())
      }
    }));
    // object values
    fns.insert("object_values", Arc::new(|_, mut args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      if !args.is_empty() {
        let param = args.remove(0);
        let obj = extract_object_param(&param)?;
        let values = obj.values().cloned().collect::<Vec<RofValue>>();
        Ok(RofValue::from(values))
      } else {
        Err(RuntimeError::InvalidArgument(*ctx.get_position(), String::from("the 'object_values' method need an object argument")).into())
      }
    }));
    // object parse
    fns.insert("object_parse", Arc::new(|_, args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first() {
        let second_arg = args.get(1);
        return match first_arg.borrow().deref(){
          Value::String(code) => {
            match RofValue::from_str(code, None){
              Ok(json_value) => Ok(json_value),
              Err(e) => {
                if let Some(alt_value) = second_arg{
                  Ok(alt_value.clone())
                } else {
                  Err(RuntimeError::InvalidArgument(first_arg.location, format!("invalid json data({:?}): {}", e, code)).into())
                }
              }
            }
          }
          Value::Undefined => {
            if let Some(alt_value) = second_arg{
              Ok(alt_value.clone())
            } else {
              Err(RuntimeError::InvalidArgument(first_arg.location, String::from("invalid json data: undefined")).into())
            }
          }
          _ => {
            Ok(first_arg.clone())
          }
        };
      }
      Err(RuntimeError::InvalidArgument(*ctx.get_position(), String::from("the 'object_parse' method need at least one argument")).into())
    }));
    // json stringify
    fns.insert("json_stringify", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first() {
        return first_arg.to_stringify_json();
      }
      Ok(RofValue::undefined())
    }));
    // default
    fns.insert("default", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      for arg in args {
        if !arg.is_nullish(){
          return Ok(arg);
        }
      }
      Ok(RofValue::undefined())
    }));
    fns.insert("safe", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first() {
        return Ok(first_arg.clone().into_safe());
      }
      Ok(RofValue::undefined().into_safe())
    }));
    // return fns
    fns
  })
}
