use rof::{
  rof_ctx,
  types::GenResult,
  AutoEscape, Rof, RofOptions, TemplateOptions,
};
use std::{
  fs,
  path::PathBuf,
  time::{SystemTime, UNIX_EPOCH},
};

fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

fn html_engine() -> Rof {
  Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  })
}

#[test]
fn engine_html_escape_rewrites_output() -> GenResult<()> {
  let rof = html_engine();
  let mut buf = vec![];
  rof.render_code(r#"{%"<b> & 'q' "%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "&lt;b&gt; &amp; &#39;q&#39; ");
  Ok(())
}

#[test]
fn default_engine_does_not_escape() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(r#"{%"<b>"%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "<b>");
  Ok(())
}

#[test]
fn safe_skips_html_escape() -> GenResult<()> {
  let rof = html_engine();
  let mut buf = vec![];
  rof.render_code(r#"{%safe("<b>")%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "<b>");
  Ok(())
}

#[test]
fn per_template_options_override_engine() -> GenResult<()> {
  let mut rof = html_engine();
  rof
    .add_template_with(
      "raw",
      r#"{%"<b>"%}"#,
      TemplateOptions::new().auto_escape(AutoEscape::None),
    )?
    .add_template_with(
      "html",
      r#"{%"<b>"%}"#,
      TemplateOptions::new().auto_escape(AutoEscape::Html),
    )?;
  let mut buf = vec![];
  rof.render("raw", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "<b>");
  buf.clear();
  rof.render("html", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "&lt;b&gt;");
  Ok(())
}

#[test]
fn render_code_with_overrides_escape() -> GenResult<()> {
  let rof = html_engine();
  let mut buf = vec![];
  rof.render_code_with(
    r#"{%"<b>"%}"#,
    rof_ctx!(),
    &mut buf,
    TemplateOptions::new().auto_escape(AutoEscape::None),
  )?;
  assert_eq!(buf_to_string(&buf), "<b>");
  Ok(())
}

#[test]
fn static_text_is_not_escaped() -> GenResult<()> {
  let rof = html_engine();
  let mut buf = vec![];
  rof.render_code(r#"<div>{%"x"%}</div>"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "<div>x</div>");
  Ok(())
}

fn unique_dir() -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos();
  let dir = std::env::temp_dir().join(format!("rof-cache-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

#[test]
fn file_templates_are_cached_until_cleared() -> GenResult<()> {
  let dir = unique_dir();
  let file = dir.join("page.rof");
  fs::write(&file, b"one")?;
  let rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  let mut buf = vec![];
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "one");
  fs::write(&file, b"two")?;
  buf.clear();
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "one");
  rof.clear_file_cache();
  buf.clear();
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "two");
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn file_template_options_apply_on_compile() -> GenResult<()> {
  let dir = unique_dir();
  let file = dir.join("page.rof");
  fs::write(&file, r#"{%"<b>"%}"#)?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof.set_template_options(
    "page.rof",
    TemplateOptions::new().auto_escape(AutoEscape::None),
  );
  let mut buf = vec![];
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "<b>");
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn render_code_reuses_compiled_template() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(r#"{%"cached"%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "cached");
  buf.clear();
  rof.render_code(r#"{%"cached"%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "cached");
  Ok(())
}

#[test]
fn array_callback_this_is_original() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%a=[1,2]%}{%a.map((v,i,arr)=>arr===a).join(',')%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "true,true");
  Ok(())
}

#[test]
fn preload_compiles_files_into_cache() -> GenResult<()> {
  let dir = unique_dir();
  let file = dir.join("page.rof");
  fs::write(&file, b"one")?;
  let rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    preload: true,
    ..Default::default()
  });
  fs::write(&file, b"two")?;
  let mut buf = vec![];
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "one");
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}
