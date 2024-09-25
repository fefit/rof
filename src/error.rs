use std::{fmt::Display, path::Path};

use crate::{
  tmpl::node::{EndBlock, IfElseType, LoopKeyword},
  types::{into_range, Byte, CodeRange},
};
use anyhow::Error;
use codespan_reporting::{
  diagnostic::{Diagnostic, Label},
  files::SimpleFile,
  term::{
    self,
    termcolor::{ColorChoice, StandardStream},
    Config as TermConfig,
  },
};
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
  #[error("{1:?} unexpected left delimiter '{0}'")]
  UnexpectedLeftDelimiter(String, CodeRange),
  #[error("{1:?} unclosed comment block '{0}'")]
  UnclosedCommentBlock(String, CodeRange),
  #[error("{1:?} unkown end block '{0}'")]
  UnkownEndBlock(String, CodeRange),
  #[error("{0:?} empty expression")]
  EmptyBlock(CodeRange),
  #[error("{1:?} unexpected loop keyword '{0}'")]
  UnexpectedLoopKeyword(LoopKeyword, CodeRange),
  #[error("{1:?} unexpected if statement feature '{0}' ")]
  UnexpectedIfStatementFeature(IfElseType, CodeRange),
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
  pub fn report(&self, code: &[Byte], maybe_file_path: Option<&Path>) {
    let mut is_runtime = false;
    let (message, code_range) = match self {
      TemplateError::UnexpectedLeftDelimiter(ld, location) => (
        format!("unexpected left delimiter '{}'", ld),
        into_range(location),
      ),
      TemplateError::UnclosedCommentBlock(start_tag, location) => (
        format!("unclosed comment block '{}'", start_tag),
        into_range(location),
      ),
      TemplateError::EmptyBlock(location) => {
        (String::from("unexpected empty block"), into_range(location))
      }
      TemplateError::UnmatchedRawBlock(location) => {
        (String::from("unmatched raw block"), into_range(location))
      }
      TemplateError::UnexpectedEndBlock(end_block) => (
        format!("unexpected end block '/{}'", end_block.r#type),
        into_range(&end_block.location),
      ),
      TemplateError::UnkownEndBlock(block_code, location) => (
        format!("unkown end block '{}'", block_code),
        into_range(location),
      ),
      TemplateError::UnexpectedLoopKeyword(keyword, location) => (
        format!(
          "unexpected keyword '{}', it only allowed appear in a 'for(.. in ..)' block",
          keyword
        ),
        into_range(location),
      ),
      TemplateError::UnexpectedIfStatementFeature(ifelse_type, location) => (
        format!("unexpected if statement feature '{}'", ifelse_type),
        into_range(location),
      ),
      TemplateError::Expression { location, source } => {
        let (expr_start_idx, info) = source.get_info();
        (
          format!("syntax error: {}", info),
          location.0 + expr_start_idx..location.1 + expr_start_idx,
        )
      }
      TemplateError::Runtime { location, source } => {
        is_runtime = true;
        let (rt_location, msg) = source.get_info();

        (
          format!("runtime error: {}", msg),
          location.0 + rt_location.0..location.0 + rt_location.1,
        )
      }
    };
    let cur_file = SimpleFile::new(
      maybe_file_path
        .map(|file_path| file_path.to_str().unwrap())
        .unwrap_or("code"),
      std::str::from_utf8(code).unwrap(),
    );
    let diagnostic = Diagnostic::error()
      .with_message(if is_runtime {
        "render template resulted in a runtime error"
      } else {
        "parsing template resulted in a parsing error"
      })
      .with_labels(vec![Label::primary((), code_range)])
      .with_notes(vec![message]);
    let writer = StandardStream::stderr(ColorChoice::Always);
    let config = TermConfig::default();
    let _ = term::emit(&mut writer.lock(), &config, &cur_file, &diagnostic);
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
  #[error("get property of {1}")]
  GetPropertyNullish(CodeRange, String),
  #[error("set property of {1}")]
  SetPropertyNullish(CodeRange, String),
  #[error("undefined variable {0}")]
  UndefinedVariable(String, CodeRange),
  #[error("unexpected {0}")]
  UnexpectedThis(String),
  #[error("")]
  UnexpectedValue(String),
  #[error("")]
  OpenTemplateFail(String),
  #[error("{0:?}")]
  Other(#[from] Error),
}

impl RuntimeError {
  pub(crate) fn get_info(&self) -> (&CodeRange, String) {
    match self {
      Self::CircleInclude(location, chains) => (
        location,
        format!("cause a circular include:{}", chains.join("->")),
      ),
      Self::GetPropertyNullish(location, field_type) => {
        (location, format!("get property of {}", field_type))
      }
      Self::SetPropertyNullish(location, field_type) => {
        (location, format!("set property of {}", field_type))
      }
      _ => (&(0, 0), String::from("")),
    }
  }
}
