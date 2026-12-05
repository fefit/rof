use rof::{
  rof_ctx,
  types::GenResult,
  AutoEscape, Rof, RofContext, RofOptions, TemplateOptions,
};
use std::{
  fs,
  path::PathBuf,
  time::{SystemTime, UNIX_EPOCH},
};

fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

fn unique_dir() -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos();
  let dir = std::env::temp_dir().join(format!("rof-runtime-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn error_debug(err: &anyhow::Error) -> String {
  format!("{err:?}")
}

fn is_circle_include(err: &anyhow::Error) -> bool {
  let debug = error_debug(err);
  debug.contains("CircleInclude") || err.to_string().contains("circular include")
}

fn is_undefined(err: &anyhow::Error, name: &str) -> bool {
  let text = format!("{err:?} {err}");
  text.contains(name)
    && (text.contains("UndefinedVariable") || text.contains("is undefined"))
}

#[test]
fn delimiters_are_cached_on_context() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(r#"{%ROF_LD%}x{%ROF_RD%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "{%x%}");
  Ok(())
}

#[test]
fn custom_delimiters_and_rof_ld_rd() -> GenResult<()> {
  let rof = Rof::new(RofOptions {
    left_delimiter: String::from("[["),
    right_delimiter: String::from("]]"),
    ..Default::default()
  });
  let mut buf = vec![];
  rof.render_code("[[$.name]] [[ROF_LD]] [[ROF_RD]]", rof_ctx!({ name: "ok" }), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "ok [[ ]]");
  Ok(())
}

#[test]
fn write_raw_scalars_and_template_string() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(r#"{%42%}|{%3.5%}|{%true%}|{%`n=${41+1}`%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "42|3.5|true|n=42");
  Ok(())
}

#[test]
fn if_scope_does_not_leak_assignments() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%a=1%}{%if(true)%}{%a=2%}inner:{%a%}{%/if%}outer:{%a%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "inner:2outer:1");
  Ok(())
}

#[test]
fn default_skips_nullish() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(r#"{%default(null, undefined, 0, "x")%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "0");
  Ok(())
}

#[test]
fn array_full_slice_shares_inner_buffer() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%a=[1,2,3]%}{%b=a.slice()%}{%b===a%}|{%b.length%}|{%b.join(',')%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "true|3|1,2,3");
  Ok(())
}

#[test]
fn array_partial_slice_keeps_values() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%a=[1,2,3]%}{%a.slice(1).join(',')%}|{%a.join(',')%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "2,3|1,2,3");
  buf.clear();
  rof.render_code(
    r#"{%a=[1,2,3]%}{%a.slice(1)===a%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "false");
  Ok(())
}

#[test]
fn concat_does_not_mutate_original() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%a=[1]%}{%b=a.concat(2,[3])%}{%a.join(',')%}|{%b.join(',')%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "1|1,2,3");
  Ok(())
}

#[test]
fn named_include_is_isolated_from_parent_scope() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .add_template("child", "{%secret%}")?
    .add_template("parent", "{%secret='leak'%}{%include('child')%}")?;
  let mut buf = vec![];
  let err = rof.render("parent", rof_ctx!(), &mut buf).unwrap_err();
  assert!(is_undefined(&err, "secret"));
  Ok(())
}

#[test]
fn named_include_uses_passed_data_as_root() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .add_template("child", "{%$.title%}")?
    .add_template("parent", "{%include('child', { title: 'ok' })%}")?;
  let mut buf = vec![];
  rof.render("parent", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "ok");
  Ok(())
}

#[test]
fn include_output_is_not_escaped_again_by_parent() -> GenResult<()> {
  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof
    .add_template_with(
      "child",
      r#"{%"<b>"%}"#,
      TemplateOptions::new().auto_escape(AutoEscape::None),
    )?
    .add_template("parent", r#"{%include('child')%}|{%"<b>"%}"#)?;
  let mut buf = vec![];
  rof.render("parent", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "<b>|&lt;b&gt;");
  Ok(())
}

#[test]
fn circle_include_is_rejected() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .add_template("a", "{%include('b')%}")?
    .add_template("b", "{%include('a')%}")?;
  let mut buf = vec![];
  let err = rof.render("a", rof_ctx!(), &mut buf).unwrap_err();
  assert!(is_circle_include(&err));
  Ok(())
}

#[test]
fn self_include_is_rejected() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.add_template("loop", "{%include('loop')%}")?;
  let mut buf = vec![];
  let err = rof.render("loop", rof_ctx!(), &mut buf).unwrap_err();
  assert!(is_circle_include(&err));
  Ok(())
}

#[test]
fn file_include_resolves_relative_to_parent() -> GenResult<()> {
  let dir = unique_dir();
  fs::create_dir_all(dir.join("inc")).unwrap();
  fs::write(dir.join("page.rof"), b"{%include(\"inc/nav.rof\")%}")?;
  fs::write(dir.join("inc/nav.rof"), b"nav-ok")?;
  let rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  let mut buf = vec![];
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "nav-ok");
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn render_code_cache_respects_escape_mode() -> GenResult<()> {
  let rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  let src = r#"{%"<b>"%}"#;
  let mut buf = vec![];
  rof.render_code(src, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "&lt;b&gt;");
  buf.clear();
  rof.render_code_with(
    src,
    rof_ctx!(),
    &mut buf,
    TemplateOptions::new().auto_escape(AutoEscape::None),
  )?;
  assert_eq!(buf_to_string(&buf), "<b>");
  Ok(())
}

#[test]
fn clone_shares_named_templates() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.add_template("hello", "hi {%$.n%}")?;
  let cloned = rof.clone();
  let mut buf = vec![];
  cloned.render("hello", rof_ctx!({ n: 7 }), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "hi 7");
  Ok(())
}

#[test]
fn render_reuses_existing_rof_value() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.add_template("hi", "Hello {%$.name%}")?;
  let ctx = rof_ctx!({ name: "Ada" });
  let data = ctx.data().clone();
  let mut buf = vec![];
  rof.render_value("hi", data.clone(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "Hello Ada");
  buf.clear();
  rof.render("hi", ctx.clone(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "Hello Ada");
  buf.clear();
  rof.render_code_value("Hi {%$.name%}", data, &mut buf)?;
  assert_eq!(buf_to_string(&buf), "Hi Ada");
  let _ctx: RofContext = rof_ctx!({ name: "Ada" });
  Ok(())
}

#[test]
fn parent_locals_survive_include() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .add_template("child", "c")?
    .add_template("parent", "{%x = 7%}{%include('child')%}{%x%}")?;
  let mut buf = vec![];
  rof.render("parent", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "c7");
  Ok(())
}

#[test]
fn deep_root_path_and_admin_flag() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.add_template(
    "deep",
    "{%$.user.profile.city%}|{%if($.user.admin)%}yes{%else%}no{%/if%}",
  )?;
  let mut buf = vec![];
  rof.render(
    "deep",
    rof_ctx!({
      user: {
        profile: { city: "Oslo" },
        admin: true,
      }
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "Oslo|yes");
  Ok(())
}

#[test]
fn include_root_and_loop_mul_trim() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .add_template("head", "{%$.title%}")?
    .add_template(
      "page",
      "{%include('head', $)%};{%for(item in $.items)%}{%item.name.trim()%}:{%item.qty * item.price%}:{%if(item.qty > 1)%}m{%else%}s{%/if%};{%/for%}",
    )?;
  let mut buf = vec![];
  rof.render(
    "page",
    rof_ctx!({
      title: "T",
      items: [
        { name: "  a  ", qty: 2, price: 5 },
        { name: " b", qty: 1, price: 3 }
      ]
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "T;a:10:m;b:3:s;");
  Ok(())
}

#[test]
fn serde_root_assignment_upgrades_frozen() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.add_template("t", "{%$.n = $.n + 1%}{%$.n%}.{%$.user.name = 'Ada'%}{%$.user.name%}")?;
  let mut buf = vec![];
  rof.render(
    "t",
    rof_ctx!({
      n: 1,
      user: { name: "Bob" }
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "2.Ada");
  Ok(())
}

#[test]
fn include_dollar_named_child() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .add_template("header", "<h>{%$.site%}</h>")?
    .add_template("item", "{%$.n%},")?
    .add_template(
      "page",
      "{%include(\"header\", $)%}{%for(it in $.items)%}{%include(\"item\", it)%}{%/for%}",
    )?;
  let mut buf = vec![];
  rof.render(
    "page",
    rof_ctx!({
      site: "S",
      items: [{ n: 1 }, { n: 2 }]
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "<h>S</h>1,2,");
  Ok(())
}
