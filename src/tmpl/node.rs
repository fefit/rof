use std::{borrow::Cow, cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use crate::{
  expr::Expr,
  get_cached_template, set_cached_template,
  types::{Byte, CowByteList},
  value::ContextValueExecutor,
};

use super::Template;

#[derive(Debug, Default)]
pub struct Text<'s> {
  pub code: CowByteList<'s>,
  pub start_idx: usize,
  pub end_idx: usize,
}

#[derive(Debug, Default)]
pub struct IfElseBlock<'s> {
  pub start_idx: usize,
  pub if_block: IfBlock<'s>,
  pub elseif_blocks: Vec<IfBlock<'s>>,
  pub else_block: Option<Box<Block<'s>>>,
}

pub enum EndBlock {
  If,
  For,
}

#[derive(Debug, Default)]
pub struct IfBlock<'s> {
  pub executor: ContextValueExecutor,
  pub first_node: Option<Box<Block<'s>>>,
}

#[derive(Debug, Default)]
pub struct ForInBlock<'s> {
  pub start_idx: usize,
  pub executor: ContextValueExecutor,
  pub first_node: Option<Box<Block<'s>>>,
}

/**
 * Code segment
 */
#[derive(Debug)]
pub enum Block<'s> {
  Text(Text<'s>),
  Assign(Assign<'s>),
  Output(Output<'s>),
  Include(Rc<Template<'s>>),
  IfElse(IfElseBlock<'s>),
  For(ForInBlock<'s>),
}

impl<'s> Default for Block<'s> {
  fn default() -> Self {
    Block::Text(Text::default())
  }
}

impl<'s> From<Text<'s>> for Block<'s> {
  fn from(text: Text<'s>) -> Self {
    Block::Text(text)
  }
}

impl<'s> Block<'s> {
  pub fn into_owned(self) -> Block<'static> {
    match self {
      Block::Text(txt) => Block::Text(Text {
        code: Cow::Owned(txt.code.into_owned()),
        ..Default::default()
      }),
      Block::Assign(assign) => Block::Assign(Assign {
        next_node: assign.next_node.map(|node| Box::new(node.into_owned())),
        ..assign
      }),

      Block::Output(output) => Block::Output(Output {
        next_node: output.next_node.map(|node| Box::new(node.into_owned())),
        ..output
      }),
      Block::Include(sub_template) => {
        let owned_sub_template =
          if let Some(cur_template) = get_cached_template(&sub_template.pathbuf) {
            cur_template
          } else if let Ok(cur_template) = Rc::try_unwrap(sub_template) {
            let cur_template = Rc::new(cur_template.into_owned());
            set_cached_template(cur_template.pathbuf.clone(), cur_template.clone());
            cur_template
          } else {
            panic!("get include template error")
          };
        Block::Include(owned_sub_template)
      }
      Block::For(for_block) => Block::For(ForInBlock {
        first_node: for_block.first_node.map(|node| Box::new(node.into_owned())),
        ..for_block
      }),
      Block::IfElse(block) => Block::IfElse(IfElseBlock {
        if_block: IfBlock {
          first_node: block
            .if_block
            .first_node
            .map(|node| Box::new(node.into_owned())),
          ..block.if_block
        },
        elseif_blocks: block
          .elseif_blocks
          .into_iter()
          .map(|elif_block| IfBlock {
            first_node: elif_block
              .first_node
              .map(|node| Box::new(node.into_owned())),
            ..elif_block
          })
          .collect(),
        else_block: block.else_block.map(|node| Box::new(node.into_owned())),
        ..block
      }),
    }
  }
}
/**
 * Assignment
 */
#[derive(Debug, Default)]
pub struct Assign<'s> {
  pub executor: ContextValueExecutor,
  pub next_node: Option<Box<Block<'s>>>,
}

/**
 * Output
 */
#[derive(Debug, Default)]
pub struct Output<'s> {
  pub executor: ContextValueExecutor,
  pub next_node: Option<Box<Block<'s>>>,
}
