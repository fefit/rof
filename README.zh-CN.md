# ROF

[![CI](https://github.com/fefit/rof/actions/workflows/ci.yml/badge.svg)](https://github.com/fefit/rof/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [Docs (EN)](docs/en/README.md) · [文档（中文）](docs/zh/README.md)

ROF 是一套面向 Rust 的类 JavaScript 模板引擎，内置数组 / 对象 / 日期 / 正则等方法。

## 目标

**易用**：表达式贴近 JavaScript（不支持语句块），前端同学上手快。

**够用**：`array`、`object` 常用方法，以及 `date`、正则，覆盖多数模板场景。

## 快速开始

```bash
cargo add rof
```

```rust
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};

let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
rof.add_template("hello", "Hello {%$.name%}")?;
let mut buf = vec![];
rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
```

特性一览、语法、示例、转义、自定义函数、Axum / Actix 接入见 [docs/zh](docs/zh/README.md)。

## 示例

```bash
cargo run --example basic
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

引擎配置用 `&mut self`，然后共享 `Arc<Rof>`。每次渲染使用独立的 `RofContext`（`!Send`），热路径不加锁。

## 测试与覆盖率

```bash
cargo test --all-features
cargo llvm-cov --all-features --fail-under-lines 90
cargo bench --bench compare
```
