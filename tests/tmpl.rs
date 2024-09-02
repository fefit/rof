use rof::{rof_ctx, types::GenResult, value::RofValue, Rof};
fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

#[test]
fn test_comment() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  // comment
  rof.render_code(
    r##"comment:{%*  
      // {%**%
      // %}
    *%}1"##,
    rof_ctx!({
      a: 100,
      b: 100,
      c: 200,
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "comment:1");
  Ok(())
}

#[test]
fn test_raw() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  // raw
  rof.render_code(
    r##"{%raw%}{%$%}{%/raw%} world!"##,
    rof_ctx!("hello"),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "{%$%} world!");
  Ok(())
}

#[test]
fn test_assign() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  // assign
  rof.render_code(r##"{%a = {b:1}%}{%a.b%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1");
  // assign
  buf.clear();
  rof.render_code(r##"{%a = {b:1}%}{%a.b = 2%}{%a.b%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "2");
  // assign
  buf.clear();
  rof.render_code(
    r##"{%a = {b:1}%}{%a["b"] = 3%}{%a.b%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "3");
  Ok(())
}

#[test]
fn test_ifelse() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  // test1
  rof.render_code(
    r##"{%if($.a == $.b)%}a==b{%else%}a!=b{%/if%}"##,
    rof_ctx!({
      a: 100,
      b: 100,
      c: 200,
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "a==b");
  // test2
  buf.clear();
  rof.render_code(
    r##"{%if($.a == $.b && $.a == $.c)%}a==b&&a==c{%elseif($.a == $.b && $.a + $.b == $.c)%}a==b&&a+b==c{%/if%}"##,
    rof_ctx!({
      a: 100,
      b: 100,
      c: 200,
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "a==b&&a+b==c");
  // rof.render_code(code, ctx, buffer)
  Ok(())
}

#[test]
fn test_for() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  // for1
  rof.render_code(
    r##"{%for((item,key) in $)%}{%key%}:{%item%},{%/for%}"##,
    rof_ctx!({
      a: 100,
      b: 100,
      c: 200,
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "a:100,b:100,c:200,");
  // for2
  buf.clear();
  rof.render_code(
    r##"{%for(item in $)%}{%item%},{%/for%}"##,
    rof_ctx!("abc"),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "a,b,c,");
  // for3
  buf.clear();
  rof.render_code(
    r##"{%for((item,key,index) in $)%}{%key%}:{%item%}:{%index%},{%/for%}"##,
    rof_ctx!({
      a: 100,
      b: 100,
      c: 200,
    }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "a:100:0,b:100:1,c:200:2,");
  Ok(())
}

#[test]
fn test_json_parse() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let ctx = rof_ctx!();
  let mut buf = vec![];
  rof.render_code(
    r##"{%json_data = object_parse("{a:1}")%}json_data:{%json_data.a%}"##,
    ctx,
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "json_data:1");
  Ok(())
}
