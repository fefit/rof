use std::{
  fmt::{Display, Formatter},
  ops::Range,
  path::PathBuf,
};

use crate::{
  tmpl::node::{EndBlock, IfElseType, LoopKeyword},
  types::{Byte, CodeRange},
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
  #[error("empty expression")]
  Empty,
  #[error("invalid {0} encoding")]
  InvalidEncoding(String, usize, Vec<Byte>),
  #[error("unexpected token")]
  UnexpectedToken(usize, Vec<Byte>),
}

impl SyntaxError {
  pub fn get_info(&self) -> (CodeRange, String) {
    match self {
      SyntaxError::Empty => ((0, 0), String::from("empty expression")),
      SyntaxError::InvalidEncoding(enc_type, start_idx, bytes) => (
        (*start_idx, *start_idx + bytes.len()),
        format!(
          "invalid '{}' encoding characters '{}'",
          enc_type,
          String::from_utf8_lossy(bytes)
        ),
      ),
      SyntaxError::UnexpectedToken(start_idx, bytes) => (
        (*start_idx, *start_idx + bytes.len()),
        format!("unexpected token '{}'", String::from_utf8_lossy(bytes)),
      ),
    }
  }
}

#[derive(Error, Debug)]
pub enum ValueSerializeError {
  #[error("invalid object key")]
  InvalidObjectKey,
  #[error("serialize error: {0}")]
  Serialize(String),
  #[error("invalid bytes")]
  InvalidBytes,
}

impl SerdeSerError for ValueSerializeError {
  fn custom<T: Display>(msg: T) -> Self {
    Self::Serialize(msg.to_string())
  }
}

#[derive(Debug)]
pub enum TemplateError {
  UnexpectedLeftDelimiter(String, CodeRange),
  UnclosedCommentBlock(String, CodeRange),
  UnclosedBlock(&'static str, CodeRange),
  UnkownEndBlock(String, CodeRange),
  EmptyBlock(CodeRange),
  UnexpectedLoopKeyword(LoopKeyword, CodeRange),
  UnexpectedIfStatementFeature(IfElseType, CodeRange),
  UnexpectedEndBlock(EndBlock),
  UnmatchedRawBlock(CodeRange),
  DynamicIncludeDisabled(CodeRange),
  Runtime {
    location: CodeRange,
    source: RuntimeError,
  },
  Expression {
    location: CodeRange,
    source: SyntaxError,
  },
}

impl TemplateError {
  pub fn user_message(&self) -> String {
    match self {
      TemplateError::UnexpectedLeftDelimiter(ld, _) => {
        format!("unexpected left delimiter '{ld}'")
      }
      TemplateError::UnclosedCommentBlock(start_tag, _) => {
        format!("unclosed comment block '{start_tag}'")
      }
      TemplateError::UnclosedBlock(kind, _) => {
        format!("unclosed '{kind}' block")
      }
      TemplateError::EmptyBlock(_) => String::from("empty expression"),
      TemplateError::UnmatchedRawBlock(_) => String::from("unmatched raw block"),
      TemplateError::UnexpectedEndBlock(end_block) => {
        format!("unexpected end block '/{}'", end_block.r#type)
      }
      TemplateError::UnkownEndBlock(block_code, _) => {
        format!("unknown end block '{block_code}'")
      }
      TemplateError::UnexpectedLoopKeyword(keyword, _) => {
        format!("'{keyword}' is only valid inside {{%for ... %}}")
      }
      TemplateError::UnexpectedIfStatementFeature(ifelse_type, _) => {
        format!("'{ifelse_type}' is only valid inside {{%if ... %}}")
      }
      TemplateError::DynamicIncludeDisabled(_) => String::from(
        "dynamic include is disabled; set RofOptions.allow_dynamic_include to allow {%include(expr)%}",
      ),
      TemplateError::Expression { source, .. } => {
        format!("syntax error: {}", source.get_info().1)
      }
      TemplateError::Runtime { source, .. } => source.get_info().1,
    }
  }

  fn span(&self, src_len: usize) -> Range<usize> {
    match self {
      TemplateError::UnexpectedLeftDelimiter(_, location)
      | TemplateError::UnclosedCommentBlock(_, location)
      | TemplateError::UnclosedBlock(_, location)
      | TemplateError::UnkownEndBlock(_, location)
      | TemplateError::EmptyBlock(location)
      | TemplateError::UnmatchedRawBlock(location)
      | TemplateError::UnexpectedLoopKeyword(_, location)
      | TemplateError::UnexpectedIfStatementFeature(_, location)
      | TemplateError::DynamicIncludeDisabled(location) => clamp_span(*location, src_len),
      TemplateError::UnexpectedEndBlock(end_block) => {
        clamp_span(end_block.location, src_len)
      }
      TemplateError::Expression { location, source } => {
        let (expr_location, _) = source.get_info();
        combine_span(*location, expr_location, src_len)
      }
      TemplateError::Runtime { location, source } => {
        combine_span(*location, *source.get_info().0, src_len)
      }
    }
  }

  fn is_runtime(&self) -> bool {
    matches!(self, TemplateError::Runtime { .. })
  }

  /// Pretty-print to stderr. Libraries should call this only when the host
  /// asked for diagnostics (`RofOptions.report_errors`).
  pub fn report(&self, code: &[Byte], opt_file_path: Option<&PathBuf>) {
    let message = self.user_message();
    let code_range = self.span(code.len());
    let source = String::from_utf8_lossy(code);
    let name = opt_file_path
      .and_then(|file_path| file_path.to_str())
      .unwrap_or("code");
    let cur_file = SimpleFile::new(name, source.as_ref());
    let diagnostic = Diagnostic::error()
      .with_message(if self.is_runtime() {
        "rendering the template failed"
      } else {
        "compiling the template failed"
      })
      .with_labels(vec![Label::primary((), code_range)])
      .with_notes(vec![message]);
    let writer = StandardStream::stderr(ColorChoice::Auto);
    let config = TermConfig::default();
    let _ = term::emit_to_write_style(&mut writer.lock(), &config, &cur_file, &diagnostic);
  }
}

impl Display for TemplateError {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    f.write_str(&self.user_message())
  }
}

impl std::error::Error for TemplateError {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      TemplateError::Runtime { source, .. } => Some(source),
      TemplateError::Expression { source, .. } => Some(source),
      _ => None,
    }
  }
}

#[derive(Debug, Error)]
pub enum ForInLoopLogic {
  #[error("unexpected 'break' keyword")]
  ShouldBreak,
  #[error("unexpected 'continue' keyword")]
  ShouldContinue,
}

#[derive(Debug)]
pub enum RuntimeError {
  InvalidIncludePath(CodeRange, String),
  IncludeOutsideRoot(CodeRange, String),
  DynamicIncludeDisabled(CodeRange),
  CircleInclude(CodeRange, Vec<String>),
  OpenTemplateFail(CodeRange, String),
  GetPropertyNullish(CodeRange, String),
  SetPropertyNullish(CodeRange, String),
  UndefinedVariable(CodeRange, String),
  CallNonFunction(CodeRange, String),
  InvalidArgument(CodeRange, String),
  UnexpectedThis(CodeRange, String),
  UnexpectedValue(CodeRange, String),
  Other(Error),
}

impl From<Error> for RuntimeError {
  fn from(value: Error) -> Self {
    Self::Other(value)
  }
}

impl RuntimeError {
  pub(crate) fn get_info(&self) -> (&CodeRange, String) {
    match self {
      Self::CircleInclude(location, chains) => (
        location,
        format!(
          "circular include, with a loop path of {} -> {}",
          chains.join(" -> "),
          chains[0]
        ),
      ),
      Self::InvalidIncludePath(location, reason) => (location, reason.clone()),
      Self::IncludeOutsideRoot(location, path) => (
        location,
        format!("include path '{path}' is outside template_dir"),
      ),
      Self::DynamicIncludeDisabled(location) => (
        location,
        String::from(
          "dynamic include is disabled; set RofOptions.allow_dynamic_include to allow {%include(expr)%}",
        ),
      ),
      Self::OpenTemplateFail(location, reason) => (location, reason.clone()),
      Self::GetPropertyNullish(location, field_type) => (
        location,
        format!("cannot read a property of {field_type}"),
      ),
      Self::SetPropertyNullish(location, field_type) => (
        location,
        format!("cannot set a property of {field_type}"),
      ),
      Self::UndefinedVariable(location, var) => {
        (location, format!("the variable '{var}' is undefined"))
      }
      Self::CallNonFunction(location, val) => (
        location,
        format!("a function is required, got {val}"),
      ),
      Self::InvalidArgument(location, reason) => (location, reason.clone()),
      Self::UnexpectedThis(location, this_type) => (location, this_type.clone()),
      Self::UnexpectedValue(location, reason) => (location, reason.clone()),
      Self::Other(e) => (&(0, 0), e.to_string()),
    }
  }
}

impl Display for RuntimeError {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    f.write_str(&self.get_info().1)
  }
}

impl std::error::Error for RuntimeError {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      Self::Other(e) => Some(e.as_ref()),
      _ => None,
    }
  }
}

pub(crate) fn arg_expects(name: &str, expected: &str) -> String {
  format!("{name}() expects {expected}")
}

pub(crate) fn arg_expects_got(name: &str, expected: &str, got: &str) -> String {
  format!("{name}() expects {expected}, got {got}")
}

/// Map a render-path `anyhow` error onto `TemplateError::Runtime`.
/// Nested `TemplateError` (for example a failed `include` compile) is kept as
/// `Other` so the parent template's source span is used, not the child's.
pub(crate) fn wrap_render_error(err: Error, block_pos: CodeRange) -> TemplateError {
  match err.downcast::<RuntimeError>() {
    Ok(source) => TemplateError::Runtime {
      location: block_pos,
      source,
    },
    Err(err) => match err.downcast::<std::io::Error>() {
      Ok(io) => TemplateError::Runtime {
        location: block_pos,
        source: RuntimeError::UnexpectedValue(block_pos, io.to_string()),
      },
      Err(err) => TemplateError::Runtime {
        location: block_pos,
        source: RuntimeError::Other(err),
      },
    },
  }
}

fn clamp_span(range: CodeRange, src_len: usize) -> Range<usize> {
  if src_len == 0 {
    return 0..0;
  }
  let start = range.0.min(src_len);
  let end = range.1.min(src_len).max(start);
  if start == end {
    start..(start + 1).min(src_len)
  } else {
    start..end
  }
}

/// Merge a template-block span with an inner expression/runtime span.
/// Inner `(0, 0)` means “use the block”. If `inner.0 >= block.0` the inner
/// range is already absolute in the source.
pub(crate) fn combine_span(block: CodeRange, inner: CodeRange, src_len: usize) -> Range<usize> {
  if inner.0 == 0 && inner.1 == 0 {
    return clamp_span(block, src_len);
  }
  if inner.0 >= block.0 {
    return clamp_span(inner, src_len);
  }
  clamp_span(
    (
      block.0.saturating_add(inner.0),
      block.0.saturating_add(inner.1),
    ),
    src_len,
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde::ser::Error as SerdeSerError;

  #[test]
  fn runtime_and_serialize_error_info() {
    let unexpected = RuntimeError::UnexpectedThis((1, 2), String::from("expected string, got number"));
    assert!(unexpected.to_string().contains("expected string, got number"));
    let _ = RuntimeError::UnexpectedValue((1, 2), String::from("bad")).get_info();
    let outside = RuntimeError::IncludeOutsideRoot((1, 2), String::from("/etc/passwd"));
    assert!(outside.to_string().contains("outside template_dir"));
    let dyn_inc = RuntimeError::DynamicIncludeDisabled((1, 2));
    assert!(dyn_inc.to_string().contains("dynamic include"));
    let _ = RuntimeError::Other(anyhow::anyhow!("x")).get_info();
    let custom = ValueSerializeError::custom("nope");
    let _ = format!("{custom}");
    let empty = SyntaxError::Empty.get_info();
    assert_eq!(empty.1, "empty expression");
    let unknown = TemplateError::UnkownEndBlock(String::from("/zzz"), (0, 3));
    assert!(unknown.to_string().contains("unknown end block"));
    assert!(!unknown.to_string().contains("unkown"));
    let undef = TemplateError::Runtime {
      location: (0, 3),
      source: RuntimeError::UndefinedVariable((0, 3), String::from("gone")),
    };
    assert_eq!(undef.to_string(), "the variable 'gone' is undefined");
    assert!(!undef.to_string().contains("UndefinedVariable"));
    assert_eq!(
      RuntimeError::CallNonFunction((0, 1), String::from("number")).to_string(),
      "a function is required, got number"
    );
    assert_eq!(
      RuntimeError::GetPropertyNullish((0, 1), String::from("undefined")).to_string(),
      "cannot read a property of undefined"
    );
    let compile = TemplateError::DynamicIncludeDisabled((0, 4));
    assert!(!compile.is_runtime());
    assert!(compile.to_string().contains("dynamic include"));
    let unclosed = TemplateError::UnclosedBlock("if", (0, 8));
    assert_eq!(unclosed.to_string(), "unclosed 'if' block");
    assert!(!unclosed.is_runtime());
    unclosed.report(b"{%if(true)%}x", None);
  }

  #[test]
  fn combine_span_absolute_relative_and_empty() {
    assert_eq!(combine_span((10, 40), (0, 0), 50), 10..40);
    assert_eq!(combine_span((10, 40), (10, 20), 50), 10..20);
    assert_eq!(combine_span((10, 40), (2, 5), 50), 12..15);
    assert_eq!(combine_span((10, 40), (0, 1), 50), 10..11);
    assert_eq!(crate::types::into_range(&(1, 4)), 1..4);
  }

  #[test]
  fn arg_helpers_are_stable() {
    assert_eq!(arg_expects("map", "a function"), "map() expects a function");
    assert_eq!(
      arg_expects_got("map", "a function", "number"),
      "map() expects a function, got number"
    );
  }

  #[test]
  fn wrap_render_error_maps_io_and_runtime() {
    let rt = wrap_render_error(
      RuntimeError::UndefinedVariable((2, 4), String::from("x")).into(),
      (0, 8),
    );
    assert!(matches!(
      rt,
      TemplateError::Runtime {
        source: RuntimeError::UndefinedVariable(_, _),
        ..
      }
    ));
    let io = wrap_render_error(
      std::io::Error::new(std::io::ErrorKind::InvalidData, "unexpected keyword 'if'").into(),
      (1, 4),
    );
    match io {
      TemplateError::Runtime {
        source: RuntimeError::UnexpectedValue(_, msg),
        ..
      } => assert!(msg.contains("unexpected keyword")),
      other => panic!("unexpected {:?}", other),
    }
  }
}
