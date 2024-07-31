use std::{borrow::Cow, cell::RefCell, ops::Deref, path::PathBuf, rc::Rc, sync::Arc};

use crate::{
  context::Context,
  error::ForInLoopLogic,
  expr::{typed::KeywordType, Expr},
  get_cached_template, set_cached_template,
  types::{Byte, CowByteList, GenResult},
  value::{ContextValueExecutor, RofValue, Value},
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
  pub feature_node: Option<Box<Block<'s>>>,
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
        feature_node: tran_option_block_into_owned(ifelse_block.feature_node),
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
  pub(crate) fn render_block(&self, ctx: &mut Context, result: &mut Vec<u8>) -> GenResult<()> {
    match self {
      Block::Text(text) => {
        result.extend_from_slice(&text.code);
        if let Some(next_node) = &text.next_node {
          next_node.render_block(ctx, result)?;
        }
      }
      Block::Assign(assign) => {
        // set scope value
        let handle = &assign.executor;
        handle(ctx);
        // set new variable
        if let Some(next_node) = &assign.next_node {
          next_node.render_block(ctx, result)?;
        }
      }
      Block::Output(output) => {
        let handle = &output.executor;
        let value = handle(ctx).to_string();
        result.extend_from_slice(value.as_bytes());
        if let Some(next_node) = &output.next_node {
          next_node.render_block(ctx, result)?;
        }
      }
      Block::Include(include) => {
        include.template.render_to(ctx, result)?;
      }
      Block::IfElseBlock(ifelse_block) => {
        // add scope first
        ctx.push_scope();
        let handle = &ifelse_block.executor;
        if handle(ctx).is_true() {
          // render child nodes
          if let Some(first_node) = &ifelse_block.first_node {
            first_node.render_block(ctx, result)?;
          }
          // pop the scope values
          ctx.pop_scope();
        } else if let Some(if_feature) = &ifelse_block.feature_node {
          // pop the scope values before render next feature
          ctx.pop_scope();
          // render the feature node
          if_feature.render_block(ctx, result)?;
        } else {
          // pop the scope values after if end
          ctx.pop_scope();
        }
        // always render next sibling nodes
        if let Some(next_node) = &ifelse_block.next_node {
          next_node.render_block(ctx, result)?;
        }
      }
      Block::ForInBlock(for_block) => {
        // first check if has child block
        if for_block.first_node.is_none() {
          return Ok(());
        }
        // add scope
        ctx.push_scope();
        // get for args
        let handle = &for_block.executor;
        let args = handle(ctx);
        // loop
        let data = match args.borrow().deref() {
          Value::Array(for_arr) => {
            if let Some(loop_target) = for_arr.last() {
              if loop_target.is_iterable() {
                let set_loop_var: Box<dyn Fn(&mut Context, Vec<RofValue>, usize)> =
                  match for_arr.len() {
                    2 => {
                      let value_name = for_arr[0].as_str().unwrap();
                      Box::new(
                        move |ctx: &mut Context, mut values: Vec<RofValue>, _: usize| {
                          ctx.set(&value_name, values.remove(0));
                        },
                      )
                    }
                    3 => {
                      let value_name = for_arr[0].as_str().unwrap();
                      let key_name = for_arr[1].as_str().unwrap();
                      Box::new(
                        move |ctx: &mut Context, mut values: Vec<RofValue>, _: usize| {
                          ctx.set(&value_name, values.remove(0));
                          ctx.set(&key_name, values.remove(0));
                        },
                      )
                    }
                    4 => {
                      let value_name = for_arr[0].as_str().unwrap();
                      let key_name = for_arr[1].as_str().unwrap();
                      let index_name = for_arr[2].as_str().unwrap();
                      Box::new(
                        move |ctx: &mut Context, mut values: Vec<RofValue>, index: usize| {
                          ctx.set(&value_name, values.remove(0));
                          ctx.set(&key_name, values.remove(0));
                          ctx.set(&index_name, RofValue::from(index));
                        },
                      )
                    }
                    _ => panic!("wrong parameters in for"),
                  };
                let first_node = for_block.first_node.as_ref().unwrap();
                for (index, args) in loop_target.into_iter().enumerate() {
                  set_loop_var(ctx, args, index);
                  if let Err(e) = first_node.render_block(ctx, result) {
                    if let Some(err) = e.downcast_ref::<ForInLoopLogic>() {
                      match err {
                        ForInLoopLogic::ShouldBreak => {
                          break;
                        }
                        ForInLoopLogic::ShouldContinue => {
                          // do nothing, start the next render
                          continue;
                        }
                      };
                    } else {
                      ctx.pop_scope();
                      return Err(e);
                    }
                  }
                }
              }
            }
            Ok(())
          }
          _ => Ok(()),
        };
        // pop the scope
        ctx.pop_scope();
        // render next sibling node
        if let Some(next_node) = &for_block.next_node {
          next_node.render_block(ctx, result)?;
        }
        return data;
      }
      Block::Keyword(keyword) => {
        return match keyword.r#type {
          LoopKeyword::Break => Err(ForInLoopLogic::ShouldBreak.into()),
          LoopKeyword::Continue => Err(ForInLoopLogic::ShouldContinue.into()),
        }
      }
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
