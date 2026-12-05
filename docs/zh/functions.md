# 内置函数

字符串长度按 Unicode 标量（`.chars().count()`），不是 JavaScript 的 UTF-16。带完整输出的场景见 [用例](examples.md)。

## string

| 成员 | 结果 | 例子 |
|---|---|---|
| `length` | number | `"你好".length` → `2` |
| `includes(substr)` | boolean | `"abc".includes("b")` |
| `startsWith(str)` | boolean | `"abc".startsWith("ab")` |
| `endsWith(str)` | boolean | `"abc".endsWith("bc")` |
| `trim()` / `trimStart()` / `trimEnd()` | string | `" a ".trim()` → `"a"` |
| `indexOf(substr)` | number | 找不到为 `-1`；按字符下标 |
| `codePointAt(i)` | number / `undefined` | `"A".codePointAt(0)` → `65` |
| `split(sep\|regex)` | array | `"a\|b".split("\|")`；`split("")` 按字符切开 |
| `slice(start, end?)` | string | 负下标从末尾算 |
| `padStart(n, fill?)` / `padEnd(n, fill?)` | string | fill 默认空格；空 fill 不补 |
| `repeat(n)` | string | `"ab".repeat(2)` → `"abab"`；结果过大报错 |
| `replace(from, to)` | string | 字符串只换第一处；正则可换函数 |
| `replaceAll(from, to)` | string | 全部替换 |
| `match(regex)` | array / `null` | 捕获组在 `[1]`… |

正则替换回调参数接近 JS：` (match, …groups, offset, origin) => string `。

## array

回调一律 `(item, index, array)`。

| 成员 | 结果 | 例子 |
|---|---|---|
| `length` | number | `[1,2].length` → `2` |
| `slice(start, end?)` | array | 不改原数组；无参返回自身 |
| `concat(…)` | array | 参数若是数组则展开 |
| `join(sep?)` | string | 默认 `","`；空数组 → `""` |
| `includes(item)` | boolean | 严格相等 |
| `indexOf` / `lastIndexOf` | number | 找不到 `-1` |
| `map(fn)` | array | `[1,2].map(x => x*2)` |
| `filter(fn)` | array | 保留真值 |
| `reduce(fn, init?)` | 任意 | 无 `init` 时用第一项作初值（空数组报错） |
| `some(fn)` / `every(fn)` | boolean | 空数组 `some`→false，`every`→true |
| `find` / `findLast` | 元素 / `undefined` | |
| `findIndex` / `findLastIndex` | number | 找不到 `-1` |
| `toReversed()` | array | 不改原数组 |
| `chunk(n)` | array&lt;array&gt; | `n` 必须是正整数；`[1,2,3,4].chunk(2)` → `[[1,2],[3,4]]` |

## object

| 成员 | 结果 |
|---|---|
| `hasOwnProperty(key)` | 自有键（字符串 / 数字 / 布尔会先转成字符串） |

遍历对象请用 `for-in` 或 `object_keys` / `object_values`（键序 = 插入序）。

## date

| 成员 | 结果 |
|---|---|
| `format(fmt)` | chrono `strftime` 文本，如 `"%Y-%m-%d %H:%M:%S"` |
| `now()` | unix 毫秒 |

构造见下面的全局 `date`。

## regexp / range

| 成员 | 结果 |
|---|---|
| `re(pattern).test(str)` | boolean |
| `range(a, b[, step]).toArray()` | 数组；`for-in` 可直接走 range |

`range` 不含终点。`step` 可为负：`range(4, 1, -1)` → 4,3,2。`step` 为 0 / NaN / 无穷报错。步长朝远离 `end` 的方向则得到空序列（`range(5, 1)` → `[]`）。无参得到空 range；单参数报错。打印为 `[object Range]`。超过 1_000_000 项会报错。

## 全局函数

| 函数 | 说明 |
|---|---|
| `typeof(x)` | 见 [数据](data.md) 类型表；无参 → `"undefined"` |
| `re(pattern)` | 构造正则（`regex` crate 语法）；模式超过 64KiB 会拒绝 |
| `date()` | 本地现在 |
| `date(ms)` | 本地时区的时间戳（毫秒） |
| `date(ms, "utc")` | UTC |
| `date(ms, "+0800")` | 固定偏移 |
| `date(ms, "local")` | 与单参相同 |
| `date(rfc2822\|rfc3339)` | 解析字符串 |
| `date(str, chronoFmt)` | 按格式解析 |
| `object_parse(str[, fallback])` | 解析 **ROF 数据字面量**（对象 / 数组 / 原始值），不是 `JSON.parse`，也不会求值表达式；失败则 fallback 或报错 |
| `json_stringify(value)` | JSON 文本；对象 `undefined` 键丢弃，数组槽位变 `null`；循环引用或嵌套超过 32 层报错 |
| `object_keys(obj)` / `object_values(obj)` | 数组；非对象报错 |
| `range(start, end[, step])` | 可迭代 |
| `default(a, b, …)` | 第一个非 `null`/`undefined` 的参数 |
| `safe(value)` | 输出时跳过 HTML 转义（信任边界） |
| `include(name[, data])` | 语句或表达式；赋值即捕获；动态名需要 `allow_dynamic_include`；嵌套最多 64 层 |

## 控制结构（也是内置名）

`if` / `elseif` / `else` / `for` 是标签，不是随便调用的函数。`include` 既可以是标签也可以是表达式。

相关：[用例](examples.md) §8–12 · [语法](syntax.md) · [特性](features.md) · [基准](benchmarks.md)（`filters` 组对比方法 vs Jinja filter）
