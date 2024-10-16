use std::{borrow::Cow, fmt::Display, io::Write, ops::Deref};

use crate::{
  context::RofContext,
  error::ForInLoopLogic,
  expr::typed::TypedExpr,
  types::{Byte, CodeRange, CowByteList, GenResult},
  value::{impls::Iterable, ContextValueExecutor, RofValue, Value},
};

#[derive(Debug, Default)]
pub struct Text<'s> {
  pub location: CodeRange,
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

impl Display for IfElseType {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "{}",
      match self {
        IfElseType::If => "if",
        IfElseType::Elseif => "elseif",
        IfElseType::Else => "else",
      }
    )
  }
}

#[derive(Debug, Default)]
pub struct IfElseBlock<'s> {
  pub is_end: bool,
  pub location: CodeRange,
  pub r#type: IfElseType,
  pub executor: ContextValueExecutor,
  pub expr: Option<TypedExpr<'s>>,
  pub next_node: Option<Box<Block<'s>>>,
  pub feature_node: Option<Box<Block<'s>>>,
  pub first_node: Option<Box<Block<'s>>>,
}

#[derive(Debug)]
pub enum EndBlockType {
  If,
  For,
}

impl Display for EndBlockType {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "{}",
      match self {
        EndBlockType::For => "for",
        EndBlockType::If => "if",
      }
    )
  }
}

#[derive(Debug)]
pub struct EndBlock {
  pub location: CodeRange,
  pub r#type: EndBlockType,
}

impl From<EndBlockType> for EndBlock {
  fn from(r#type: EndBlockType) -> Self {
    EndBlock {
      location: (0, 0),
      r#type,
    }
  }
}

#[derive(Debug, Default)]
pub struct ForInBlock<'s> {
  pub is_end: bool,
  pub location: CodeRange,
  pub executor: ContextValueExecutor,
  pub expr: Option<TypedExpr<'s>>,
  pub first_node: Option<Box<Block<'s>>>,
  pub next_node: Option<Box<Block<'s>>>,
}

#[derive(Debug)]
pub struct Keyword<'s> {
  pub location: CodeRange,
  pub r#type: LoopKeyword,
  pub next_node: Option<Box<Block<'s>>>,
}

#[derive(Debug)]
pub enum LoopKeyword {
  Break,
  Continue,
}

impl Display for LoopKeyword {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "{}",
      match self {
        LoopKeyword::Break => "break",
        LoopKeyword::Continue => "continue",
      }
    )
  }
}

impl<'s> From<(LoopKeyword, CodeRange)> for Keyword<'s> {
  fn from((r#type, location): (LoopKeyword, CodeRange)) -> Self {
    Keyword {
      location,
      r#type,
      next_node: None,
    }
  }
}

/**
 * Code segment
 */
#[derive(Debug)]
pub enum Block<'s> {
  Text(Text<'s>),
  Assign(Assign<'s>),
  Output(Output<'s>),
  IfElseBlock(IfElseBlock<'s>),
  ForInBlock(ForInBlock<'s>),
  Keyword(Keyword<'s>),
  Comment(Comment<'s>),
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

impl<'s> From<Comment<'s>> for Block<'s> {
  fn from(comment: Comment<'s>) -> Self {
    Block::Comment(comment)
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
        expr: None,
        ..assign
      }),
      Block::Output(output) => Block::Output(Output {
        next_node: tran_option_block_into_owned(output.next_node),
        expr: None,
        ..output
      }),
      Block::ForInBlock(for_block) => Block::ForInBlock(ForInBlock {
        first_node: tran_option_block_into_owned(for_block.first_node),
        next_node: tran_option_block_into_owned(for_block.next_node),
        expr: None,
        ..for_block
      }),
      Block::IfElseBlock(ifelse_block) => Block::IfElseBlock(IfElseBlock {
        feature_node: tran_option_block_into_owned(ifelse_block.feature_node),
        first_node: tran_option_block_into_owned(ifelse_block.first_node),
        next_node: tran_option_block_into_owned(ifelse_block.next_node),
        expr: None,
        ..ifelse_block
      }),
      Block::Keyword(keyword) => Block::Keyword(Keyword {
        next_node: tran_option_block_into_owned(keyword.next_node),
        ..keyword
      }),
      Block::Comment(comment) => Block::Comment(Comment {
        content: Cow::Owned(comment.content.into_owned()),
        next_node: tran_option_block_into_owned(comment.next_node),
        ..comment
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
      Block::Keyword(keyword) => get_linked_next_node(&mut keyword.next_node),
      Block::Comment(comment) => get_linked_next_node(&mut comment.next_node),
    }
  }
  pub(crate) fn get_pos(&self) -> CodeRange {
    match self {
      Block::Assign(assign) => assign.location,
      Block::Output(output) => output.location,
      Block::IfElseBlock(ifelse) => ifelse.location,
      Block::ForInBlock(for_in) => for_in.location,
      Block::Keyword(keyword) => keyword.location,
      Block::Text(text) => text.location,
      Block::Comment(comment) => comment.location,
    }
  }
  // render
  pub(crate) fn render_block(
    &self,
    ctx: &mut RofContext,
    buffer: &mut dyn Write,
    block_pos: &mut CodeRange,
  ) -> GenResult<()> {
    *block_pos = self.get_pos();
    match self {
      Block::Text(text) => {
        buffer.write_all(&text.code)?;
        if let Some(next_node) = &text.next_node {
          next_node.render_block(ctx, buffer, block_pos)?;
        }
      }
      Block::Assign(assign) => {
        // set scope value
        let executor = &assign.executor;
        ctx.set_assign(true);
        executor.exec(ctx, buffer)?;
        ctx.set_assign(false);
        // set new variable
        if let Some(next_node) = &assign.next_node {
          next_node.render_block(ctx, buffer, block_pos)?;
        }
      }
      Block::Output(output) => {
        let executor = &output.executor;
        let value = executor.exec(ctx, buffer)?;
        if !output.is_include {
          buffer.write_all(&value.inner_value.lock().unwrap().deref().as_bytes())?;
        }
        if let Some(next_node) = &output.next_node {
          next_node.render_block(ctx, buffer, block_pos)?;
        }
      }
      Block::IfElseBlock(ifelse_block) => {
        // add scope first
        ctx.push_scope();
        let executor = &ifelse_block.executor;
        if executor.exec(ctx, buffer)?.is_true() {
          // render child nodes
          if let Some(first_node) = &ifelse_block.first_node {
            first_node.render_block(ctx, buffer, block_pos)?;
          }
          // pop the scope values
          ctx.pop_scope();
        } else if let Some(if_feature) = &ifelse_block.feature_node {
          // pop the scope values before render next feature
          ctx.pop_scope();
          // render the feature node
          if_feature.render_block(ctx, buffer, block_pos)?;
        } else {
          // pop the scope values after if end
          ctx.pop_scope();
        }
        // always render next sibling nodes
        if let Some(next_node) = &ifelse_block.next_node {
          next_node.render_block(ctx, buffer, block_pos)?;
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
        let executor = &for_block.executor;
        let args = executor.exec(ctx, buffer)?;
        // loop
        let data = match args.inner_value.lock().unwrap().deref() {
          Value::Array(for_arr) => {
            if let Some(loop_target) = for_arr.last() {
              if loop_target.is_iterable() {
                let params_count = for_arr.len();
                let set_loop_var: Box<dyn Fn(&mut RofContext, Vec<RofValue>, usize)> =
                  match params_count {
                    2 => {
                      let value_name = for_arr[0].as_str().unwrap();
                      Box::new(
                        move |ctx: &mut RofContext, mut values: Vec<RofValue>, _: usize| {
                          ctx.set(&value_name, values.remove(0));
                        },
                      )
                    }
                    3 => {
                      let value_name = for_arr[0].as_str().unwrap();
                      let key_name = for_arr[1].as_str().unwrap();
                      Box::new(
                        move |ctx: &mut RofContext, mut values: Vec<RofValue>, _: usize| {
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
                        move |ctx: &mut RofContext, mut values: Vec<RofValue>, index: usize| {
                          ctx.set(&value_name, values.remove(0));
                          ctx.set(&key_name, values.remove(0));
                          ctx.set(&index_name, RofValue::from(index));
                        },
                      )
                    }
                    _ => unreachable!(""),
                  };
                let first_node = for_block.first_node.as_ref().unwrap();
                for (index, args) in loop_target.into_iter().enumerate() {
                  set_loop_var(ctx, args, index);
                  if let Err(e) = first_node.render_block(ctx, buffer, block_pos) {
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
          next_node.render_block(ctx, buffer, block_pos)?;
        }
        return data;
      }
      Block::Keyword(keyword) => {
        return match keyword.r#type {
          LoopKeyword::Break => Err(ForInLoopLogic::ShouldBreak.into()),
          LoopKeyword::Continue => Err(ForInLoopLogic::ShouldContinue.into()),
        }
      }
      Block::Comment(comment) => {
        // ignore comment node's content
        // just render next sibling nodes
        if let Some(next_node) = &comment.next_node {
          next_node.render_block(ctx, buffer, block_pos)?;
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
  pub location: CodeRange,
  pub executor: ContextValueExecutor,
  pub expr: Option<TypedExpr<'s>>,
  pub next_node: Option<Box<Block<'s>>>,
}

/**
 * Output
 */
#[derive(Debug, Default)]
pub struct Output<'s> {
  pub is_include: bool,
  pub location: CodeRange,
  pub executor: ContextValueExecutor,
  pub expr: Option<TypedExpr<'s>>,
  pub next_node: Option<Box<Block<'s>>>,
}

#[derive(Debug, Default)]
pub struct Comment<'s> {
  pub location: CodeRange,
  pub content: Cow<'s, [Byte]>,
  pub next_node: Option<Box<Block<'s>>>,
}
