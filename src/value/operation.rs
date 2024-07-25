use std::ops::{Add, Deref};

use super::{RofValue, Value};

pub trait ToNumber {
  fn to_number(&self) -> RofValue;
}

impl ToNumber for RofValue {
  fn to_number(&self) -> RofValue {
    match self.borrow().deref(){
        Value::Int()
      }
  }
}

// add +
impl Add for RofValue {
  type Output = RofValue;
  fn add(self, rhs: Self) -> Self::Output {
    match self.borrow().deref() {
      Value::Int(num) => match rhs.borrow().deref() {
        Value::Int(r_num) => Value::Int(*num + *r_num).into(),
        Value::Float(r_num) => Value::Float(*r_num + *num as f64).into(),
        Value::Bool(r_bool) => Value::Int(if *r_bool { *num + 1 } else { *num }).into(),
        Value::Undefined => Value::Float(f64::NAN).into(),
        Value::Null => Value::Int(*num).into(),
        Value::Keyword(kw) => {
          panic!("unexpected keyword");
        }
        other => {
          let mut cur_str = num.to_string();
          cur_str.push_str(&rhs.to_string());
          Value::String(cur_str).into()
        }
      },
      Value::Float(num) => match rhs.borrow().deref() {
        Value::Int(r_num) => Value::Float(*num + *r_num as f64).into(),
        Value::Float(r_num) => Value::Float(*num + *r_num as f64).into(),
        Value::Bool(r_bool) => Value::Float(if *r_bool { *num + 1.0 } else { *num }).into(),
        Value::Undefined => Value::Float(f64::NAN).into(),
        Value::Null => Value::Float(*num).into(),
        Value::Keyword(kw) => {
          panic!("unexpected keyword");
        }
        other => {
          let mut cur_str = num.to_string();
          cur_str.push_str(&rhs.to_string());
          Value::String(cur_str).into()
        }
      },
      Value::Undefined => match rhs.borrow().deref() {
        Value::Int(_) | Value::Float(_) | Value::Undefined | Value::Null => {}
      },
      Value::String(str) => {
        let mut cur_str = str.clone();
        cur_str.push_str(&rhs.to_string());
        Value::String(cur_str).into()
      }
    }
  }
}
