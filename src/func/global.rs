use std::sync::{Arc, OnceLock};
use crate::{
  context::RofContext,
  error::{arg_expects, arg_expects_got, RuntimeError},
  expr::Expr,
  types::GenResult,
  value::{
    extend::ForRange, extend::RegExp, extract_object_param, impls::RofDynValue, impls::TypeOf,
    ContextValueExecutor, FuncHandle, RofValue, Value,
  },
};
use anyhow::Error;
use chrono::{DateTime, FixedOffset, Local, TimeZone};
use std::{
  collections::HashMap, convert::TryFrom, ops::Deref, str::FromStr,
};

fn object_parse_syntax_err(err: anyhow::Error) -> RuntimeError {
  let detail = err
    .downcast_ref::<crate::error::SyntaxError>()
    .map(|syntax| syntax.get_info().1)
    .unwrap_or_else(|| err.to_string());
  RuntimeError::InvalidArgument(
    (0, 0),
    format!("object_parse() could not parse the input: {detail}"),
  )
}

fn parse_data_literal(code: &str) -> GenResult<RofValue> {
  let mut expr = Expr::new();
  expr.parse(code).map_err(object_parse_syntax_err)?;
  let typed = expr.typed().map_err(object_parse_syntax_err)?;
  if !typed.is_data_literal() {
    return Err(
      RuntimeError::InvalidArgument(
        typed.get_pos(),
        arg_expects(
          "object_parse",
          "a data literal (object, array, or primitive), not an expression",
        ),
      )
      .into(),
    );
  }
  let executor = ContextValueExecutor::try_from(typed)?;
  let mut output = vec![];
  let mut ctx = RofContext::new();
  executor.exec(&mut ctx, &mut output)
}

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
        (first_arg.location, arg_expects_got("re", "a string pattern", first_arg.type_of()))
      } else {
        (*ctx.get_position(), arg_expects("re", "a string pattern"))
      };
      Err(RuntimeError::InvalidArgument(location, reason).into())
    }));
    // global 'range' method: creating a for range loop
    fns.insert("range", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      if args.len() == 1 {
        return Err(
          RuntimeError::InvalidArgument(
            args[0].location,
            arg_expects("range", "a start and end"),
          )
          .into(),
        );
      }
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
          if !step.is_finite() || step == 0.0 {
            let loc = args.get(2).map(|arg| arg.location).unwrap_or(first_arg.location);
            return Err(
              RuntimeError::InvalidArgument(
                loc,
                arg_expects("range", "a non-zero finite step"),
              )
              .into(),
            );
          }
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
          let (from, to, _) = cur_range;
          let dist = (to - from) / step;
          if dist > 0.0 && (!dist.is_finite() || dist > 1_000_000.0) {
            return Err(
              RuntimeError::InvalidArgument(
                first_arg.location,
                arg_expects("range", "a span of at most 1000000 items"),
              )
              .into(),
            );
          }
          return Ok(RofValue::from(ForRange::new(cur_range)));
        }
      }
      Ok(RofValue::from(ForRange::default()))
    }));
    // global 'date' method: creating a DateTime instance
    fns.insert("date", Arc::new(|_, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first(){
        let (opt_format, opt_second_location) = if let Some(second_arg) = args.get(1){
          let second_ty = second_arg.type_of();
          if let Value::String(format) = second_arg.borrow().deref(){
            (Some(format.to_string()), Some(second_arg.location))
          } else {
            return Err(RuntimeError::InvalidArgument(
              second_arg.location,
              arg_expects_got("date", "a timezone or format string", second_ty),
            ).into());
          }
        } else {
          (None, None)
        };
        let first_ty = first_arg.type_of();
        return match first_arg.borrow().deref() {
          Value::Int(timestamp) => {
            if let Some(format) = opt_format{
              if format == "local"{
                // the default value
              } else if format == "utc"{
                let dt = DateTime::from_timestamp_millis(*timestamp).ok_or(Error::from(RuntimeError::InvalidArgument(first_arg.location, format!("date() got an invalid timestamp {timestamp}"))))?;
                return Ok(RofValue::from(dt));
              } else {
                let fixed_offset = FixedOffset::from_str(&format).map_err(|_|{
                  RuntimeError::InvalidArgument(opt_second_location.unwrap(), format!("date() expects a timezone such as 'utc' or '+0800', got '{format}'"))
                })?;
                let fixed_dt = fixed_offset.timestamp_millis_opt(*timestamp).single().ok_or(Error::from(RuntimeError::InvalidArgument(first_arg.location, format!("date() got an invalid timestamp {timestamp}"))))?;
                return Ok(RofValue::from(fixed_dt));
              }
            }
            let local_dt = Local.timestamp_millis_opt(*timestamp).single().ok_or(Error::from(RuntimeError::InvalidArgument(first_arg.location, format!("date() got an invalid timestamp {timestamp}"))))?;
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
            result.map(RofValue::from).map_err(|_|{
              RuntimeError::InvalidArgument(first_arg.location, String::from("date() could not parse the date string")).into()
            })
          },
          _ => {
            return Err(RuntimeError::InvalidArgument(
              first_arg.location,
              arg_expects_got("date", "a timestamp or date string", first_ty),
            ).into())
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
        let keys = obj.keys().into_iter().map(RofValue::from).collect::<Vec<RofValue>>();
        Ok(RofValue::from(keys))
      } else {
        Err(RuntimeError::InvalidArgument(*ctx.get_position(), arg_expects("object_keys", "an object")).into())
      }
    }));
    // object values
    fns.insert("object_values", Arc::new(|_, mut args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      if !args.is_empty() {
        let param = args.remove(0);
        let obj = extract_object_param(&param)?;
        let values = obj.values();
        Ok(RofValue::from(values))
      } else {
        Err(RuntimeError::InvalidArgument(*ctx.get_position(), arg_expects("object_values", "an object")).into())
      }
    }));
    // object parse
    fns.insert("object_parse", Arc::new(|_, args: Vec<RofValue>, ctx, _| -> GenResult<RofValue> {
      if let Some(first_arg) = args.first() {
        let second_arg = args.get(1);
        return match first_arg.borrow().deref(){
          Value::String(code) => {
            match parse_data_literal(code) {
              Ok(value) => Ok(value),
              Err(e) => {
                if let Some(alt_value) = second_arg{
                  Ok(alt_value.clone())
                } else {
                  Err(e)
                }
              }
            }
          }
          Value::Undefined => {
            if let Some(alt_value) = second_arg{
              Ok(alt_value.clone())
            } else {
              Err(RuntimeError::InvalidArgument(
                first_arg.location,
                arg_expects_got("object_parse", "a data literal", "undefined"),
              ).into())
            }
          }
          _ => {
            Ok(first_arg.clone())
          }
        };
      }
      Err(RuntimeError::InvalidArgument(*ctx.get_position(), arg_expects("object_parse", "a data literal")).into())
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn date_and_object_parse_errors() {
    let fns = global_funcs();
    let mut ctx = RofContext::new();
    let mut out = vec![];
    assert!(fns
      .get("date")
      .unwrap()(
        &None,
        vec![RofValue::from(0i64), RofValue::from("not-a-zone")],
        &mut ctx,
        &mut out,
      )
      .is_err());
    assert!(fns
      .get("date")
      .unwrap()(
        &None,
        vec![
          RofValue::from("2020-01-01 00:00:00"),
          RofValue::from("%Y-%m-%d %H:%M:%S"),
        ],
        &mut ctx,
        &mut out,
      )
      .is_err());
    assert!(fns
      .get("object_parse")
      .unwrap()(&None, vec![RofValue::from("{")], &mut ctx, &mut out)
      .is_err());
  }
}
