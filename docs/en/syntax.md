# Syntax reference

The tag language (delimiters, control flow, include) and the expression language inside those tags. Checklist: [Features](features.md). Worked snippets: [Examples](examples.md).

## Delimiters

Defaults are `{%` … `%}`. Change them with `RofOptions.left_delimiter` / `right_delimiter`.

```
Hello {%$.name%}
```

`%}` **always** closes the current tag (the two-character pair). Remainder `%` is fine inside the tag, including `{%n%3%}`:

```
{% n % 3 %}     // 1
{% (n%3) %}     // 1
{%n%3%}         // 1  (content is n%3, closer is the final %})
```

A bare `{%n%}` outputs `n`; it is not remainder.

## Output, assignment, comments, raw

```
{%$.user.email%}
{%count = 1%}
{%user.role = "admin"%}
{%list[0] = "x"%}
{%* comment; may contain {% %} *%}
{%raw%}this {% 1+2 %} is literal{%/raw%}
```

There is no `+=`. Write `{%n = n + 1%}` or `{%n++%}`. Optional-chaining on the left-hand side of assignment (`{%a.c?.d = 1%}`) is rejected. Array writes at `length` append; a hole (`{%a[9]=1%}` on a two-item array) is an error rather than a sparse grow. Indices must be non-negative integers (bools coerce: `true` → 1).

## Literals

```
{%true%} {%false%} {%null%} {%undefined%}
{%1_2_300%} {%0b100%} {%0o755%} {%0x1fff%} {%1.25e2%} {%.5%} {%Infinity%} {%NaN%}
{%"abc\t\n\u{00af}\xaf"%}
{%'single'%}
{%`hi ${1+2}:${name}`%}
{%[1, 2, hexInt]%}
{%{ "abc": 1, arr, [str]: "dynamic key" }%}
```

Object keys may be identifiers, strings, numbers, booleans, or computed `{[k]: v}`. Shorthand `{ arr }` means `{ arr: arr }`. Nested literals (arrays / objects / interpolations) are capped at 32 levels.

## Keywords

`true` `false` `null` `undefined` `if` `elseif` `else` `for` `in` `break` `continue` `include`.

`%` on the right-hand side of a pipeline is the piped value, not remainder.

## Operators (high to low)

| Level | Operators | Assoc. |
|---|---|---|
| 18 | `(…)` grouping | — |
| 17 | `.` `[]` `()` `?.` | left |
| 15 | postfix `++` `--` | — |
| 14 | prefix `++` `--` unary `+` `-` `!` `~` | right |
| 13 | `**` | right |
| 12 | `*` `/` `%` | left |
| 11 | `+` `-` | left |
| 10 | `<<` `>>` `>>>` | left |
| 9 | `<` `<=` `>` `>=` `in` (for-in) | left |
| 8 | `==` `!=` `===` `!==` | left |
| 7 | `&` | left |
| 6 | `^` | left |
| 5 | `\|` | left |
| 4 | `&&` | left |
| 3 | `\|\|` `??` | left |
| 2 | `? :` `=` `=>` `\|>` | right (pipeline left) |
| 1 | `,` | left |

`+` concatenates when either side is a string (`1 + 'x'` → `"1x"`, `true + ''` → `"true"`). Otherwise both sides are numeric (`true + true` → `2`, `null + 1` → `1`, `undefined + 1` → `NaN`). Integer `+` / `-` / unary `+` / `-` stay on `i64` until overflow (then `f64`). `===` / `!==` are strict; `==` / `!=` coerce (`"" == 0`, `" " == 0`, `[1] == 1`; `null == 0` is still false). String-to-number follows JS `Number()`: trim, hex `0x`, not `0b`/`0o`. `??` takes the right-hand side only when the left is `null` or `undefined` (`0` and `""` stay). Ternary is right-associative and nestable: `{%a ? b ? 1 : 2 : 3%}`.

## Members and optional chaining

```
{%$.a.b%}
{%$.items[0].name%}
{%$.gone?.email ?? "n/a"%}
{%$.items?.[0]%}
{%obj['dynamic']%}
{%"你好"[1]%}
```

A missing field, or a property of `null` / `undefined`, yields `undefined` with `.` or `[]` (calling that result as a function is a runtime error). Assignment to a property of `null` / `undefined` is still an error. `?.`, `?.[…]`, and `?.()` short-circuit on nullish values. An undeclared identifier is still an error (`a?.x` when `a` was never assigned). Strings index by Unicode scalar (`"ab"[0]` → `"a"`); array and string reads accept integer-like keys (`arr['0']`, `arr[true]`); `1.x` is a float literal, use `(1).x` / `{%n=1%}{%n.x%}`. Empty `\u{}` is invalid.

A **bare identifier** in the template must already be assigned (or be a loop binding). An unknown `gone` is a runtime error; missing root fields are `$.gone` / `$.gone?.email`.

## Arrow functions and pipeline

```
{%$.items.map(x => x * 2)%}
{%$.items.filter((item, index) => index > 0)%}
{%[1, 2, 3] |> ((xs) => xs.join("-"))(%)%}
```

The pipeline right-hand side must be a function; `%` is the left-hand value. This is **not** a Jinja filter: do not write `{% $.html | safe %}`. Write `{%safe($.html)%}`.

## if / elseif / else

```
{%if($.n > 10)%}
  large
{%elseif($.n > 0)%}
  small
{%else%}
  empty
{%/if%}
```

The condition is any expression. Falsy: `false`, `0`, `NaN`, `""`, `null`, `undefined`. Everything else is truthy, including empty arrays `[]`, empty objects `{}`, dates, regexps, ranges, and non-empty strings (`"0"`, `" "`). An `{%if%}` or `{%for%}` that is never closed is a compile error.

## for-in

One, two, or three bindings. Objects follow insertion order. Strings iterate by character (the second binding is the index).

The key/index tuple **must be parenthesized**: `{%for((v, k) in $)%}`, not `{%for(v, k in $)%}`.

```
{%for(item in $.items)%}{%item%}{%/for%}
{%for((value, key) in $.map)%}{%key%}={%value%}{%/for%}
{%for((value, key, index) in $.map)%}{%index%}:{%key%}{%/for%}
{%for(n in range(1, 5))%}{%n%}{%/for%}
{%for(ch in "ab")%}{%ch%}{%/for%}
```

`{%break%}` and `{%continue%}` are valid inside the loop. Nesting is allowed. `range(start, end)` excludes `end`: `range(1,5)` → 1,2,3,4. `range()` with no arguments is an empty range; one argument is an error. Printing a range yields `[object Range]`. `null` / `undefined` iterate as empty; other non-iterables (numbers, booleans, dates, regexps) are a runtime error. A range that would yield more than 1_000_000 items is rejected.

## include

The child gets its own `$`, assignment scope, and loops. The second argument is the child’s root; pass `$` to share the parent root.

```
{%include("header")%}
{%include("card", { title: $.name, n: 1 })%}
{%include("layout", $)%}
{%html = include("partial")%}
```

- Names resolve to a named template first, then to a path relative to `template_dir` (or the current file’s directory). File includes cannot leave `template_dir`.
- `{%include(expr)%}` (non-literal name, including `"static" + ".rof"`) needs `RofOptions.allow_dynamic_include = true`.
- Assignment captures output as a string; if the child used HTML escape, the capture is marked safe.
- Circular includes error. Include nesting is capped at 64.

## Scope

| Name | Meaning |
|---|---|
| `$` | Root data for this render (or this include child) |
| Assigned identifiers | Locals on the current template frame |
| Loop bindings | Loop body only |

A child include does not see parent locals unless you put them in the second argument or pass `$`.

See also: [Features](features.md) · [Examples](examples.md) · [Functions](functions.md) · [Data](data.md)
