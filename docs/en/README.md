# ROF documentation

ROF is a JavaScript-like template engine for Rust. Compiled templates are frozen `Send + Sync` snapshots. Configure an engine with `&mut self`, then share `Arc<Rof>` across threads. Each render uses its own `RofContext` / `RofValue` data (`!Send`).

- [Feature tour](features.md)
- [Syntax](syntax.md)
- [Data, escape, cache](data.md)
- [Built-in functions](functions.md)
- [Custom functions and concurrency](custom.md)
- [Usage examples](examples.md)
- [Web framework examples](integrations.md)
- [Contributing, tests, coverage](contributing.md)

Chinese docs: [docs/zh](../zh/README.md)
