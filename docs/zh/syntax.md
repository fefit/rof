# 语法参考

标签语言（定界符、控制流、include）和定界符**里面**的表达式。对照清单见 [特性](features.md)，运算符用法见 [用例](examples.md)。

## 定界符

默认 `{%` … `%}`。用 `RofOptions.left_delimiter` / `right_delimiter` 改。

```
Hello {%$.name%}
```

`%}` **始终**结束当前标签。取余运算符 `%` 不能紧贴右定界符：

```
{% n % 3 %}     // ok
{% (n%3) %}     // ok
{%n%3%}         // 会被看成右定界符，语法错误
```

## 输出、赋值、注释、raw

```
{%$.user.email%}
{%count = 1%}
{%user.role = "admin"%}
{%list[0] = "x"%}
{%* 注释，里面可以出现 {% %} *%}
{%raw%}这里的 {% 1+2 %} 原样输出{%/raw%}
```

赋值没有 `+=`。请写 `{%n = n + 1%}` 或 `{%n++%}`。可选链左侧不能当赋值目标：`{%a.c?.d = 1%}` 会报错。

## 字面量

```
{%true%} {%false%} {%null%} {%undefined%}
{%1_2_300%} {%0b100%} {%0o755%} {%0x1fff%} {%1.25e2%}
{%"abc\t\n\u{00af}\xaf"%}
{%'single'%}
{%`hi ${1+2}:${name}`%}
{%[1, 2, hexInt]%}
{%{ "abc": 1, arr, [str]: "dynamic key" }%}
```

对象键可以是标识符、字符串、数字、布尔，或计算键 `{[k]: v}`。简写 `{ arr }` 等于 `{ arr: arr }`。

## 关键字

`true` `false` `null` `undefined` `if` `elseif` `else` `for` `in` `break` `continue` `include`。

管道右侧的 `%` 是管道主题（被传入的值），不是取余。

## 运算符（优先级从高到低）

| 级 | 运算符 | 结合 |
|---|---|---|
| 18 | `(…)` 分组 | — |
| 17 | `.` `[]` `()` `?.` | 左 |
| 15 | 后缀 `++` `--` | — |
| 14 | 前缀 `++` `--` 一元 `+` `-` `!` `~` | 右 |
| 13 | `**` | 右 |
| 12 | `*` `/` `%` | 左 |
| 11 | `+` `-` | 左 |
| 10 | `<<` `>>` `>>>` | 左 |
| 9 | `<` `<=` `>` `>=` `in`（for-in） | 左 |
| 8 | `==` `!=` `===` `!==` | 左 |
| 7 | `&` | 左 |
| 6 | `^` | 左 |
| 5 | `\|` | 左 |
| 4 | `&&` | 左 |
| 3 | `\|\|` `??` | 左 |
| 2 | `? :` `=` `=>` `\|>` | 右（管道左） |
| 1 | `,` | 左 |

`+` 遇到字符串会拼接（`1 + 'x'` → `"1x"`）。`===` / `!==` 严格比较；`==` / `!=` 会做弱转换。`??` 只在左值是 `null` 或 `undefined` 时取右值（`0` 和 `""` 会留下）。

## 成员访问与可选链

```
{%$.a.b%}
{%$.items[0].name%}
{%$.gone?.email ?? "n/a"%}
{%obj['dynamic']%}
```

缺字段、对 `null` / `undefined` 取属性：普通 `.` 得到 `undefined`（进一步当函数调用会运行时报错）。`?.` 在空值上短路。

模板里的**裸标识符**必须已经赋值（或来自循环绑定）。`gone` 未定义会运行时报错；根数据上的缺字段请写 `$.gone` / `$.gone?.email`。

## 箭头函数与管道

```
{%$.items.map(x => x * 2)%}
{%$.items.filter((item, index) => index > 0)%}
{%[1, 2, 3] |> ((xs) => xs.join("-"))(%)%}
```

管道右侧必须是函数；`%` 是左侧的值。这**不是** Jinja 过滤器：不要写 `{% $.html | safe %}`，请写 `{%safe($.html)%}`。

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

条件是任意表达式。真值：非 0 数字、非空字符串、`true`、非空数组/对象。`false`、`0`、`NaN`、`""`、`null`、`undefined` 为假。

## for-in

一个、两个或三个绑定。对象按插入序。字符串按字符迭代（第二个绑定是索引）。

键/下标元组**必须加括号**：`{%for((v, k) in $)%}`，不是 `{%for(v, k in $)%}`。

```
{%for(item in $.items)%}{%item%}{%/for%}
{%for((value, key) in $.map)%}{%key%}={%value%}{%/for%}
{%for((value, key, index) in $.map)%}{%index%}:{%key%}{%/for%}
{%for(n in range(1, 5))%}{%n%}{%/for%}
{%for(ch in "ab")%}{%ch%}{%/for%}
```

循环内可用 `{%break%}` `{%continue%}`。可嵌套。`range(start, end)` 不包含 `end`：`range(1,5)` → 1,2,3,4。

## include

子模板有自己的 `$`、赋值作用域和循环。第二个参数是子模板的根数据；传 `$` 则共享父根对象。

```
{%include("header")%}
{%include("card", { title: $.name, n: 1 })%}
{%include("layout", $)%}
{%html = include("partial")%}
```

- 名字先找命名模板，找不到再当相对 `template_dir`（或当前文件目录）的路径。文件 include 不能逃出 `template_dir`。
- `{%include(expr)%}`（非字面量名字，包括 `"static" + ".rof"`）需要 `RofOptions.allow_dynamic_include = true`。
- 赋值形式捕获输出为字符串；若子模板开了 HTML 转义，捕获结果标为 safe。
- 循环 include 报错。

## 作用域

| 名字 | 含义 |
|---|---|
| `$` | 本次渲染（或 include 子模板）的根数据 |
| 赋值出的标识符 | 当前模板栈帧的局部变量 |
| 循环绑定 | 仅循环体内 |

子 include 看不到父模板的局部变量，除非你放进第二个参数或传 `$`。

相关：[特性](features.md) · [用例](examples.md) · [函数](functions.md) · [数据](data.md)
