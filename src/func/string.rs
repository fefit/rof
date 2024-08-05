use std::{cmp::Ordering, collections::HashMap, ops::Deref, rc::Rc};

use regex::Captures;

use crate::{
  context::RofContext,
  error::{CallProtoFn, MethodCall},
  types::GenResult,
  utils::fix_array_index,
  value::{extend::RegExp, extract_this_string, impls::ToNumber, FuncHandle, RofValue, Value},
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
    // repeat method
    fns.insert(
      "repeat",
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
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
            Ordering::Greater => return Ok(RofValue::from(cur_str.repeat(repeat_times as usize))),
            Ordering::Less => return Err(MethodCall::Argument("call 'repeat' with invalid count value".to_string()).into()),
            _ => {
              // continue
            }
          };
        }
        Ok(RofValue::from(""))
      }),
    );
    // trim method
    fns.insert(
      "trim",
      Rc::new(|this: &Option<RofValue>, _: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        Ok(RofValue::from(cur_str.trim()))
      }),
    );
    // trimStart method
    fns.insert(
      "trimStart",
      Rc::new(|this: &Option<RofValue>, _: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        Ok(RofValue::from(cur_str.trim_start()))
      }),
    );
    // trimEnd method
    fns.insert(
      "trimEnd",
      Rc::new(|this: &Option<RofValue>, _: Vec<RofValue>, _| -> GenResult<RofValue>  {
        let cur_str = extract_this_string(this)?;
        Ok(RofValue::from(cur_str.trim_end()))
      }),
    );
    // padStart method
    // fns.insert(
    //   "padStart",
    //   Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, _| -> GenResult<RofValue>  {
    //     let cur_str = extract_this_string(this)?;
    //     if let Some(first) = args.first(){
    //       let count = match first.borrow().deref(){
    //         Value::Int(int) => *int,
    //         Value::Float(float) => {
    //           if float.is_infinite(){
    //             return Err(MethodCall::Argument("'padStart' invalid count value 'Infinity'".to_string()).into());
    //           } else float.is_nan(){
    //             0
    //           } else{
    //             *float as i64
    //           }
    //         },
    //         _ => 0
    //       };
    //       if count > 0 {
    //         if let Some(fill) = args.get(1){
    //           match fill.borrow().deref(){
    //             Value::String(pad) => {
    //               return Ok(RofValue::from(format!("{<width}")))
    //             }
    //             Value::Undefined => String::from(" "),
    //           };
    //         }
    //       }
    //     }
    //     Ok(RofValue::from(this.unwrap().clone()))
    //   }),
    // );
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
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, ctx: &mut RofContext| -> GenResult<RofValue>  {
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
                  return Ok(RofValue::from(exp.replace(&cur_str, |caps: &Captures|{
                      let args: Vec<RofValue> = caps.iter().map(|v|{
                        if let Some(v) = v{
                          RofValue::from(v.as_str())
                        } else {
                          RofValue::undefined()
                        }
                      }).collect();
                      rep_handle.exec(args, ctx).unwrap().to_string()
                  })));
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
      Rc::new(|this: &Option<RofValue>, args: Vec<RofValue>, ctx: &mut RofContext| -> GenResult<RofValue>  {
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
                  return Ok(RofValue::from(exp.replace_all(&cur_str, |caps: &Captures|{
                      let args: Vec<RofValue> = caps.iter().map(|v|{
                        if let Some(v) = v{
                          RofValue::from(v.as_str())
                        } else {
                          RofValue::undefined()
                        }
                      }).collect();
                      rep_handle.exec(args, ctx).unwrap().to_string()
                  })));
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
  };
}
