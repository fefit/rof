use std::{borrow::Cow, collections::HashMap, path::PathBuf};

use anyhow::Error;
use node::{
  Assign, Block, EndBlock, ForInBlock, IfElseBlock, IfElseType, Keyword as KeywordNode,
  LoopKeyword, Output, Text,
};

use crate::{
  error::TemplateError,
  expr::{
    typed::{BooleanLiteral, Keyword, KeywordType, TypedExpr},
    Expr,
  },
  types::{Byte, GenResult},
  utils::{detect_if_endblock, find_bytes_pos_in},
  value::ContextValueExecutor,
  ROF_CONFIG,
};

pub mod node;

pub struct IncludeChains {
  ids: HashMap<u32, PathBuf>,
  deps: HashMap<u32, Vec<u32>>,
}

impl IncludeChains {
  pub fn calc_circle_include(&self, cur_id: u32, inc_id: u32) -> GenResult<()> {
    // calc if inc_id includes cur_id
    let mut chains = vec![vec![inc_id]];
    loop {
      let mut next_chains: Vec<Vec<u32>> = vec![vec![]];
      for cur_chain in &chains {
        let last_id = cur_chain.last().unwrap();
        if let Some(inc_ids) = self.deps.get(last_id) {
          for id in inc_ids {
            if id == &cur_id {
              // find circle depends
              return Err(TemplateError::CircleInclude.into());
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
  pub fn add_include(&mut self, cur_path: &PathBuf, inc_path: &PathBuf) -> GenResult<()> {
    let mut cur_id: Option<u32> = None;
    let mut inc_id: Option<u32> = None;
    // generate id to pathbuf hashmap
    for (id, path) in &self.ids {
      if cur_id.is_none() && cur_path == path {
        cur_id = Some(*id);
        if inc_id.is_some() {
          break;
        }
      } else if inc_id.is_none() && inc_path == path {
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
      self.ids.insert(id, cur_path.clone());
      id
    };
    // get last inc path id
    let inc_id = if let Some(id) = inc_id {
      id
    } else {
      let id = self.ids.len() as u32;
      self.ids.insert(id, inc_path.clone());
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
    self.calc_circle_include(cur_id, inc_id)
  }
}
/**
 * template
 */
#[derive(Debug, Default)]
pub struct Template<'s> {
  pub pathbuf: PathBuf,
  pub include_pathbuf: Vec<PathBuf>,
  pub blocks: Vec<Block<'s>>,
  pub(crate) block_chains: Vec<Block<'s>>,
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
      ..self
    }
  }
  pub(crate) fn get_last_block(&mut self) -> Option<&mut Block<'s>> {
    self.block_chains.last_mut().or(self.blocks.last_mut())
  }
  // add text block
  pub(crate) fn set_text_block(&mut self, text: Text<'s>) -> GenResult<()> {
    let block = text.into();
    if let Some(last_block) = self.get_last_block() {
      (*last_block.get_mut_next_node()) = Some(Box::new(block));
    } else {
      self.blocks.push(block);
    }
    Ok(())
  }
  // add assign block
  pub(crate) fn set_assign_block(&mut self, assign: Assign<'s>) -> GenResult<()> {
    let block = assign.into();
    if let Some(last_block) = self.get_last_block() {
      (*last_block.get_mut_next_node()) = Some(Box::new(block));
    } else {
      self.blocks.push(block);
    }
    Ok(())
  }
  pub(crate) fn set_end_block(&mut self, end_block: EndBlock) -> GenResult<()> {
    println!("set end block{:?}", end_block);
    Ok(())
  }
  // if block
  pub(crate) fn set_if_block(&mut self, if_block: IfElseBlock<'s>) -> GenResult<()> {
    println!("set if block:{:?}", if_block);
    Ok(())
  }
  // elseif block
  pub(crate) fn set_elif_block(&mut self, elif_block: IfElseBlock<'s>) -> GenResult<()> {
    println!("set else if block:{:?}", elif_block);
    Ok(())
  }
  // else block
  pub(crate) fn set_else_block(&mut self, else_block: IfElseBlock<'s>) -> GenResult<()> {
    Ok(())
  }
  // for block
  pub(crate) fn set_for_block(&mut self, for_block: ForInBlock<'s>) -> GenResult<()> {
    Ok(())
  }
  // add output block
  pub(crate) fn set_output_block(&mut self, output: Output<'s>) -> GenResult<()> {
    let block = output.into();
    if let Some(last_block) = self.get_last_block() {
      (*last_block.get_mut_next_node()) = Some(Box::new(block));
    } else {
      self.blocks.push(block);
    }
    Ok(())
  }
  // for loop keyword: break/continue
  pub(crate) fn set_keyword_block(&mut self, keyword: KeywordNode<'s>) -> GenResult<()> {
    if let Some(last_block) = self.block_chains.last_mut() {
      if matches!(last_block, Block::For(_)) {
        (*last_block.get_mut_next_node()) = Some(Box::new(keyword.into()));
      }
    }
    Err(TemplateError::UnexpectedLoopKeyword.into())
  }
}

impl<'s> TryFrom<&'s [u8]> for Template<'s> {
  type Error = Error;
  fn try_from(code: &'s [u8]) -> Result<Self, Self::Error> {
    let config = ROF_CONFIG.lock().unwrap();
    let mut template = Template::default();
    let ld = config.left_delimiter.as_ref().unwrap().as_bytes();
    let rd = config.right_delimiter.as_ref().unwrap().as_bytes();
    let ld_len = ld.len();
    let rd_len = rd.len();
    let mut start_index = 0;
    let mut all_left_code = &code[start_index..];
    loop {
      if let Some(ld_idx) = find_bytes_pos_in(all_left_code, ld) {
        let search_idx = ld_idx + ld_len;
        let next_code = &all_left_code[search_idx..];
        if let Some(mut rd_idx) = find_bytes_pos_in(next_code, rd) {
          let mut seg = &next_code[..rd_idx];
          // check if empty expression
          if seg.iter().all(|byte| byte.is_ascii_whitespace()) {
            return Err(TemplateError::EmptyExpression.into());
          }
          // check if /if or /for end block first
          if let Some(end_block) = detect_if_endblock(seg)? {
            // end block
            if ld_idx != 0 {
              template.set_text_block(Text {
                code: Cow::Borrowed(&all_left_code[..ld_idx]),
                start_idx: start_index,
                end_idx: start_index + ld_idx,
                next_node: None,
              })?;
            }
            template.set_end_block(end_block)?;
          } else {
            let mut left_code = &next_code[rd_idx + rd_len..];
            let mut expr = Expr::new();
            loop {
              match expr.parse(seg) {
                Ok(_) => {
                  if ld_idx != 0 {
                    template.set_text_block(Text {
                      code: Cow::Borrowed(&all_left_code[..ld_idx]),
                      start_idx: start_index,
                      end_idx: start_index + ld_idx,
                      next_node: None,
                    })?;
                  }
                  // the expression is ok
                  let typed_expr = expr.typed()?;
                  match &typed_expr {
                    TypedExpr::Assign(_) => {
                      template.set_assign_block(Assign {
                        executor: typed_expr.try_into()?,
                        ..Default::default()
                      })?;
                    }
                    TypedExpr::Keyword(keyword) => match keyword.r#type {
                      KeywordType::Else => {
                        let start_idx = typed_expr.start_index();
                        template.set_else_block(IfElseBlock {
                          r#type: node::IfElseType::Else,
                          is_end: false,
                          next_node: None,
                          first_node: None,
                          start_idx,
                          executor: TypedExpr::Bool(BooleanLiteral {
                            start_idx,
                            end_idx: start_idx + 4,
                            value: true,
                          })
                          .try_into()?,
                        })?;
                      }
                      KeywordType::Break => {
                        template.set_keyword_block(KeywordNode::from((
                          LoopKeyword::Break,
                          start_index,
                        )))?;
                      }
                      KeywordType::Continue => {
                        template.set_keyword_block(KeywordNode::from((
                          LoopKeyword::Continue,
                          start_index,
                        )))?;
                      }
                      _ => {
                        template.set_output_block(Output {
                          executor: typed_expr.try_into()?,
                          next_node: None,
                        })?;
                      }
                    },
                    TypedExpr::Fn(func) => {
                      if matches!(
                        func.name.as_ref(),
                        TypedExpr::Keyword(Keyword {
                          r#type: KeywordType::If,
                          ..
                        })
                      ) {
                        template.set_if_block(IfElseBlock {
                          is_end: false,
                          start_idx: typed_expr.start_index(),
                          executor: typed_expr.try_into()?,
                          r#type: IfElseType::If,
                          next_node: None,
                          first_node: None,
                        })?;
                      } else if matches!(
                        func.name.as_ref(),
                        TypedExpr::Keyword(Keyword {
                          r#type: KeywordType::Elseif,
                          ..
                        })
                      ) {
                        template.set_elif_block(IfElseBlock {
                          is_end: false,
                          start_idx: typed_expr.start_index(),
                          executor: typed_expr.try_into()?,
                          r#type: IfElseType::Elseif,
                          next_node: None,
                          first_node: None,
                        })?;
                      } else if matches!(
                        func.name.as_ref(),
                        TypedExpr::Keyword(Keyword {
                          r#type: KeywordType::For,
                          ..
                        })
                      ) {
                        template.set_for_block(ForInBlock {
                          is_end: false,
                          start_idx: typed_expr.start_index(),
                          executor: typed_expr.try_into()?,
                          first_node: None,
                          next_node: None,
                        })?;
                      } else {
                        template.set_output_block(Output {
                          executor: typed_expr.try_into()?,
                          next_node: None,
                        })?;
                      }
                    }
                    _ => {
                      template.set_output_block(Output {
                        executor: typed_expr.try_into()?,
                        next_node: None,
                      })?;
                    }
                  };
                  break;
                }
                Err(e) => {
                  if expr.is_in_string {
                    if let Some(next_rd_idx) = find_bytes_pos_in(left_code, rd) {
                      let bt_rd_size = rd_len + next_rd_idx;
                      rd_idx += bt_rd_size;
                      left_code = &left_code[bt_rd_size..];
                      seg = &next_code[..rd_idx];
                      // reset expr status
                      expr.is_in_string = false;
                      continue;
                    }
                  }
                  return Err(TemplateError::UnpairdLeftDelimiter.into());
                }
              }
            }
          }
          // change start_index and left code
          let done_len = search_idx + rd_idx + rd_len;
          start_index += done_len;
          all_left_code = &all_left_code[done_len..];
        } else {
          return Err(TemplateError::UnpairdLeftDelimiter.into());
        }
      } else {
        // set text block
        if !all_left_code.is_empty() {
          template.set_text_block(Text {
            code: Cow::from(all_left_code),
            start_idx: start_index,
            end_idx: code.len(),
            next_node: None,
          })?;
        }
        break;
      }
    }
    Ok(template)
  }
}
