use core::f64;
use std::ops::{Add, Deref, Div, Mul, Neg, Not, Rem, Sub};

use super::{RofValue, ToNumber, Value};

// unary -
impl Neg for RofValue {
  type Output = Self;
  fn neg(self) -> Self::Output {
    match self.value_of().borrow().deref() {
      Value::Int(a) => Value::Int(-a).into(),
      Value::Float(a) => Value::Float(-a).into(),
      _ => Value::Float(f64::NAN).into(),
    }
  }
}

// unary not !
impl Not for RofValue {
  type Output = Self;
  fn not(self) -> Self::Output {
    match self.borrow().deref() {
      Value::Bool(bl) => Value::Bool(!bl).into(),
      Value::Int(a) => Value::Bool(*a == 0).into(),
      Value::Float(a) => Value::Bool(*a == 0.0).into(),
      Value::Null | Value::Undefined => Value::Bool(true).into(),
      Value::String(str) => Value::Bool(str.is_empty()).into(),
      _ => Value::Bool(false).into(),
    }
  }
}

// add +
impl Add for RofValue {
  type Output = Self;
  fn add(self, rhs: Self) -> Self::Output {
    match (self.borrow().deref(), rhs.borrow().deref()) {
      (Value::String(str), _) => {
        let mut cur_str = str.clone();
        cur_str.push_str(&rhs.to_string());
        Value::String(cur_str).into()
      }
      (_, Value::String(str)) => {
        let mut cur_str = self.to_string();
        cur_str.push_str(str);
        Value::String(cur_str).into()
      }
      (_, _) => {
        let left_value = self.value_of();
        let right_value = rhs.value_of();
        if left_value.is_undefined() || right_value.is_undefined() {
          return Value::Float(f64::NAN).into();
        }
        return match (left_value.borrow().deref(), right_value.borrow().deref()) {
          (Value::Int(a), Value::Int(b)) => Value::Int(a + b).into(),
          (Value::Int(a), Value::Float(b)) => Value::Float(*a as f64 + b).into(),
          (Value::Float(a), Value::Int(b)) => Value::Float(a + *b as f64).into(),
          (Value::Float(a), Value::Float(b)) => Value::Float(a + b).into(),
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
      self.value_of().borrow().deref(),
      rhs.value_of().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => Value::Int(a - b).into(),
      (Value::Int(a), Value::Float(b)) => Value::Float(*a as f64 - b).into(),
      (Value::Float(a), Value::Int(b)) => Value::Float(a - *b as f64).into(),
      (Value::Float(a), Value::Float(b)) => Value::Float(a - b).into(),
      (_, _) => Value::Float(f64::NAN).into(),
    }
  }
}

// mul *
impl Mul for RofValue {
  type Output = Self;
  fn mul(self, rhs: Self) -> Self::Output {
    match (
      self.value_of().borrow().deref(),
      rhs.value_of().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => Value::Int(a * b).into(),
      (Value::Int(a), Value::Float(b)) => Value::Float(*a as f64 * b).into(),
      (Value::Float(a), Value::Int(b)) => Value::Float(a * (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => Value::Float(a * b).into(),
      (_, _) => Value::Float(f64::NAN).into(),
    }
  }
}

// div /
impl Div for RofValue {
  type Output = Self;
  fn div(self, rhs: Self) -> Self::Output {
    match (
      self.value_of().borrow().deref(),
      rhs.value_of().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => Value::Float(*a as f64 / *b as f64).into(),
      (Value::Int(a), Value::Float(b)) => Value::Float(*a as f64 / b).into(),
      (Value::Float(a), Value::Int(b)) => Value::Float(a / (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => Value::Float(a / b).into(),
      (_, _) => Value::Float(f64::NAN).into(),
    }
  }
}

// rem %
impl Rem for RofValue {
  type Output = Self;
  fn rem(self, rhs: Self) -> Self::Output {
    match (
      self.value_of().borrow().deref(),
      rhs.value_of().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => Value::Int(a % b).into(),
      (Value::Int(a), Value::Float(b)) => Value::Float(*a as f64 % b).into(),
      (Value::Float(a), Value::Int(b)) => Value::Float(a % *b as f64).into(),
      (Value::Float(a), Value::Float(b)) => Value::Float(a % b).into(),
      (_, _) => Value::Float(f64::NAN).into(),
    }
  }
}
