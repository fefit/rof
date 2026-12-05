# Syntax reference

The tag language (delimiters, control flow, include) and the expression language inside those tags. Checklist: [Features](features.md). Worked snippets: [Examples](examples.md).

## Delimiters

Defaults are `{%` … `%}`. Change them with `RofOptions.left_delimiter` / `right_delimiter`.

```
Hello {%$.name%}
```

`%}` **always** closes the current tag. Remainder `%` must not sit against the right delimiter:

```
{% n % 3 %}     // ok
{% (n%3) %}     // ok
{%n%3%}         // parsed as the closer — syntax error
```

## Output, assignment, comments, raw

```
{%$.user.email%}
{%count = 1%}
{%user.role = "admin"%}
{%list[0] = "x"%}
{%* comment; may contain {% %} *%}
{%raw%}this {% 1+2 %} is literal{%/raw%}
```

There is no `+=`. Write `{%n = n + 1%}` or `{%n++%}`. Optional-chaining on the left-hand side of assignment (`{%a.c?.d = 1%}`) is rejected.

## Literals

```
{%true%} {%false%} {%null%} {%undefined%}
{%1_2_300%} {%0b100%} {%0o755%} {%0x1fff%} {%1.25e2%}
{%"abc\t\n\u{00af}\xaf"%}
{%'single'%}
{%`hi ${1+2}:${name}`%}
{%[1, 2, hexInt]%}
{%{ "abc": 1, arr, [str]: "dynamic key" }%}
```

Object keys may be identifiers, strings, numbers, booleans, or computed `{[k]: v}`. Shorthand `{ arr }` means `{ arr: arr }`.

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

`+` concatenates when a string is involved (`1 + 'x'` → `"1x"`). `===` / `!==` are strict; `==` / `!=` coerce. `??` takes the right-hand side only when the left is `null` or `undefined` (`0` and `""` stay).

## Members and optional chaining

```
{%$.a.b%}
{%$.items[0].name%}
{%$.gone?.email ?? "n/a"%}
{%obj['dynamic']%}
```

A missing field, or a property of `null` / `undefined`, yields `undefined` with `.` (calling it as a function is a runtime error). `?.` short-circuits on nullish values.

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

The condition is any expression. Truthy: non-zero numbers, non-empty strings, `true`, non-empty arrays/objects. Falsy: `false`, `0`, `NaN`, `""`, `null`, `undefined`.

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

`{%break%}` and `{%continue%}` are valid inside the loop. Nesting is allowed. `range(start, end)` excludes `end`: `range(1,5)` → 1,2,3,4.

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
- Circular includes error.

## Scope

| Name | Meaning |
|---|---|
| `$` | Root data for this render (or this include child) |
| Assigned identifiers | Locals on the current template frame |
| Loop bindings | Loop body only |

A child include does not see parent locals unless you put them in the second argument or pass `$`.

See also: [Features](features.md) · [Examples](examples.md) · [Functions](functions.md) · [Data](data.md)
