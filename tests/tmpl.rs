use rof::{
  error::{RuntimeError, TemplateError},
  rof_ctx,
  types::GenResult,
  value::RofValue,
  Rof,
};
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
  // raw1
  rof.render_code(
    r##"{%raw%}{%$%}{%/raw%} world!"##,
    rof_ctx!("hello"),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "{%$%} world!");
  // raw2
  buf.clear();
  rof.render_code(
    r##"{%raw%}{%{%/raw%}{%raw%}%}{%/raw%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "{%%}");
  Ok(())
}

#[test]
fn test_expressions() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  // +
  rof.render_code(r##"{%a = 1%}{%a + 2%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "3");
  // op
  buf.clear();
  rof.render_code(r##"{%a = 1%}{%a + 2 + 'x'%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "3x");
  // op
  buf.clear();
  rof.render_code(r##"{%a = 1%}{%a + 'x' + 2%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1x2");
  // op
  buf.clear();
  rof.render_code(r##"{%a = 1%}{%a + `${a}`%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "11");
  // op
  buf.clear();
  rof.render_code(
    r##"{%a = 'ha'%}{%a + `|${a.repeat(2)}|`%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "ha|haha|");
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
  // assign
  buf.clear();
  rof.render_code(r##"{%a = {b:1}%}{%a.c = 4%}{%a.c%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "4");
  // assign
  buf.clear();
  let assign_undefined = rof.render_code(r##"{%a = {b:1}%}{%a.c.d = 5%}"##, rof_ctx!(), &mut buf);
  assert!(assign_undefined.is_err());
  let assign_err = assign_undefined.unwrap_err();
  assert!(assign_err.downcast_ref::<TemplateError>().is_some());
  assert!(matches!(
    assign_err.downcast_ref::<TemplateError>().unwrap(),
    TemplateError::Runtime {
      location: _,
      source: RuntimeError::SetPropertyNullish(_, _)
    }
  ));
  // assign
  buf.clear();
  let assign_chain = rof.render_code(r##"{%a = {b:1}%}{%a.c?.d = 6%}"##, rof_ctx!(), &mut buf);
  assert!(assign_chain.is_err());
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
fn test_string_methods() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let ctx = rof_ctx!();
  let mut buf = vec![];
  // object methods
  rof.render_code(
    r##"
    {%str = "a|b|c|d|e"%}
    replace:{%str.replace('|', '')%}
    replace_regex:{%str.replace(re('\\|'),'')%}
    replace_regex2:{%str.replace(re('\\w'), '')%}
    replaceAll:{%str.replaceAll('|', '')%}
    replaceAll_regex:{%str.replaceAll(re('\\|'), '')%}
    split:{%str.split("|").join(",")%}
    includes:{%str.includes('b|c')%}
    startsWith:{%str.startsWith('a|b')%}
    endsWith:{%str.endsWith('d|e')%}
    indexOf:{%str.indexOf('c')%}
    indexOf2:{%str.indexOf('f')%}
    slice:{%str.slice(2, -2)%}.
    repeat:{%str.repeat(2)%}.
    {%str = " a "%}
    trimStart:{%str.trimStart()%}.
    trimEnd:{%str.trimEnd()%}.
    trim:{%str.trim()%}.
    padStart:{%str.padStart(5, "0")%}.
    padEnd:{%str.padEnd(5, "0")%}.
    "##,
    ctx,
    &mut buf,
  )?;
  let result = buf_to_string(&buf);
  println!("{}", result);
  assert!(result.contains("replace:ab|c|d|e"));
  assert!(result.contains("replace_regex:ab|c|d|e"));
  assert!(result.contains("replace_regex2:|b|c|d|e"));
  assert!(result.contains("replaceAll:abcde"));
  assert!(result.contains("replaceAll_regex:abcde"));
  assert!(result.contains("split:a,b,c,d,e"));
  assert!(result.contains("includes:true"));
  assert!(result.contains("startsWith:true"));
  assert!(result.contains("endsWith:true"));
  assert!(result.contains("indexOf:4"));
  assert!(result.contains("indexOf2:-1"));
  assert!(result.contains("slice:b|c|d."));
  assert!(result.contains("repeat:a|b|c|d|ea|b|c|d|e."));
  assert!(result.contains("trimStart:a ."));
  assert!(result.contains("trimEnd: a."));
  assert!(result.contains("trim:a."));
  assert!(result.contains("padStart:00 a ."));
  assert!(result.contains("padEnd: a 00."));
  Ok(())
}

#[test]
fn test_object_methods() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let ctx = rof_ctx!();
  let mut buf = vec![];
  // object methods
  rof.render_code(
    r##"
    {%json_data = object_parse("{a:1,b:2}")%}
    {%keys = object_keys(json_data)%}
    keys.length:{%keys.length%}
    keys.join:{%keys.join('|')%}
    {%values = object_values(json_data)%}
    values.length:{%values.length%}
    values.join:{%values.join('|')%}
    hasOwnProperty:a:{%json_data.hasOwnProperty('a')%}
    hasOwnProperty:c:{%json_data.hasOwnProperty('c')%}
    "##,
    ctx,
    &mut buf,
  )?;
  let result = buf_to_string(&buf);
  assert!(result.contains("keys.length:2"));
  assert!(result.contains("keys.join:a|b"));
  assert!(result.contains("values.length:2"));
  assert!(result.contains("values.join:1|2"));
  assert!(result.contains("hasOwnProperty:a:true"));
  assert!(result.contains("hasOwnProperty:c:false"));
  Ok(())
}

#[test]
fn test_global_methods() -> GenResult<()> {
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
