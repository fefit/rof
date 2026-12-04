//! Compile once, share `Arc<Rof>` across threads. Each thread owns its
//! `RofContext` / `RofValue` tree (`!Send`).
//!
//! [docs/en/integrations.md](../docs/en/integrations.md) · [docs/zh/integrations.md](../docs/zh/integrations.md).

use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use std::sync::Arc;
use std::thread;

fn main() {
  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof
    .add_template("hello", "hello {%$.name%}")
    .unwrap();
  let rof = Arc::new(rof);

  let workers: Vec<_> = vec!["Ada", "Lin", "Grace"]
    .into_iter()
    .map(|name| {
      let rof = Arc::clone(&rof);
      thread::spawn(move || {
        let mut buf = Vec::new();
        rof
          .render("hello", rof_ctx!({ name: name }), &mut buf)
          .unwrap();
        String::from_utf8(buf).unwrap()
      })
    })
    .collect();

  for worker in workers {
    println!("{}", worker.join().unwrap());
  }
}
