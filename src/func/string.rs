use std::cell::RefCell;
use std::sync::{Arc, OnceLock};
use std::{cmp::Ordering, collections::HashMap, ops::Deref};

use regex::Captures;

use crate::{
  context::RofContext,
  error::{arg_expects, arg_expects_got, RuntimeError},
  types::GenResult,
  utils::fix_array_index,
  value::{
    extend::{regex_haystack, RegExp}, extract_this_string,
    impls::{ToNumber, TypeOf},
    FuncHandle, RofValue, Value,
  },
};

pub fn string_proto_funcs() -> &'static HashMap<&'static str, FuncHandle> {
  static FUNCS: OnceLock<HashMap<&'static str, FuncHandle>> = OnceLock::new();
  FUNCS.get_or_init(|| {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // slice method
    fns.insert(
      "match",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let (location, reason) = if let Some(value) = args.first(){
          if let Value::Extend(ext_value) = value.borrow().deref(){
            if let Some(exp) = ext_value.as_any().downcast_ref::<RegExp>(){
              regex_haystack(&cur_str)?;
              return Ok(exp.r#match(&cur_str));
            }
          }
          (value.location, arg_expects_got("match", "a regexp", value.type_of()))
        } else {
          (this.as_ref().unwrap().location, arg_expects("match", "a regexp"))
        };
        Err(RuntimeError::InvalidArgument(location, reason).into())
      }),
    );
    // includes method
    fns.insert(
      "includes",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(value) = args.first() {
          if let Some(search) = value.as_str() {
            return Ok(RofValue::from(cur_str.contains(&*search)));
          }
        }
        Ok(RofValue::from(false))
      }),
    );
    // startsWith method
    fns.insert(
      "startsWith",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let mut flag = false;
        if let Some(value) = args.first() {
          flag = match value.borrow().deref() {
            Value::String(search) => cur_str.starts_with(search.as_str()),
            _ => cur_str.starts_with(&value.to_string())
          };
        }
        Ok(RofValue::from(flag))
      }),
    );
    // endsWith method
    fns.insert(
      "endsWith",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let mut flag = false;
        if let Some(value) = args.first() {
          flag = match value.borrow().deref() {
            Value::String(search) => cur_str.ends_with(search.as_str()),
            _ => cur_str.ends_with(&value.to_string())
          };
        }
        Ok(RofValue::from(flag))
      }),
    );
    // repeat method
    fns.insert(
      "repeat",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(value) = args.first() {
          let repeat_times = match value.to_number().borrow().deref() {
            Value::Int(int) => *int,
            Value::Float(float) => {
              if float.is_nan() {
                0
              } else if float.is_infinite(){
                -1
              } else {
                *float as i64
              }
            }
            _ => 0
          };
          match repeat_times.cmp(&0) {
            Ordering::Greater => {
              let n = repeat_times as usize;
              let too_large = cur_str
                .len()
                .checked_mul(n)
                .map(|len| len > 16 * 1024 * 1024)
                .unwrap_or(true);
              if too_large {
                return Err(
                  RuntimeError::InvalidArgument(
                    value.location,
                    arg_expects("repeat", "a count whose result fits in 16MiB"),
                  )
                  .into(),
                );
              }
              return Ok(RofValue::from(cur_str.repeat(n)));
            }
            Ordering::Less => return Err(RuntimeError::InvalidArgument(value.location, arg_expects("repeat", "a non-negative count")).into()),
            _ => {
              // continue
            }
          };
        }
        Ok(RofValue::from(""))
      }),
    );
    // indexOf method
    fns.insert(
      "indexOf",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(first) = args.first(){
          let opt_index = match first.borrow().deref(){
            Value::Undefined | Value::Null => None,
            Value::String(search) => cur_str.find(search.as_str()),
            _ => cur_str.find(&first.to_string()),
          };
          if let Some(index) = opt_index{
            let bytes = cur_str.as_bytes();
            let bytes = &bytes[..index];
            return Ok(RofValue::from(std::str::from_utf8(bytes).unwrap().chars().count()));
          }
        }
        Ok(RofValue::from(-1))
      }),
    );
    // codePointAt method
    fns.insert(
      "codePointAt",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(first) = args.first(){
          let index = first.to_number();
          let opt_index = match index.borrow().deref(){
            Value::Int(int) => {
              if *int >= 0{
                Some(*int as usize)
              } else {
                None
              }
            }
            Value::Float(float) => {
              if float.is_nan() || float.is_infinite() || *float < 0.0{
                None
              } else {
                Some(*float as usize)
              }
            }
            _ => None
          };
          if let Some(index) = opt_index{
            let chars = cur_str.chars().collect::<Vec<char>>();
            if index < chars.len(){
              return Ok(RofValue::from(chars[index] as usize));
            }
          }
        }
        Ok(RofValue::undefined())
      }),
    );
    // trim method
    fns.insert(
      "trim",
      Arc::new(|this, _: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let trimmed = cur_str.trim();
        if trimmed.len() == cur_str.len() {
          return Ok(this.clone().unwrap());
        }
        Ok(RofValue::from(trimmed))
      }),
    );
    // trimStart method
    fns.insert(
      "trimStart",
      Arc::new(|this, _: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let trimmed = cur_str.trim_start();
        if trimmed.len() == cur_str.len() {
          return Ok(this.clone().unwrap());
        }
        Ok(RofValue::from(trimmed))
      }),
    );
    // trimEnd method
    fns.insert(
      "trimEnd",
      Arc::new(|this, _: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let trimmed = cur_str.trim_end();
        if trimmed.len() == cur_str.len() {
          return Ok(this.clone().unwrap());
        }
        Ok(RofValue::from(trimmed))
      }),
    );
    // padStart method
    fns.insert(
      "padStart",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
        let cur_str = extract_this_string(this)?;
        if let Some(first) = args.first(){
          let count = match first.borrow().deref(){
            Value::Int(int) => *int,
            Value::Float(float) => {
              if float.is_infinite(){
                return Err(RuntimeError::InvalidArgument(first.location, arg_expects("padStart", "a finite count")).into());
              } else if float.is_nan(){
                0
              } else {
                *float as i64
              }
            },
            _ => 0
          };
          let total_chars = cur_str.chars().count();
          if count > total_chars as i64 {
            let pad = if let Some(fill) = args.get(1){
              match fill.borrow().deref(){
                Value::String(pad) => {
                  pad.as_str().to_string()
                }
                Value::Undefined => String::from(" "),
                _ => fill.to_string(),
              }
            } else {
              String::from(" ")
            };
            let prepend_count = (count as usize) - total_chars;
            if prepend_count > 16 * 1024 * 1024 {
              return Err(
                RuntimeError::InvalidArgument(
                  first.location,
                  arg_expects("padStart", "a count whose result fits in 16MiB"),
                )
                .into(),
              );
            }
            let pad_chars = pad.chars().collect::<Vec<char>>();
            let total_pad_chars = pad_chars.len();
            if total_pad_chars == 0 {
              return Ok(this.clone().unwrap());
            }
            let repeat_count = prepend_count / total_pad_chars;
            let left_count = prepend_count - repeat_count * total_pad_chars;
            let mut ret = if repeat_count != 0{
              pad.repeat(repeat_count)
            } else {
              String::new()
            };
            if left_count != 0{
              for &ch in &pad_chars[..left_count]{
                ret.push(ch);
              }
            }
            ret.push_str(&cur_str);
            return Ok(RofValue::from(ret));
          }
        }
        Ok(this.clone().unwrap())
      }),
    );
    // padEnd method
    fns.insert(
      "padEnd",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
        let cur_str = extract_this_string(this)?;
        if let Some(first) = args.first(){
          let count = match first.borrow().deref(){
            Value::Int(int) => *int,
            Value::Float(float) => {
              if float.is_infinite(){
                return Err(RuntimeError::InvalidArgument(first.location, arg_expects("padEnd", "a finite count")).into());
              } else if float.is_nan(){
                0
              } else {
                *float as i64
              }
            },
            _ => 0
          };
          let total_chars = cur_str.chars().count();
          if count > total_chars as i64 {
            let pad = if let Some(fill) = args.get(1){
              match fill.borrow().deref(){
                Value::String(pad) => {
                  pad.as_str().to_string()
                }
                Value::Undefined => String::from(" "),
                _ => fill.to_string(),
              }
            } else {
              String::from(" ")
            };
            let prepend_count = (count as usize) - total_chars;
            if prepend_count > 16 * 1024 * 1024 {
              return Err(
                RuntimeError::InvalidArgument(
                  first.location,
                  arg_expects("padEnd", "a count whose result fits in 16MiB"),
                )
                .into(),
              );
            }
            let pad_chars = pad.chars().collect::<Vec<char>>();
            let total_pad_chars = pad_chars.len();
            if total_pad_chars == 0 {
              return Ok(this.clone().unwrap());
            }
            let repeat_count = prepend_count / total_pad_chars;
            let left_count = prepend_count - repeat_count * total_pad_chars;
            let mut ret = cur_str.to_string();
            if repeat_count != 0{
              for _ in 0..repeat_count{
                ret.push_str(&pad);
              }
            }
            if left_count != 0{
              for &ch in &pad_chars[..left_count]{
                ret.push(ch);
              }
            }
            return Ok(RofValue::from(ret));
          }
        }
        Ok(this.clone().unwrap())
      }),
    );
    // slice method
    fns.insert(
      "slice",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let chars = cur_str.chars().collect::<Vec<char>>();
        let total = chars.len();
        let args_count = args.len();
        let (start_index, end_index) = if args_count >= 2{
          let start_index = fix_array_index(&args[0], total);
          let end_index = fix_array_index(&args[1], total);
          if start_index > end_index{
            (start_index, start_index)
          } else {
            (start_index, end_index)
          }
        } else if args_count == 1{
          (fix_array_index(&args[0], total), total)
        } else {
          (0, total)
        };
        if start_index == 0 && end_index == total {
          return Ok(this.clone().unwrap());
        }
        Ok(RofValue::from(chars[start_index..end_index].iter().collect::<String>()))
      }),
    );
    // split method
    fns.insert(
      "split",
      Arc::new(|this, args: Vec<RofValue>, _, _| -> GenResult<RofValue> {
        let cur_str = extract_this_string(this)?;
        if let Some(first_arg) = args.first(){
          match first_arg.borrow().deref(){
            Value::String(sep) => {
              if sep.is_empty() {
                return Ok(RofValue::from(
                  cur_str
                    .chars()
                    .map(|ch| RofValue::from(ch.to_string()))
                    .collect::<Vec<RofValue>>(),
                ));
              }
              return Ok(RofValue::from(cur_str.split(sep.as_str()).map(RofValue::from).collect::<Vec<RofValue>>()));
            },
            Value::Extend(ext_value) => {
              if let Some(exp) = ext_value.as_any().downcast_ref::<RegExp>(){
                regex_haystack(&cur_str)?;
                let segs = exp.split(&cur_str).map(RofValue::from).collect::<Vec<RofValue>>();
                return Ok(RofValue::from(segs));
              }
              return Ok(RofValue::from(cur_str.split(&ext_value.to_string()).map(RofValue::from).collect::<Vec<RofValue>>()));
            }
            other => {
              return Ok(RofValue::from(cur_str.split(&other.to_string()).map(RofValue::from).collect::<Vec<RofValue>>()));
            }
          };
        }
        Ok(RofValue::from(vec![this.clone().unwrap()]))
      }),
    );
    // replace method
    fns.insert(
      "replace",
      Arc::new(|this, args: Vec<RofValue>, ctx: &mut RofContext, output| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if !args.is_empty(){
          let undef = RofValue::undefined();
          let to = if let Some(to) = args.get(1){
            to
          } else {
            &undef
          };
          let ret = match args[0].borrow().deref(){
            Value::String(from) => cur_str.replacen(from.as_str(), &to.to_string(), 1),
            Value::Extend(ext_value) => {
              if let Some(exp) = ext_value.as_any().downcast_ref::<RegExp>(){
                regex_haystack(&cur_str)?;
                if let Value::Function(rep_handle) = to.borrow().deref(){
                  let captured = RefCell::new(None);
                  let replaced = exp.replace(&cur_str, |caps: &Captures|{
                      if captured.borrow().is_some() {
                        return String::new();
                      }
                      let mut args: Vec<RofValue> = vec![];
                      for cap in caps.iter() {
                        let v = if let Some(cap) = cap{
                          RofValue::from(cap.as_str())
                        } else {
                          RofValue::undefined()
                        };
                        args.push(v);
                      }
                      let offset = caps.get(0).unwrap().start();
                      args.push(RofValue::from(offset));
                      args.push(this.clone().unwrap());
                      match rep_handle.exec(args, ctx, output) {
                        Ok(value) => value.to_string(),
                        Err(err) => {
                          *captured.borrow_mut() = Some(err);
                          String::new()
                        }
                      }
                  });
                  if let Some(err) = captured.into_inner() {
                    return Err(err);
                  }
                  return Ok(RofValue::from(replaced));
                } else {
                  exp.replace(&cur_str, &to.to_string())
                }
              } else {
                cur_str.replacen(&ext_value.to_string(), &to.to_string(), 1)
              }
            }
            _ => cur_str.replacen(&args[0].to_string(), &to.to_string(), 1)
          };
          return Ok(RofValue::from(ret));
        }
        Ok(this.clone().unwrap())
      }),
    );
    // replaceAll
    fns.insert(
      "replaceAll",
      Arc::new(|this, args: Vec<RofValue>, ctx: &mut RofContext, output| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if !args.is_empty(){
          let undef = RofValue::undefined();
          let to = if let Some(to) = args.get(1){
            to
          } else {
            &undef
          };
          let ret = match args[0].borrow().deref(){
            Value::String(from) => cur_str.replace(from.as_str(), &to.to_string()),
            Value::Extend(ext_value) => {
              if let Some(exp) = ext_value.as_any().downcast_ref::<RegExp>(){
                regex_haystack(&cur_str)?;
                if let Value::Function(rep_handle) = to.borrow().deref(){
                  let captured = RefCell::new(None);
                  let replaced = exp.replace_all(&cur_str, |caps: &Captures|{
                      if captured.borrow().is_some() {
                        return String::new();
                      }
                      let mut args: Vec<RofValue> = vec![];
                      for cap in caps.iter() {
                        let v = if let Some(cap) = cap{
                          RofValue::from(cap.as_str())
                        } else {
                          RofValue::undefined()
                        };
                        args.push(v);
                      }
                      let offset = caps.get(0).unwrap().start();
                      args.push(RofValue::from(offset));
                      args.push(this.clone().unwrap());
                      match rep_handle.exec(args, ctx, output) {
                        Ok(value) => value.to_string(),
                        Err(err) => {
                          *captured.borrow_mut() = Some(err);
                          String::new()
                        }
                      }
                  });
                  if let Some(err) = captured.into_inner() {
                    return Err(err);
                  }
                  return Ok(RofValue::from(replaced));
                } else {
                  exp.replace_all(&cur_str, &to.to_string())
                }
              } else {
                cur_str.replace(&ext_value.to_string(), &to.to_string())
              }
            }
            _ => cur_str.replace(&args[0].to_string(), &to.to_string())
          };
          return Ok(RofValue::from(ret));
        }
        Ok(this.clone().unwrap())
      }),
    );
    fns
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::context::RofContext;
  use crate::value::{extend::RegExp, RofValue};
  use std::convert::TryFrom;

  #[test]
  fn string_method_edge_values() {
    let fns = string_proto_funcs();
    let this = Some(RofValue::from("aba"));
    let mut ctx = RofContext::new();
    let mut out = vec![];
    let nan = RofValue::from(<f64>::NAN);
    let inf = RofValue::from(f64::INFINITY);
    let _ = fns.get("endsWith").unwrap()(&this, vec![RofValue::from(1i64)], &mut ctx, &mut out);
    let _ = fns.get("repeat").unwrap()(&this, vec![nan.clone()], &mut ctx, &mut out);
    let _ = fns.get("repeat").unwrap()(&this, vec![RofValue::from(2.25f64)], &mut ctx, &mut out);
    let _ = fns.get("repeat").unwrap()(&this, vec![RofValue::from("x")], &mut ctx, &mut out);
    let _ = fns.get("indexOf").unwrap()(&this, vec![RofValue::null()], &mut ctx, &mut out);
    let _ = fns.get("codePointAt").unwrap()(&this, vec![nan.clone()], &mut ctx, &mut out);
    let _ = fns.get("codePointAt").unwrap()(&this, vec![RofValue::from("x")], &mut ctx, &mut out);
    let _ = fns.get("padStart").unwrap()(&this, vec![nan.clone()], &mut ctx, &mut out);
    let _ = fns.get("padStart").unwrap()(&this, vec![RofValue::from(4.5f64)], &mut ctx, &mut out);
    let _ = fns.get("padStart").unwrap()(&this, vec![RofValue::from(1i64)], &mut ctx, &mut out);
    let _ = fns.get("padStart").unwrap()(
      &this,
      vec![RofValue::from(4i64), RofValue::from("xy")],
      &mut ctx,
      &mut out,
    );
    let _ = fns.get("padEnd").unwrap()(&this, vec![RofValue::from(8.25f64)], &mut ctx, &mut out);
    let _ = fns.get("padEnd").unwrap()(
      &this,
      vec![RofValue::from(8i64), RofValue::from("xy")],
      &mut ctx,
      &mut out,
    );
    let _ = fns.get("replace").unwrap()(&this, vec![], &mut ctx, &mut out);
    let _ = fns.get("replaceAll").unwrap()(&this, vec![], &mut ctx, &mut out);
    let re = RofValue::from(RegExp::try_from("(a)|(x)").unwrap());
    let repl = RofValue::from_str("(m, a, b)=>b || 'z'", None).unwrap();
    let _ = fns.get("replace").unwrap()(&this, vec![re.clone(), repl.clone()], &mut ctx, &mut out);
    let _ = fns.get("replaceAll").unwrap()(&this, vec![re, repl], &mut ctx, &mut out);
    let _ = inf;
  }
}
