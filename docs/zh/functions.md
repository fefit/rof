# 内置函数

字符串长度按 Unicode 标量（`.chars().count()`）计算，与 JavaScript 的 UTF-16 不同。

## string

| 成员 | 结果 |
|---|---|
| `length` | number |
| `includes(substr)` | boolean |
| `startsWith(str)` / `endsWith(str)` | boolean |
| `trim()` / `trimStart()` / `trimEnd()` | string |
| `indexOf(substr)` | number（找不到为 `-1`） |
| `codePointAt(i)` | number 或 `undefined` |
| `split(sep\|regex)` | array |
| `slice(start, end?)` | string |
| `padStart(n, fill?)` / `padEnd(n, fill?)` | string |
| `repeat(n)` | string |
| `replace(str\|regex, rep)` / `replaceAll(...)` | string |
| `match(regex)` | array 或 `null` |

用正则替换时，`rep` 可以是函数。

## array

`length`、`slice`、`concat`、`join`、`includes`、`indexOf`、`lastIndexOf`、`map`、`filter`、`reduce`、`some`、`every`、`find`、`findLast`、`findIndex`、`findLastIndex`、`toReversed`、`chunk`。

回调参数为 `(item, index, array)`。`join()` 默认 `","`；非字符串分隔符会先转成字符串。空数组 join 得到 `""`。

## object

`hasOwnProperty(key)`

## date

`format(fmt)`（chrono 格式）、`now()`（unix 毫秒）。

## regex / range

`re(pattern).test(str)`，`range(start, end[, step]).toArray()`。

## 全局函数

| 函数 | 说明 |
|---|---|
| `typeof(x)` | `string` / `number` / `boolean` / `array` / `object` / `date` / `regexp` / `range` / `function` / `null` / `undefined` |
| `re(pattern)` | 正则 |
| `date([ts\|string][, "local"\|"utc"\|"+0800"])` | 日期 |
| `object_parse(str)` | 解析类 JS 对象/数组字面量 |
| `json_stringify(value)` | JSON 文本 |
| `object_keys(obj)` / `object_values(obj)` | 数组 |
| `range(start, end[, step])` | 可迭代 |
| `default(a, b, ...)` | 第一个非空参数 |
| `safe(value)` | 跳过 HTML 自动转义 |
| `include(name[, data])` | 也可用作语句；赋值会捕获输出 |

运算符：`+ - * / % **`、`<< >> >>>`、`& | ^ ~`、`&& \|\| ??`、`== != === !==`、`< <= > >=`、一元 `+ - !`、可选链 `?.`、管道 `\|>`。
