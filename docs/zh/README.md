# ROF 文档

ROF 是一套面向 Rust 的类 JavaScript 模板引擎。编译后的模板是冻结的 `Send + Sync` 快照。用 `&mut self` 完成配置，再把 `Arc<Rof>` 跨线程共享。每次渲染使用各自的 `RofContext` / `RofValue`（`!Send`），热路径不加锁。

- [特性一览](features.md)
- [语法](syntax.md)
- [数据、转义与缓存](data.md)
- [内置函数](functions.md)
- [自定义函数与并发](custom.md)
- [使用示例](examples.md)
- [Web 框架示例](integrations.md)
- [贡献、测试与覆盖率](contributing.md)

English docs: [docs/en](../en/README.md)
