use std::{borrow::Cow, cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use crate::{
  context::Context,
  expr::{typed::KeywordType, Expr},
  get_cached_template, set_cached_template,
  types::{Byte, CowByteList, GenResult},
  value::ContextValueExecutor,
};

use super::Template;

#[derive(Debug, Default)]
pub struct Text<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub code: CowByteList<'s>,
  pub next_node: Option<Box<Block<'s>>>,
}

#[derive(Debug, Default)]
pub enum IfElseType {
  #[default]
  If,
  Elseif,
  Else,
}
#[derive(Debug, Default)]
pub struct IfElseBlock<'s> {
  pub is_end: bool,
  pub start_idx: usize,
  pub r#type: IfElseType,
  pub executor: ContextValueExecutor,
  pub next_node: Option<Box<Block<'s>>>,
  pub first_node: Option<Box<Block<'s>>>,
}

#[derive(Debug)]
pub enum EndBlock {
  If,
  For,
}

#[derive(Debug, Default)]
pub struct ForInBlock<'s> {
  pub is_end: bool,
  pub start_idx: usize,
  pub executor: ContextValueExecutor,
  pub first_node: Option<Box<Block<'s>>>,
  pub next_node: Option<Box<Block<'s>>>,
}

#[derive(Debug)]
pub struct Keyword<'s> {
  pub start_idx: usize,
  pub r#type: LoopKeyword,
  pub next_node: Option<Box<Block<'s>>>,
}

#[derive(Debug)]
pub enum LoopKeyword {
  Break,
  Continue,
}

impl<'s> From<(LoopKeyword, usize)> for Keyword<'s> {
  fn from((r#type, start_idx): (LoopKeyword, usize)) -> Self {
    Keyword {
      start_idx,
      r#type,
      next_node: None,
    }
  }
}

#[derive(Debug)]
pub struct Include<'s> {
  pub template: Rc<Template<'s>>,
  pub next_node: Option<Box<Block<'s>>>,
}
/**
 * Code segment
 */
#[derive(Debug)]
pub enum Block<'s> {
  Text(Text<'s>),
  Assign(Assign<'s>),
  Output(Output<'s>),
  Include(Include<'s>),
  IfElseBlock(IfElseBlock<'s>),
  ForInBlock(ForInBlock<'s>),
  Keyword(Keyword<'s>),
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

impl<'s> From<Assign<'s>> for Block<'s> {
  fn from(assign: Assign<'s>) -> Self {
    Block::Assign(assign)
  }
}

impl<'s> From<Output<'s>> for Block<'s> {
  fn from(output: Output<'s>) -> Self {
    Block::Output(output)
  }
}

impl<'s> From<Keyword<'s>> for Block<'s> {
  fn from(keyword: Keyword<'s>) -> Self {
    Block::Keyword(keyword)
  }
}

impl<'s> From<IfElseBlock<'s>> for Block<'s> {
  fn from(ifelse_block: IfElseBlock<'s>) -> Self {
    Block::IfElseBlock(ifelse_block)
  }
}

impl<'s> From<ForInBlock<'s>> for Block<'s> {
  fn from(for_block: ForInBlock<'s>) -> Self {
    Block::ForInBlock(for_block)
  }
}

#[inline]
fn tran_option_block_into_owned(
  option_block: Option<Box<Block<'_>>>,
) -> Option<Box<Block<'static>>> {
  option_block.map(|node| Box::new(node.into_owned()))
}

#[inline]
fn get_linked_next_node<'a, 's>(
  next_node: &'a mut Option<Box<Block<'s>>>,
) -> &'a mut Option<Box<Block<'s>>> {
  if let Some(next_node) = next_node {
    next_node.get_mut_next_node()
  } else {
    next_node
  }
}

impl<'s> Block<'s> {
  // translate into static
  pub fn into_owned(self) -> Block<'static> {
    match self {
      Block::Text(text) => Block::Text(Text {
        code: Cow::Owned(text.code.into_owned()),
        next_node: tran_option_block_into_owned(text.next_node),
        ..Default::default()
      }),
      Block::Assign(assign) => Block::Assign(Assign {
        next_node: tran_option_block_into_owned(assign.next_node),
        ..assign
      }),

      Block::Output(output) => Block::Output(Output {
        next_node: tran_option_block_into_owned(output.next_node),
        ..output
      }),
      Block::Include(include) => {
        let owned_sub_template =
          if let Some(cur_template) = get_cached_template(&include.template.pathbuf) {
            cur_template
          } else if let Ok(cur_template) = Rc::try_unwrap(include.template) {
            let cur_template = Rc::new(cur_template.into_owned());
            set_cached_template(cur_template.pathbuf.clone(), cur_template.clone());
            cur_template
          } else {
            panic!("get include template error")
          };
        Block::Include(Include {
          template: owned_sub_template,
          next_node: tran_option_block_into_owned(include.next_node),
        })
      }
      Block::ForInBlock(for_block) => Block::ForInBlock(ForInBlock {
        first_node: tran_option_block_into_owned(for_block.first_node),
        next_node: tran_option_block_into_owned(for_block.next_node),
        ..for_block
      }),
      Block::IfElseBlock(ifelse_block) => Block::IfElseBlock(IfElseBlock {
        first_node: tran_option_block_into_owned(ifelse_block.first_node),
        next_node: tran_option_block_into_owned(ifelse_block.next_node),
        ..ifelse_block
      }),
      Block::Keyword(keyword) => Block::Keyword(Keyword {
        next_node: tran_option_block_into_owned(keyword.next_node),
        ..keyword
      }),
    }
  }
  // get first node
  pub(crate) fn get_mut_next_node(&mut self) -> &mut Option<Box<Block<'s>>> {
    match self {
      Block::IfElseBlock(ifelse_block) => {
        let next_node = if ifelse_block.is_end {
          &mut ifelse_block.next_node
        } else {
          &mut ifelse_block.first_node
        };
        get_linked_next_node(next_node)
      }
      Block::ForInBlock(for_block) => {
        let next_node = if for_block.is_end {
          &mut for_block.next_node
        } else {
          &mut for_block.first_node
        };
        get_linked_next_node(next_node)
      }
      Block::Text(text) => get_linked_next_node(&mut text.next_node),
      Block::Assign(assign) => get_linked_next_node(&mut assign.next_node),
      Block::Output(output) => get_linked_next_node(&mut output.next_node),
      Block::Include(include) => get_linked_next_node(&mut include.next_node),
      Block::Keyword(keyword) => get_linked_next_node(&mut keyword.next_node),
    }
  }
  // render
  pub(crate) fn render_block(&mut self, ctx: &mut Context, result: &mut Vec<u8>) -> GenResult<()> {
    match self {
      Block::Text(text) => {
        result.extend_from_slice(&text.code);
        if let Some(next_node) = text.next_node.as_mut() {
          next_node.render_block(ctx, result)?;
        }
      }
      Block::Assign(assign) => {
        // set new variable
        if let Some(next_node) = assign.next_node.as_mut() {
          next_node.render_block(ctx, result)?;
        }
      }
      Block::Output(output) => {
        let handle = &mut output.executor;
        let value = handle(ctx).to_string();
        result.extend_from_slice(value.as_bytes());
        if let Some(next_node) = output.next_node.as_mut() {
          next_node.render_block(ctx, result)?;
        }
      }
      Block::Include(include) => {
        include.template.render(ctx, result)?;
      }
      Block::IfElseBlock(ifelse_block) => {}
      Block::ForInBlock(for_block) => {}
      Block::Keyword(keyword) => {}
    };
    Ok(())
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
