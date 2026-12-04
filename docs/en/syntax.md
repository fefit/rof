# Syntax

Delimiters default to `{%` and `%}`. Change them with `RofOptions.left_delimiter` / `right_delimiter`.

## Output

```
Hello {%$.name%}
{% $.user.email %}
{% $.html | safe %}   // not a Jinja filter: use safe($.html)
{%safe($.html)%}
```

Root data is `$`. Missing fields are `undefined` unless you use optional chaining `?.`.

## Assignment

```
{%count = 1%}
{%user.role = "admin"%}
{%list = [1, 2, 3]%}
{%obj = { name: "ada", [key]: "dynamic" }%}
```

Numbers support `_` separators and `0x` / `0b` / `0o` / scientific notation. Strings support `"..."`, `'...'`, `` `tmpl ${expr}` ``, `\n`, `\u{63}`, `\x63`.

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

Conditions can be paths, comparisons, or any expression. `&&`, `||`, `??`, `===`, `!==`, `==`, `!=` work like JavaScript.

## for-in

One, two, or three bindings. `break` and `continue` are allowed inside the loop.

```
{%for(item in $.items)%}{%item%}{%/for%}
{%for((value, key) in $.map)%}{%key%}={%value%}{%/for%}
{%for((value, key, index) in $.map)%}{%index%}:{%key%}{%/for%}
{%for(n in range(1, 5))%}{%n%}{%/for%}
```

Object iteration follows `BTreeMap` key order (stable).

## include

The child template gets its own `$`, scopes, and loops. Pass data with the second argument. Use `$` to share the parent root.

```
{%include("header")%}
{%include("card", { title: $.name, n: 1 })%}
{%include("layout", $)%}
{%html = include("partial")%}   // capture as a string
{%include(name)%}              // dynamic name (looks up named or file templates)
```

Circular includes are rejected.

## raw and comments

```
{%raw%}{% not parsed %}{%/raw%}
{%* comment, may contain {% %} *%}
```

## Operators and literals

```
{%n = 0x2a + 0b11 + 0o7 + 1_000%}
{%s = `hi ${$.name}\n`%}
{%u = "\x41\u0042\u{1F600}"%}
{%a && b || c ?? d%}
{%x === 1 ? "one" : "other"%}
{%obj?.nested?.field%}
{%[1,2,3] |> ((xs) => xs.join("-"))(%)%}
{%8 >> 1%}   {%~0%}   {%2 ** 3%}
```

Compound assignment is `=`. Use `{%n = n + 1%}` or `{%n++%}`. Object keys may be identifiers, strings, numbers, booleans, or computed `{[k]: v}`.

Remainder (`%`) must not sit against the right delimiter: write `{% n % 3 %}` rather than `{%n%3%}`.

## Methods on values

```
{%"  Ada  ".trim()%}
{%"ab".padStart(5, ".")%}
{%[1,2,3].map(x => x * 2).join(",")%}
{%[1,2,3].filter(x => x > 1).find(x => x === 3)%}
{%date("2024-01-01T00:00:00Z").format("%Y")%}
{%re("a+").test("aaa")%}
{%range(1, 5).toArray().join(",")%}
```
