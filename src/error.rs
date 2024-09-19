use std::fmt::Display;

use crate::{
  tmpl::node::{EndBlock, IfElseType, LoopKeyword},
  types::{Byte, CodeRange},
  utils::get_code_line_col,
};
use anyhow::Error;
use serde::ser::Error as SerdeSerError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SyntaxError {
  #[error("empty")]
  Empty,
  #[error("[{1}] invalid {0} encoding {2:?}")]
  InvalidEncoding(String, usize, Vec<Byte>),
  #[error("[{0}] unexpected token {1:?}")]
  UnexpectedToken(usize, Vec<Byte>),
}

impl SyntaxError {
  pub fn get_info(&self) -> (usize, String) {
    match self {
      SyntaxError::Empty => (0, String::from("empty exression")),
      SyntaxError::InvalidEncoding(enc_type, start_idx, bytes) => (
        *start_idx,
        format!(
          "invalid '{}' encoding characters '{}'",
          enc_type,
          std::str::from_utf8(bytes).unwrap()
        ),
      ),
      SyntaxError::UnexpectedToken(start_idx, bytes) => (
        *start_idx,
        format!("unexpected token '{}'", std::str::from_utf8(bytes).unwrap()),
      ),
    }
  }
}

#[derive(Error, Debug)]
pub enum ValueSerializeError {
  #[error("invalid object key")]
  InvalidObjectKey,
  #[error("serialize error:{0}")]
  Serialize(String),
  #[error("invalid bytes")]
  InvalidBytes,
}

impl SerdeSerError for ValueSerializeError {
  fn custom<T: Display>(msg: T) -> Self {
    Self::Serialize(msg.to_string())
  }
}

#[derive(Debug, Error)]
pub enum TemplateError {
  #[error("{1:?} unpaird left delimiter '{0}'")]
  UnexpectedLeftDelimiter(String, CodeRange),
  #[error("{1:?} unexpected comment block '{0}'")]
  UnexpectedCommentBlock(String, CodeRange),
  #[error("{1:?} unkown end block '{0}'")]
  UnkownEndBlock(String, CodeRange),
  #[error("{0:?} empty expression")]
  EmptyBlock(CodeRange),
  #[error("{1:?} unexpected loop keyword '{0}'")]
  UnexpectedLoopKeyword(LoopKeyword, CodeRange),
  #[error("{1:?} unexpected '{0}' block")]
  UnexpectedConditionBlock(IfElseType, CodeRange),
  #[error("unexpected end block {0:?}")]
  UnexpectedEndBlock(EndBlock),
  #[error("unmatched raw block {0:?}")]
  UnmatchedRawBlock(CodeRange),
  #[error("{location:?} runtime error: {source:?}")]
  Runtime {
    location: CodeRange,
    source: RuntimeError,
  },
  #[error("{location:?} syntax error: {source:?}")]
  Expression {
    location: CodeRange,
    source: SyntaxError,
  },
}

impl TemplateError {
  pub fn dump(&self, code: &[Byte]) {
    match self {
      TemplateError::UnexpectedLeftDelimiter(ld, location) => {
        println!(
          "{:?} unexpected left delimiter '{}'",
          get_code_line_col(code, location.0),
          ld
        );
      }
      TemplateError::UnexpectedCommentBlock(ld, location) => {
        println!(
          "{:?} unexpected comment block '{}*'",
          get_code_line_col(code, location.0),
          ld
        );
      }
      TemplateError::EmptyBlock(location) => {
        println!(
          "{:?}-{:?} unexpected empty block",
          get_code_line_col(code, location.0),
          get_code_line_col(code, location.1)
        );
      }
      TemplateError::UnmatchedRawBlock(location) => {
        println!(
          "{:?}-{:?} unmatched raw block",
          get_code_line_col(code, location.0),
          get_code_line_col(code, location.1)
        );
      }
      TemplateError::UnexpectedEndBlock(end_block) => {
        println!(
          "{:?} unexpected end block '/{}'",
          get_code_line_col(code, end_block.location.0),
          end_block.r#type
        );
      }
      TemplateError::UnkownEndBlock(block_code, location) => {
        println!(
          "{:?} unexpected end block '{}'",
          get_code_line_col(code, location.0),
          block_code
        );
      }
      TemplateError::UnexpectedLoopKeyword(keyword, location) => {
        println!(
          "{:?} unexpected keyword '{}', it only allowed appear in a 'for .. in ..' block",
          get_code_line_col(code, location.0),
          keyword
        );
      }
      TemplateError::UnexpectedConditionBlock(ifelse_type, location) => {
        println!(
          "{:?} unexpected condition feature '{}'",
          get_code_line_col(code, location.0),
          ifelse_type
        );
      }
      TemplateError::Expression { location, source } => {
        let (expr_start_idx, info) = source.get_info();
        println!(
          "{:?} syntax error: {}",
          get_code_line_col(code, location.0 + expr_start_idx),
          info
        );
      }
      TemplateError::Runtime { location, source } => {
        let (start_idx, end_idx) = *location;
        println!(
          "{:?} runtime error: {:?} when execute the code '{}'",
          get_code_line_col(code, start_idx),
          source,
          std::str::from_utf8(&code[start_idx..end_idx]).unwrap()
        );
      }
    };
  }
}

#[derive(Debug, Error)]
pub enum ForInLoopLogic {
  #[error("unexpected 'break' keyword")]
  ShouldBreak,
  #[error("unexpected 'continue' keyword")]
  ShouldContinue,
}

#[derive(Debug, Error)]
pub enum RuntimeError {
  #[error("cicle include: chains {0:?}")]
  CircleInclude(CodeRange, Vec<String>),
  #[error("call non function")]
  CallNonFunction(CodeRange),
  #[error("invalid include path argument")]
  InvalidIncludePath(CodeRange, String),
  #[error("invalid regexp")]
  InvalidRegExpContext,
  #[error("invalid parameter '{0}'")]
  InvalidArgument(String),
  #[error("get property of {0}")]
  GetPropertyNullish(String, CodeRange),
  #[error("set property of {0}")]
  SetPropertyNullish(String, CodeRange),
  #[error("undefined variable {0}")]
  UndefinedVariable(String, CodeRange),
  #[error("unexpected {0}")]
  UnexpectedThis(String),
  #[error("")]
  UnexpectedValue(String),
  #[error("{0:?}")]
  Other(#[from] Error),
}
