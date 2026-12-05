# Examples

Capability-by-capability cases: template (or Rust) on the left, output on the right. Rules: [Syntax](syntax.md). Signatures: [Functions](functions.md).

Runnable programs in this repo:

```bash
cargo run --example basic        # named templates, HTML escape, include, custom fn
cargo run --example main         # render examples/template/*.rof
cargo run --example axum         # http://127.0.0.1:3000  (/, /shop, /article)
cargo run --example actix
cargo run --example concurrent   # Arc<Rof> across threads
cargo test --test templates      # lock output of those file templates
```

[`examples/template/`](../../examples/template/) is the file-template suite. Output is locked by [`tests/templates.rs`](../../tests/templates.rs).

| File | Capability |
|---|---|
| `literals.rof` | literals, bases, template strings, `json_stringify` |
| `operators.rof` | arithmetic / bitwise / compare / `??` `\|\|` ternary / comma |
| `assign.rof` | assignment, `++` `--`, property and index writes |
| `optional.rof` | optional chaining and `??` |
| `control.rof` | if/elseif/else, for-in (array/object/string/range), break/continue, nesting |
| `strings.rof` / `arrays.rof` / `objects.rof` | every builtin method |
| `dates.rof` / `regex.rof` | `date` `re` `range` |
| `typeof_pipe.rof` | `typeof`, pipe, arrow functions |
| `includes.rof` | pass `$`, capture, dynamic name, isolation |
| `escape.rof` / `page.rof` | HTML escape, `safe`, a full page |
| `comment.rof` `raw.rof` `constants.rof` `serialize.rof` | comments, raw, delimiter constants, serde structs |

Snippets below are equivalent to:

```rust
let rof = Rof::new(Default::default());
let mut buf = Vec::new();
rof.render_code(TEMPLATE, rof_ctx!(DATA), &mut buf)?;
```

---

## 1. Three render entry points

```rust
let mut rof = Rof::new(Default::default());
rof.add_template("hello", "Hi {%$.name%}")?;
rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
rof.render_code("Hi {%$.name%}", rof_ctx!({ name: "Ada" }), &mut buf)?;
// files: RofOptions { template_dir: "views".into(), .. }
// rof.render("hello.rof", ctx, &mut buf)?;
```

Output: `Hi Ada`

Reuse an already-built tree:

```rust
let ctx = rof_ctx!({ name: "Ada" });
let data = ctx.data().clone();
rof.render_value("hello", data, &mut buf)?;
```

---

## 2. Literals and `$`

Data: `rof_ctx!({ title: "ROF", n: 2 })`

```
{%true%} {%false%} {%null%} {%undefined%}
{%0x2a%} {%0b111%} {%0o10%} {%1_000%}
{%"A\nB"%} {%`n=${$.n}`%}
{%[$.n, 3]%}
{%json_stringify({ a: 1, title: $.title, k: 9 })%}
```

Output (whitespace follows the template):

```
true false null undefined
42 7 8 1000
A
B n=2
2,3
{"a":1, "title":"ROF", "k":9}
```

Printing an object yields `[object Object]` (same as JS). Use `json_stringify` when you need structure.

---

## 3. Arithmetic, compare, logic, bits

```
{%1 + 2 * 3%} | {%2 ** 3%} | {% 10 % 3 %} | {%8 >> 1%} | {%~0%}
{%1 === "1"%} | {%1 == "1"%} | {%0 ?? 5%} | {%null ?? 5%}
{%"" || "x"%} | {%0 || 5%} | {%default(null, undefined, 7)%}
```

Output:

```
7 | 8 | 1 | 4 | -1
false | true | 0 | 5
x | 5 | 7
```

`??` skips only `null` / `undefined`; `||` skips every falsy value. `default()` is the multi-arg cousin of `??`.

---

## 4. Assignment, increment, optional chaining

```
{%n = 1%}{%n++%}|{%n%}|{%++n%}|{%n%}
{%obj = {x: 1}%}{%obj.x++%}|{%obj.x%}
{%$.gone?.email ?? "n/a"%}|{%$.user?.name ?? "-"%}
```

Data: `rof_ctx!({ user: { name: "Ada" } })`

Output: `1|2|3|3|1|2|n/a|Ada`

A bare identifier like `gone` is an undefined-variable error. Optional chaining belongs on `$`: `$.gone?.…`.

Ternary: `{%$.n > 10 ? "large" : "small"%}`

---

## 5. if / elseif / else

Data: `{ n: 100 }`

```
{%if($.n > 10)%}large{%elseif($.n > 0)%}small{%else%}empty{%/if%}
```

Output: `large`

A path is a valid condition: `{%if($.user)%}…{%/if%}`. Empty objects/arrays are truthy; `0` / `""` / `null` / `undefined` are falsy.

---

## 6. for-in: arrays, objects, strings, ranges

```
{%for(item in [1, 8, 3])%}{%if(item === 8)%}{%continue%}{%/if%}{%item%},{%/for%}
{%for((v, k, i) in {b: 2, a: 1})%}{%i%}:{%k%}={%v%} {%/for%}
{%for((ch, idx) in "ab")%}{%idx%}{%ch%}{%/for%}
{%for(n in range(1, 5, 2))%}{%n%}{%/for%}
```

Output:

```
1,3,
0:b=2 1:a=1
0a1b
13
```

Object key order is insertion order (`b` before `a`, as written). `range(1,5)` excludes 5. `{%break%}` leaves the loop immediately. Multi-binding form is `{%for((v, k) in $)%}`, not `{%for(v, k in $)%}`.

---

## 7. include: isolation, `$`, capture, dynamic names

```rust
let mut rof = Rof::new(Default::default());
rof.add_template("card", "<b>{%$.title%}</b>")?;
rof.add_template("header", "H:{%$.title%}")?;
rof.add_template(
  "page",
  r#"{%include("header", $)%}|{%c = include("card", { title: "X" })%}{%c%}"#,
)?;
rof.render("page", rof_ctx!({ title: "T" }), &mut buf)?;
```

Output: `H:T|<b>X</b>`

- `include("header", $)`: child sees the parent root (`title=T`).
- `include("card", { title: "X" })`: child sees only the passed object.
- Assignment captures a string for the parent to print.
- File includes cannot leave `template_dir`. `{%include($.which)%}` needs `RofOptions { allow_dynamic_include: true, .. }`.

A cyclic `include("a")` → `include("a")` errors.

---

## 8. String methods

```
{%s = "a|b|c|d|e"%}
{%s.length%}
{%s.includes("b|c")%} {%s.startsWith("a")%} {%s.endsWith("e")%}
{%s.indexOf("c")%} {%s.slice(2, -2)%}
{%s.split("|").join(",")%}
{%s.replace("|", "-")%} {%s.replaceAll("|", "-")%}
{%s.replaceAll(re("\\|"), "/")%}
{%"  z  ".trim()%} {%"ab".padStart(5, ".")%} {%"ab".repeat(2)%}
{%"你好".length%} {%"A".codePointAt(0)%}
{%"abc123".match(re("c(\\d+)"))[1]%}
```

Highlights: `length` is 9; `slice(2, -2)` → `b|c|d`; `replace` changes the first `|` only → `a-b|c|d|e`; `replaceAll` → `a-b-c-d-e`; `padStart` → `...ab`; `"你好".length` → `2`; capture group `123`.

---

## 9. Array methods

```
{%a = [1, 2, 3, 5, 8, 13]%}
{%a.length%} {%a.join("-")%} {%a.includes(8)%}
{%a.concat([21]).join(",")%}
{%a.chunk(2).map(xs => xs.join(",")).join("|")%}
{%a.map((x, i) => x + i).join("|")%}
{%a.filter(x => x % 2 === 0).join("|")%}
{%a.reduce((s, x) => s + x, 0)%}
{%a.find(x => x > 4)%} {%a.findIndex(x => x > 4)%}
{%a.findLast(x => x > 4)%} {%a.every(x => x > 0)%} {%a.some(x => x > 10)%}
{%a.toReversed().join(",")%} {%a.slice(1, 4).join("|")%}
```

Highlights:

```
6  1-2-3-5-8-13  true
1,2,3,5,8,13,21
1,2|3,5|8,13
1|3|5|8|12|18
2|8
32
5  3
13  true  true
13,8,5,3,2,1  2|3|5
```

Failed `find` → `undefined`; failed `findIndex` → `-1`.

---

## 10. Objects and JSON

```
{%o = object_parse("{a:1, b:2}")%}
{%object_keys(o).join("|")%} {%object_values(o).join("|")%}
{%o.hasOwnProperty("a")%} {%o.hasOwnProperty("z")%}
{%json_stringify({ a: 1, b: undefined, c: null })%}
{%json_stringify([1, undefined, "a\"b"])%}
```

Output:

```
a|b  1|2
true false
{"a":1, "c":null}
[1, null, "a\"b"]
```

`object_parse(str, fallback)` parses a ROF data literal (not JSON, not `1+1`). It returns fallback when parsing fails.

---

## 11. Dates, regex, range

```
{%date(1725467509603, "utc").format("%Y-%m-%d %H:%M:%S")%}
{%date("Thu, 05 Sep 2024 22:52:01 +0800").format("%Y-%m-%d %H:%M:%S")%}
{%re("a+").test("aaa")%} {%re("a+").test("bbb")%}
{%range(1, 4).toArray().join(",")%}
{%range(4, 1, -1).toArray().join(",")%}
```

Output:

```
2024-09-04 16:31:49
2024-09-05 22:52:01
true false
1,2,3
4,3,2
```

`date()` with no args is local now. Zone args: `"local"` / `"utc"` / `"+0800"`.

---

## 12. typeof and pipeline

```
{%typeof(1)%} {%typeof("a")%} {%typeof([1])%} {%typeof({a:1})%}
{%typeof(date())%} {%typeof(re("x"))%} {%typeof(range(1,2))%}
{%typeof(null)%} {%typeof(undefined)%} {%typeof(x => x)%}
{%[1, 2, 3] |> ((xs) => xs.map(n => n * 2).join("-"))(%)%}
```

Output: `number string array object date regexp range null undefined function` and `2-4-6`.

---

## 13. HTML escape and `safe`

```rust
let mut rof = Rof::html();
rof.add_template("t", "{%$.x%}|{%safe($.x)%}")?;
rof.render("t", rof_ctx!({ x: "<em>ok</em>" }), &mut buf)?;
```

Output: `&lt;em&gt;ok&lt;/em&gt;|<em>ok</em>`

Static HTML is never escaped. Mail / CSV: `add_template_with(..., TemplateOptions::new().auto_escape(AutoEscape::None))`.

Captured include: if the child rendered with HTML escape, the captured string is marked safe so the parent does not escape twice.

---

## 14. Custom functions and methods

```rust
use rof::{func::FuncType, value::RofValue, Rof};

let mut rof = Rof::new(Default::default());
rof.register_fn("upper", |args, _| {
  Ok(RofValue::from(
    args.first().map(|v| v.to_string().to_uppercase()).unwrap_or_default(),
  ))
});
rof.register_method(FuncType::StringProto, "shout", |this, _, _| {
  Ok(RofValue::from(format!("{}!", this.as_str().unwrap_or_default())))
});
```

```
{%upper("ada")%} {%"ok".shout()%}
```

Output: `ADA ok!`

Proc macros (picked up by `Rof::new`):

```rust
#[rof::function]
fn concat_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::method(array, name = "sum")]
fn sum(this: Vec<i64>) -> i64 {
  this.iter().sum()
}
```

A custom name shadows the builtin. Details: [Custom](custom.md).

---

## 15. Custom delimiters, raw, comments

```rust
let rof = Rof::new(RofOptions {
  left_delimiter: "{{".into(),
  right_delimiter: "}}".into(),
  ..Default::default()
});
rof.render_code("{{$.n}} {{/* skip */}} {{{{raw}}}}{{ 1 }}{{{{/raw}}}}", ctx, &mut buf)?;
```

With the default delimiters:

```
{%* dropped *%}{%raw%}{% 1+2 %}{%/raw%}
```

Output: `{% 1+2 %}`

---

## 16. Files, preload, watch

```rust
let mut rof = Rof::new(RofOptions {
  template_dir: PathBuf::from("views"),
  preload: false,
  ..Default::default()
});
rof.preload()?; // optional: compile at boot
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").build())?;
let rof = Arc::new(rof);
rof.render("home.rof", rof_ctx!({ title: "Hi" }), &mut buf)?;
```

Relative paths resolve against `template_dir`. After a file change, the next `render` of that path recompiles.

---

## 17. Threads / Web

```rust
let mut rof = Rof::new(Default::default());
rof.add_template("hello", "hi {%$.name%}")?;
let rof = Arc::new(rof);
let handle = thread::spawn({
  let rof = Arc::clone(&rof);
  move || {
    let mut buf = Vec::new();
    rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf).unwrap();
    buf
  }
});
```

Axum / Actix store `Arc<Rof>` in State — **not** `RofContext`. The examples serve a small storefront (`/`, `/shop`, `/shop/{sku}`, `/article`) from [`examples/site/`](../../examples/site/). Full handlers: [Integrations](integrations.md).

---

## 18. A typical page (capabilities together)

```
<!doctype html>
{%include("header", $)%}
<h1>{%$.title%}</h1>
<ul>
{%for((item, _, i) in $.items)%}
  {%if(item.ok)%}
    <li>{%i%}. {%item.name.trim()%} — {%item.tags.join(", ")%}</li>
  {%/if%}
{%/for%}
</ul>
<p>{%$.gone?.email ?? "no email"%}</p>
<p>{%date($.ts, "utc").format("%Y-%m")%}</p>
<footer>{%safe($.footer)%}</footer>
```

Data: `{ title, items: [{ name, ok, tags }], ts, footer }`. With `AutoEscape::Html`, `item.name` is escaped and `footer` is raw because of `safe`.

See also: [Features](features.md) · [Syntax](syntax.md) · [Functions](functions.md) · [Data](data.md) · [Custom](custom.md) · [Web](integrations.md) · [Coverage](coverage.md) · [Benchmarks](benchmarks.md) (`article` / `listing` / `page` / `filters` / `include` groups)
