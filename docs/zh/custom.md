# 自定义函数与并发

编译后的模板和函数表是冻结的 `Send + Sync`。用 `&mut self` 注册（`register_*`、`add_template`），再共享 `Arc<Rof>`。每个请求/线程持有自己的 `RofContext`。

自定义函数属于单个引擎实例（及其 clone），查找顺序优先于同名内置函数。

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

## 过程宏

由 `Rof::new()` / `discover()` 收集：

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

`FromRofArg` / `IntoRofRet` 在模板值与 Rust 类型之间转换（`String`、`i64`、`f64`、`bool`、`Option<T>`、`Vec<T>`、`BTreeMap<String, T>` 等）。

clone 引擎后再注册函数是写时复制：原来的快照不变。
