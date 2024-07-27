use std::{path::PathBuf, rc::Rc};

use crate::{
  expr::Expr,
  types::{Byte, CowByteList},
  value::ContextValueExecutor,
};

use super::scope::Scope;

pub struct Text<'s> {
  pub code: CowByteList<'s>,
  pub start_idx: usize,
  pub end_idx: usize,
}

pub struct IfElseBlock<'s> {
  pub start_idx: usize,
  pub if_block: IfBlock<'s>,
  pub elseif_blocks: Vec<IfBlock<'s>>,
  pub else_block: Option<Box<Block<'s>>>,
}

pub struct IfBlock<'s> {
  executor: ContextValueExecutor,
  first_node: Option<Box<Block<'s>>>,
}

pub struct ForInBlock {
  pub start_idx: usize,
  pub executor: ContextValueExecutor,
}

/**
 * Code segment
 */
pub enum Block<'s> {
  Text(Text<'s>),
  Assign(Assign),
  Output(Output),
  Include(Rc<Template<'s>>),
  IfElse(IfElseBlock<'s>),
  Null,
}

/**
 * Assignment
 */
pub struct Assign {
  pub executor: ContextValueExecutor,
}

/**
 * Output
 */
pub struct Output {
  pub executor: ContextValueExecutor,
}

/**
 * template
 */
pub struct Template<'s> {
  pub path: PathBuf,
  pub root_node: Box<Block<'s>>,
  pub sub_tmpl_paths: Vec<PathBuf>,
  pub scope: Scope<'s>,
}

impl<'s> Template<'s> {
  pub async fn parse<C: AsRef<[Byte]> + ?Sized>(&mut self, code: &'s C) {}
}
