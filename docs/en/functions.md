# Built-in functions

String length uses Unicode scalars (`.chars().count()`), not JavaScript UTF-16. Full scenarios with output: [Examples](examples.md).

## string

| Member | Result | Example |
|---|---|---|
| `length` | number | `"你好".length` → `2` |
| `includes(substr)` | boolean | `"abc".includes("b")` |
| `startsWith(str)` | boolean | `"abc".startsWith("ab")` |
| `endsWith(str)` | boolean | `"abc".endsWith("bc")` |
| `trim()` / `trimStart()` / `trimEnd()` | string | `" a ".trim()` → `"a"` |
| `indexOf(substr)` | number | `-1` if missing; character index |
| `codePointAt(i)` | number / `undefined` | `"A".codePointAt(0)` → `65` |
| `split(sep\|regex)` | array | `"a\|b".split("\|")`; `split("")` splits by character |
| `slice(start, end?)` | string | negative indexes count from the end |
| `padStart(n, fill?)` / `padEnd(n, fill?)` | string | fill defaults to space; empty fill leaves the string unchanged |
| `repeat(n)` | string | `"ab".repeat(2)` → `"abab"`; oversize results error |
| `replace(from, to)` | string | strings replace once; regex `to` may be a function |
| `replaceAll(from, to)` | string | replace every match |
| `match(regex)` | array / `null` | capture groups at `[1]`… |

A regex replacement callback is JS-like: `(match, …groups, offset, origin) => string`.

## array

Callbacks always receive `(item, index, array)`.

| Member | Result | Example |
|---|---|---|
| `length` | number | `[1,2].length` → `2` |
| `slice(start, end?)` | array | does not mutate; no-args returns self |
| `concat(…)` | array | array arguments are flattened one level |
| `join(sep?)` | string | default `","`; empty array → `""` |
| `includes(item)` | boolean | strict equality |
| `indexOf` / `lastIndexOf` | number | `-1` if missing |
| `map(fn)` | array | `[1,2].map(x => x*2)` |
| `filter(fn)` | array | keeps truthy callback results |
| `reduce(fn, init?)` | any | without `init`, the seed is the first item (empty array is an error) |
| `some(fn)` / `every(fn)` | boolean | empty: `some`→false, `every`→true |
| `find` / `findLast` | item / `undefined` | |
| `findIndex` / `findLastIndex` | number | `-1` if missing |
| `toReversed()` | array | does not mutate |
| `chunk(n)` | array&lt;array&gt; | `n` must be a positive integer; `[1,2,3,4].chunk(2)` → `[[1,2],[3,4]]` |

## object

| Member | Result |
|---|---|
| `hasOwnProperty(key)` | own key (strings / numbers / booleans stringify first) |

Walk objects with `for-in` or `object_keys` / `object_values` (key order = insertion order).

## date

| Member | Result |
|---|---|
| `format(fmt)` | chrono `strftime` text, e.g. `"%Y-%m-%d %H:%M:%S"` |
| `now()` | unix milliseconds |

Construction: global `date` below.

## regexp / range

| Member | Result |
|---|---|
| `re(pattern).test(str)` | boolean |
| `range(a, b[, step]).toArray()` | array; `for-in` can iterate a range directly |

`range` excludes the end. `step` may be negative: `range(4, 1, -1)` → 4,3,2. A zero / NaN / infinite step is an error. A step that points away from `end` yields an empty sequence (`range(5, 1)` → `[]`). No arguments yields an empty range; a single argument is an error. Printing a range yields `[object Range]`. A span of more than 1_000_000 items is an error.

## Globals

| Function | Notes |
|---|---|
| `typeof(x)` | see the type table in [Data](data.md); no args → `"undefined"` |
| `re(pattern)` | regex (`regex` crate syntax); patterns longer than 64KiB are rejected |
| `date()` | local now |
| `date(ms)` | timestamp in local zone (milliseconds) |
| `date(ms, "utc")` | UTC |
| `date(ms, "+0800")` | fixed offset |
| `date(ms, "local")` | same as one argument |
| `date(rfc2822\|rfc3339)` | parse a string |
| `date(str, chronoFmt)` | parse with a format |
| `object_parse(str[, fallback])` | parse a **ROF data literal** (object / array / primitive), not `JSON.parse` and not a full expression; fallback or error |
| `json_stringify(value)` | JSON text; drops `undefined` object keys; array holes become `null`; circular structures and nesting deeper than 32 error |
| `object_keys(obj)` / `object_values(obj)` | arrays; non-objects error |
| `range(start, end[, step])` | iterable |
| `default(a, b, …)` | first argument that is not `null` / `undefined` |
| `safe(value)` | skip HTML escape on output (trust boundary) |
| `include(name[, data])` | statement or expression; assignment captures; dynamic names need `allow_dynamic_include`; nesting cap 64 |

## Control structures (also builtin names)

`if` / `elseif` / `else` / `for` are tags, not free functions. `include` is both a tag and an expression.

See also: [Examples](examples.md) §§8–12 · [Syntax](syntax.md) · [Features](features.md) · [Benchmarks](benchmarks.md) (`filters` group: methods vs Jinja filters)
