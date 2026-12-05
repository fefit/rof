use crate::{
  constants::RAW_BLOCK_BYTES,
  context::RofContext,
  escape::AutoEscape,
  error::{wrap_render_error, SyntaxError, TemplateError},
  expr::{
    token::set_escape_bytes_value,
    typed::{FunctionCall, KeywordType, StringLiteral, TypedExpr},
    Expr,
  },
  types::{CodeRange, GenResult},
  utils::{detect_if_endblock, find_bytes_pos_in, find_end_raw_block, is_equal_bytes_trimed},
  value::{ContextValueExecutor, RofStr},
  RofOptions,
};
use std::convert::TryFrom;
use node::{EndBlockType, IfElseType, LoopKeyword};
use std::{collections::HashMap, io::Write, path::PathBuf, sync::Arc};

pub(crate) mod code;
mod fast;
pub mod node;
mod path;
pub(crate) mod store;

pub(crate) struct DynWriter<'a>(pub &'a mut dyn Write);

impl Write for DynWriter<'_> {
  fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
    self.0.write(buf)
  }
  fn flush(&mut self) -> std::io::Result<()> {
    self.0.flush()
  }
}

/**
 * Frozen compiled template. The source bytes are kept so text nodes can be
 * reproduced from spans, and so runtime errors can be reported.
 */
#[derive(Debug)]
pub struct Template {
  pub(crate) file_path: Option<PathBuf>,
  pub(crate) source: Arc<[u8]>,
  pub(crate) auto_escape: AutoEscape,
  pub(crate) code: Vec<code::Instr>,
  pub(crate) has_include: bool,
  pub(crate) needs_attach: bool,
  pub(crate) is_linear: bool,
}

impl Default for Template {
  fn default() -> Self {
    Template {
      file_path: None,
      source: Arc::from(Vec::<u8>::new()),
      auto_escape: AutoEscape::None,
      code: Vec::new(),
      has_include: false,
      needs_attach: false,
      is_linear: true,
    }
  }
}

impl Template {
  pub(crate) fn render<W: Write>(
    &self,
    ctx: &mut RofContext,
    writer: &mut W,
  ) -> GenResult<()> {
    ctx.auto_escape = self.auto_escape;
    let run_result = if self.is_linear {
      code::run_linear(&self.code, &self.source, ctx, writer)
    } else {
      code::run(&self.code, &self.source, ctx, writer)
    };
    if let Err(err) = run_result {
      let last_err = wrap_render_error(err, *ctx.get_position());
      if ctx.rof_options.report_errors {
        last_err.report(&self.source, self.file_path.as_ref());
      }
      return Err(last_err.into());
    }
    Ok(())
  }
  pub(crate) fn compile(
    source: Arc<[u8]>,
    options: &RofOptions,
    opt_file_path: Option<&PathBuf>,
    auto_escape: AutoEscape,
    named: Option<&HashMap<RofStr, Arc<Template>>>,
  ) -> GenResult<Self> {
    let code: &[u8] = source.as_ref();
    let mut emit = code::Emitter::new(named, auto_escape);
    emit.allow_dynamic_include = options.allow_dynamic_include;
    let ld = options.left_delimiter.as_bytes();
    let rd = options.right_delimiter.as_bytes();
    let ld_len = ld.len();
    let rd_len = rd.len();
    let mut start_index = 0;
    let mut all_left_code = &code[start_index..];
    let mut c_rd = vec![b'*'];
    c_rd.extend_from_slice(rd);
    loop {
      if let Some(ld_idx) = find_bytes_pos_in(all_left_code, ld) {
        let search_idx = ld_idx + ld_len;
        let next_code = &all_left_code[search_idx..];
        if ld_idx != 0 {
          emit.emit_text((start_index, start_index + ld_idx));
        }
        let is_comment = next_code.starts_with(b"*");
        if is_comment {
          let left_code = &next_code[1..];
          if let Some(rd_idx) = find_bytes_pos_in(left_code, &c_rd) {
            let done_len = search_idx + 2 + rd_idx + rd_len;
            start_index += done_len;
            all_left_code = &all_left_code[done_len..];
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
        if let Some(mut rd_idx) = find_bytes_pos_in(next_code, rd) {
          let mut seg = &next_code[..rd_idx];
          let left_code_idx = start_index + search_idx;
          let right_code_idx = left_code_idx + rd_idx;
          if seg.iter().all(|byte| byte.is_ascii_whitespace()) {
            return Err(TemplateError::EmptyBlock((left_code_idx, right_code_idx)).into());
          }
          if is_equal_bytes_trimed(seg, RAW_BLOCK_BYTES) {
            let left_code = &next_code[rd_idx + rd_len..];
            if let Some((eb_start_idx, eb_end_idx)) = find_end_raw_block(left_code, ld, rd) {
              let block_end_idx = search_idx + rd_idx + rd_len;
              start_index += block_end_idx;
              if eb_start_idx != 0 {
                emit.emit_text((start_index, start_index + eb_start_idx));
              }
              start_index += eb_end_idx;
              all_left_code = &all_left_code[block_end_idx + eb_end_idx..];
              continue;
            } else {
              return Err(TemplateError::UnmatchedRawBlock((left_code_idx, right_code_idx)).into());
            }
          }
          if let Some(mut end_block) = detect_if_endblock(seg, || (left_code_idx, right_code_idx))?
          {
            end_block.location = (left_code_idx, right_code_idx);
            match end_block.r#type {
              EndBlockType::If => emit.emit_end_if(end_block)?,
              EndBlockType::For => emit.emit_end_for(end_block)?,
            }
          } else {
            let mut left_code = &next_code[rd_idx + rd_len..];
            loop {
              let location = (left_code_idx, left_code_idx + seg.len());
              if let Some(fast) = fast::try_fast_emit(&mut emit, seg, location) {
                fast?;
                break;
              }
              let mut expr = Expr::new();
              match expr.parse(seg) {
                Ok(_) => {
                  let typed_expr = expr.typed()?;
                  emit_statement(&mut emit, typed_expr, location)?;
                  break;
                }
                Err(e) => {
                  if expr.is_wait_end {
                    if let Some(next_rd_idx) = find_bytes_pos_in(left_code, rd) {
                      let bt_rd_size = rd_len + next_rd_idx;
                      rd_idx += bt_rd_size;
                      left_code = &left_code[bt_rd_size..];
                      seg = &next_code[..rd_idx];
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
        if !all_left_code.is_empty() {
          emit.emit_text((start_index, code.len()));
        }
        break;
      }
    }
    let emitted = emit.finish()?;
    Ok(Template {
      file_path: opt_file_path.cloned(),
      source,
      auto_escape,
      code: emitted.code,
      has_include: emitted.has_include,
      needs_attach: emitted.needs_attach,
      is_linear: emitted.is_linear,
    })
  }
}

fn emit_statement(
  emit: &mut code::Emitter<'_>,
  typed_expr: TypedExpr<'_>,
  location: CodeRange,
) -> GenResult<()> {
  match typed_expr {
    TypedExpr::Assign(_) => {
      emit.emit_assign(ContextValueExecutor::try_from(typed_expr)?);
    }
    TypedExpr::Keyword(keyword) => match keyword.r#type {
      KeywordType::Else => {
        emit.emit_if(ContextValueExecutor::default(), IfElseType::Else, location)?;
      }
      KeywordType::Break => {
        emit.emit_loop_kw(LoopKeyword::Break, location)?;
      }
      KeywordType::Continue => {
        emit.emit_loop_kw(LoopKeyword::Continue, location)?;
      }
      _ => {
        emit.emit_output(ContextValueExecutor::try_from(TypedExpr::Keyword(keyword))?, false);
      }
    },
    TypedExpr::Fn(func) => {
      let kt = if let TypedExpr::Keyword(kw) = func.name.as_ref() {
        Some(kw.r#type)
      } else {
        None
      };
      match kt {
        Some(KeywordType::If) => {
          emit.emit_if(compile_call_cond(func)?, IfElseType::If, location)?;
        }
        Some(KeywordType::Elseif) => {
          emit.emit_if(compile_call_cond(func)?, IfElseType::Elseif, location)?;
        }
        Some(KeywordType::For) => {
          emit.emit_for(compile_call_cond(func)?);
        }
        Some(KeywordType::Include) => compile_include(emit, func, location)?,
        _ => {
          emit.emit_output(ContextValueExecutor::try_from(TypedExpr::Fn(func))?, false);
        }
      }
    }
    other => {
      emit.emit_output(ContextValueExecutor::try_from(other)?, false);
    }
  }
  Ok(())
}

fn compile_call_cond(mut func: FunctionCall<'_>) -> GenResult<ContextValueExecutor> {
  if func.args.len() == 1 {
    ContextValueExecutor::try_from(func.args.pop().unwrap())
  } else {
    ContextValueExecutor::try_from(TypedExpr::Fn(func))
  }
}

fn compile_include(
  emit: &mut code::Emitter<'_>,
  mut func: FunctionCall<'_>,
  location: CodeRange,
) -> GenResult<()> {
  if func.args.is_empty() {
    emit.emit_output(ContextValueExecutor::try_from(TypedExpr::Fn(func))?, true);
    return Ok(());
  }
  let name = match func.args.remove(0) {
    TypedExpr::String(lit) => string_lit_to_rofstr(&lit),
    other => {
      if !emit.allow_dynamic_include {
        return Err(TemplateError::DynamicIncludeDisabled(location).into());
      }
      func.args.insert(0, other);
      emit.emit_output(ContextValueExecutor::try_from(TypedExpr::Fn(func))?, true);
      return Ok(());
    }
  };
  let data = if func.args.is_empty() {
    None
  } else {
    Some(ContextValueExecutor::try_from(func.args.remove(0))?)
  };
  emit.emit_include(name, data, location);
  Ok(())
}

fn string_lit_to_rofstr(lit: &StringLiteral<'_>) -> RofStr {
  let mut cur = String::new();
  for escape_bytes in &lit.segments {
    set_escape_bytes_value(&mut cur, escape_bytes);
  }
  RofStr::from(cur)
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::Write;

  #[test]
  fn dyn_writer_write_and_flush() {
    let mut buf = vec![];
    {
      let mut w = DynWriter(&mut buf);
      w.write_all(b"hi").unwrap();
      w.flush().unwrap();
    }
    assert_eq!(&buf, b"hi");
  }

  #[test]
  fn emit_statement_keywords_and_include() {
    use crate::expr::typed::{FunctionCall, Keyword, KeywordType, NumberLiteral, NumberValue, TypedExpr};
    let mut emit = code::Emitter::new(None, AutoEscape::None);
    let loc = (0, 1);
    for kw in [
      KeywordType::Else,
      KeywordType::Break,
      KeywordType::Continue,
      KeywordType::Null,
    ] {
      let _ = emit_statement(
        &mut emit,
        TypedExpr::Keyword(Keyword {
          r#type: kw,
          start_idx: 0,
          end_idx: 4,
        }),
        loc,
      );
    }
    let include = FunctionCall {
      optional: false,
      anonymous: false,
      end_idx: 8,
      name: Box::new(TypedExpr::Keyword(Keyword {
        r#type: KeywordType::Include,
        start_idx: 0,
        end_idx: 7,
      })),
      args: vec![],
    };
    let _ = compile_include(&mut emit, include, loc);
    let include_dyn = FunctionCall {
      optional: false,
      anonymous: false,
      end_idx: 8,
      name: Box::new(TypedExpr::Keyword(Keyword {
        r#type: KeywordType::Include,
        start_idx: 0,
        end_idx: 7,
      })),
      args: vec![TypedExpr::Number(NumberLiteral {
        value: NumberValue::Int(1),
        start_idx: 8,
        end_idx: 9,
      })],
    };
    let _ = compile_include(&mut emit, include_dyn, loc);
    let include_str = FunctionCall {
      optional: false,
      anonymous: false,
      end_idx: 12,
      name: Box::new(TypedExpr::Keyword(Keyword {
        r#type: KeywordType::Include,
        start_idx: 0,
        end_idx: 7,
      })),
      args: vec![TypedExpr::String(crate::expr::token::StringToken {
        start_idx: 8,
        end_idx: 11,
        quote: b'\'',
        segments: vec![(
          crate::expr::token::EscapeCharacter::None,
          std::borrow::Cow::Borrowed(&b"x"[..]),
        )],
      })],
    };
    let _ = compile_include(&mut emit, include_str, loc);
    let call = FunctionCall {
      optional: false,
      anonymous: false,
      end_idx: 3,
      name: Box::new(TypedExpr::Keyword(Keyword {
        r#type: KeywordType::Undefined,
        start_idx: 0,
        end_idx: 1,
      })),
      args: vec![],
    };
    let _ = emit_statement(&mut emit, TypedExpr::Fn(call), loc);
  }
}
