# 自定义函数

给**某一个** `Rof` 实例加全局函数或原型方法。查找顺序：自定义 → 内置（同名覆盖）。编译后的函数表随模板一起冻结；配完再 `Arc<Rof>`。带输出的片段见 [用例 §14](examples.md#14-自定义函数与方法)。

## 闭包

```rust
use rof::{func::FuncType, Rof, RofOptions, value::RofValue};

let mut rof = Rof::new(RofOptions::default());
rof.register_fn("concat_all", |args, _ctx| {
  Ok(RofValue::from(
    args.iter().map(|v| v.to_string()).collect::<String>(),
  ))
});
rof.register_method(FuncType::StringProto, "reverse", |this, _, _| {
  Ok(RofValue::from(
    this.as_str().map(|s| s.chars().rev().collect::<String>()).unwrap_or_default(),
  ))
});
```

`FuncType`：`Global`、`StringProto`、`ArrayProto`、`ObjectProto`、`DateProto`。

全局：`{%concat_all(1, "x")%}`。方法：`{%"rof".reverse()%}`。

闭包签名：

- 全局：`Fn(&[RofValue], &mut RofContext) -> Result<RofValue, _>`
- 方法：`Fn(&RofValue, &[RofValue], &mut RofContext) -> Result<RofValue, _>`（第一个是 `this`）

需要 `Send + Sync + 'static`（会进冻结表）。

## 过程宏

`Rof::new()` / `discover()` 收集当前二进制里登记的函数：

```rust
#[rof::function]
fn concat_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::function(name = "join_all")]
fn join_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::method(string)]
fn reverse(this: String) -> String {
  this.chars().rev().collect()
}

#[rof::method(array, name = "sum")]
fn sum(this: Vec<i64>) -> i64 {
  this.iter().sum()
}

#[derive(rof::RofType)]
struct Point { x: i64, y: i64 }
```

`FromRofArg` / `IntoRofRet` 已实现：`RofValue`、`String`、`&str` 风格、`bool`、`i64` / `f64` / `usize`、`Option<T>`、`Vec<T>`、`BTreeMap<String, T>`、`()`、`Result`。第一个方法参数是 `this`；`&RofContext` / `&mut RofContext` 可插在参数列表里；`&[RofValue]` 吃剩余参数。

clone 引擎后再 `register_*` 是写时复制：旧 `Arc<Rof>` 不变。

相关：[用例 §14](examples.md#14-自定义函数与方法) · [`tests/custom_fn.rs`](../../tests/custom_fn.rs) · [覆盖率](coverage.md) · [`rof-macros/src/lib.rs`](../../rof-macros/src/lib.rs)
