use std::{borrow::Borrow, cell::RefCell, collections::HashMap, ops::Deref, sync::Arc};

use anyhow::Ok;

use crate::{
  error::RuntimeError,
  types::GenResult,
  utils::fix_array_index,
  value::{extract_this_array, impls::StrictEq, FuncHandle, RofValue, Value},
};

thread_local! {
  pub static ARRAY_PROTO_FUNCS: RefCell<HashMap<&'static str, FuncHandle>> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // map method
    fns.insert(
      "map",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              let mut new_arr = Vec::with_capacity(arr.len());
              for (index, value) in arr.iter().enumerate(){
                let args = vec![
                  value.clone(),
                  RofValue::from(index),
                  RofValue::from(arr.clone())
                ];
                new_arr.push(fn_handle.exec(args, ctx, output)?);
              }
              Ok(RofValue::from(new_arr))
            }
            _ => {
              Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'map' method needs a function parameter, but got {}", first_arg)).into())
            }
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'map' method needs a function parameter".to_string()).into())
      }),
    );
    // reduce method
    fns.insert(
      "reduce",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              let mut init_value = if let Some(init_value) = args.get(1){
                init_value.clone()
              } else {
                RofValue::undefined()
              };
              for (index, value) in arr.iter().enumerate(){
                let args = vec![
                  init_value,
                  value.clone(),
                  RofValue::from(index),
                  RofValue::from(arr.clone())
                ];
                init_value = fn_handle.exec(args, ctx, output)?;
              }
              Ok(init_value)
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'reduce' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'reduce' method needs a function parameter".to_string()).into())
      }),
    );
    // filter method
    fns.insert(
      "filter",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              let mut new_arr = Vec::with_capacity(arr.len());
              for (index, value) in arr.iter().enumerate(){
                let args = vec![
                  value.clone(),
                  RofValue::from(index),
                  RofValue::from(arr.clone())
                ];
                let ret = fn_handle.exec(args, ctx, output)?;
                if ret.is_true(){
                  new_arr.push(value.clone());
                }
              }
              Ok(RofValue::from(new_arr))
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'filter' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'filter' method needs a function parameter".to_string()).into())
      }),
    );
    // find method
    fns.insert(
      "find",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              for (index, value) in arr.iter().enumerate(){
                let args = vec![
                  value.clone(),
                  RofValue::from(index),
                  RofValue::from(arr.clone())
                ];
                let ret = fn_handle.exec(args, ctx, output)?;
                if ret.is_true(){
                  return Ok(value.clone());
                }
              }
              Ok(RofValue::undefined())
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'find' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'find' method needs a function parameter".to_string()).into())
      }),
    );
    // findLast method
    fns.insert(
      "findLast",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              let last_index = arr.len() - 1;
              for (index, value) in arr.iter().rev().enumerate(){
                let args = vec![
                  value.clone(),
                  RofValue::from(last_index - index),
                  RofValue::from(arr.clone())
                ];
                let ret = fn_handle.exec(args, ctx, output)?;
                if ret.is_true(){
                  return Ok(value.clone());
                }
              }
              Ok(RofValue::undefined())
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'findLast' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'findLast' method needs a function parameter".to_string()).into())
      }),
    );
    // findIndex method
    fns.insert(
      "findIndex",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              for (index, value) in arr.iter().enumerate(){
                let args = vec![
                  value.clone(),
                  RofValue::from(index),
                  RofValue::from(arr.clone())
                ];
                let ret = fn_handle.exec(args, ctx, output)?;
                if ret.is_true(){
                  return Ok(RofValue::from(index));
                }
              }
              Ok(RofValue::from(-1))
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'findIndex' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'findIndex' method needs a function parameter".to_string()).into())
      }),
    );
    // findLastIndex method
    fns.insert(
      "findLastIndex",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue>  {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              let last_index = arr.len() - 1;
              for (index, value) in arr.iter().rev().enumerate(){
                let actual_index = last_index - index;
                let args = vec![
                  value.clone(),
                  RofValue::from(actual_index),
                  RofValue::from(arr.clone())
                ];
                let ret = fn_handle.exec(args, ctx, output)?;
                if ret.is_true(){
                  return Ok(RofValue::from(actual_index));
                }
              }
              Ok(RofValue::from(-1))
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'findLastIndex' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'findLastIndex' method needs a function parameter".to_string()).into())
      }),
    );
    // every method
    fns.insert(
      "every",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              for (index, value) in arr.iter().enumerate(){
                let args = vec![
                  value.clone(),
                  RofValue::from(index),
                  RofValue::from(arr.clone())
                ];
                let ret = fn_handle.exec(args, ctx, output)?;
                if ret.is_false(){
                  return Ok(RofValue::from(false));
                }
              }
              Ok(RofValue::from(true))
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'every' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'every' method needs a function parameter".to_string()).into())
      }),
    );
    // some method
    fns.insert(
      "some",
      Arc::new(|this, args, ctx, output| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          return match first_arg.inner_value.lock().unwrap().deref(){
            Value::Function(fn_handle) => {
              for (index, value) in arr.iter().enumerate(){
                let args = vec![
                  value.clone(),
                  RofValue::from(index),
                  RofValue::from(arr.clone())
                ];
                let ret = fn_handle.exec(args, ctx, output)?;
                if ret.is_true(){
                  return Ok(RofValue::from(true));
                }
              }
              Ok(RofValue::from(false))
            }
            _ => Err(RuntimeError::InvalidArgument(first_arg.location, format!("the 'some' method needs a function parameter, but got {}", first_arg)).into())
          };
        }
        Err(RuntimeError::InvalidArgument(this.as_ref().unwrap().location, "the 'some' method needs a function parameter".to_string()).into())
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
          } else if let Value::String(cur_sep) = args[0].inner_value.lock().unwrap().deref(){
            cur_sep.to_string()
          }  else {
            args[0].to_string()
          };
          let mut ret = arr[0].to_string();
          for item in &arr[1..]{
            ret.push_str(&sep);
            if let Value::String(value) = item.inner_value.lock().unwrap().deref(){
              ret.push_str(value);
            } else {
              ret.push_str(&item.to_string());
            }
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
        Ok(RofValue::from(arr[start_index..end_index].to_vec()))
      }),
    );
    // chunk method
    fns.insert(
      "chunk",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        if let Some(first_arg) = args.first(){
          if let &Value::Int(count) = first_arg.inner_value.lock().unwrap().deref(){
            if count > 0 {
              let count = count as usize;
              let total = arr.len();
              let dec_count = if total % count != 0 { 1 } else { 0 };
              let group_count = total / count + dec_count;
              let mut chunks = Vec::with_capacity(group_count);
              let mut start_idx = 0;
              if group_count > 1{
                for _ in 0..(group_count-1){
                  let end_idx = start_idx + count;
                  chunks.push(RofValue::from(arr[start_idx .. end_idx].to_vec()));
                  start_idx = end_idx;
                }
              }
              chunks.push(RofValue::from(arr[start_idx..].to_vec()));
              return Ok(RofValue::from(chunks));
            }
          }
        }
        Ok(RofValue::from(vec![this.clone().unwrap()]))
      }),
    );
    // concat method
    fns.insert(
      "concat",
      Arc::new(|this, args, _, _| -> GenResult<RofValue> {
        let arr = extract_this_array(this)?;
        let mut ret = arr.inner_value.lock().unwrap().deref().to_vec();
        for item in args.iter(){
          if let Value::Array(item) = item.inner_value.lock().unwrap().deref(){
            ret.extend_from_slice(item);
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
    RefCell::new(fns)
  };
}
