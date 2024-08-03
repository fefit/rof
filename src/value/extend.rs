use core::f64;
use std::fmt::Display;

use regex::Regex;

use crate::types::GenResult;

use super::{
  impls::{RofDynValue, ToNumber},
  RofValue,
};

#[derive(Debug, Clone)]
pub struct RegExp {
  pub rule: Regex,
}

impl ToNumber for RegExp {
  fn to_number(&self) -> RofValue {
    RofValue::from(f64::NAN)
  }
}

impl Display for RegExp {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.rule)
  }
}

impl RofDynValue for RegExp {
  fn get(&self, key: &RofValue) -> Option<RofValue> {
    None
  }
}
