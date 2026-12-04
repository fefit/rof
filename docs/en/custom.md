# Custom functions and concurrency

Compiled templates and function tables are frozen `Send + Sync`. Configure with `&mut self` (`register_*`, `add_template`), then share `Arc<Rof>`. Each request/thread owns its `RofContext`.

Custom functions belong to one engine (and its clones). They are looked up before builtins of the same name.

## Closures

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

`FuncType`: `Global`, `StringProto`, `ArrayProto`, `ObjectProto`, `DateProto`.

## Process macros

Discovered by `Rof::new()` / `discover()`:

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

`FromRofArg` / `IntoRofRet` convert between template values and Rust types (`String`, `i64`, `f64`, `bool`, `Option<T>`, `Vec<T>`, `BTreeMap<String, T>`, …).

Cloning an engine then registering more functions is copy-on-write: the original snapshot is unchanged.
