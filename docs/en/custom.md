# Custom functions

Add globals or prototype methods on **one** `Rof` instance. Lookup order: custom → builtin (same name wins). The function table is frozen with the templates; share `Arc<Rof>` afterwards. Snippets with output: [Examples §14](examples.md#14-custom-functions-and-methods).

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

Global: `{%concat_all(1, "x")%}`. Method: `{%"rof".reverse()%}`.

Signatures:

- Global: `Fn(&[RofValue], &mut RofContext) -> Result<RofValue, _>`
- Method: `Fn(&RofValue, &[RofValue], &mut RofContext) -> Result<RofValue, _>` (first value is `this`)

Closures must be `Send + Sync + 'static` (they go into the frozen table).

## Process macros

`Rof::new()` / `discover()` collect functions registered in this binary:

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

`FromRofArg` / `IntoRofRet` exist for `RofValue`, `String`, `bool`, `i64` / `f64` / `usize`, `Option<T>`, `Vec<T>`, `BTreeMap<String, T>`, `()`, and `Result`. The first method argument is `this`; `&RofContext` / `&mut RofContext` may appear in the list; `&[RofValue]` takes the remaining args.

Cloning an engine then calling `register_*` is copy-on-write: the old `Arc<Rof>` is unchanged.

See also: [Examples §14](examples.md#14-custom-functions-and-methods) · [`tests/custom_fn.rs`](../../tests/custom_fn.rs) · [Coverage](coverage.md) · [`rof-macros/src/lib.rs`](../../rof-macros/src/lib.rs)
