# ROF

[![CI](https://github.com/fefit/rof/actions/workflows/ci.yml/badge.svg)](https://github.com/fefit/rof/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [Docs (EN)](docs/en/README.md) · [文档（中文）](docs/zh/README.md)

ROF is a template engine for Rust that utilizes syntax and data types akin to JavaScript, and incorporates a variety of methods for different data types, offering robust capabilities for template processing.

## Goals

**Easily**: The expression syntax closely follows JavaScript language(note:statements blocks are not supported), making it simple and quick to write, especially user-friendly for frontend developers.

**Powerful**: Support `array`, `object`, and their corresponding common methods, includes built-in `date` and `regular expression` types, meeting most template development requirements.

## Examples

```bash
cargo run --example basic
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

Guides: [docs/en](docs/en/README.md) (feature tour, syntax, data, functions, Axum/Actix, contributing). Coverage gate: `cargo llvm-cov --all-features --fail-under-lines 90`.

## Getting started

First, add `rof` crate to your project using `cargo`

```bash
cargo add rof
```

or just add the rof dependency to your `cargo.toml`

#### cargo.toml

```toml
[dependencies]
rof = "0.1.0"
```

Next, you can use ROF to render **a template file**, **a named string template**, or **plain string**.

### 1. Template file example

#### views/sample.rof

```html
<div>title:{%$.title%}</div>
<div>content:{%$.content%}</div>
```

#### code in project

```rust
use rof::{AutoEscape, Rof, rof_ctx, RofOptions};
use rof::context::RofContext;
use std::path::PathBuf;

#[derive(Serialize)]
pub struct Data{
  pub title: String,
  pub content: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  // render template file
  let rof = Rof::new(RofOptions{
    left_delimiter: "{%", // default
    right_delimiter: "%}", // default
    template_dir: PathBuf::from("views"),
    auto_escape: AutoEscape::None, // default; use AutoEscape::Html for HTML templates
    preload: false, // default; do not walk the work dir
    ..Default::default()
  });
  let mut buf = vec![];
  let data = Data{
    title: String::from("A sample template of ROF"),
    content: String::from("ROF's expression use syntax similar to the JS"),
  };
  rof.render("sample.rof", rof_ctx!(data), &mut buf)?;
}
```

### 2. A named string code template example

```rust
// ...
rof.add_template("sample.code", r##"
  <div>title:{%$.title%}</div>
  <div>content:{%$.content%}</div>
"##).render("sample.code", rof_ctx!(data), &mut buf)?;
```

### 3. plain string

```rust
// ...
rof.render_code(r##"
  <div>title:{%$.title%}</div>
  <div>content:{%$.content%}</div>
"##, rof_ctx!(data), &mut buf)?;
```

## Overview

### Syntax

1. **if-elseif-else**

   ```js
   {%a = 100%}
   {%if($.a > 1 && $.a < 100)%}
    1 < {%a%} < 100
   {%elseif($.a >= 100)%}
    {%a%} >= 100
   {%else%}
     {%a%} <= 1
   {%/if%}
   ```

2. **for-in**

   Supports loop control keywords like `break` and `continue`, as well as iteration over 1, 2, or 3 different parameter formats.

   ```js
   {%name = "rof"%}
   {%arr = [1, 0x1f, 'test', true, `${name} template`]%}
   {%for(item in arr)%}
      item={%item%}
      {%if(item === 'test')%}
          {%continue%}
      {%/if%}
      {%if(item === true)%}
          {%break%}
      {%/if%}
   {%/for%}
   // output: item=1 item=31
   {%obj = {a: 1, b: 2}%}
   {%for((item, key) in obj)%}
      {%key%}:{%item%}
   {%/for%}
   // output: a:1 b:2
   {%for((item, key, index) in obj)%}
      {%index%}-{%key%}:{%item%}
   {%/for%}
   // ouput: 0-a:1 1-b:2
   {%for(num in range(1, 100, 2))%}
      {%num%}
   {%/for%}
   // output: odd numbers in 1 to 100
   ```

3. **include**

   The included template has its own separate data scope. By using the second parameter of the `include` function, you can set the data for the included template. If you want to directly pass data from the parent template to the included sub-template, you can set the second parameter as the global data object `$`.

   ```js
   {%include("static.rof")%}
   {%include("static" + ".rof")%}
   {%include("var.rof", {
     title: "hello",
     desc: "rof"
   })%}
   {%include("var.rof", $)%}
   ```

4. **assignment**

   ```js
   {%bool = true%}
   {%int = 1_2_300e10%}
   {%binaryInt = 0b100%}
   {%octalInt = 0o755%}
   {%hexInt = 0x1ffff%}
   {%float = 1.25%}
   {%str = "abc\t\n\u{00af}\xaf"%}
   {%tmplStr = `abc${1+2}:${str}`%}
   {%arr = [1, 2, 3, hexInt]%}
   {%obj = { "abc": 1, arr, [str]: "dynamic key" }%}
   {%obj.more = "set more data"%}
   {%curDate = date().format("Y-m-d HH:MM:SS")%}
   {%regex = re("^[a-z]{3,5}$").test("abcd")%}
   ```

5. **raw**

   Any code within a raw block will be treated as plain text, and its content will not undergo parsing for ROF syntax.

   ```js
   {%raw%} {%1+2%} Any code within a raw block will not be parsed by the ROF template syntax. {%/raw%}
   ```

6. **comment**

   ```js
   {%*
     this is a comment
   *%}
   ```

7. **output**

   ```js
   {% $ %}    // root data
   {% $.a %}  // field 'a' of root data object
   {% $.a.replaceAll(re("\n"), "")%} // remove all \n in the string `$.a`
   ```

### Template data

`ROF` templates use the `RofContext` object as the data for the template, there are three ways to generate an `RofContext`:

1. **`RofContext::from_ser(&data)`**, the `data` parameter is an instance of a type that implements the serde `Serialize `trait.

2. **`RofContext::from_str(code, Option<&mut RofContext>)`** the `code` parameter can be an expression and the second parameter is an optional `RofContext` data that can be used as variables within the `code` expression.

3. **`rof_ctx!`** macro, can accept various types of data such as `number`, `string`, `boolean`, `array`, `object`, and variable identifiers that implement the `Serialize` trait.

In fact, the `rof_ctx!` macro can directly replace the `RofContext::from_ser` method and in most cases it can also replace the `RofContext::from_str` method. Therefore, Therefore, it is recommended to use the `rof_ctx!` macro directly to define the root object data for template file or template code.

`RofContext` is `Clone` (root `$` is a cheap `Rc` bump). To skip serde on later renders, keep the value and call `render_value` / `render_code_value`:

```rust
let ctx = rof_ctx!(person);
let data = ctx.data().clone();
rof.render("sample.rof", ctx.clone(), &mut buf)?;
rof.render_value("sample.rof", data, &mut buf)?;
```

As shown in the example code earlier, in the template, you can use the `$` symbol to access the root object of the `RofContext` data injected into the template.

```rust
use rof::{Rof, rof_ctx};
use rof::context::RofContext;

#[derive(Serialize)]
pub struct Person{
  pub name: String,
  pub age: u8,
  pub intro: String
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  // from Serialize type data
  let code = r##"
    <p>name:{%$.name%}</p>
    <p> age:{%$.age%}</p>
    <p>intro:{%$.intro%}</p>
  "##;
  let person = Person{ name: String::from("jack"), age: 28, intro: String::from("jack is a good guy.") };
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  // from_ser()
  let ctx = RofContext::from_ser(&person)?;
  // from_str()
  let ctx = RofContext::from_str(r##"{
    name: "jack",
    age: 28,
    intro: "jack is a good guy."
  }"##, None);
  // macro rof_ctx
  let ctx = rof_ctx!(person);
  let ctx = rof_ctx!({
    name: "jack",
    age: 28,
    intro: "jack is a good guy."
  });
  rof.render_code(code, ctx, &mut buf)?;
}
```

### Built-in functions

- `string` data type:

  Note that in ROF, the character count of a `string` is calculated using `.chars().count()`, where all characters have a length of 1 regardless of the code point size. This differs from the way it is calculated in JavaScript. This rule applies to all properties or methods related to character count, such as `length`, `slice()`, `indexOf()`, `repeat()`, and so on.

  - **`length`** number
  - **`includes(substr)`** boolean
  - **`startsWith(str)`** boolean
  - **`endsWith(str)`** boolean
  - **`trim()`** string
  - **`trimStart()`** string
  - **`trimEnd()`** string
  - **`indexOf(substr)`** number
  - **`split(sep)`** array&lt;string&gt;
  - **`slice(start, end)`** string
  - **`padStart(count, fill = " ")`** string
  - **`padEnd(count, fill = " ")`** string
  - **`repeat(count, fill = " ")`** string
  - **`replace(str|regex, rep)`** string
  - **`replaceAll(str|regex, rep)`** string
  - **`match(regex)`** array|null

- `array` data type:

  - **`length`** number
  - **`slice(start, end)`** array
  - **`concat(arr|item, ...)`** array
  - **`map((item,index) => expr)`** array
  - **`filter((item,index) => expr)`** array
  - **`reduce((acc,item,index) => expr, initValue)`** depends on expr
  - **`some((item,index) => expr)`** boolean
  - **`every((item,index) => expr)`** boolean
  - **`indexOf(item)`** number
  - **`lastIndexOf(item)`** number
  - **`find((item,index) => expr)`** item
  - **`findLast((item,index) => expr)`** item
  - **`findIndex((item,index) => expr)`** number
  - **`findLastIndex((item,index) => expr)`** number
  - **`join(sep)`** string
  - **`toReversed()`** array
  - **`chunk(count)`** array&lt;array&gt;

- `object` data type:

  - **`hasOwnProperty(key)`** boolean

- `date` data type:

  - **`format(formatStr)`** string
  - **`now()`** number(timestamp)

- `regex` data type:

  - **`test(str)`** boolean

- `range` data type:

  - **`toArray()`** array

- glboal functions

  - **`re(context)`** Regex
  - **`date([timestamp|date string][, "local"|"utc"|"+0800"])`** Date
  - **`object_parse(str)`**
  - **`json_stringify(data)`** string
  - **`object_keys(obj)`** array
  - **`object_values(obj)`** array
  - **`typeof(any)`** string
  - **`range(start,end[,step])`** Range
  - **`default(a, b, ...)`** first non-nullish argument
  - **`safe(value)`** mark output as trusted (skip HTML auto-escape)

### Auto escape and template cache

Output expressions `{% expr %}` can be HTML-escaped. Static template text is never escaped. Default is off, because not every template is HTML.

```rust
use rof::{AutoEscape, Rof, RofOptions, TemplateOptions, rof_ctx};

// Engine default for every template that does not override it
let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});

// One named template stays raw (e.g. JSON, mail body, CSV)
rof.add_template_with(
  "mail.txt",
  "Hello {%$.name%}",
  TemplateOptions::new().auto_escape(AutoEscape::None),
)?;

// File templates are compiled into the engine cache on first render.
// Trusted HTML: {%safe($.html)%}
```

Call `watch` on `&mut self` before sharing the engine. File changes mark matching paths stale so the next render recompiles from disk (other cached files stay). `clear_file_cache()` drops all cached files. `preload()` (or `RofOptions.preload = true`) compiles every file under `template_dir` up front; leave it off when the directory is the working dir.

### Examples

```bash
cargo run --example basic
cargo run --example axum    # http://127.0.0.1:3000
cargo run --example actix
```

Share one `Arc<Rof>` in Axum / Actix / any tower service. Each request keeps its own `RofContext`. See [docs/en/integrations.md](docs/en/integrations.md).

### Tests, coverage, and benchmarks

```bash
cargo test --all-features
cargo llvm-cov --all-features --fail-under-lines 90
cargo bench --bench compare
```

`benches/compare.rs` measures **precompiled render** (and a separate compile pass) against MiniJinja, Tera, Handlebars, Upon, and Askama. Askama generates Rust at compile time and is a lower-bound reference, not a same-class runtime engine. ROF/Tera bind data in Criterion setup so the timed region is render. Criterion writes HTML reports under `target/criterion/`.

### Register custom global functions or object methods

Compiled templates and function tables are frozen `Send + Sync` snapshots. Configure with `&mut self` (`register_*`, `add_template`), then share `Arc<Rof>` across threads. Each render uses its own `RofContext` / `RofValue` data (`!Send`), so the hot path does not take a lock.

Custom functions belong to a `Rof` instance (and its clones). They are looked up before built-in functions of the same name, so you can extend or override engine APIs without touching process-wide state.

Low-cost process macros (`#[rof::function]`, `#[rof::method]`) are collected by `Rof::new()` / `discover()`. Closures that capture environment still use `register_fn` / `register_method`.

```rust
use rof::{Rof, RofOptions, rof_ctx};
use rof::context::RofContext;
use rof::error::RuntimeError;
use rof::func::FuncType;
use rof::value::RofValue;

let mut rof = Rof::new(RofOptions::default());

// global function: {%concat_all(1, 3, "hello")%}
rof.register_fn("concat_all", |args, ctx| {
  if args.is_empty() {
    return Err(
      RuntimeError::InvalidArgument(
        *ctx.get_position(),
        String::from("'concat_all' needs at least one parameter"),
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

// prototype method: {%"rof".reverse()%}
rof.register_method(FuncType::StringProto, "reverse", |this, _args, _ctx| {
  let reversed = this
    .as_str()
    .map(|s| s.chars().rev().collect::<String>())
    .unwrap_or_default();
  Ok(RofValue::from(reversed))
});

// process-macro registration (discovered by Rof::new / discover)
#[rof::function]
fn concat_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::method(string)]
fn reverse(this: String) -> String {
  this.chars().rev().collect()
}
```

```js
{%concat_all(1, 3, "hello")%} // output: 13hello
{%"rof".reverse()%}          // output: for
```
