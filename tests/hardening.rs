//! Security and usability details: HTML constructor, include sandbox,
//! literal-only `object_parse`, and typed `extract_this` errors.

use rof::{
  error::{RuntimeError, TemplateError},
  rof_ctx,
  types::GenResult,
  value::{extract_this_string, RofValue},
  AutoEscape, Rof, RofOptions,
};
use std::{
  fs,
  path::PathBuf,
  time::{SystemTime, UNIX_EPOCH},
};

fn unique_dir() -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos();
  let dir = std::env::temp_dir().join(format!("rof-hard-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn render(rof: &Rof, code: &str, ctx: rof::RofContext) -> GenResult<String> {
  let mut buf = vec![];
  rof.render_code(code, ctx, &mut buf)?;
  Ok(String::from_utf8(buf).unwrap())
}

#[test]
fn html_engine_escapes_by_default() -> GenResult<()> {
  let mut rof = Rof::html();
  assert_eq!(rof.options.auto_escape, AutoEscape::Html);
  rof.add_template("p", "{%$.x%}")?;
  let mut buf = vec![];
  rof.render("p", rof_ctx!({ x: "<em>" }), &mut buf)?;
  assert_eq!(std::str::from_utf8(&buf).unwrap(), "&lt;em&gt;");
  Ok(())
}

#[test]
fn include_rejects_path_outside_template_dir() -> GenResult<()> {
  let root = unique_dir();
  let views = root.join("views");
  fs::create_dir_all(&views)?;
  fs::write(views.join("ok.rof"), b"OK")?;
  fs::write(root.join("secret.rof"), b"LEAK")?;
  let rof = Rof::new(RofOptions {
    template_dir: views.clone(),
    ..Default::default()
  });
  assert_eq!(render(&rof, r#"{%include("ok.rof")%}"#, rof_ctx!())?, "OK");
  let err = render(&rof, r#"{%include("../secret.rof")%}"#, rof_ctx!()).unwrap_err();
  assert!(
    err.downcast_ref::<RuntimeError>().is_some()
      || format!("{err:#}").contains("outside template_dir"),
    "{:#}",
    err
  );
  let _ = fs::remove_dir_all(&root);
  Ok(())
}

#[test]
fn dynamic_include_requires_option() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.add_template("card", "C")?;
  let err = rof
    .add_template("page", r#"{%include($.which)%}"#)
    .unwrap_err();
  assert!(
    matches!(
      err.downcast_ref::<TemplateError>(),
      Some(TemplateError::DynamicIncludeDisabled(_))
    ),
    "{:#}",
    err
  );

  let mut rof = Rof::new(RofOptions {
    allow_dynamic_include: true,
    ..Default::default()
  });
  rof
    .add_template("card", "C")?
    .add_template("page", r#"{%include($.which)%}"#)?;
  assert_eq!(
    {
      let mut buf = vec![];
      rof.render("page", rof_ctx!({ which: "card" }), &mut buf)?;
      String::from_utf8(buf).unwrap()
    },
    "C"
  );
  Ok(())
}

#[test]
fn object_parse_is_literal_only() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  assert_eq!(
    render(&rof, r#"{%object_parse("{a:1}").a%}"#, rof_ctx!())?,
    "1"
  );
  assert_eq!(
    render(&rof, r#"{%object_parse("1+1", 9)%}"#, rof_ctx!())?,
    "9"
  );
  let err = render(&rof, r#"{%object_parse("1+1")%}"#, rof_ctx!()).unwrap_err();
  let msg = format!("{err:#}");
  assert!(
    msg.contains("object_parse") || msg.contains("literals"),
    "{}",
    msg
  );
  let err = render(&rof, r#"{%object_parse("include('x')")%}"#, rof_ctx!()).unwrap_err();
  let msg = format!("{err:#}");
  assert!(
    msg.contains("object_parse") || msg.contains("literals"),
    "{}",
    msg
  );
  Ok(())
}

#[test]
fn error_display_is_a_human_sentence() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let gone = render(&rof, "{%gone%}", rof_ctx!()).unwrap_err();
  assert_eq!(gone.to_string(), "the variable 'gone' is undefined");

  let empty = Rof::new(Default::default())
    .add_template("x", "{%%}")
    .unwrap_err();
  assert!(empty.to_string().contains("empty expression"), "{}", empty);
  assert!(!empty.to_string().contains("EmptyBlock"), "{}", empty);

  let call = render(&rof, "{%1()%}", rof_ctx!()).unwrap_err();
  assert!(
    call.to_string().contains("a function is required, got number"),
    "{}",
    call
  );

  let map = render(&rof, "{%[1].map(1)%}", rof_ctx!()).unwrap_err();
  assert!(
    map.to_string().contains("map() expects a function, got number"),
    "{}",
    map
  );

  let prop = render(&rof, "{%null.x%}", rof_ctx!()).unwrap_err();
  assert!(
    prop.to_string().contains("cannot read a property of null"),
    "{}",
    prop
  );
  Ok(())
}

#[test]
fn extract_this_names_actual_type() {
  let err = extract_this_string(&Some(RofValue::from(1i64))).unwrap_err();
  assert!(
    err.to_string().contains("expected string, got number"),
    "{}",
    err
  );
  let err = extract_this_string(&None).unwrap_err();
  assert!(err.to_string().contains("got undefined"), "{}", err);
}
