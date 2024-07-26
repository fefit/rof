use core::f64;
use std::{
  cell::RefCell,
  cmp::Ordering,
  fmt::Display,
  ops::{Add, BitAnd, Deref, Div, Mul, Neg, Not, Rem, Sub},
  rc::Rc,
};

use super::{RofValue, Value};

// to string
impl ToString for RofValue {
  fn to_string(&self) -> String {
    match self.borrow().deref() {
      Value::Undefined => String::from("undefined"),
      Value::Null => String::from("null"),
      Value::Bool(bl) => bl.to_string(),
      Value::Int(num) => num.to_string(),
      Value::Float(num) => num.to_string(),
      Value::String(str) => str.clone(),
      Value::Array(arr) => arr.iter().map(|item| item.to_string()).collect::<String>(),
      Value::Object(_) => String::from("[object Object]"),
      Value::Keyword(_) => panic!("unexpected keyword token"),
      Value::Function(_) => String::from("function(){ [native code] }"),
    }
  }
}

impl<T: Into<Value>> From<T> for RofValue {
  fn from(value: T) -> Self {
    RofValue {
      value: Rc::new(RefCell::new(value.into())),
    }
  }
}

pub fn str_to_number_value(cur_str: &str) -> RofValue {
  if cur_str.is_empty() {
    0.into()
  } else if cur_str == "Infinity" {
    f64::INFINITY.into()
  } else if cur_str == "-Infinity" {
    (-f64::INFINITY).into()
  } else if let Ok(num) = cur_str.parse::<f64>() {
    if num % 1.0 == 0.0 && !cur_str.contains('.') {
      (num as i64).into()
    } else {
      num.into()
    }
  } else {
    f64::NAN.into()
  }
}

pub trait ToPrimitive {
  fn to_primitive(&self) -> RofValue;
}

impl ToPrimitive for RofValue {
  fn to_primitive(&self) -> RofValue {
    match self.borrow().deref() {
      Value::Bool(bl) => (*bl).into(),
      Value::Int(num) => (*num).into(),
      Value::Float(num) => (*num).into(),
      Value::String(cur_str) => cur_str.clone().into(),
      Value::Null => 0.into(),
      Value::Undefined => f64::NAN.into(),
      Value::Object(_) | Value::Array(_) | Value::Function(_) => self.to_string().into(),
      Value::Keyword(_) => panic!("unexpected keyword token"),
    }
  }
}

// to number
pub trait ToNumber {
  fn to_number(&self) -> RofValue;
}

impl ToNumber for RofValue {
  fn to_number(&self) -> RofValue {
    match self.borrow().deref() {
      Value::Int(num) => (*num).into(),
      Value::Float(num) => (*num).into(),
      Value::Undefined => f64::NAN.into(),
      Value::Null => 0.into(),
      Value::Bool(bl) => (if *bl { 1 } else { 0 }).into(),
      Value::String(cur_str) => str_to_number_value(cur_str),
      Value::Keyword(kw) => panic!("unexpected keyword token"),
      _ => str_to_number_value(&self.to_string()),
    }
  }
}
// equal
impl PartialEq for RofValue {
  fn eq(&self, other: &Self) -> bool {
    match (self.borrow().deref(), other.borrow().deref()) {
      (Value::Bool(a), Value::Bool(b)) => a == b,
      (Value::Int(a), Value::Int(b)) => a == b,
      (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
      (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
      (Value::Float(a), Value::Float(b)) => a == b,
      (Value::String(a), Value::String(b)) => a == b,
      (Value::Null | Value::Undefined, b) => matches!(b, Value::Null | Value::Undefined),
      (a, Value::Null | Value::Undefined) => matches!(a, Value::Null | Value::Undefined),
      (Value::Object(a), Value::Object(b)) => std::ptr::eq(a, b),
      (Value::Array(a), Value::Array(b)) => std::ptr::eq(a, b),
      (Value::Bool(a), _) => RofValue::from(if *a { 1 } else { 0 }).eq(other),
      (_, Value::Bool(b)) => self.eq(&RofValue::from(if *b { 1 } else { 0 })),
      (Value::String(a), Value::Int(_) | Value::Float(_)) => {
        if let Ok(a) = a.parse::<f64>() {
          let b = other.as_f64().unwrap();
          a == b
        } else {
          false
        }
      }
      (Value::Int(_) | Value::Float(_), Value::String(b)) => {
        if let Ok(b) = b.parse::<f64>() {
          let a = self.as_f64().unwrap();
          a == b
        } else {
          false
        }
      }
      (_, _) => {
        if self.is_primitive() {
          self.eq(&RofValue::from(other.to_string()))
        } else {
          RofValue::from(self.to_string()).eq(other)
        }
      }
    }
  }
}

// order
impl PartialOrd for RofValue {
  fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
    let left_value = self.to_primitive();
    let right_value = other.to_primitive();
    return match (left_value.borrow().deref(), right_value.borrow().deref()) {
      (Value::String(a), Value::String(b)) => a.partial_cmp(b),
      _ => {
        let left_value = left_value.to_number();
        let right_value = right_value.to_number();
        return match (left_value.borrow().deref(), right_value.borrow().deref()) {
          (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
          (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
          (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
          (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
          _ => unreachable!(""),
        };
      }
    };
  }
}

// unary -
impl Neg for RofValue {
  type Output = Self;
  fn neg(self) -> Self::Output {
    match self.to_number().borrow().deref() {
      Value::Int(a) => (-a).into(),
      Value::Float(a) => (-a).into(),
      _ => f64::NAN.into(),
    }
  }
}

// unary not !
impl Not for RofValue {
  type Output = Self;
  fn not(self) -> Self::Output {
    RofValue::from(self.is_false())
  }
}

// add +
impl Add for RofValue {
  type Output = Self;
  fn add(self, rhs: Self) -> Self::Output {
    match (self.borrow().deref(), rhs.borrow().deref()) {
      (Value::String(a), Value::String(b)) => {
        let mut a = a.clone();
        a.push_str(&b);
        a.into()
      }
      (Value::String(a), _) => {
        let mut a = a.clone();
        a.push_str(&rhs.to_string());
        a.into()
      }
      (_, Value::String(b)) => {
        let mut a = self.to_string();
        a.push_str(b);
        a.into()
      }
      (_, _) => {
        let left_value = self.to_primitive();
        let right_value = rhs.to_primitive();
        return match (left_value.borrow().deref(), right_value.borrow().deref()) {
          (Value::Int(a), Value::Int(b)) => (a + b).into(),
          (Value::Int(a), Value::Float(b)) => (*a as f64 + b).into(),
          (Value::Float(a), Value::Int(b)) => (a + *b as f64).into(),
          (Value::Float(a), Value::Float(b)) => (a + b).into(),
          (_, _) => {
            let mut cur_str = left_value.to_string();
            cur_str.push_str(&right_value.to_string());
            Value::String(cur_str).into()
          }
        };
      }
    }
  }
}

// sub -
impl Sub for RofValue {
  type Output = Self;
  fn sub(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => (a - b).into(),
      (Value::Int(a), Value::Float(b)) => (*a as f64 - b).into(),
      (Value::Float(a), Value::Int(b)) => (a - *b as f64).into(),
      (Value::Float(a), Value::Float(b)) => (a - b).into(),
      (_, _) => f64::NAN.into(),
    }
  }
}

// mul *
impl Mul for RofValue {
  type Output = Self;
  fn mul(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => (a * b).into(),
      (Value::Int(a), Value::Float(b)) => (*a as f64 * b).into(),
      (Value::Float(a), Value::Int(b)) => (a * (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => (a * b).into(),
      (_, _) => f64::NAN.into(),
    }
  }
}

// div /
impl Div for RofValue {
  type Output = Self;
  fn div(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a as f64) / (*b as f64)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a as f64) / b).into(),
      (Value::Float(a), Value::Int(b)) => (a / (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => (a / b).into(),
      (_, _) => f64::NAN.into(),
    }
  }
}

// rem %
impl Rem for RofValue {
  type Output = Self;
  fn rem(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => (a % b).into(),
      (Value::Int(a), Value::Float(b)) => ((*a as f64) % b).into(),
      (Value::Float(a), Value::Int(b)) => (a % (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => (a % b).into(),
      (_, _) => Value::Float(f64::NAN).into(),
    }
  }
}

// pow
pub trait Pow {
  type Output;
  fn pow(self, rhs: Self) -> Self::Output;
}

impl Pow for RofValue {
  type Output = Self;
  fn pow(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => {
        if *b < 0 {
          f64::powi(*a as f64, *b as i32).into()
        } else {
          i64::pow(*a, *b as u32).into()
        }
      }
      (Value::Int(a), Value::Float(b)) => f64::powf(*a as f64, *b).into(),
      (Value::Float(a), Value::Int(b)) => f64::powi(*a, *b as i32).into(),
      (Value::Float(a), Value::Float(b)) => f64::powf(*a, *b).into(),
      (_, _) => f64::NAN.into(),
    }
  }
}

// bitand
impl BitAnd for RofValue {
  type Output = Self;
  fn bitand(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a) & (*b)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a as f64) & *b).into(),
      (Value::Float(a), Value::Int(b)) => f64::powi(*a, *b as i32).into(),
      (Value::Float(a), Value::Float(b)) => f64::powf(*a, *b).into(),
      (_, _) => f64::NAN.into(),
    }
  }
}
