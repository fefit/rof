use std::sync::{Arc, OnceLock};
use std::{collections::HashMap, ops::Deref};

use anyhow::Ok;

use crate::{
  error::{arg_expects, arg_expects_got, RuntimeError},
  types::GenResult,
  utils::fix_array_index,
  value::{
    extract_this_array,
    impls::{StrictEq, TypeOf},
    FuncHandle, RofValue, Value,
  },
};

fn expect_callback(name: &'static str, this: &Option<RofValue>, arg: Option<&RofValue>) -> anyhow::Error {
  match arg {
    Some(value) => RuntimeError::InvalidArgument(
      value.location,
      arg_expects_got(name, "a function", value.type_of()),
    )
    .into(),
    None => RuntimeError::InvalidArgument(
      this.as_ref().map(|value| value.location).unwrap_or((0, 0)),
      arg_expects(name, "a function"),
    )
    .into(),
  }
}

fn proto_this(this: &Option<RofValue>) -> RofValue {
  this.clone().expect("array prototype this")
}

fn iter_args(this: &RofValue, item: &RofValue, index: usize) -> Vec<RofValue> {
  vec![item.clone(), RofValue::from(index), this.clone()]
}

pub fn array_proto_funcs() -> &'static HashMap<&'static str, FuncHandle> {
  static FUNCS: OnceLock<HashMap<&'static str, FuncHandle>> = OnceLock::new();
  FUNCS.get_or_init(|| {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // map method
    fns.insert(
      "map",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              let mut new_arr = Vec::with_capacity(arr.len());
              for (index, value) in arr.iter().enumerate(){
                new_arr.push(fn_handle.exec(iter_args(&this_val, value, index), ctx, output)?);
              }
              Ok(RofValue::from(new_arr))
            }
            _ => Err(expect_callback("map", this, Some(first_arg))),
          };
        }
        Err(expect_callback("map", this, None))
      }),
    );
    // reduce method
    fns.insert(
      "reduce",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              let (mut init_value, start) = if let Some(init_value) = args.get(1) {
                (init_value.clone(), 0usize)
              } else if arr.is_empty() {
                return Err(
                  RuntimeError::InvalidArgument(
                    this.as_ref().map(|value| value.location).unwrap_or((0, 0)),
                    String::from("reduce() of empty array with no initial value"),
                  )
                  .into(),
                );
              } else {
                (arr[0].clone(), 1usize)
              };
              for (index, value) in arr.iter().enumerate().skip(start) {
                let args = vec![
                  init_value,
                  value.clone(),
                  RofValue::from(index),
                  this_val.clone(),
                ];
                init_value = fn_handle.exec(args, ctx, output)?;
              }
              Ok(init_value)
            }
            _ => Err(expect_callback("reduce", this, Some(first_arg))),
          };
        }
        Err(expect_callback("reduce", this, None))
      }),
    );
    // filter method
    fns.insert(
      "filter",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              let mut new_arr = Vec::with_capacity(arr.len());
              for (index, value) in arr.iter().enumerate(){
                let ret = fn_handle.exec(iter_args(&this_val, value, index), ctx, output)?;
                if ret.is_true(){
                  new_arr.push(value.clone());
                }
              }
              Ok(RofValue::from(new_arr))
            }
            _ => Err(expect_callback("filter", this, Some(first_arg))),
          };
        }
        Err(expect_callback("filter", this, None))
      }),
    );
    // find method
    fns.insert(
      "find",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              for (index, value) in arr.iter().enumerate(){
                let ret = fn_handle.exec(iter_args(&this_val, value, index), ctx, output)?;
                if ret.is_true(){
                  return Ok(value.clone());
                }
              }
              Ok(RofValue::undefined())
            }
            _ => Err(expect_callback("find", this, Some(first_arg))),
          };
        }
        Err(expect_callback("find", this, None))
      }),
    );
    // findLast method
    fns.insert(
      "findLast",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              let last_index = arr.len().saturating_sub(1);
              for (index, value) in arr.iter().rev().enumerate(){
                let ret = fn_handle.exec(iter_args(&this_val, value, last_index - index), ctx, output)?;
                if ret.is_true(){
                  return Ok(value.clone());
                }
              }
              Ok(RofValue::undefined())
            }
            _ => Err(expect_callback("findLast", this, Some(first_arg))),
          };
        }
        Err(expect_callback("findLast", this, None))
      }),
    );
    // findIndex method
    fns.insert(
      "findIndex",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              for (index, value) in arr.iter().enumerate(){
                let ret = fn_handle.exec(iter_args(&this_val, value, index), ctx, output)?;
                if ret.is_true(){
                  return Ok(RofValue::from(index));
                }
              }
              Ok(RofValue::from(-1))
            }
            _ => Err(expect_callback("findIndex", this, Some(first_arg))),
          };
        }
        Err(expect_callback("findIndex", this, None))
      }),
    );
    // findLastIndex method
    fns.insert(
      "findLastIndex",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              let last_index = arr.len().saturating_sub(1);
              for (index, value) in arr.iter().rev().enumerate(){
                let actual_index = last_index - index;
                let ret = fn_handle.exec(iter_args(&this_val, value, actual_index), ctx, output)?;
                if ret.is_true(){
                  return Ok(RofValue::from(actual_index));
                }
              }
              Ok(RofValue::from(-1))
            }
            _ => Err(expect_callback("findLastIndex", this, Some(first_arg))),
          };
        }
        Err(expect_callback("findLastIndex", this, None))
      }),
    );
    // every method
    fns.insert(
      "every",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              for (index, value) in arr.iter().enumerate(){
                let ret = fn_handle.exec(iter_args(&this_val, value, index), ctx, output)?;
                if ret.is_false(){
                  return Ok(RofValue::from(false));
                }
              }
              Ok(RofValue::from(true))
            }
            _ => Err(expect_callback("every", this, Some(first_arg))),
          };
        }
        Err(expect_callback("every", this, None))
      }),
    );
    // some method
    fns.insert(
      "some",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.borrow().deref(){
            Value::Function(fn_handle) => {
              let this_val = proto_this(this);
              for (index, value) in arr.iter().enumerate(){
                let ret = fn_handle.exec(iter_args(&this_val, value, index), ctx, output)?;
                if ret.is_true(){
                  return Ok(RofValue::from(true));
                }
              }
              Ok(RofValue::from(false))
            }
            _ => Err(expect_callback("some", this, Some(first_arg))),
          };
        }
        Err(expect_callback("some", this, None))
      }),
    );
    // join method
    fns.insert(
      "join",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        let total = arr.len();
        let ret = if total == 0{
          RofValue::from("")
        } else if total == 1{
          RofValue::from(arr[0].to_string())
        } else {
          let sep = if args.is_empty(){
            String::from(",")
          } else if let Value::String(cur_sep) = args[0].borrow().deref(){
            cur_sep.as_str().to_string()
          }  else {
            args[0].to_string()
          };
          let mut ret = String::new();
          arr[0].append_to(&mut ret);
          for item in &arr[1..]{
            ret.push_str(&sep);
            item.append_to(&mut ret);
          }
          RofValue::from(ret)
        };
        Ok(ret)
      }),
    );
    // slice method
    fns.insert(
      "slice",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        let total = arr.len();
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
          if let Some(this_val) = this {
            return Ok(this_val.clone());
          }
        }
        Ok(RofValue::from(arr[start_index..end_index].to_vec()))
      }),
    );
    // chunk method
    fns.insert(
      "chunk",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        let count = args.first().and_then(|arg| arg.as_i64()).filter(|n| *n > 0);
        if let Some(count) = count {
          let count = count as usize;
          let total = arr.len();
          let dec_count = if total % count != 0 { 1 } else { 0 };
          let group_count = total / count + dec_count;
          let mut chunks = Vec::with_capacity(group_count);
          let mut start_idx = 0;
          if group_count > 1 {
            for _ in 0..(group_count - 1) {
              let end_idx = start_idx + count;
              chunks.push(RofValue::from(arr[start_idx..end_idx].to_vec()));
              start_idx = end_idx;
            }
          }
          chunks.push(RofValue::from(arr[start_idx..].to_vec()));
          return Ok(RofValue::from(chunks));
        }
        let (location, reason) = match args.first() {
          Some(first_arg) => (
            first_arg.location,
            if first_arg.as_i64().is_some() {
              arg_expects("chunk", "a positive integer")
            } else {
              arg_expects_got("chunk", "a positive integer", first_arg.type_of())
            },
          ),
          None => (
            this.as_ref().map(|value| value.location).unwrap_or((0, 0)),
            arg_expects("chunk", "a positive integer"),
          ),
        };
        Err(RuntimeError::InvalidArgument(location, reason).into())
      }),
    );
    // concat method
    fns.insert(
      "concat",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        let mut ret = arr.to_vec();
        for item in args.iter(){
          if let Value::Array(item) = item.borrow().deref(){
            ret.extend_from_slice(item.as_slice());
          } else {
            ret.push(item.clone());
          }
        }
        Ok(RofValue::from(ret))
      }),
    );
     // toReversed method
     fns.insert(
      "toReversed",
      Arc::new(|this, _, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        let ret = arr.iter().rev().cloned().collect::<Vec<RofValue>>();
        Ok(RofValue::from(ret))
      }),
    );
    // includes method
    fns.insert(
      "includes",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(search) = args.first() {
          for item in arr.iter() {
            if item.strict_eq(search) {
              return Ok(RofValue::from(true));
            }
          }
        }
        Ok(RofValue::from(false))
      }),
    );
    // indexOf method
    fns.insert(
      "indexOf",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(search) = args.first() {
          for (index, item) in arr.iter().enumerate() {
            if item.strict_eq(search) {
              return Ok(RofValue::from(index));
            }
          }
        }
        Ok(RofValue::from(-1))
      }),
    );
    // lastIndexOf method
    fns.insert(
      "lastIndexOf",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(search) = args.first() {
          for (index, item) in arr.iter().rev().enumerate() {
            if item.strict_eq(search) {
              return Ok(RofValue::from(arr.len() - index - 1));
            }
          }
        }
        Ok(RofValue::from(-1))
      }),
    );
    fns
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::context::RofContext;
  use crate::value::RofValue;

  #[test]
  fn slice_and_chunk_edges() {
    let fns = array_proto_funcs();
    let this = Some(RofValue::from(vec![
      RofValue::from(1i64),
      RofValue::from(2i64),
      RofValue::from(3i64),
      RofValue::from(4i64),
    ]));
    let mut ctx = RofContext::new();
    let mut out = vec![];
    let _ = fns.get("slice").unwrap()(&this, vec![], &mut ctx, &mut out);
    let _ = fns.get("chunk").unwrap()(
      &this,
      vec![RofValue::from(2i64)],
      &mut ctx,
      &mut out,
    );
    let _ = fns.get("chunk").unwrap()(
      &this,
      vec![RofValue::from(0i64)],
      &mut ctx,
      &mut out,
    );
  }
}
