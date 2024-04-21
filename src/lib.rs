use std::{collections::HashMap, path::PathBuf};

use anyhow::Ok;
use binding::value::Value;
use tmpl::node::Template;
use types::{ByteList, GenResult};

pub mod binding;
pub mod constants;
pub mod error;
pub mod expr;
pub mod tmpl;
pub mod types;
pub mod utils;

#[derive(Default)]
pub struct Rof<'s> {
  pub config: Config,
  pub paths: HashMap<String, u32>,
  pub codes: HashMap<u32, ByteList>,
  pub templates: HashMap<u32, Template<'s>>,
}

#[derive(Default)]
pub struct Config {
  pub root_dir: PathBuf,
}

impl<'s> Rof<'s> {
  /// Create a new Rof Template Engine
  pub fn new(config: Config) -> Self {
    Rof {
      config,
      ..Default::default()
    }
  }
  /// Render a template
  pub async fn render<P: Into<PathBuf>, D: Into<Value<'s>>>(
    tmpl_path: P,
    data: D,
  ) -> GenResult<ByteList> {
    Ok(b"".to_vec())
  }
}
