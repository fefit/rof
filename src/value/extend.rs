use core::f64;
use std::{any::Any, convert::TryFrom, fmt::Display, io::Write, ops::Deref, rc::Rc, sync::Arc};

use anyhow::Error;
use regex::{Regex, RegexBuilder, Replacer, Split};

use crate::{context::RofContext, error::RuntimeError, types::GenResult};

use super::{
  extract_this_extend,
  impls::{Iterable, RofDynValue, ToNumber, TypeOf},
  Function, RofValue, Value,
};

/** RegExp */
#[derive(Debug, Clone)]
pub struct RegExp {
  pub regex: Rc<Regex>,
}

impl ToNumber for RegExp {
  fn to_number(&self) -> RofValue {
    RofValue::from(<f64>::NAN)
  }
}

impl Display for RegExp {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.regex)
  }
}

impl Iterable for RegExp {}

impl TypeOf for RegExp {
  fn type_of(&self) -> &'static str {
    "regexp"
  }
}

pub(crate) fn regex_haystack(haystack: &str) -> GenResult<&str> {
  if haystack.len() > 16 * 1024 * 1024 {
    return Err(
      RuntimeError::InvalidArgument((0, 0), String::from("regexp input is too large")).into(),
    );
  }
  Ok(haystack)
}

impl RegExp {
  pub fn test(&self, haystack: &str) -> bool {
    self.regex.is_match(haystack)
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
  pub fn replace<P: Replacer>(&self, haystack: &str, rep: P) -> String {
    self.regex.replace(haystack, rep).to_string()
  }
  pub fn replace_all<P: Replacer>(&self, haystack: &str, rep: P) -> String {
    self.regex.replace_all(haystack, rep).to_string()
  }
  pub fn split<'a, 'h>(&'a self, haystack: &'h str) -> Split<'a, 'h> {
    self.regex.split(haystack)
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
    if re.len() > 64 * 1024 {
      return Err(
        RuntimeError::InvalidArgument(
          (0, 0),
          String::from("re() pattern is too long"),
        )
        .into(),
      );
    }
    Ok(RegExp::from(
      RegexBuilder::new(re)
        .size_limit(10 * 1024 * 1024)
        .dfa_size_limit(2 * 1024 * 1024)
        .nest_limit(32)
        .build()?,
    ))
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
  fn get(&self, key: &RofValue, ctx: &mut RofContext) -> Option<RofValue> {
    ctx.set_position(key.location);
    match key.borrow().deref() {
      Value::String(str) => {
        if str == "test" {
          return Some(RofValue::from(Value::Function(Function {
            this: Some(RofValue::from(self.clone())),
            handle: Arc::new(
              |this: &Option<RofValue>,
               args: Vec<RofValue>,
               _: &mut RofContext,
               _: &mut dyn Write|
               -> GenResult<RofValue> {
                let cur_regexp = extract_this_extend(this)?;
                if let Some(cur_regexp) = cur_regexp.deref().as_any().downcast_ref::<RegExp>() {
                  if let Some(first_arg) = args.first() {
                    let haystack = match first_arg.borrow().deref() {
                      Value::String(haystack) => haystack.to_string(),
                      _ => first_arg.to_string(),
                    };
                    regex_haystack(&haystack)?;
                    return Ok(RofValue::from(cur_regexp.test(&haystack)));
                  }
                  Ok(RofValue::from(false))
                } else {
                  Err(
                    RuntimeError::UnexpectedThis(
                      this.as_ref().unwrap().location,
                      String::from("not a regexp object"),
                    )
                    .into(),
                  )
                }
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

#[derive(Debug, Clone, Default)]
pub struct ForRange {
  pub(crate) is_int: bool,
  #[allow(dead_code)]
  pub(crate) from: f64,
  pub(crate) to: f64,
  pub(crate) current: f64,
  pub(crate) step: f64,
  pub(crate) yielded: u32,
}

impl ForRange {
  pub fn new(range: (f64, f64, f64)) -> Self {
    let (from, to, step) = range;
    let is_int = from % 1.0 == 0.0 && to % 1.0 == 0.0 && step % 1.0 == 0.0;
    Self {
      is_int,
      from,
      to,
      current: from,
      step,
      yielded: 0,
    }
  }
}

impl TypeOf for ForRange {
  fn type_of(&self) -> &'static str {
    "range"
  }
}

impl ToNumber for ForRange {
  fn to_number(&self) -> RofValue {
    RofValue::from(<f64>::NAN)
  }
}

impl Display for ForRange {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str("[object Range]")
  }
}

impl Iterable for ForRange {
  fn is_iterable(&self) -> bool {
    true
  }
  fn as_iterator(&self) -> Option<Box<dyn Iterator<Item = RofValue>>> {
    Some(Box::new(self.clone()))
  }
}

impl RofDynValue for ForRange {
  fn as_any(&self) -> &dyn Any {
    self
  }
  fn get(&self, key: &RofValue, ctx: &mut RofContext) -> Option<RofValue> {
    ctx.set_position(key.location);
    match key.borrow().deref() {
      Value::String(str) => {
        if str == "toArray" {
          return Some(RofValue::from(Value::Function(Function {
            this: Some(RofValue::from(self.clone())),
            handle: Arc::new(
              |this: &Option<RofValue>,
               _: Vec<RofValue>,
               _: &mut RofContext,
               _: &mut dyn Write|
               -> GenResult<RofValue> {
                let cur_range = extract_this_extend(this)?;
                if let Some(cur_range) = cur_range.deref().as_any().downcast_ref::<ForRange>() {
                  Ok(RofValue::from(
                    cur_range.as_iterator().unwrap().collect::<Vec<RofValue>>(),
                  ))
                } else {
                  Err(
                    RuntimeError::UnexpectedThis(
                      this.as_ref().unwrap().location,
                      String::from("not a range object"),
                    )
                    .into(),
                  )
                }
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

impl From<ForRange> for RofValue {
  fn from(value: ForRange) -> Self {
    RofValue::from(Value::Extend(Box::new(value)))
  }
}

/// Marks a value as trusted so HTML auto-escape will not rewrite it.
#[derive(Debug, Clone)]
pub struct SafeOutput(pub RofValue);

impl Display for SafeOutput {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Display::fmt(&self.0, f)
  }
}

impl ToNumber for SafeOutput {
  fn to_number(&self) -> RofValue {
    self.0.to_number()
  }
}

impl Iterable for SafeOutput {}

impl TypeOf for SafeOutput {
  fn type_of(&self) -> &'static str {
    self.0.type_of()
  }
}

impl RofDynValue for SafeOutput {
  fn as_any(&self) -> &dyn Any {
    self
  }
  fn get(&self, key: &RofValue, ctx: &mut RofContext) -> Option<RofValue> {
    self.0.get(key, ctx)
  }
}

impl From<SafeOutput> for RofValue {
  fn from(value: SafeOutput) -> Self {
    RofValue::from(Box::new(value) as Box<dyn RofDynValue>)
  }
}

impl Iterator for ForRange {
  type Item = RofValue;
  fn next(&mut self) -> Option<Self::Item> {
    if !self.step.is_finite() || self.step == 0.0 {
      return None;
    }
    let current = self.current;
    let done = if self.step > 0.0 {
      current >= self.to
    } else {
      current <= self.to
    };
    if done || self.yielded >= 1_000_000 {
      None
    } else {
      self.current += self.step;
      self.yielded += 1;
      let value = if self.is_int {
        RofValue::from(current as i64)
      } else {
        RofValue::from(current)
      };
      Some(value)
    }
  }
}

#[cfg(test)]
mod tests {
  use super::regex_haystack;

  #[test]
  fn regex_haystack_rejects_oversize_input() {
    assert!(regex_haystack("ok").is_ok());
    let too_big = "x".repeat(16 * 1024 * 1024 + 1);
    let err = regex_haystack(&too_big).unwrap_err();
    assert!(err.to_string().contains("too large"), "{}", err);
  }
}
