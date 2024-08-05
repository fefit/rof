use std::{collections::HashMap, ops::Deref, rc::Rc};

use crate::{
  error::CallProtoFn,
  types::GenResult,
  utils::fix_array_index,
  value::{extend::RegExp, extract_this_string, FuncHandle, RofValue, Value},
};

thread_local! {
  pub static STRING_PROTO_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    // slice method
    fns.insert(
      "match",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(value) = args.first(){
          if let Value::Extend(ext_value) = value.borrow().deref(){
            if let Some(exp) = ext_value.as_any().downcast_ref::<RegExp>(){
              return Ok(exp.r#match(cur_str.as_str()));
            }
          }
        }
        Err(CallProtoFn::StringProtoThisArg.into())
      }),
    );
    // includes method
    fns.insert(
      "includes",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        if let Some(value) = args.first() {
          if let Some(search) = value.as_str() {
            return Ok(RofValue::from(cur_str.contains(search.as_str())));
          }
        }
        Ok(RofValue::from(false))
      }),
    );
    // startsWith method
    fns.insert(
      "startsWith",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let mut flag = false;
        if let Some(value) = args.first() {
          flag = match value.borrow().deref() {
            Value::String(search) => cur_str.starts_with(search),
            _ => cur_str.starts_with(&value.to_string())
          };
        }
        Ok(RofValue::from(flag))
      }),
    );
    // endsWith method
    fns.insert(
      "endsWith",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        let mut flag = false;
        if let Some(value) = args.first() {
          flag = match value.borrow().deref() {
            Value::String(search) => cur_str.ends_with(search),
            _ => cur_str.ends_with(&value.to_string())
          };
        }
        Ok(RofValue::from(flag))
      }),
    );
    // slice method
    fns.insert(
      "slice",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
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
        Ok(RofValue::from(chars[start_index..end_index].iter().collect::<String>()))
      }),
    );
    // replace method
    fns.insert(
      "replace",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
        if !args.is_empty(){
          let cur_str = extract_this_string(this)?;
          let undef = RofValue::undefined();
          let to = if let Some(to) = args.get(1){
            to
          } else {
            &undef
          };
          let ret = match args[0].borrow().deref(){
            Value::String(from) => cur_str.replacen(from, &to.to_string(), 1),
            Value::Extend(ext_value) => {
              if let Some(exp) = ext_value.as_any().downcast_ref::<RegExp>(){
                if let Value::Function(rep_handle) = to.borrow().deref(){
                  let caps = exp.r#match(&cur_str);
                  
                } else {
                  exp.replace(&cur_str, &to.to_string())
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
  };
}
