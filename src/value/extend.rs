use core::f64;
use std::{any::Any, fmt::Display, ops::Deref, rc::Rc};

use anyhow::Error;
use chrono::{DateTime, Local, TimeZone};
use regex::{Captures, Regex};

use crate::{context::RofContext, types::GenResult};

use super::{
  extract_this_extend,
  impls::{RofDynValue, ToNumber},
  Function, RofValue, Value,
};

/** RegExp */
#[derive(Debug, Clone)]
pub struct RegExp {
  pub regex: Rc<Regex>,
}

impl ToNumber for RegExp {
  fn to_number(&self) -> RofValue {
    RofValue::from(f64::NAN)
  }
}

impl Display for RegExp {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.regex)
  }
}

impl RegExp {
  pub fn test(&self, haystack: &str) -> bool {
    self.regex.is_match(haystack)
  }
  pub fn captures<'b>(&self, haystack: &'b str) -> Option<Captures<'b>> {
    self.regex.captures(haystack)
  }
  pub fn r#match(&self, haystack: &str) -> RofValue {
    if let Some(captures) = self.regex.captures(haystack) {
      let mut matches: Vec<RofValue> = Vec::with_capacity(captures.len());
      for cap in captures.iter() {
        if let Some(seg) = cap {
          matches.push(RofValue::from(seg.as_str()));
        } else {
          matches.push(RofValue::undefined());
        }
      }
      RofValue::from(matches)
    } else {
      RofValue::from(Value::Null)
    }
  }
  pub fn replace(&self, from: &str, to: &str) -> String {
    self.regex.replace(from, to).to_string()
  }
  pub fn replace_all(&self, from: &str, to: &str) -> String {
    self.regex.replace_all(from, to).to_string()
  }
}

impl From<Regex> for RegExp {
  fn from(regex: Regex) -> Self {
    RegExp {
      regex: Rc::new(regex),
    }
  }
}

impl TryFrom<&str> for RegExp {
  type Error = Error;
  fn try_from(re: &str) -> Result<Self, Self::Error> {
    Ok(RegExp::from(Regex::new(re)?))
  }
}

impl From<Rc<Regex>> for RegExp {
  fn from(regex: Rc<Regex>) -> Self {
    RegExp {
      regex: regex.clone(),
    }
  }
}

impl From<RegExp> for RofValue {
  fn from(exp: RegExp) -> Self {
    RofValue::from(Value::Extend(Box::new(exp) as Box<dyn RofDynValue>))
  }
}

impl RofDynValue for RegExp {
  fn as_any(&self) -> &dyn Any {
    self
  }
  fn get(&self, key: &RofValue) -> Option<RofValue> {
    match key.borrow().deref() {
      Value::String(str) => {
        if str == "test" {
          return Some(RofValue::from(Value::Function(Function {
            this: Some(RofValue::from(self.clone())),
            handle: Rc::new(
              |this: &Option<RofValue>,
               args: Vec<RofValue>,
               _: &mut RofContext|
               -> GenResult<RofValue> {
                let cur_regexp = extract_this_extend(this)?;
                if let Some(cur_regexp) = cur_regexp.deref().as_any().downcast_ref::<RegExp>() {
                  if let Some(first_arg) = args.first() {
                    let flag = match first_arg.borrow().deref() {
                      Value::String(haystack) => cur_regexp.test(haystack),
                      _ => cur_regexp.test(&first_arg.to_string()),
                    };
                    return Ok(RofValue::from(flag));
                  }
                }
                Ok(RofValue::from(false))
              },
            ),
          })));
        }
        None
      }
      _ => None,
    }
  }
}

/** Date */
#[derive(Debug, Clone)]
pub struct Date {
  pub datetime: Rc<DateTime<Local>>,
}

impl ToNumber for Date {
  fn to_number(&self) -> RofValue {
    RofValue::from(self.datetime.timestamp_millis())
  }
}

impl Display for Date {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.datetime)
  }
}

// impl<Tz: TimeZone> From<DateTime<Tz>> for Date {
//   fn from(value: DateTime<Tz>) -> Self {}
// }
