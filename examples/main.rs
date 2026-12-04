//! File templates under `examples/template/`. Exact output: `tests/templates.rs`.
//!
//! [docs/en/examples.md](../docs/en/examples.md) · [docs/zh/examples.md](../docs/zh/examples.md).

use chrono::{FixedOffset, TimeZone};
use rof::{
  error::RuntimeError, rof_ctx, types::GenResult, value::RofValue, AutoEscape, Rof, RofOptions,
};
use serde::Serialize;
use std::path::PathBuf;

fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

#[derive(Serialize)]
pub struct Person {
  pub name: &'static str,
  pub age: u8,
  pub is_student: bool,
  pub update: chrono::DateTime<FixedOffset>,
  pub friends: Vec<Person>,
}

fn main() -> GenResult<()> {
  // create a new ROF engine
  let mut rof = Rof::new(RofOptions {
    template_dir: PathBuf::from("./examples/template"),
    ..Default::default()
  });
  rof.register_fn("concat_all", |args, ctx| {
    if args.is_empty() {
      return Err(
        RuntimeError::InvalidArgument(
          *ctx.get_position(),
          String::from("'concat_all' method need at least one parameter"),
        )
        .into(),
      );
    }
    let mut ret = String::new();
    for arg in args {
      ret.push_str(&arg.to_string());
    }
    Ok(RofValue::from(ret))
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
  // for in
  buf.clear();
  rof.render("for_in.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "a,b,c,");
  // for in range
  buf.clear();
  rof.render("for_in_range.rof", rof_ctx!(), &mut buf)?;
  let output = buf_to_string(&buf);
  assert!(output.contains("range1:1,3,"));
  assert!(output.contains("range2:1,2.5,4,"));
  assert!(output.contains("range3:1,2,3,4,"));
  assert!(output.contains("range4:5,4,3,2,"));
  // for in array with key
  buf.clear();
  rof.render("for_in_key.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "0:a,1:b,2:c,");
  // for in obj with key
  buf.clear();
  rof.render("for_in_key_obj.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "a:1,b:2,c:3,");
  // for in obj with key and index
  buf.clear();
  rof.render("for_in_key_obj_index.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "a:1:0,b:2:1,c:3:2,");
  // for in keyword break
  buf.clear();
  rof.render("for_in_break.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "a,b,c,d,");
  // for in keyword continue
  buf.clear();
  rof.render("for_in_continue.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "a,b,c,e,");
  // raw
  buf.clear();
  rof.render("raw.rof", rof_ctx!("test fine!"), &mut buf)?;
  assert!(!buf_to_string(&buf).contains("test fine!"));
  // include
  buf.clear();
  rof.render("include.rof", rof_ctx!({ title: "title.rof"}), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "from:title.rof,include:nav.rof");
  // constants
  buf.clear();
  rof.render("constants.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "{%%}");
  // string
  buf.clear();
  rof.render("string.rof", rof_ctx!(), &mut buf)?;
  assert!(buf_to_string(&buf).contains("split:a,b,c,,."));
  assert!(buf_to_string(&buf).contains("concat_all:13hello."));
  // array
  buf.clear();
  rof.render("array.rof", rof_ctx!(), &mut buf)?;
  assert!(buf_to_string(&buf).contains("chunk:12,34,5,"));
  // register code template
  buf.clear();
  rof
    .add_template("sub", "{%$.name%}")?
    .add_template("index", "{%include('sub', { name: 'test name'})%}")?
    .render("index", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "test name");
  // render serialize data
  buf.clear();
  let person = Person {
    name: "Jack",
    age: 28,
    is_student: false,
    update: FixedOffset::east_opt(8 * 3600)
      .unwrap()
      .with_ymd_and_hms(2024, 9, 30, 11, 20, 33)
      .unwrap(),
    friends: vec![Person {
      name: "Jerry",
      age: 25,
      is_student: false,
      update: FixedOffset::east_opt(8 * 3600)
        .unwrap()
        .with_ymd_and_hms(2024, 9, 30, 11, 20, 33)
        .unwrap(),
      friends: vec![],
    }],
  };
  rof.render("serialize.rof", rof_ctx!(person), &mut buf)?;
  assert!(buf_to_string(&buf).contains("Jack has 1 friends."));

  let empty_tags: Vec<String> = vec![];
  let showcase = rof_ctx!({
    title: "T",
    n: 2,
    user: { name: "Ada", email: null, tags: empty_tags },
    which: "inc/card.rof",
    x: "<em>ok</em>",
    items: [{ name: " Ada ", ok: true, tags: ["x", "y"] }],
    ts: 1725467509603i64,
    footer: "<i>f</i>"
  });
  for name in [
    "literals.rof",
    "operators.rof",
    "assign.rof",
    "optional.rof",
    "strings.rof",
    "arrays.rof",
    "objects.rof",
    "dates.rof",
    "regex.rof",
    "typeof_pipe.rof",
    "control.rof",
    "includes.rof",
  ] {
    buf.clear();
    rof.render(name, showcase.clone(), &mut buf)?;
    assert!(!buf.is_empty(), "{}", name);
  }

  let html_rof = Rof::new(RofOptions {
    template_dir: PathBuf::from("./examples/template"),
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  buf.clear();
  html_rof.render("escape.rof", showcase.clone(), &mut buf)?;
  assert!(buf_to_string(&buf).contains("&lt;em&gt;"));
  buf.clear();
  html_rof.render("page.rof", showcase, &mut buf)?;
  assert!(buf_to_string(&buf).contains("no email"));
  Ok(())
}
