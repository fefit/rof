//! Named templates, HTML auto-escape, include, and custom functions.
//!
//! Walkthrough: [docs/en/examples.md](../docs/en/examples.md) · [docs/zh/examples.md](../docs/zh/examples.md).

use rof::{
  func::FuncType, rof_ctx, types::GenResult, value::RofValue, AutoEscape, Rof, RofOptions,
  TemplateOptions,
};

fn main() -> GenResult<()> {
  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });

  rof
    .register_fn("upper", |args, _| {
      let text = args.first().map(|v| v.to_string()).unwrap_or_default();
      Ok(RofValue::from(text.to_uppercase()))
    })
    .register_method(FuncType::StringProto, "shout", |this, _, _| {
      Ok(RofValue::from(format!(
        "{}!",
        this.as_str().unwrap_or_default()
      )))
    })
    .add_template("header", "<header>{%$.title%}</header>")?
    .add_template(
      "page",
      r#"<!doctype html>
<html>
{%include("header", $)%}
<main>
  <p>{%upper($.user)%}</p>
  <p>{%$.note.shout()%}</p>
  <p>trusted: {%safe($.html)%}</p>
</main>
</html>"#,
    )?
    .add_template_with(
      "mail.txt",
      "Hello {%$.user%}",
      TemplateOptions::new().auto_escape(AutoEscape::None),
    )?;

  let mut html = vec![];
  rof.render(
    "page",
    rof_ctx!({
      title: "ROF",
      user: "ada",
      note: "ok",
      html: "<em>raw</em>",
    }),
    &mut html,
  )?;
  println!("{}", std::str::from_utf8(&html)?);

  let mut mail = vec![];
  rof.render("mail.txt", rof_ctx!({ user: "Ada" }), &mut mail)?;
  println!("{}", std::str::from_utf8(&mail)?);
  Ok(())
}
