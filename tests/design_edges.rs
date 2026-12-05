//! Behavioral contracts for expressions and control flow.
//!
//! These assert real and abnormal data against the documented JS-like design.
//! They are not coverage probes: a swallowed error here is a failure.

use rof::{rof_ctx, Rof, RofContext, RofValue};

fn render(code: &str) -> Result<String, String> {
  render_ctx(code, rof_ctx!())
}

fn render_ctx(code: &str, ctx: RofContext) -> Result<String, String> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  match rof.render_code(code, ctx, &mut buf) {
    Ok(()) => Ok(String::from_utf8(buf).unwrap()),
    Err(e) => Err(e.to_string()),
  }
}

fn ok(code: &str) -> String {
  render(code).unwrap_or_else(|e| panic!("{} => {}", code, e))
}

fn err_has(code: &str, needle: &str) -> bool {
  match render(code) {
    Err(e) => e.contains(needle),
    Ok(s) => panic!("expected error containing {:?}, got {:?}", needle, s),
  }
}

fn is_nan(s: &str) -> bool {
  s.eq_ignore_ascii_case("nan")
}

#[test]
fn remainder_delimiter_div_and_mod_zero() {
  assert_eq!(ok("{% 10 % 3 %}"), "1");
  assert_eq!(ok("{%(10%3)%}"), "1");
  assert_eq!(ok("{%n=10%}{%n%3%}"), "1");
  assert!(render("{%n%3%}").is_err());
  assert_eq!(ok("{%1/0%}"), "inf");
  assert!(is_nan(&ok("{%0/0%}")));
  assert!(is_nan(&ok("{%5%0%}")));
  assert_eq!(ok("{%-5%2%}"), "-1");
}

#[test]
fn truthiness_js_like() {
  assert_eq!(ok("{%if([])%}T{%else%}F{%/if%}"), "T");
  assert_eq!(ok("{%if({})%}T{%else%}F{%/if%}"), "T");
  assert_eq!(ok("{%if(0)%}T{%else%}F{%/if%}"), "F");
  assert_eq!(ok(r#"{%if("")%}T{%else%}F{%/if%}"#), "F");
  assert_eq!(ok(r#"{%if(" ")%}T{%else%}F{%/if%}"#), "T");
  assert_eq!(ok(r#"{%if("0")%}T{%else%}F{%/if%}"#), "T");
  assert_eq!(ok("{%if(0/0)%}T{%else%}F{%/if%}"), "F");
  assert_eq!(ok("{%if(null)%}T{%else%}F{%/if%}"), "F");
  assert_eq!(ok("{%if(re('a'))%}T{%else%}F{%/if%}"), "T");
  assert_eq!(ok("{%if($)%}T{%else%}F{%/if%}"), "T");
}

#[test]
fn coercion_plus_eq_and_nullish() {
  assert_eq!(ok(r#"{%1+"x"%}"#), "1x");
  assert_eq!(ok("{%null+1%}"), "1");
  assert_eq!(ok("{%true+true%}"), "2");
  assert_eq!(ok("{%true+1%}"), "2");
  assert_eq!(ok("{%false+false%}"), "0");
  assert_eq!(ok(r#"{%true+""%}"#), "true");
  assert_eq!(ok(r#"{%""+false%}"#), "false");
  assert!(is_nan(&ok("{%undefined+1%}")));
  assert_eq!(ok(r#"{%"1"-1%}"#), "0");
  assert_eq!(ok("{%1==true%}"), "true");
  assert_eq!(ok("{%1===true%}"), "false");
  assert_eq!(ok("{%null==undefined%}"), "true");
  assert_eq!(ok("{%null===undefined%}"), "false");
  assert_eq!(ok("{%0/0==0/0%}"), "false");
  assert_eq!(ok("{%[]==[]%}"), "false");
  assert_eq!(ok("{%0 ?? 5%}"), "0");
  assert_eq!(ok("{%null ?? 5%}"), "5");
  assert_eq!(ok("{%0 || 5%}"), "5");
  assert_eq!(ok("{%a=0%}{%false && (a=9)%}{%a%}"), "false0");
  assert_eq!(ok("{%a=0%}{%true || (a=9)%}{%a%}"), "true0");
}

#[test]
fn nested_ternary_comma_pipeline_and_ushr() {
  assert_eq!(ok("{%true ? false ? 1 : 2 : 3%}"), "2");
  assert_eq!(ok("{%false ? 1 : true ? 2 : 3%}"), "2");
  assert_eq!(ok("{%(a=1, b=2, a+b)%}"), "3");
  assert_eq!(ok("{%[1,2] |> ((xs) => xs.join('-'))(%)%}"), "1-2");
  assert_eq!(ok("{%8>>>1%}"), "4");
  assert_eq!(ok("{%8 >> 1%}"), "4");
  assert_eq!(ok("{%1<<3%}"), "8");
  assert_eq!(ok("{%1<<64%}"), "1");
  assert_eq!(ok("{%~0%}"), "-1");
}

#[test]
fn unicode_for_in_and_array_edges() {
  assert_eq!(ok(r#"{%"你好".length%}"#), "2");
  assert_eq!(ok(r#"{%"😀".length%}"#), "1");
  assert_eq!(ok(r#"{%for(ch in "")%}X{%/for%}ok"#), "ok");
  assert_eq!(ok("{%for(v in null)%}X{%/for%}Z"), "Z");
  assert_eq!(ok("{%for(v in undefined)%}X{%/for%}Z"), "Z");
  let num = render("{%for(v in 1)%}X{%/for%}Z");
  assert!(
    num.as_ref().err().map(|e| e.contains("for-in")).unwrap_or(false),
    "{:?}",
    num
  );
  let flag = render("{%for(v in true)%}X{%/for%}Z");
  assert!(flag.is_err(), "{:?}", flag);
  assert_eq!(ok("{%for((v,k,i) in [7])%}{%v%}:{%k%}:{%i%}{%/for%}"), "7:0:0");
  assert_eq!(
    ok(r#"{%for((v,k) in {z:1,a:2,"10":3})%}{%k%}{%/for%}"#),
    "za10"
  );
  assert_eq!(ok("{%[].every(x => false)%}"), "true");
  assert_eq!(ok("{%[].some(x => true)%}"), "false");
  assert_eq!(ok("{%[1,2].includes('1')%}"), "false");
  let empty_reduce = render("{%[].reduce((a,b)=>a+b)%}");
  assert!(
    empty_reduce
      .as_ref()
      .err()
      .map(|e| e.contains("empty array"))
      .unwrap_or(false),
    "{:?}",
    empty_reduce
  );
  assert_eq!(ok("{%[1,2,3].reduce((a,b)=>a+b)%}"), "6");
  assert_eq!(ok("{%[1,2,3].reduce((a,b)=>a+b, 0)%}"), "6");
  assert_eq!(
    ok("{%[1,2].map((x,i,arr)=>arr.length+i+x).join(',')%}"),
    "3,5"
  );
  let chunk0 = render("{%[1,2,3].chunk(0)%}");
  assert!(
    chunk0
      .as_ref()
      .err()
      .map(|e| e.contains("positive integer"))
      .unwrap_or(false),
    "{:?}",
    chunk0
  );
}

#[test]
fn optional_scope_typeof_and_overflow_do_not_abort() {
  assert_eq!(ok("{%typeof($)%}"), "object");
  assert_eq!(ok("{%typeof($.gone)%}"), "undefined");
  assert_eq!(render_ctx("{%$.gone%}", rof_ctx!()).unwrap(), "undefined");
  assert_eq!(ok("{%null.x%}"), "undefined");
  assert_eq!(ok("{%undefined.x%}"), "undefined");
  assert_eq!(ok("{%null[0]%}"), "undefined");
  assert!(render("{%gone%}").unwrap_err().contains("undefined"));
  assert_eq!(ok("{%a=null%}{%a?.x ?? 'n'%}"), "n");
  assert_eq!(ok("{%a=null%}{%a?.()%}"), "undefined");
  let call = render("{%null.x()%}");
  assert!(
    call.as_ref().err().map(|e| e.contains("function")).unwrap_or(false),
    "{:?}",
    call
  );
  assert!(render("{%if(true)%}{%a=1%}{%/if%}{%a%}").is_err());
  assert!(render("{%for(i in [1])%}{%a=i%}{%/for%}{%a%}").is_err());
  let max1 = ok("{%9223372036854775807+1%}");
  assert!(max1.contains("922337203685477"), "{}", max1);
  assert_eq!(
    ok("{%n=-9223372036854775807%}{%n-1%}"),
    "-9223372036854775808"
  );
  assert_eq!(ok("{%-9223372036854775807-1%}"), "-9223372036854775808");
  assert_eq!(ok("{%(-9223372036854775807)-1%}"), "-9223372036854775808");
  assert_eq!(ok("{%+9223372036854775807%}"), "9223372036854775807");
  assert_eq!(ok("{%9223372036854775807-1%}"), "9223372036854775806");
  assert_eq!(
    ok("{%n=-9223372036854775807%}{%--n%}"),
    "-9223372036854775808"
  );
  assert_eq!(ok("{%9223372036854775807 & -1%}"), "9223372036854775807");
  let n_plus = ok("{%n=9223372036854775807%}{%n+1%}");
  assert!(n_plus.contains("922337203685477"), "{}", n_plus);
  assert!(!is_nan(&ok("{%2**10%}")));
  let pow = ok("{%2**63%}");
  assert!(pow.contains("922337203685477") || is_nan(&pow), "{}", pow);
}

#[test]
fn string_and_parse_abnormal() {
  assert_eq!(ok(r#"{%"abc".slice(1, -1)%}"#), "b");
  assert!(render(r#"{%"abc".repeat(-1)%}"#).is_err());
  assert_eq!(ok(r#"{%"abc".codePointAt(9)%}"#), "undefined");
  assert!(render(r#"{%"abc".match("b")%}"#).is_err());
  assert_eq!(ok("{%object_parse('{a:1}').a%}"), "1");
  assert!(render("{%re('(')%}").is_err());
  assert!(render("{%date('not-a-date')%}").is_err());
  assert!(render("{%include('nope')%}").is_err());
}

#[test]
fn equality_coercion_empty_string_and_arrays() {
  assert_eq!(ok(r#"{%""==0%}"#), "true");
  assert_eq!(ok(r#"{%" "==0%}"#), "true");
  assert_eq!(ok(r#"{%"1"==1%}"#), "true");
  assert_eq!(ok(r#"{%"1"===1%}"#), "false");
  assert_eq!(ok("{%false==0%}"), "true");
  assert_eq!(ok(r#"{%false==""%}"#), "true");
  assert_eq!(ok("{%true==1%}"), "true");
  assert_eq!(ok("{%true==\"1\"%}"), "true");
  assert_eq!(ok("{%null==0%}"), "false");
  assert_eq!(ok("{%undefined==0%}"), "false");
  assert_eq!(ok("{%[]==0%}"), "true");
  assert_eq!(ok(r#"{%[]==""%}"#), "true");
  assert_eq!(ok("{%[1]==1%}"), "true");
  assert_eq!(ok("{%[1,2]==[1,2]%}"), "false");
  assert_eq!(ok("{%a=[]%}{%a==a%}"), "true");
  assert_eq!(ok("{%0/0==0/0%}"), "false");
  assert_eq!(ok("{%0/0===0/0%}"), "false");
}

#[test]
fn unary_logic_pow_and_increment() {
  assert_eq!(ok(r#"{%+""%}"#), "0");
  assert_eq!(ok("{%+null%}"), "0");
  assert!(is_nan(&ok("{%+undefined%}")));
  assert_eq!(ok("{%+true%}"), "1");
  assert_eq!(ok("{%![]%}"), "false");
  assert_eq!(ok("{%!{}%}"), "false");
  assert_eq!(ok(r#"{%!""%}"#), "true");
  assert_eq!(ok("{%1 && 2%}"), "2");
  assert_eq!(ok("{%0 && 2%}"), "0");
  assert_eq!(ok("{%null ?? 0 ?? 1%}"), "0");
  assert_eq!(ok("{%undefined ?? \"x\"%}"), "x");
  assert_eq!(ok("{%2**3**2%}"), "512");
  assert_eq!(ok("{%(2**3)**2%}"), "64");
  assert_eq!(ok("{%n=1%}{%n++%}|{%n%}"), "1|2");
  assert_eq!(ok("{%n=1%}{%++n%}|{%n%}"), "2|2");
  assert_eq!(ok("{%n=1%}{%n--%}|{%n%}"), "1|0");
  assert_eq!(ok("{%~~0%}"), "0");
  assert_eq!(ok("{%~~1%}"), "1");
  assert_eq!(ok("{%~-1%}"), "0");
  assert_eq!(ok("{%+-1%}"), "-1");
  assert_eq!(ok("{%-+1%}"), "-1");
  assert_eq!(ok("{%!!true%}"), "true");
  assert_eq!(ok("{%!![]%}"), "true");
  assert_eq!(ok("{%!!0%}"), "false");
  assert_eq!(ok("{%!~0%}"), "false");
  let bumped = ok("{%n=9223372036854775807%}{%n++%}|{%n%}");
  assert!(bumped.starts_with("9223372036854775807|"), "{}", bumped);
  assert_ne!(&bumped[bumped.find('|').unwrap() + 1..], "9223372036854775807");
}

#[test]
fn indexing_assignment_and_optional() {
  assert_eq!(ok("{%[1,2][9]%}"), "undefined");
  assert_eq!(ok("{%[1,2][-1]%}"), "undefined");
  assert_eq!(ok("{%[1,2]['0']%}"), "1");
  assert_eq!(ok("{%[1,2][false]%}"), "1");
  assert_eq!(ok("{%[1,2][true]%}"), "2");
  assert_eq!(ok("{%[1,2]['00']%}"), "undefined");
  assert_eq!(ok(r#"{%"ab"[0]%}"#), "a");
  assert_eq!(ok(r#"{%"ab"['0']%}"#), "a");
  assert_eq!(ok(r#"{%"你好"[1]%}"#), "好");
  assert_eq!(ok(r#"{%"ab"[-1]%}"#), "undefined");
  assert_eq!(ok(r#"{%""[0]%}"#), "undefined");
  assert!(render("{%1.x%}").is_err());
  assert_eq!(ok("{%n=1%}{%n.x%}"), "undefined");
  assert_eq!(ok("{%true[0]%}"), "undefined");
  assert_eq!(ok("{%a=[1,2]%}{%a[0]=9%}{%a%}"), "9,2");
  assert_eq!(ok("{%a=[1,2]%}{%a[2]=9%}{%a%}"), "1,2,9");
  assert_eq!(ok("{%a=[1]%}{%a[true]=3%}{%a%}"), "1,3");
  assert!(err_has("{%a=[1,2]%}{%a[9]=9%}{%a%}", "out of range"));
  assert!(err_has("{%a=[1,2]%}{%a[-1]=9%}{%a%}", "out of range"));
  assert!(err_has("{%a=[1]%}{%a['z']=9%}", "integer"));
  assert_eq!(ok("{%o={a:1}%}{%o.b=2%}{%o.b%}"), "2");
  assert_eq!(ok("{%a=null%}{%a?.b.c%}"), "undefined");
  assert!(render("{%a?.b = 1%}").is_err());
  assert!(render("{%n += 1%}").is_err());
}

#[test]
fn array_methods_abnormal() {
  assert_eq!(ok("{%[7].reduce((a,b)=>a+b)%}"), "7");
  assert_eq!(ok("{%[1,2,3].find(x=>x>9)%}"), "undefined");
  assert_eq!(ok("{%[1,2,3].findIndex(x=>x>9)%}"), "-1");
  assert_eq!(ok("{%[1,2,3].findLast(x=>x<3)%}"), "2");
  assert_eq!(ok("{%[1,2,3].findLastIndex(x=>x<3)%}"), "1");
  assert_eq!(ok("{%json_stringify([1,2,3].chunk(2))%}"), "[[1, 2], [3]]");
  assert_eq!(ok("{%[1].concat([2,3], 4)%}"), "1,2,3,4");
  assert_eq!(ok("{%a=[1,2]%}{%a.toReversed()%}|{%a%}"), "2,1|1,2");
  assert_eq!(ok("{%[1,2,3].slice(-2)%}"), "2,3");
  assert_eq!(ok("{%[].join('-')%}"), "");
  assert_eq!(ok("{%[0,1,2].filter(x=>x)%}"), "1,2");
  assert_eq!(ok("{%[0/0].includes(0/0)%}"), "false");
  assert_eq!(ok("{%[].map(x=>x)%}"), "");
  assert_eq!(ok("{%[null, undefined].join()%}"), "null,undefined");
}

#[test]
fn string_methods_abnormal() {
  assert_eq!(ok(r#"{%"abc".split("").join("-")%}"#), "a-b-c");
  assert_eq!(ok(r#"{%"abc".split()[0]%}"#), "abc");
  assert_eq!(ok(r#"{%"x".padStart(5, "")%}"#), "x");
  assert_eq!(ok(r#"{%"x".padEnd(5, "")%}"#), "x");
  assert_eq!(ok(r#"{%"你好".slice(1)%}"#), "好");
  assert_eq!(ok(r#"{%"你好世界".indexOf("世")%}"#), "2");
  assert_eq!(ok(r#"{%"abc".includes("")%}"#), "true");
  assert_eq!(ok(r#"{%"aaa".replace("a", "b")%}"#), "baa");
  assert_eq!(ok(r#"{%"aaa".replaceAll("a", "b")%}"#), "bbb");
  assert_eq!(ok(r#"{%"abc".match(re("b(c)"))[1]%}"#), "c");
  assert_eq!(ok(r#"{%"ab".repeat(0)%}"#), "");
  assert!(err_has(r#"{%"ab".repeat(10000000)%}"#, "16MiB"));
  assert_eq!(ok(r#"{%"A".codePointAt(-1)%}"#), "undefined");
  assert!(err_has(r#"{%"ab".replace(re("a"), x => gone)%}"#, "undefined"));
}

#[test]
fn range_direction_step_and_json_cycle() {
  assert_eq!(ok("{%range(5,1).toArray().join(',')%}"), "");
  assert_eq!(ok("{%range(1,5,-1).toArray().join(',')%}"), "");
  assert_eq!(ok("{%range(4,1,-1).toArray().join(',')%}"), "4,3,2");
  assert!(err_has("{%range(1,5,0)%}", "step"));
  assert!(err_has("{%range(1,5,0/0)%}", "step"));
  assert!(err_has("{%range(0, 1000001)%}", "1000000"));
  assert!(err_has("{%range(0, 1e12)%}", "1000000"));
  assert_eq!(ok("{%typeof(range())%}"), "range");
  assert_eq!(ok("{%range()%}"), "[object Range]");
  assert_eq!(ok("{%typeof(range(0, 10))%}"), "range");
  assert!(err_has("{%range(1)%}", "start and end"));
  assert_eq!(ok("{%range(0,1,0.5).toArray().join(',')%}"), "0,0.5");
  assert_eq!(ok("{%json_stringify({a:1, b:undefined, c:2})%}"), r#"{"a":1, "c":2}"#);
  assert_eq!(ok("{%json_stringify([1, undefined, 3])%}"), "[1, null, 3]");
  assert!(err_has("{%a={x:1}%}{%a.self=a%}{%json_stringify(a)%}", "circular"));
  let mut nested = RofValue::from(1i64);
  for _ in 0..40 {
    nested = RofValue::from(vec![nested]);
  }
  let err = nested.to_stringify_json().unwrap_err().to_string();
  assert!(err.contains("deeply"), "{}", err);
  let cyclic = ok("{%a=[]%}{%a[0]=a%}{%a%}");
  assert!(cyclic.contains("..."), "{}", cyclic);
  assert_eq!(
    ok("{%x={n:1}%}{%json_stringify({a:x,b:x})%}"),
    r#"{"a":{"n":1}, "b":{"n":1}}"#
  );
}

#[test]
fn objects_control_typeof_default_and_literals() {
  assert_eq!(ok("{%k='z'%}{%{[k]:9}[k]%}"), "9");
  assert_eq!(ok("{%k='z'%}{%o={[k]:9}%}{%o.z%}"), "9");
  assert_eq!(ok("{%arr=[1]%}{%{arr}.arr%}"), "1");
  assert_eq!(ok("{%{a:1}.hasOwnProperty('a')%}"), "true");
  assert_eq!(ok("{%{a:1}.hasOwnProperty('nope')%}"), "false");
  assert_eq!(ok("{%object_parse('[1,2]')[1]%}"), "2");
  assert!(err_has("{%object_parse('1+2')%}", "data literal"));
  assert_eq!(ok("{%object_parse('1+2', 7)%}"), "7");
  assert_eq!(ok("{%for((ch,i) in '你好')%}{%i%}{%ch%}{%/for%}"), "0你1好");
  assert_eq!(
    ok("{%for(i in [1,2])%}{%for(j in [8,9])%}{%if(j===8)%}{%break%}{%/if%}{%j%}{%/for%}{%i%}{%/for%}"),
    "12"
  );
  assert_eq!(ok("{%for(i in [1,2,3])%}{%if(i===2)%}{%continue%}{%/if%}{%i%}{%/for%}"), "13");
  assert!(render("{%[1,2] |> 3(%)}").is_err());
  assert_eq!(ok("{%`hi ${1+2}`%}"), "hi 3");
  assert_eq!(ok("{%1_000%}"), "1000");
  assert_eq!(ok("{%0x10%}"), "16");
  assert_eq!(ok("{%0b101%}"), "5");
  assert_eq!(ok("{%Infinity%}"), "inf");
  assert_eq!(ok("{%-Infinity%}"), "-inf");
  assert!(is_nan(&ok("{%NaN%}")));
  assert_eq!(ok("{%typeof(Infinity)%}"), "number");
  assert_eq!(ok("{%typeof([])%}"), "array");
  assert_eq!(ok("{%typeof({})%}"), "object");
  assert_eq!(ok("{%typeof(x=>x)%}"), "function");
  assert_eq!(ok("{%typeof(re('a'))%}"), "regexp");
  assert_eq!(ok("{%default(0, 5)%}"), "0");
  assert_eq!(ok("{%default(null, undefined)%}"), "undefined");
  assert_eq!(ok("{%\"10\" < \"2\"%}"), "true");
  assert_eq!(ok("{%10 < \"2\"%}"), "false");
  assert_eq!(ok("{%null < 1%}"), "true");
  assert_eq!(ok("{%undefined < 1%}"), "false");
  assert_eq!(ok("{%~(-1)%}"), "0");
  assert_eq!(ok("{%~0%}"), "-1");
  assert!(err_has("{%re('x'.repeat(70000))%}", "too long"));
  assert_eq!(ok("{%-1 >> 1%}"), "-1");
  assert_eq!(ok("{%-1 >>> 1%}"), "9223372036854775807");
  assert_eq!(ok("{%1 << 32%}"), "4294967296");
  assert_eq!(ok("{%re('a+').test('baa')%}"), "true");
  assert_eq!(ok("{%[]+[]%}"), "");
  assert_eq!(ok("{%[]+{}%}"), "[object Object]");
  assert!(render("{%re('(')%}").is_err());
}

#[test]
fn include_depth_cap() {
  let mut rof = Rof::new(Default::default());
  for i in 0..64 {
    let name = format!("d{i}");
    let child = format!("d{}", i + 1);
    rof
      .add_template(&name, &format!("{{%include('{child}')%}}"))
      .unwrap();
  }
  rof.add_template("d64", "ok").unwrap();
  let mut buf = vec![];
  let err = rof.render("d0", rof_ctx!(), &mut buf).unwrap_err();
  assert!(
    err.to_string().contains("nested too deeply"),
    "{}",
    err
  );
}

#[test]
fn unclosed_if_and_for_are_errors() {
  assert!(err_has("{%if(true)%}x", "unclosed"));
  assert!(err_has("{%for(i in [1])%}x", "unclosed"));
  assert!(err_has("{%if(true)%}{%else%}x", "unclosed"));
  assert!(err_has("{%if(true)%}{%for(i in [1])%}x", "unclosed 'for'"));
  assert!(err_has("{%for(i in [1])%}{%if(true)%}x", "unclosed 'if'"));
  assert!(err_has("{%/if%}", "end block"));
  assert!(err_has("{% %}", "empty"));
  assert!(err_has("{%break%}", "for"));
  assert!(err_has("{%continue%}", "for"));
  assert!(err_has("{%elseif(true)%}x{%/if%}", "if"));
  assert!(err_has("{%(1%}", "unexpected"));
  assert!(err_has("{%a[1%}", "unexpected"));
  assert!(err_has("{%foo(%}", "unexpected"));
  assert!(err_has(r#"{%"\u{}"%}"#, "unicode"));
  assert!(err_has("{%if(1)%}{%else%}{%else%}{%/if%}", "else"));
  assert!(err_has("{%if(1)%}{%else%}{%elseif(1)%}x{%/if%}", "else"));
  assert!(err_has("{%a?.()%}", "undefined"));
  assert_eq!(ok("{%a=undefined%}{%a?.()%}"), "undefined");
  assert_eq!(ok("{%null?.[0]%}"), "undefined");
  assert_eq!(ok("{%[1,2]?.[0]%}"), "1");
  assert_eq!(ok("{%a=undefined%}{%a?.[0]%}"), "undefined");
  assert_eq!(ok("{%.5%}"), "0.5");
  assert_eq!(ok("{%.5e2%}"), "50");
}

#[test]
fn object_keys_values_reject_non_objects() {
  assert!(err_has("{%object_keys()%}", "object"));
  assert!(err_has("{%object_keys(null)%}", "object"));
  assert!(err_has("{%object_keys([1,2])%}", "object"));
  assert!(err_has("{%object_values(1)%}", "object"));
  assert!(!render("{%object_keys(null)%}").unwrap_err().contains("heap value"));
  assert_eq!(ok("{%object_keys({b:1,a:2})%}"), "b,a");
  assert_eq!(ok("{%object_parse(1)%}"), "1");
  assert_eq!(ok("{%object_parse('null')%}"), "null");
  assert_eq!(ok("{%object_parse('true')%}"), "true");
  assert!(err_has("{%object_parse('')%}", "parse"));
}

#[test]
fn tonumber_trims_and_accepts_hex() {
  assert_eq!(ok(r#"{%+"  12 "%}"#), "12");
  assert_eq!(ok(r#"{%+"0x10"%}"#), "16");
  assert_eq!(ok(r#"{%"0x10"==16%}"#), "true");
  assert!(is_nan(&ok(r#"{%+"0b11"%}"#)));
  assert_eq!(ok(r#"{%+"   "%}"#), "0");
}

#[test]
fn remaining_expression_and_runtime_edges() {
  assert!(render("{%++1%}").is_err());
  assert!(render("{%1++%}").is_err());
  assert!(render("{%++[]%}").is_err());
  assert!(render("{%for(v, k in {a:1})%}x{%/for%}").is_err());
  assert_eq!(ok("{%json_stringify()%}"), "undefined");
  assert_eq!(ok("{%json_stringify(undefined)%}"), "undefined");
  assert_eq!(ok("{%json_stringify(null)%}"), "null");
  assert_eq!(ok("{%json_stringify(x=>x)%}"), "undefined");
  assert_eq!(ok("{%json_stringify(re('a'))%}"), "undefined");
  assert_eq!(ok("{%json_stringify(Infinity)%}"), "null");
  assert_eq!(ok("{%json_stringify(0/0)%}"), "null");
  assert_eq!(ok("{%typeof()%}"), "undefined");
  assert_eq!(ok("{%default()%}"), "undefined");
  assert_eq!(ok("{%[]==false%}"), "true");
  assert_eq!(ok("{%null==false%}"), "false");
  assert_eq!(ok("{%undefined==false%}"), "false");
  assert_eq!(ok(r#"{%{}=="[object Object]"%}"#), "true");
  assert_eq!(ok(r#"{%[1,2]=="1,2"%}"#), "true");
  assert_eq!(ok("{%null>=0%}"), "true");
  assert_eq!(ok("{%undefined>=0%}"), "false");
  assert_eq!(ok("{%true<2%}"), "true");
  assert_eq!(ok(r#"{%"10">2%}"#), "true");
  assert!(is_nan(&ok("{%Infinity-Infinity%}")));
  assert!(is_nan(&ok("{%Infinity/Infinity%}")));
  assert_eq!(ok("{%(-1)/0%}"), "-inf");
  assert_eq!(ok("{%0**0%}"), "1");
  assert_eq!(ok("{%2**-1%}"), "0.5");
  assert_eq!(ok("{%5.9 & 3%}"), "1");
  assert_eq!(ok(r#"{%"3"<<1%}"#), "6");
  assert_eq!(ok("{%~true%}"), "-2");
  assert_eq!(ok("{%~null%}"), "-1");
  assert_eq!(ok("{%1.5 | 0%}"), "1");
  assert_eq!(ok("{%NaN << 1%}"), "0");
  assert!(render("{%(x,y)=>y)(1)%}").is_err());
  assert_eq!(ok("{%(()=>1)(9)%}"), "1");
  assert_eq!(ok("{%(x=>x)()%}"), "undefined");
  assert_eq!(ok("{%for(i in range(1,1))%}X{%/for%}Z"), "Z");
  assert_eq!(ok("{%a=[1]%}{%a['0']=9%}{%a%}"), "9");
  assert_eq!(ok("{%{1:2}[1]%}"), "2");
  assert_eq!(ok("{%{true:1}['true']%}"), "1");
  assert_eq!(ok("{%{a:1, a:2}.a%}"), "2");
  assert_eq!(ok("{%[1,].length%}"), "1");
  assert_eq!(ok("{%[1,,2].length%}"), "2");
  assert_eq!(ok("{%{a:1,}.a%}"), "1");
  assert_eq!(ok(r#"{%"abc".slice(2,1)%}"#), "");
  assert_eq!(ok(r#"{%"ab".slice(1,100)%}"#), "b");
  assert_eq!(ok(r#"{%"x".padStart(1)%}"#), "x");
  assert_eq!(ok(r#"{%"x".repeat(0/0)%}"#), "");
  assert_eq!(ok(r#"{%"x".repeat(2.9)%}"#), "xx");
  assert_eq!(ok(r#"{%"abc".indexOf("")%}"#), "0");
  assert_eq!(ok(r#"{%"😀".codePointAt(0)%}"#), "128512");
  assert_eq!(ok("{%[1,2].slice()%}"), "1,2");
  assert_eq!(ok("{%[1].concat(2,[3,[4]])%}"), "1,2,3,4");
  assert_eq!(ok("{%[1,2].indexOf(2)%}"), "1");
  assert_eq!(ok("{%[1,2,2].lastIndexOf(2)%}"), "2");
  assert!(err_has("{%[1,2].map(1)%}", "function"));
  assert!(err_has("{%[1,2,3].chunk(1.5)%}", "positive"));
  assert!(err_has("{%[1,2,3].chunk()%}", "positive"));
  assert_eq!(ok(r#"{%"aaa".replace(re('a'),'b')%}"#), "baa");
  assert_eq!(ok(r#"{%"aaa".replaceAll(re('a'),'b')%}"#), "bbb");
  assert_eq!(ok("{%1 |> ((x)=>x)(%)%}"), "1");
  assert!(render("{%[1] |> ((xs)=>xs)%}").is_err());
  assert_eq!(ok("{%null?.a.b.c%}"), "undefined");
  assert_eq!(ok("{%undefined?.()%}"), "undefined");
  assert_eq!(ok("{%$.z=3%}{%$.z%}"), "3");
  assert_eq!(ok("{%a=[1]%}{%a.length=9%}{%a.length%}"), "1");
  assert_eq!(ok(r#"{%s='ab'%}{%s[0]='z'%}{%s%}"#), "ab");
  assert_eq!(ok("{%1 in [1]%}"), "1");
  assert_eq!(ok(r#"{%"%}"%}"#), "%}");
  assert_eq!(ok("{%raw%}{% 1+2 %}{%/raw%}"), "{% 1+2 %}");
  assert_eq!(ok("{%* {% x %} *%}ok"), "ok");
  assert_eq!(ok("{%if(1,2)%}T{%else%}F{%/if%}"), "T");
  assert!(render("{%date(0, 'not-a-zone')%}").is_err());
  assert!(err_has(r#"{%"x".padStart(20000000)%}"#, "16MiB"));
  assert_eq!(ok("{%f=x=>x%}{%typeof(f)%}"), "function");
  assert_eq!(ok("{%{1:2}.hasOwnProperty(1)%}"), "true");
  assert_eq!(ok("{%{1:2}.hasOwnProperty('1')%}"), "true");
  assert_eq!(ok("{%json_stringify({b:1,a:2})%}"), r#"{"b":1, "a":2}"#);
  assert_eq!(ok("{%for((v,k) in {b:1,a:2})%}{%k%}{%/for%}"), "ba");
  assert_eq!(ok("{%a={x:1}%}{%a.x++%}|{%a.x%}"), "1|2");
  assert_eq!(ok("{%a=[1]%}{%a[0]++%}|{%a%}"), "1|2");
  assert_eq!(ok("{%[]-[]%}"), "0");
  assert_eq!(ok("{%{}+1%}"), "[object Object]1");
  assert_eq!(ok("{%[1,2]+3%}"), "1,23");
  assert_eq!(ok("{%1+[2]%}"), "12");
  assert_eq!(ok("{%if(date())%}T{%else%}F{%/if%}"), "T");
  assert_eq!(ok("{%if(x=>x)%}T{%else%}F{%/if%}"), "T");
  assert_eq!(ok("{%if(range(1,2))%}T{%else%}F{%/if%}"), "T");
  assert_eq!(ok("{%null && 1%}"), "null");
  assert_eq!(ok(r#"{%"" && "x"%}"#), "");
  assert_eq!(ok(r#"{%"" ?? "x"%}"#), "");
  assert_eq!(ok("{%false ?? 1%}"), "false");
  assert_eq!(ok("{%undefined || 2%}"), "2");
  assert_eq!(ok("{%(1,2)%}"), "2");
  assert_eq!(ok("{%for(i in [1])%}{%break%}X{%/for%}Z"), "Z");
  assert_eq!(ok("{%for(i in [1,2,3])%}{%if(i===1)%}{%continue%}{%/if%}{%i%}{%/for%}"), "23");
}

#[test]
fn expression_nest_cap() {
  assert_eq!(ok("{%[[[[1]]]]%}"), "1");
  let mut too_deep = String::from("{%");
  for _ in 0..40 {
    too_deep.push('[');
  }
  too_deep.push('1');
  for _ in 0..40 {
    too_deep.push(']');
  }
  too_deep.push_str("%}");
  assert!(render(&too_deep).is_err());
}
