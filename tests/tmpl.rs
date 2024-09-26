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

fn is_expr_syntax_error(e: anyhow::Error) -> bool {
  if let Some(e) = e.downcast_ref::<TemplateError>() {
    return matches!(
      e,
      TemplateError::Expression {
        location: _,
        source: _
      }
    );
  }
  false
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
  // op
  buf.clear();
  rof.render_code(r##"{%1/2%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "0.5");
  // op
  buf.clear();
  rof.render_code(r##"{%1/2 + 3.2%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "3.7");
  // op
  buf.clear();
  rof.render_code(r##"{%1/2 + 3.2*3>=10.1%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "true");
  // op
  buf.clear();
  rof.render_code(r##"{%1/2 * 4 - 5.2%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "-3.2");
  // number
  buf.clear();
  let ret = rof.render_code(r##"{%0x_1f%}"##, rof_ctx!(), &mut buf);
  assert!(ret.is_err());
  assert!(is_expr_syntax_error(ret.unwrap_err()));
  // number
  buf.clear();
  let ret = rof.render_code(r##"{%0x1__f%}"##, rof_ctx!(), &mut buf);
  assert!(ret.is_err());
  assert!(is_expr_syntax_error(ret.unwrap_err()));
  // number
  buf.clear();
  let ret = rof.render_code(r##"{%0x1f_%}"##, rof_ctx!(), &mut buf);
  assert!(ret.is_err());
  assert!(is_expr_syntax_error(ret.unwrap_err()));
  // number
  buf.clear();
  let ret = rof.render_code(r##"{%0x1gf%}"##, rof_ctx!(), &mut buf);
  assert!(ret.is_err());
  assert!(is_expr_syntax_error(ret.unwrap_err()));
  // number
  buf.clear();
  let ret = rof.render_code(r##"{%0b1021%}"##, rof_ctx!(), &mut buf);
  assert!(ret.is_err());
  assert!(is_expr_syntax_error(ret.unwrap_err()));
  // number
  buf.clear();
  let ret = rof.render_code(r##"{%0o18%}"##, rof_ctx!(), &mut buf);
  assert!(ret.is_err());
  assert!(is_expr_syntax_error(ret.unwrap_err()));
  // number
  buf.clear();
  rof.render_code(r##"{%0x1f%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "31");
  // number
  buf.clear();
  rof.render_code(r##"{%0x1_f%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "31");
  // number
  buf.clear();
  rof.render_code(r##"{%0X1f%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "31");
  // number
  buf.clear();
  rof.render_code(r##"{%0b01_100_111%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "103");
  // number
  buf.clear();
  rof.render_code(r##"{%0o755%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "493");
  // number
  buf.clear();
  rof.render_code(r##"{%1e0%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1");
  // number
  buf.clear();
  rof.render_code(r##"{%1e+0%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1");
  // number
  buf.clear();
  rof.render_code(r##"{%2e+02%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "200");
  // number
  buf.clear();
  rof.render_code(r##"{%2.53e2 >= 253%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "true");
  // number
  buf.clear();
  rof.render_code(r##"{%2e-2%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "0.02");
  // string
  buf.clear();
  rof.render_code(r##"{%"abc"%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "abc");
  // string
  buf.clear();
  rof.render_code(r##"{%"a\tbc"%}"##, rof_ctx!(), &mut buf)?;
  // string
  buf.clear();
  rof.render_code(r##"{%"ab\c"%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "abc");
  // string
  buf.clear();
  rof.render_code(r##"{%"ab\u0063"%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "abc");
  // string
  buf.clear();
  rof.render_code(r##"{%"ab\u{63}"%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "abc");
  // string
  buf.clear();
  let ret = rof.render_code(r##"{%"ab\u63"%}"##, rof_ctx!(), &mut buf);
  assert!(ret.is_err());
  assert!(is_expr_syntax_error(ret.unwrap_err()));
  // string
  buf.clear();
  rof.render_code(r##"{%'ab\x63'%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "abc");
  // string
  buf.clear();
  rof.render_code(r##"{%'ab"c'%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "ab\"c");
  // template string
  buf.clear();
  rof.render_code(r##"{%`ab${3}`%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "ab3");
  // template string
  buf.clear();
  rof.render_code(r##"{%`${$}hello`%}"##, rof_ctx!(3.12), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "3.12hello");
  // template string
  buf.clear();
  rof.render_code(r##"{%`good${$}hello`%}"##, rof_ctx!(true), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "goodtruehello");
  // template string
  buf.clear();
  rof.render_code(r##"{%`ab${3}`%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "ab3");
  // template string
  buf.clear();
  rof.render_code(r##"{%`${$}hello`%}"##, rof_ctx!(3.12), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "3.12hello");
  // object
  buf.clear();
  rof.render_code(r##"{%{a:1}["a"]%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1");
  // object
  buf.clear();
  rof.render_code(r##"{%{a:1}.a%}"##, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1");
  // conditonal
  buf.clear();
  rof.render_code(
    r##"{%$.a > $.b ? $.a : $.b%}"##,
    rof_ctx!({ a: 1, b: 2}),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "2");
  // conditonal
  buf.clear();
  rof.render_code(
    r##"{%$.a > $.b ? $.a : $.b > $.c ? $.b : "c is " + $.c%}"##,
    rof_ctx!({ a: 1, b: 2, c: 3}),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "c is 3");
  // function
  buf.clear();
  rof.render_code(
    r##"{%((a, b) => a + b)($.a, $.b)%}"##,
    rof_ctx!({ a: 1, b: 2}),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "3");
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
  // for4
  buf.clear();
  rof.render_code(
    r##"{%for((item,key,index) in $)%}{%key%}:{%item%}:{%index%},{%/for%}"##,
    rof_ctx!("abc"),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "0:a:0,1:b:1,2:c:2,");
  // for5
  buf.clear();
  rof.render_code(
    r##"{%for(item in $)%}{%if(item % 2 === 0)%}{%break%}{%/if%}{%item%},{%/for%}"##,
    rof_ctx!([1, 3, 8, 5]),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "1,3,");
  // for6
  buf.clear();
  rof.render_code(
    r##"{%for(item in $)%}{%if(item % 2 === 0)%}{%continue%}{%/if%}{%item%},{%/for%}"##,
    rof_ctx!([1, 3, 8, 5]),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "1,3,5,");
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
    length:{%str.length%}.
    replace:{%str.replace('|', '')%}.
    replace_regex:{%str.replace(re('\\|'),'')%}.
    replace_regex2:{%str.replace(re('\\w'), '')%}.
    replaceAll:{%str.replaceAll('|', '')%}.
    replaceAll_regex:{%str.replaceAll(re('\\|'), '')%}.
    split:{%str.split("|").join(",")%}.
    includes:{%str.includes('b|c')%}.
    startsWith:{%str.startsWith('a|b')%}.
    endsWith:{%str.endsWith('d|e')%}.
    indexOf:{%str.indexOf('c')%}.
    indexOf2:{%str.indexOf('f')%}.
    slice:{%str.slice(2, -2)%}.
    repeat:{%str.repeat(2)%}.
    {%str = " a "%}
    trimStart:{%str.trimStart()%}.
    trimEnd:{%str.trimEnd()%}.
    trim:{%str.trim()%}.
    padStart:{%str.padStart(5, "0")%}.
    padEnd:{%str.padEnd(5, "0")%}.
    {%matched = "abc123def".match(re("c([^a-zA-Z]+)"))%}
    matched:{%matched[1]%}.
    "##,
    ctx,
    &mut buf,
  )?;
  let result = buf_to_string(&buf);
  println!("string:{}", result);
  assert!(result.contains("length:9."));
  assert!(result.contains("replace:ab|c|d|e."));
  assert!(result.contains("replace_regex:ab|c|d|e."));
  assert!(result.contains("replace_regex2:|b|c|d|e."));
  assert!(result.contains("replaceAll:abcde."));
  assert!(result.contains("replaceAll_regex:abcde."));
  assert!(result.contains("split:a,b,c,d,e."));
  assert!(result.contains("includes:true."));
  assert!(result.contains("startsWith:true."));
  assert!(result.contains("endsWith:true."));
  assert!(result.contains("indexOf:4."));
  assert!(result.contains("indexOf2:-1."));
  assert!(result.contains("slice:b|c|d."));
  assert!(result.contains("repeat:a|b|c|d|ea|b|c|d|e."));
  assert!(result.contains("trimStart:a ."));
  assert!(result.contains("trimEnd: a."));
  assert!(result.contains("trim:a."));
  assert!(result.contains("padStart:00 a ."));
  assert!(result.contains("padEnd: a 00."));
  assert!(result.contains("matched:123."));
  Ok(())
}

#[test]
fn test_array_methods() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let ctx = rof_ctx!();
  let mut buf = vec![];
  // object methods
  rof.render_code(
    r##"
    {%arr = [1, 2, 3, 5, 8, 13]%}
    length:{%arr.length%}.
    length1:{%[].length%}.
    join:{%arr.join('@@')%}.
    includes:{%arr.includes(8)%}.
    concat:{%arr.concat([21, 34]).join(',')%}.
    chunk:{%arr.chunk(2).map(item => item.join(',')).join('|')%}.
    indexOf:{%arr.indexOf(1)%}.
    indexOf2:{%arr.indexOf(6)%}.
    lastIndexOf:{%arr.concat([1]).lastIndexOf(1)%}.
    lastIndexOf2:{%arr.lastIndexOf(1)%}.
    find:{%arr.find(item => item > 1)%}.
    find2:{%arr.find(item => item > 100)%}.
    findLast:{%arr.findLast(item => item > 1)%}.
    findLast2:{%arr.findLast(item => item > 100)%}.
    findIndex:{%arr.findIndex(item => item > 1)%}.
    findIndex2:{%arr.findIndex(item => item > 100)%}.
    findLastIndex:{%arr.findLastIndex(item => item > 1)%}.
    findLastIndex2:{%arr.findLastIndex(item => item > 100)%}.
    slice:{%arr.slice(1,4).join('|')%}.
    map:{%arr.map((item, index) => item + index).join('|')%}.
    filter:{%arr.filter((item, index) => item % 2 === 0).join('|')%}.
    every:{%arr.every(item => item % 2 === 0)%}.
    some:{%arr.some(item => item % 2 === 0)%}.
    reduce:{%arr.reduce((total, item) => total + item, 0)%}.
    "##,
    ctx,
    &mut buf,
  )?;
  let result = buf_to_string(&buf);
  assert!(result.contains("length:6."));
  assert!(result.contains("length1:0."));
  assert!(result.contains("join:1@@2@@3@@5@@8@@13."));
  assert!(result.contains("includes:true."));
  assert!(result.contains("concat:1,2,3,5,8,13,21,34."));
  assert!(result.contains("chunk:1,2|3,5|8,13."));
  assert!(result.contains("indexOf:0."));
  assert!(result.contains("indexOf2:-1."));
  assert!(result.contains("lastIndexOf:6."));
  assert!(result.contains("lastIndexOf2:0."));
  assert!(result.contains("find:2."));
  assert!(result.contains("find2:undefined."));
  assert!(result.contains("findLast:13."));
  assert!(result.contains("findLast2:undefined."));
  assert!(result.contains("findIndex:1."));
  assert!(result.contains("findIndex2:-1."));
  assert!(result.contains("findLastIndex:5."));
  assert!(result.contains("findLastIndex2:-1."));
  assert!(result.contains("slice:2|3|5."));
  assert!(result.contains("map:1|3|5|8|12|18."));
  assert!(result.contains("filter:2|8."));
  assert!(result.contains("every:false."));
  assert!(result.contains("some:true."));
  assert!(result.contains("reduce:32."));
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
  let mut buf = vec![];
  rof.render_code(
    r##"{%json_data = object_parse("{a:1}")%}json_data:{%json_data.a%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "json_data:1");
  // typeOf
  buf.clear();
  rof.render_code(
    r##"
    {%matched = "abc".match(re('(\\w)'))%}
    typeof:{%typeof(matched)%}.
    typeof1:{%typeof(1)%}.
    typeof2:{%typeof(1.5)%}.
    typeof3:{%typeof(true)%}.
    typeof4:{%typeof(false)%}.
    typeof5:{%typeof("abc")%}.
    typeof6:{%typeof(null)%}.
    typeof7:{%typeof(undefined)%}.
    typeof8:{%typeof([1,2])%}.
    typeof8.1:{%typeof([])%}.
    typeof9:{%typeof({a:1})%}.
    typeof10:{%typeof(date())%}.
    typeof11:{%typeof(re("[a-z]"))%}.
    typeof12:{%typeof(range(1,5))%}.
    "##,
    rof_ctx!(),
    &mut buf,
  )?;
  let result = buf_to_string(&buf);
  assert!(result.contains("typeof:array."));
  assert!(result.contains("typeof1:number."));
  assert!(result.contains("typeof2:number."));
  assert!(result.contains("typeof3:boolean."));
  assert!(result.contains("typeof4:boolean."));
  assert!(result.contains("typeof5:string."));
  assert!(result.contains("typeof6:null."));
  assert!(result.contains("typeof7:undefined."));
  assert!(result.contains("typeof8:array."));
  assert!(result.contains("typeof8.1:array."));
  assert!(result.contains("typeof9:object."));
  assert!(result.contains("typeof10:date."));
  assert!(result.contains("typeof11:regexp."));
  assert!(result.contains("typeof12:range."));
  // return
  Ok(())
}

#[test]
fn test_date_methods() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r##"{%date(1725467509603, "utc").format("%Y-%m-%d %H:%M:%S")%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "2024-09-04 16:31:49");
  // date
  buf.clear();
  rof.render_code(
    r##"{%date(1725467509603, "+0800").format("%Y-%m-%d %H:%M:%S")%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  // date
  buf.clear();
  rof.render_code(
    r##"{%date(1725467509603, "local").format("%Y-%m-%d %H:%M:%S")%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  // date
  buf.clear();
  rof.render_code(
    r##"{%date("Thu, 05 Sep 2024 22:52:01 +0800").format("%Y-%m-%d %H:%M:%S")%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "2024-09-05 22:52:01");
  // return
  Ok(())
}

#[test]
fn test_range() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r##"{%for(i in range(1,5))%}{%i%},{%/for%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "1,2,3,4,");
  // range
  buf.clear();
  rof.render_code(
    r##"{%range(1,5).toArray().reduce((total, item) => total + item, 0)%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "10");
  // return
  Ok(())
}

#[test]
fn test_json_stringify() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r##"{%obj = {a: 1, b: undefined, c: null}%}{%json_stringify(obj)%}"##,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), r#"{"a":1, "c":null}"#);
  // json stringify
  buf.clear();
  rof.render_code(
    "{%arr = [1, undefined, true, null, 'a\"bc', '\ta\nz\x00']%}{%json_stringify(arr)%}",
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(
    buf_to_string(&buf),
    r#"[1, null, true, null, "a\"bc", "\ta\nz\u0000"]"#
  );
  // return
  Ok(())
}
