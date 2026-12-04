# Built-in functions

String length uses Unicode scalar values (`.chars().count()`), not UTF-16 as in JavaScript.

## string

| Member | Result |
|---|---|
| `length` | number |
| `includes(substr)` | boolean |
| `startsWith(str)` / `endsWith(str)` | boolean |
| `trim()` / `trimStart()` / `trimEnd()` | string |
| `indexOf(substr)` | number (`-1` if missing) |
| `codePointAt(i)` | number or `undefined` |
| `split(sep\|regex)` | array |
| `slice(start, end?)` | string |
| `padStart(n, fill?)` / `padEnd(n, fill?)` | string |
| `repeat(n)` | string |
| `replace(str\|regex, rep)` / `replaceAll(...)` | string |
| `match(regex)` | array or `null` |

`rep` may be a function when replacing with a regex.

## array

`length`, `slice`, `concat`, `join`, `includes`, `indexOf`, `lastIndexOf`, `map`, `filter`, `reduce`, `some`, `every`, `find`, `findLast`, `findIndex`, `findLastIndex`, `toReversed`, `chunk`.

Callbacks receive `(item, index, array)`. `join()` uses `","`; `join(sep)` stringifies a non-string separator. Empty arrays join to `""`.

## object

`hasOwnProperty(key)`

## date

`format(fmt)` (chrono format), `now()` (unix millis).

## regex / range

`re(pattern).test(str)`, `range(start, end[, step]).toArray()`.

## globals

| Function | Notes |
|---|---|
| `typeof(x)` | `string` / `number` / `boolean` / `array` / `object` / `date` / `regexp` / `range` / `function` / `null` / `undefined` |
| `re(pattern)` | regex |
| `date([ts\|string][, "local"\|"utc"\|"+0800"])` | datetime |
| `object_parse(str)` | parse a JS-like object/array literal |
| `json_stringify(value)` | JSON text |
| `object_keys(obj)` / `object_values(obj)` | arrays |
| `range(start, end[, step])` | iterable |
| `default(a, b, ...)` | first non-nullish argument |
| `safe(value)` | skip HTML auto-escape |
| `include(name[, data])` | also a statement; assignment captures output |

Operators: `+ - * / % **`, `<< >> >>>`, `& | ^ ~`, `&& \|\| ??`, `== != === !==`, `< <= > >=`, unary `+ - !`, optional `?.`, pipeline `\|>`.
