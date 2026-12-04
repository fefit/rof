# 语法

默认定界符是 `{%` 与 `%}`，可用 `RofOptions.left_delimiter` / `right_delimiter` 修改。

## 输出

```
Hello {%$.name%}
{% $.user.email %}
{%safe($.html)%}
```

根数据是 `$`。缺字段为 `undefined`；可选链用 `?.`。

## 赋值

```
{%count = 1%}
{%user.role = "admin"%}
{%list = [1, 2, 3]%}
{%obj = { name: "ada", [key]: "dynamic" }%}
```

数字支持 `_` 分隔以及 `0x` / `0b` / `0o` / 科学计数法。字符串支持 `"..."`、`'...'`、`` `tmpl ${expr}` ``、`\n`、`\u{63}`、`\x63`。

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

条件可以是路径、比较或任意表达式。`&&`、`||`、`??`、`===`、`!==` 行为接近 JavaScript。

## for-in

支持 1、2、3 个绑定变量，循环内可用 `break` / `continue`。

```
{%for(item in $.items)%}{%item%}{%/for%}
{%for((value, key) in $.map)%}{%key%}={%value%}{%/for%}
{%for((value, key, index) in $.map)%}{%index%}:{%key%}{%/for%}
{%for(n in range(1, 5))%}{%n%}{%/for%}
```

对象按 `BTreeMap` 键序迭代（稳定）。

## include

子模板拥有独立的 `$`、作用域和循环。第二个参数传入数据；传 `$` 则共享父模板根对象。

```
{%include("header")%}
{%include("card", { title: $.name, n: 1 })%}
{%include("layout", $)%}
{%html = include("partial")%}
{%include(name)%}
```

循环 include 会被拒绝。

## raw 与注释

```
{%raw%}{% not parsed %}{%/raw%}
{%* comment *%}
```

## 运算符与字面量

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

没有 `+=` 这类复合赋值，请写 `{%n = n + 1%}` 或 `{%n++%}`。对象键可以是标识符、字符串、数字、布尔，或计算键 `{[k]: v}`。

取余 `%` 不要紧贴右定界符：写 `{% n % 3 %}`，不要写 `{%n%3%}`。

## 值上的方法

```
{%"  Ada  ".trim()%}
{%"ab".padStart(5, ".")%}
{%[1,2,3].map(x => x * 2).join(",")%}
{%[1,2,3].filter(x => x > 1).find(x => x === 3)%}
{%date("2024-01-01T00:00:00Z").format("%Y")%}
{%re("a+").test("aaa")%}
{%range(1, 5).toArray().join(",")%}
```
