use std::{collections::HashMap, path::PathBuf};

use anyhow::Error;
use node::{Assign, Block, EndBlock, IfElseBlock, IfElseType, KeywordBlock, Output, Text};

use crate::{
  error::TemplateError,
  expr::{
    typed::{KeywordType, TypedExpr},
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

  pub(crate) fn set_assign_block(&mut self, assign: Block<'s>) -> GenResult<()> {
    Ok(())
  }
  pub(crate) fn set_end_block(&mut self, end_block: EndBlock) -> GenResult<()> {
    Ok(())
  }

  pub(crate) fn set_if_block(&mut self, if_block: Block<'s>) -> GenResult<()> {
    Ok(())
  }

  pub(crate) fn set_elif_block(&mut self, if_block: Block<'s>) -> GenResult<()> {
    Ok(())
  }
  pub(crate) fn set_else_block(&mut self, else_block: Block<'s>) -> GenResult<()> {
    Ok(())
  }

  pub(crate) fn set_output_block(&mut self, output_block: Block<'s>) -> GenResult<()> {
    Ok(())
  }

  pub(crate) fn set_keyword_block(&mut self, keyword_block: Block<'s>) -> GenResult<()> {
    Ok(())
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
    loop {
      let left_code = &code[start_index..];
      if let Some(ld_idx) = find_bytes_pos_in(left_code, ld) {
        if ld_idx != 0 {
          // normal text
        }
        let start_idx = ld_idx + ld_len;
        let next_code = &left_code[start_idx..];
        if let Some(mut rd_idx) = find_bytes_pos_in(next_code, rd) {
          let mut seg = &next_code[..rd_idx];
          if seg.iter().all(|byte| byte.is_ascii_whitespace()) {
            return Err(TemplateError::EmptyExpression.into());
          }
          if let Some(end_block) = detect_if_endblock(seg)? {
            // end block
            template.set_end_block(end_block)?;
          } else {
            let mut left_code = &next_code[rd_idx + rd_len..];
            let mut expr = Expr::new();
            loop {
              match expr.parse(seg) {
                Ok(_) => {
                  //
                  let typed_expr = expr.typed()?;
                  let block = match &typed_expr {
                    TypedExpr::Assign(_) => {
                      template.set_assign_block(Block::Assign(Assign {
                        executor: typed_expr.try_into()?,
                        ..Default::default()
                      }))?;
                    }
                    TypedExpr::Keyword(keyword) => match keyword.r#type {
                      KeywordType::Else => {
                        template.set_else_block(Block::IfElse(IfElseBlock {
                          executor: typed_expr.try_into()?,
                          r#type: node::IfElseType::Else,
                          next_node: None,
                          start_idx: typed_expr.start_index(),
                        }));
                      }
                      KeywordType::Break => {
                        template.set_keyword_block(Block::Keyword(KeywordBlock::Break))?;
                      }
                      KeywordType::Continue => {
                        template.set_keyword_block(Block::Keyword(KeywordBlock::Continue))?;
                      }
                      _ => {
                        template.set_output_block(Block::Output(Output {
                          executor: typed_expr.try_into()?,
                          next_node: None,
                        }));
                      }
                    },
                    TypedExpr::Fn(func) => {
                      if matches!(func.name.as_ref(), TypedExpr::Keyword(KeywordType::If)) {
                        template.set_if_block(Block::IfElse(IfElseBlock {
                          start_idx: typed_expr.start_index(),
                          executor: typed_expr.try_into()?,
                          r#type: IfElseType::If,
                          next_node: None,
                        }))?;
                      } else if matches!(&func.name, TypedExpr::Keyword(KeywordType::Elseif)) {
                        template.set_elif_block(Block::IfElse(IfElseBlock {
                          start_idx: typed_expr.start_index(),
                          executor: typed_expr.try_into()?,
                          r#type: IfElseType::Elseif,
                          next_node: None,
                        }))?;
                      } else {
                        template.set_output_block(Block::Output(Output {
                          executor: typed_expr.try_into()?,
                          next_node: None,
                        }))?;
                      }
                    }
                    _ => {
                      template.set_output_block(Block::Output(Output {
                        executor: typed_expr.try_into()?,
                        next_node: None,
                      }))?;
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
                      expr.is_in_string = false;
                      seg = &next_code[..rd_idx];
                      continue;
                    }
                  }
                  return Err(TemplateError::UnpairdLeftDelimiter.into());
                }
              }
            }
          }
        } else {
          return Err(TemplateError::UnpairdLeftDelimiter.into());
        }
      } else {
        break;
      }
    }

    Ok(template)
  }
}
