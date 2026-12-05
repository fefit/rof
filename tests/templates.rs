//! Renders `examples/template/*.rof` so every documented template capability
//! is exercised as a real file (not only `render_code`).

use chrono::{FixedOffset, TimeZone};
use rof::{
  context::RofContext, error::RuntimeError, rof_ctx, types::GenResult, value::RofValue, AutoEscape,
  Rof, RofOptions,
};
use serde::Serialize;
use std::{fs, path::PathBuf};

fn template_dir() -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/template")
}

fn engine(html: bool) -> Rof {
  let mut rof = Rof::new(RofOptions {
    template_dir: template_dir(),
    auto_escape: if html {
      AutoEscape::Html
    } else {
      AutoEscape::None
    },
    allow_dynamic_include: true,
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
  rof
}

fn render(rof: &Rof, name: &str, ctx: RofContext) -> String {
  let mut buf = vec![];
  rof.render(name, ctx, &mut buf).unwrap_or_else(|e| {
    panic!("render {}: {:#}", name, e);
  });
  String::from_utf8(buf).unwrap()
}

fn eq(name: &str, got: &str, expected: &str) {
  let got = got.replace("\r\n", "\n");
  let expected = expected.replace("\r\n", "\n");
  if got != expected {
    panic!(
      "template {}\n--- got ---\n{:?}\n{}\n--- expected ---\n{:?}\n{}",
      name, got, got, expected, expected
    );
  }
}

#[derive(Serialize)]
struct Person {
  name: &'static str,
  age: u8,
  is_student: bool,
  update: chrono::DateTime<FixedOffset>,
  friends: Vec<Person>,
}

#[test]
fn file_templates_showcase_every_capability() -> GenResult<()> {
  let rof = engine(false);
  let html = engine(true);

  eq(
    "comment.rof",
    &render(&rof, "comment.rof", rof_ctx!()),
    "12",
  );
  eq(
    "constants.rof",
    &render(&rof, "constants.rof", rof_ctx!()),
    "{%%}",
  );
  eq(
    "for_in.rof",
    &render(&rof, "for_in.rof", rof_ctx!()),
    "a,b,c,",
  );
  eq(
    "for_in_key.rof",
    &render(&rof, "for_in_key.rof", rof_ctx!()),
    "0:a,1:b,2:c,",
  );
  eq(
    "for_in_key_obj.rof",
    &render(&rof, "for_in_key_obj.rof", rof_ctx!()),
    "a:1,b:2,c:3,",
  );
  eq(
    "for_in_key_obj_index.rof",
    &render(&rof, "for_in_key_obj_index.rof", rof_ctx!()),
    "a:1:0,b:2:1,c:3:2,",
  );
  eq(
    "for_in_break.rof",
    &render(&rof, "for_in_break.rof", rof_ctx!()),
    "a,b,c,d,",
  );
  eq(
    "for_in_continue.rof",
    &render(&rof, "for_in_continue.rof", rof_ctx!()),
    "a,b,c,e,",
  );
  eq(
    "for_in_range.rof",
    &render(&rof, "for_in_range.rof", rof_ctx!()),
    "range1:1,3,\nrange2:1,2.5,4,\nrange3:1,2,3,4,\nrange4:5,4,3,2,",
  );
  eq(
    "include.rof",
    &render(&rof, "include.rof", rof_ctx!({ title: "title.rof" })),
    "from:title.rof,include:nav.rof",
  );
  eq(
    "array.rof",
    &render(&rof, "array.rof", rof_ctx!()),
    "chunk:12,34,5,",
  );

  let comment_if = render(&rof, "ifelse.rof", rof_ctx!());
  assert!(comment_if.contains("a=100"), "{:?}", comment_if);
  let raw = render(&rof, "raw.rof", rof_ctx!("test fine!"));
  assert!(!raw.contains("test fine!"));
  assert!(raw.contains("{%$%}"));
  assert!(raw.contains("very good!"));

  let string = render(&rof, "string.rof", rof_ctx!());
  assert!(string.contains("split:a,b,c,,."));
  assert!(string.contains("concat_all:13hello."));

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
  let ser = render(&rof, "serialize.rof", rof_ctx!(person));
  assert!(ser.contains("name:Jack"));
  assert!(ser.contains("Jack has 1 friends."));
  assert!(ser.contains("Jerry|25|false|0"));

  eq(
    "literals.rof",
    &render(&rof, "literals.rof", rof_ctx!({ title: "ROF", n: 2 })),
    "true false null undefined\n42 7 8 1000 125 inf\nc A q n=2\n2,3\n{\"a\":1, \"title\":\"ROF\", \"k\":9}\n",
  );
  eq(
    "operators.rof",
    &render(&rof, "operators.rof", rof_ctx!({ n: 3 })),
    "7|8|1|16|4|4|-1|1|7|4\nfalse|true|true|false|true|true|true|true\n0|5|x|5|7|true|3\nsmall|3|3|-4|0|0|true\n",
  );
  eq(
    "assign.rof",
    &render(&rof, "assign.rof", rof_ctx!()),
    "1|2|3|3|3|2|1|1\n1|2|9\nzb\n",
  );
  let empty_tags: Vec<String> = vec![];
  eq(
    "optional.rof",
    &render(
      &rof,
      "optional.rof",
      rof_ctx!({ user: { name: "Ada", email: null, tags: empty_tags } }),
    ),
    "n/a|Ada|none|no-tag\n",
  );
  eq(
    "strings.rof",
    &render(&rof, "strings.rof", rof_ctx!()),
    "\nlength:9\nincludes:true startsWith:true endsWith:true\nindexOf:4 indexMissing:-1\nslice:b|c|d\nsplit:a,b,c,d,e\nreplace:a-b|c|d|e replaceAll:a-b-c-d-e\nreplaceRe:a/b/c/d/e\nreplaceFn:aab\ntrim:z trimStart:z trimEnd:z\npadStart:...ab padEnd:ab...\nrepeat:abab\nunicode:2 codePoint:65\nmatch:123\nsplitRe:a-b-c\n",
  );
  eq(
    "arrays.rof",
    &render(&rof, "arrays.rof", rof_ctx!()),
    "\nlength:6 join:1-2-3-5-8-13 includes:true\nconcat:1,2,3,5,8,13,21\nchunk:1,2|3,5|8,13\nmap:1|3|5|8|12|18\nfilter:2|8\nreduce:32\nfind:5 findIndex:3 findMiss:undefined findIndexMiss:-1\nfindLast:13 findLastIndex:5\nevery:true some:true\nindexOf:0 lastIndexOf:6\ntoReversed:13,8,5,3,2,1 slice:2|3|5\nemptyEvery:true emptySome:false\n",
  );
  eq(
    "objects.rof",
    &render(&rof, "objects.rof", rof_ctx!()),
    "\nkeys:a|b values:1|2\nhasA:true hasZ:false\njsonObj:{\"a\":1, \"c\":null}\njsonArr:[1, null, \"a\\\"b\"]\nshorthand:{\"arr\":[9], \"b\":2}\nquoted:{\"a\":1, \"dyn\":2}\nfallback:1\n",
  );
  eq(
    "dates.rof",
    &render(&rof, "dates.rof", rof_ctx!()),
    "utc:2024-09-04 16:31:49\noffset:2024-09-05 00:31:49\nrfc:2024-09-05 22:52:01\nnowType:number\n",
  );
  eq(
    "regex.rof",
    &render(&rof, "regex.rof", rof_ctx!()),
    "test:true false\nmatch:a,a,undefined\nsplit:a-b-c\nreplace:aab\nreplaceAll:bb\nrange:1,2,3 4,3,2 1,3\n",
  );
  eq(
    "typeof_pipe.rof",
    &render(&rof, "typeof_pipe.rof", rof_ctx!()),
    "number string boolean array object date regexp range null undefined function undefined\npipe:2-4-6\narrow:2,4 2,3\n",
  );
  eq(
    "control.rof",
    &render(&rof, "control.rof", rof_ctx!()),
    "if:C\nstr:0a1b\nrange:13\nobj:0:b=2 1:a=1 \nskip:1,3,\nstop:1,\nnested:[12][3]\ntruthy:emptyArremptyObjnotZero\n",
  );
  eq(
    "includes.rof",
    &render(
      &rof,
      "includes.rof",
      rof_ctx!({ title: "T", which: "inc/card.rof" }),
    ),
    "share:from:T,include:nav.rof\ncapture:[X]\ndyn:[undefined]\niso:[undefined]\n",
  );
  eq(
    "escape.rof",
    &render(&html, "escape.rof", rof_ctx!({ x: "<em>ok</em>" })),
    "expr:&lt;em&gt;ok&lt;/em&gt;\nsafe:<em>ok</em>\nstatic:<em>ok</em>\n",
  );
  eq(
    "page.rof",
    &render(
      &html,
      "page.rof",
      rof_ctx!({
        title: "Hi<>",
        items: [
          { name: " Ada ", ok: true, tags: ["x", "y"] },
          { name: "skip", ok: false, tags: ["x"] }
        ],
        ts: 1725467509603i64,
        footer: "<i>f</i>"
      }),
    ),
    "from:Hi&lt;&gt;,include:nav.rof\n<h1>Hi&lt;&gt;</h1>\n<ul><li>0. Ada — x, y</li></ul>\n<p>no email</p>\n<p>2024-09</p>\n<footer><i>f</i></footer>\n",
  );
  Ok(())
}

#[test]
fn every_root_template_file_is_covered() {
  let mut found: Vec<String> = fs::read_dir(template_dir())
    .unwrap()
    .filter_map(|entry| {
      let path = entry.unwrap().path();
      if path.extension().and_then(|e| e.to_str()) == Some("rof") {
        Some(path.file_name().unwrap().to_string_lossy().into_owned())
      } else {
        None
      }
    })
    .collect();
  found.sort();
  let expected = [
    "array.rof",
    "arrays.rof",
    "assign.rof",
    "comment.rof",
    "constants.rof",
    "control.rof",
    "dates.rof",
    "escape.rof",
    "for_in.rof",
    "for_in_break.rof",
    "for_in_continue.rof",
    "for_in_key.rof",
    "for_in_key_obj.rof",
    "for_in_key_obj_index.rof",
    "for_in_range.rof",
    "ifelse.rof",
    "include.rof",
    "includes.rof",
    "literals.rof",
    "objects.rof",
    "operators.rof",
    "optional.rof",
    "page.rof",
    "raw.rof",
    "regex.rof",
    "serialize.rof",
    "string.rof",
    "strings.rof",
    "typeof_pipe.rof",
  ];
  assert_eq!(found, expected);
}
