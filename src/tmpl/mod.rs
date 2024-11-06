use crate::{
  constants::RAW_BLOCK_BYTES,
  context::RofContext,
  error::{RuntimeError, SyntaxError, TemplateError},
  expr::{
    typed::{Keyword, KeywordType, TypedExpr},
    Expr,
  },
  types::{Byte, CodeRange, GenResult},
  utils::{detect_if_endblock, find_bytes_pos_in, find_end_raw_block, is_equal_bytes_trimed},
  value::ContextValueExecutor,
  RofOptions, TmplKey,
};
use anyhow::Error;
use lazy_static::lazy_static;
use node::{
  Assign, Block, Comment, EndBlock, EndBlockType, ForInBlock, IfElseBlock, IfElseType,
  Keyword as KeywordNode, LoopKeyword, Output, Text,
};
use std::{
  borrow::Cow, collections::HashMap, convert::TryFrom, io::Write, path::PathBuf, sync::Mutex,
};

lazy_static! {
  pub static ref ROF_INCLUDE_CHAINS: Mutex<IncludeChains> = Mutex::new(IncludeChains::default());
}

pub mod node;

pub fn set_include_chain(
  cur_tmpl_key: &TmplKey<'static>,
  inc_tmpl_key: &TmplKey<'static>,
  pos: &CodeRange,
) -> GenResult<()> {
  let mut include_chains = ROF_INCLUDE_CHAINS.lock().unwrap();
  include_chains.add_include(cur_tmpl_key, inc_tmpl_key, pos)
}

#[derive(Debug, Default)]
pub struct IncludeChains {
  ids: HashMap<u32, TmplKey<'static>>,
  deps: HashMap<u32, Vec<u32>>,
}

impl IncludeChains {
  pub(crate) fn calc_circle_include(
    &self,
    cur_id: u32,
    inc_id: u32,
    pos: &CodeRange,
  ) -> GenResult<()> {
    // calc if inc_id includes cur_id
    let mut chains = vec![vec![inc_id]];
    loop {
      let mut next_chains: Vec<Vec<u32>> = vec![];
      for cur_chain in &chains {
        let last_id = cur_chain.last().unwrap();
        if let Some(inc_ids) = self.deps.get(last_id) {
          for id in inc_ids {
            if id == &cur_id {
              // find circle depends
              let mut inc_chains = vec![cur_id];
              inc_chains.extend_from_slice(cur_chain);
              let circles = inc_chains
                .iter()
                .map(|id| self.ids.get(id).as_ref().unwrap().to_string())
                .collect::<Vec<String>>();
              return Err(RuntimeError::CircleInclude(*pos, circles).into());
            } else {
              // set next chain
              let mut chain = cur_chain.clone();
              chain.push(*id);
              next_chains.push(chain);
            }
          }
        }
      }
      // check if has chains
      if next_chains.is_empty() {
        break;
      }
      chains = next_chains;
    }
    Ok(())
  }
  pub fn add_include(
    &mut self,
    cur_tmpl_key: &TmplKey<'static>,
    inc_tmpl_key: &TmplKey<'static>,
    pos: &CodeRange,
  ) -> GenResult<()> {
    if cur_tmpl_key == inc_tmpl_key {
      return Err(RuntimeError::CircleInclude(*pos, vec![cur_tmpl_key.to_string()]).into());
    }
    let mut cur_id: Option<u32> = None;
    let mut inc_id: Option<u32> = None;
    // generate id to pathbuf hashmap
    for (id, path) in &self.ids {
      if cur_id.is_none() && cur_tmpl_key == path {
        cur_id = Some(*id);
        if inc_id.is_some() {
          break;
        }
      } else if inc_id.is_none() && inc_tmpl_key == path {
        inc_id = Some(*id);
        if cur_id.is_some() {
          break;
        }
      }
    }
    // get last cur path id
    let cur_id = if let Some(id) = cur_id {
      id
    } else {
      let id = self.ids.len() as u32;
      self.ids.insert(id, cur_tmpl_key.clone());
      id
    };
    // get last inc path id
    let inc_id = if let Some(id) = inc_id {
      id
    } else {
      let id = self.ids.len() as u32;
      self.ids.insert(id, inc_tmpl_key.clone());
      id
    };
    if let Some(inc_id_list) = self.deps.get_mut(&cur_id) {
      if inc_id_list.contains(&inc_id) {
        // alread exist
        return Ok(());
      }
      inc_id_list.push(inc_id);
    } else {
      // new depends
      self.deps.insert(cur_id, vec![inc_id]);
    }
    self.calc_circle_include(cur_id, inc_id, pos)
  }
}
/**
 * template
 */
#[derive(Debug, Default)]
pub struct Template<'s> {
  pub blocks: Vec<Block<'s>>,
  pub(crate) block_chains: Vec<Block<'s>>,
  pub(crate) file_path: Option<PathBuf>,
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
      block_chains: vec![],
      file_path: self.file_path,
    }
  }
  // render to vector bytes
  pub(crate) fn render<C: AsRef<[Byte]> + ?Sized>(
    &self,
    ctx: &mut RofContext,
    writer: &mut dyn Write,
    code: &'s C,
  ) -> GenResult<()> {
    if !self.blocks.is_empty() {
      let mut block_pos = self.blocks[0].get_pos();
      for block in &self.blocks {
        if let Err(err) = block.render_block(ctx, writer, &mut block_pos) {
          let last_err = if err.downcast_ref::<RuntimeError>().is_some() {
            TemplateError::Runtime {
              location: block_pos,
              source: err.downcast::<RuntimeError>().unwrap(),
            }
          } else {
            TemplateError::Runtime {
              location: block_pos,
              source: RuntimeError::Other(err),
            }
          };
          // report the error message
          last_err.report(code.as_ref(), self.file_path.as_ref());
          return Err(last_err.into());
        }
      }
    }
    Ok(())
  }
  // get last block
  pub(crate) fn get_last_block(&mut self) -> Option<&mut Block<'s>> {
    self.block_chains.last_mut().or(self.blocks.last_mut())
  }
  // add block
  #[inline]
  pub(crate) fn add_block(&mut self, block: Block<'s>) {
    if let Some(last_block) = self.get_last_block() {
      (*last_block.get_mut_next_node()) = Some(Box::new(block));
    } else {
      self.blocks.push(block);
    }
  }
  // set normal block
  pub(crate) fn set_normal_block<B: Into<Block<'s>>>(&mut self, block: B) -> GenResult<()> {
    self.add_block(block.into());
    Ok(())
  }
  // set end block
  pub(crate) fn set_end_block(&mut self, end_block: EndBlock) -> GenResult<()> {
    match end_block.r#type {
      EndBlockType::For => {
        if let Some(Block::ForInBlock(for_block)) = self.block_chains.last_mut() {
          // set block end
          for_block.is_end = true;
          // pop the for block
          let block = self.block_chains.pop().unwrap();
          // add the for block to the blocks
          self.add_block(block);
          return Ok(());
        }
        Err(TemplateError::UnexpectedEndBlock(end_block).into())
      }
      EndBlockType::If => {
        let mut next_ifelse_block: Option<Box<Block<'_>>> = None;
        while let Some(Block::IfElseBlock(mut ifelse_block)) = self.block_chains.pop() {
          // set end
          ifelse_block.is_end = true;
          // pop until meet the 'if' block
          match ifelse_block.r#type {
            IfElseType::If => {
              // set feature node
              ifelse_block.feature_node = next_ifelse_block;
              // into block
              let block = Block::from(ifelse_block);
              // add the for block to the blocks
              self.add_block(block);
              return Ok(());
            }
            IfElseType::Elseif | IfElseType::Else => {
              ifelse_block.feature_node = next_ifelse_block;
              next_ifelse_block = Some(Box::new(Block::from(ifelse_block)));
            }
          };
        }
        Err(TemplateError::UnexpectedEndBlock(end_block).into())
      }
    }
  }
  // if block
  pub(crate) fn set_if_block(&mut self, if_block: IfElseBlock<'s>) -> GenResult<()> {
    self.block_chains.push(Block::from(if_block));
    Ok(())
  }
  // elseif/else block
  pub(crate) fn set_elif_block(&mut self, elif_block: IfElseBlock<'s>) -> GenResult<()> {
    if let Some(Block::IfElseBlock(IfElseBlock {
      r#type: IfElseType::If | IfElseType::Elseif,
      ref mut is_end,
      ..
    })) = self.block_chains.last_mut()
    {
      // end the prev if/ifelse
      *is_end = true;
      // add the block the chain
      self.block_chains.push(Block::from(elif_block));
      // return
      return Ok(());
    }
    Err(TemplateError::UnexpectedIfStatementFeature(elif_block.r#type, elif_block.location).into())
  }
  // for block
  pub(crate) fn set_for_block(&mut self, for_block: ForInBlock<'s>) -> GenResult<()> {
    self.block_chains.push(Block::from(for_block));
    Ok(())
  }
  // for loop keyword: break/continue
  pub(crate) fn set_keyword_block(&mut self, keyword: KeywordNode<'s>) -> GenResult<()> {
    let mut is_in_for_block = false;
    for for_block in self.block_chains.iter_mut().rev() {
      if matches!(for_block, Block::ForInBlock(_)) {
        is_in_for_block = true;
        break;
      }
    }
    if is_in_for_block {
      let last_block = self.block_chains.last_mut().unwrap();
      (*last_block.get_mut_next_node()) = Some(Box::new(keyword.into()));
      return Ok(());
    }
    Err(TemplateError::UnexpectedLoopKeyword(keyword.r#type, keyword.location).into())
  }
}

impl<'s> TryFrom<(&'s [u8], &RofOptions, bool, Option<&PathBuf>)> for Template<'s> {
  type Error = Error;
  fn try_from(
    (code, options, use_expr, opt_file_path): (&'s [u8], &RofOptions, bool, Option<&PathBuf>),
  ) -> Result<Self, Self::Error> {
    let mut template = Template {
      file_path: opt_file_path.cloned(),
      ..Default::default()
    };
    let ld = options.left_delimiter.as_bytes();
    let rd = options.right_delimiter.as_bytes();
    let ld_len = ld.len();
    let rd_len = rd.len();
    let mut start_index = 0;
    let mut all_left_code = &code[start_index..];
    let transform_typed_expr = if use_expr {
      |typed_expr: TypedExpr<'s>| -> GenResult<(ContextValueExecutor, Option<TypedExpr<'s>>)> {
        Ok((ContextValueExecutor::default(), Some(typed_expr)))
      }
    } else {
      |typed_expr: TypedExpr<'s>| -> GenResult<(ContextValueExecutor, Option<TypedExpr<'s>>)> {
        Ok((ContextValueExecutor::try_from(typed_expr)?, None))
      }
    };
    // comment right delimiter
    let mut c_rd = vec![b'*'];
    c_rd.extend_from_slice(rd);
    loop {
      if let Some(ld_idx) = find_bytes_pos_in(all_left_code, ld) {
        let search_idx = ld_idx + ld_len;
        let next_code = &all_left_code[search_idx..];
        // add previous plain text
        if ld_idx != 0 {
          template.set_normal_block(Text {
            code: Cow::Borrowed(&all_left_code[..ld_idx]),
            location: (start_index, start_index + ld_idx),
            next_node: None,
          })?;
        }
        // first, check if is a comment block
        let is_comment = next_code.starts_with(b"*");
        if is_comment {
          let left_code = &next_code[1..];
          if let Some(rd_idx) = find_bytes_pos_in(left_code, &c_rd) {
            // set comment block
            let left_code_idx = start_index + search_idx + 1;
            let right_code_idx = left_code_idx + rd_idx;
            template.set_normal_block(Comment {
              location: (left_code_idx, right_code_idx),
              content: Cow::Borrowed(&left_code[..rd_idx]),
              next_node: None,
            })?;
            // change start_index and left code
            let done_len = search_idx + 2 + rd_idx + rd_len;
            start_index += done_len;
            all_left_code = &all_left_code[done_len..];
            // jump over the next steps
            continue;
          } else {
            return Err(
              TemplateError::UnclosedCommentBlock(
                options.left_delimiter.clone() + "*",
                (start_index + ld_idx, start_index + search_idx + 1),
              )
              .into(),
            );
          }
        }
        // otherwise, other block types
        if let Some(mut rd_idx) = find_bytes_pos_in(next_code, rd) {
          let mut seg = &next_code[..rd_idx];
          let left_code_idx = start_index + search_idx;
          let right_code_idx = left_code_idx + rd_idx;
          // check if empty expression
          if seg.iter().all(|byte| byte.is_ascii_whitespace()) {
            return Err(TemplateError::EmptyBlock((left_code_idx, right_code_idx)).into());
          }
          // check if row block
          if is_equal_bytes_trimed(seg, RAW_BLOCK_BYTES) {
            // raw block
            let left_code = &next_code[rd_idx + rd_len..];
            if let Some((eb_start_idx, eb_end_idx)) = find_end_raw_block(left_code, ld, rd) {
              let block_end_idx = search_idx + rd_idx + rd_len;
              start_index += block_end_idx;
              // find end raw block
              if eb_start_idx != 0 {
                template.set_normal_block(Text {
                  code: Cow::Borrowed(&left_code[..eb_start_idx]),
                  location: (start_index, start_index + eb_start_idx),
                  next_node: None,
                })?;
              }
              // change start_index and left code
              start_index += eb_end_idx;
              all_left_code = &all_left_code[block_end_idx + eb_end_idx..];
              continue;
            } else {
              return Err(TemplateError::UnmatchedRawBlock((left_code_idx, right_code_idx)).into());
            }
          }
          // check blocks
          if let Some(mut end_block) = detect_if_endblock(seg, || (left_code_idx, right_code_idx))?
          {
            // [/if] [/for] end block first
            end_block.location = (left_code_idx, right_code_idx);
            template.set_end_block(end_block)?;
          } else {
            // other blocks
            let mut left_code = &next_code[rd_idx + rd_len..];
            loop {
              let mut expr = Expr::new();
              match expr.parse(seg) {
                Ok(_) => {
                  // the expression is ok
                  let right_code_idx = left_code_idx + seg.len();
                  let location = (left_code_idx, right_code_idx);
                  let typed_expr = expr.typed()?;
                  match &typed_expr {
                    TypedExpr::Assign(_) => {
                      let (executor, expr) = transform_typed_expr(typed_expr)?;
                      template.set_normal_block(Assign {
                        executor,
                        expr,
                        location,
                        ..Default::default()
                      })?;
                    }
                    TypedExpr::Keyword(keyword) => match keyword.r#type {
                      KeywordType::Else => {
                        let (executor, expr) = transform_typed_expr(typed_expr)?;
                        template.set_elif_block(IfElseBlock {
                          r#type: node::IfElseType::Else,
                          is_end: false,
                          location,
                          next_node: None,
                          first_node: None,
                          feature_node: None,
                          executor,
                          expr,
                        })?;
                      }
                      KeywordType::Break => {
                        template
                          .set_keyword_block(KeywordNode::from((LoopKeyword::Break, location)))?;
                      }
                      KeywordType::Continue => {
                        template.set_keyword_block(KeywordNode::from((
                          LoopKeyword::Continue,
                          location,
                        )))?;
                      }
                      _ => {
                        let (executor, expr) = transform_typed_expr(typed_expr)?;
                        template.set_normal_block(Output {
                          is_include: false,
                          location,
                          executor,
                          expr,
                          next_node: None,
                        })?;
                      }
                    },
                    TypedExpr::Fn(func) => {
                      if let TypedExpr::Keyword(Keyword { r#type: kt, .. }) = func.name.as_ref() {
                        match kt {
                          KeywordType::If => {
                            let (executor, expr) = transform_typed_expr(typed_expr)?;
                            template.set_if_block(IfElseBlock {
                              is_end: false,
                              location,
                              executor,
                              expr,
                              r#type: IfElseType::If,
                              next_node: None,
                              first_node: None,
                              feature_node: None,
                            })?;
                          }
                          KeywordType::Elseif => {
                            let (executor, expr) = transform_typed_expr(typed_expr)?;
                            template.set_elif_block(IfElseBlock {
                              is_end: false,
                              location,
                              executor,
                              expr,
                              r#type: IfElseType::Elseif,
                              next_node: None,
                              first_node: None,
                              feature_node: None,
                            })?;
                          }
                          KeywordType::For => {
                            let (executor, expr) = transform_typed_expr(typed_expr)?;
                            template.set_for_block(ForInBlock {
                              is_end: false,
                              location,
                              executor,
                              expr,
                              first_node: None,
                              next_node: None,
                            })?;
                          }
                          _ => {
                            let is_include = matches!(kt, KeywordType::Include);
                            let (executor, expr) = transform_typed_expr(typed_expr)?;
                            template.set_normal_block(Output {
                              is_include,
                              location,
                              executor,
                              expr,
                              next_node: None,
                            })?;
                          }
                        };
                      } else {
                        let (executor, expr) = transform_typed_expr(typed_expr)?;
                        template.set_normal_block(Output {
                          is_include: false,
                          location,
                          executor,
                          expr,
                          next_node: None,
                        })?;
                      }
                    }
                    _ => {
                      let (executor, expr) = transform_typed_expr(typed_expr)?;
                      template.set_normal_block(Output {
                        is_include: false,
                        location,
                        executor,
                        expr,
                        next_node: None,
                      })?;
                    }
                  };
                  break;
                }
                Err(e) => {
                  if expr.is_wait_end {
                    if let Some(next_rd_idx) = find_bytes_pos_in(left_code, rd) {
                      let bt_rd_size = rd_len + next_rd_idx;
                      rd_idx += bt_rd_size;
                      left_code = &left_code[bt_rd_size..];
                      seg = &next_code[..rd_idx];
                      // reset expr status
                      expr.is_wait_end = false;
                      continue;
                    }
                  }
                  let expr_err = e.downcast::<SyntaxError>().unwrap();
                  return Err(
                    TemplateError::Expression {
                      location: (left_code_idx, left_code_idx + seg.len()),
                      source: expr_err,
                    }
                    .into(),
                  );
                }
              }
            }
          }
          // change start_index and left code
          let done_len = search_idx + rd_idx + rd_len;
          start_index += done_len;
          all_left_code = &all_left_code[done_len..];
        } else {
          return Err(
            TemplateError::UnexpectedLeftDelimiter(
              options.left_delimiter.clone(),
              (start_index + ld_idx, start_index + search_idx),
            )
            .into(),
          );
        }
      } else {
        // set text block
        if !all_left_code.is_empty() {
          template.set_normal_block(Text {
            code: Cow::from(all_left_code),
            location: (start_index, code.len()),
            next_node: None,
          })?;
        }
        break;
      }
    }
    Ok(template)
  }
}
