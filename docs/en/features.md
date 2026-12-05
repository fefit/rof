# Feature checklist

What the crate **already supports**. Language details → [Syntax](syntax.md). Every method → [Functions](functions.md). Snippets with output → [Examples](examples.md).

## Engine and rendering

| Capability | Entry |
|---|---|
| Named string templates | `add_template` / `add_template_with` → `render` |
| File templates (compile on first use) | `RofOptions.template_dir` + `render("home.rof", …)` |
| Compile a file now | `add_file_template` / `add_file_template_with` |
| One-shot source | `render_code` / `render_code_with` |
| Reuse an existing `RofValue` (skip serde) | `render_value` / `render_code_value` |
| Custom delimiters | `left_delimiter` / `right_delimiter` |
| Per-template escape | `TemplateOptions` / `set_template_options` |
| Precompile a directory | `preload()` or `RofOptions.preload` |
| Drop file cache | `clear_file_cache()` |
| File watch (`dev` feature, on by default) | `watch(&WatchOptions::builder()…)` |
| Proc-macro discovery | `Rof::new` collects them; or `discover()` |

## Data

| Capability | Notes |
|---|---|
| `rof_ctx!(…)` | literals, arrays, objects, `Serialize` identifiers |
| `RofContext::from_ser` | any `Serialize` |
| `RofContext::from_str` | same expressions as templates; optional outer ctx |
| `$` | root object; missing fields are `undefined` |
| Assigned names | `{%name = …%}` inside the template, separate from `$` |
| `Clone` context | root `$` is a cheap `Rc` bump |
| Types | `undefined` `null` bool int float string array object date regexp range function |

## Syntax

| Capability | Example |
|---|---|
| Output | `{%$.title%}` |
| Comments | `{%* … *%}` |
| raw (unparsed) | `{%raw%}{% 1+2 %}{%/raw%}` |
| Assignment / property write | `{%n = 1%}` `{%obj.x = 2%}` `{%arr[0] = 3%}` |
| Increment / decrement | `{%n++%}` `{%++n%}` `{%n--%}` `{%--n%}` |
| if / elseif / else | `{%if(a)%}…{%elseif(b)%}…{%else%}…{%/if%}` (must close) |
| for-in, 1–3 bindings | `item` / `(value, key)` / `(value, key, index)` — tuples need inner `()` |
| break / continue | inside the loop |
| Iterate arrays, objects, strings, ranges | objects follow insertion order |
| include statement | `{%include("card", { title })%}` |
| Captured include | `{%html = include("card")%}` |
| Dynamic include name | `{%include(name)%}` (off unless `allow_dynamic_include`) |
| Include path sandbox | file includes stay under `template_dir` |
| Pass `$` to share parent data | `{%include("header", $)%}` |
| Circular include errors | cycle detection |
| Human error messages | `err.to_string()` is one line (`the variable 'x' is undefined`); `RofOptions.report_errors` prints a codespan snippet to stderr |

## Expressions (JS-like)

| Capability | Tokens |
|---|---|
| Numbers | `1_000` `0x2a` `0b11` `0o7` `1.25e2` `Infinity` |
| Strings | `"…"` `'…'` `` `hi ${x}` `` `\n` `\t` `\x63` `\u0041` `\u{1F600}` |
| Array / object literals | `[1, x]` `{ a: 1, [k]: v, x }` (shorthand) |
| Member / computed | `obj.a` `arr[0]` `obj['a']` |
| Optional chaining | `$.user?.email`, `$.items?.[0]`, `fn?.()` |
| Call | `fn(1, 2)` `str.trim()` |
| Arithmetic | `+ - * / % **` (unary `+` `-`) |
| Bitwise | `<< >> >>> & \| ^ ~` |
| Compare | `< <= > >= == != === !==` |
| Logic | `! && \|\|` |
| Nullish coalescing | `??` (skips only `null` / `undefined`) |
| Ternary | `cond ? a : b` |
| Arrow functions | `x => x + 1` `(a, b) => a + b` |
| Pipeline | `[1,2] \|> ((xs) => xs.join("-"))(%)` |
| Comma sequence | `(a = 1, a + 2)` |

`%}` closes a tag. `{% n % 3 %}` and `{%n%3%}` are both remainder; `{%n%}` just prints `n`.

## String methods

Property `length`, plus `includes` `startsWith` `endsWith` `trim` `trimStart` `trimEnd` `indexOf` `codePointAt` `split` `slice` `padStart` `padEnd` `repeat` `replace` `replaceAll` `match`.

Length is Unicode scalars. `split` / `replace` / `replaceAll` / `match` accept regex; regex replace may take a function as the replacement.

## Array methods

`length`, `slice` `concat` `join` `includes` `indexOf` `lastIndexOf` `map` `filter` `reduce` `some` `every` `find` `findLast` `findIndex` `findLastIndex` `toReversed` `chunk`.

Callbacks receive `(item, index, array)`. `find` returns `undefined` when missing; `*Index` returns `-1`.

## Object / date / regex / range

| Type | Capabilities |
|---|---|
| object | `hasOwnProperty(key)`; `object_keys` / `object_values` / `object_parse` |
| date | `date()` now; timestamp + `"local"` / `"utc"` / `"+0800"`; RFC2822 / RFC3339 strings; `.format(chrono)` `.now()` |
| regexp | `re(pattern).test(str)`; string `.match` / `.split` / `.replace` |
| range | `range(start, end[, step])` is `for-in`-able; `.toArray()` |

## Globals

`typeof` `re` `date` `range` `object_keys` `object_values` `object_parse` `json_stringify` `default` `safe` `include`.

`typeof` results: `string` `number` `boolean` `array` `object` `date` `regexp` `range` `function` `null` `undefined`.

## Escaping

- Static text is never escaped.
- `{% expr %}` follows that template’s `AutoEscape` (default `None`).
- `AutoEscape::Html` escapes `< > & " '`.
- `{%safe(x)%}` skips escaping. A captured HTML include is marked safe so the parent does not escape twice.

## Extension and concurrency

- Per-engine `register_fn` / `register_method` (same name shadows builtins).
- `#[rof::function]` / `#[rof::method(string\|array\|object\|date)]` / `#[derive(RofType)]`.
- `FuncType`: `Global` `StringProto` `ArrayProto` `ObjectProto` `DateProto`.
- Cloning then registering is copy-on-write.
- `Arc<Rof>` is shareable; see [Web and concurrency](integrations.md).

## Quality gates

- Line coverage ≥ 90%: [Coverage](coverage.md), CI [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)
- Precompiled render comparison: [Benchmarks](benchmarks.md), [`benches/compare.rs`](../../benches/compare.rs), realistic pages in [`benches/realistic.rs`](../../benches/realistic.rs)

See also: [Goals](goals.md) · [Syntax](syntax.md) · [Examples](examples.md)
