use chrono::Utc;
use rof::{
  context::RofContext,
  expr::Expr,
  rof_ctx, rof_value,
  types::GenResult,
  value::{ContextValueExecutor, RofDateTime, RofValue, Value},
  Rof, RofOptions,
};
use serde::Serialize;
use std::{
  cell::RefCell,
  collections::{BTreeMap, HashMap},
  path::PathBuf,
  rc::Rc,
  str::FromStr,
  time::Instant,
};

fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

#[derive(Serialize)]
pub struct Person {
  pub name: &'static str,
  pub age: u8,
  pub is_student: bool,
  pub date: RofDateTime,
  pub mates: Option<HashMap<&'static str, Box<Person>>>,
}

fn main() -> GenResult<()> {
  // create a new ROF engine
  let rof = Rof::new(RofOptions {
    template_dir: PathBuf::from("./examples/template"),
    ..Default::default()
  });
  // buffer
  let mut buf = vec![];
  // comment
  rof.render("comment.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "12");
  // ifelse
  buf.clear();
  rof.render("ifelse.rof", rof_ctx!(), &mut buf)?;
  assert!(buf_to_string(&buf).contains("a=100"));

  Ok(())
}
