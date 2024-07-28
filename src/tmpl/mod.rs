use std::path::PathBuf;

use anyhow::Error;
use node::Block;

use crate::types::Byte;

pub mod node;
/**
 * template
 */
#[derive(Debug, Default)]
pub struct Template<'s> {
  pub pathbuf: PathBuf,
  pub blocks: Vec<Block<'s>>,
  pub(crate) nested_blocks: Vec<Block<'s>>,
}

impl<'s> Template<'s> {
  // into static template
  pub fn into_owned(self) -> Template<'static> {
    let blocks = self
      .blocks
      .into_iter()
      .map(|block| block.into_owned())
      .collect();
    Template {
      blocks,
      nested_blocks: vec![],
      ..self
    }
  }
  //
  pub(crate) fn add_normal_block(&mut self, block: Block<'s>) {}
}

impl<'s> TryFrom<&'s [u8]> for Template<'s> {
  type Error = Error;
  fn try_from(code: &'s [u8]) -> Result<Self, Self::Error> {
    let mut template = Template::default();
    Ok(template)
  }
}
