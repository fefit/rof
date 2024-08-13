use std::fmt::Display;

use crate::{
  tmpl::node::{EndBlock, IfElseType, LoopKeyword},
  types::{Byte, CodeRange},
};
use serde::ser::Error as SerdeSerError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SyntaxError {
  #[error("empty")]
  Empty,
  #[error("wrong utf8 charcter")]
  WrontUtf8Character,
  #[error("invalid string escape")]
  InvalidStringEscapeSequence,
  #[error("invalid number {0}")]
  InvalidNumberDigits(String),
  #[error("unrecognized {0}")]
  UnrecognizedToken(String),
  #[error("unmatched operator {0}")]
  UnmatchedOperator(String),
  #[error("unexpected operator {0}")]
  UnexpectedOperator(String),
  #[error("unexpected token '{0}'")]
  UnexpectedToken(String),

  #[error("invalid function call")]
  InvalidFunctionCall,
  #[error("{0} can only used for statement")]
  InvalidKeyword(String),
  #[error("{0} invalid statement")]
  InvalidStatement(String),
  #[error("invalid object value")]
  InvalidObjectValue,
  #[error("invalid object key")]
  InvalidObjectKey,
  #[error("unclosed token {0}")]
  UnclosedToken(usize, Vec<Byte>),
  #[error("")]
  Unexpected(usize, Vec<Byte>),
  #[error("")]
  UnexpectedFuncParameters,
  #[error("")]
  FuncParameterMustBeIdent(CodeRange),
}

#[derive(Error, Debug)]
pub enum ExprExecError {
  #[error("{0} is not a function")]
  NotFunction(String),
  #[error("")]
  FuncParameterNotIdent,
  #[error("")]
  ArrayMethodNonFuncArg,
}

#[derive(Error, Debug)]
pub enum ValueSerializeError {
  #[error("")]
  InvalidObjectKey,
  #[error("")]
  Serialize(String),
  #[error("")]
  InvalidBytes,
}

impl SerdeSerError for ValueSerializeError {
  fn custom<T: Display>(msg: T) -> Self {
    Self::Serialize(msg.to_string())
  }
}

#[derive(Debug, Error)]
pub enum TemplateError {
  #[error("unpaird left delimiter")]
  UnexpectedLeftDelimiter(String, CodeRange),
  #[error("unkown end block")]
  UnkownEndBlock(String, CodeRange),
  #[error("empty expression")]
  EmptyBlock(CodeRange),
  #[error("unexpected loop keyword")]
  UnexpectedLoopKeyword(LoopKeyword, CodeRange),
  #[error("unexpected elseif/else block")]
  UnexpectedConditionBlock(IfElseType, CodeRange),
  #[error("unexpected end block")]
  UnexpectedEndBlock(EndBlock),
  #[error("")]
  Runtime {
    location: CodeRange,
    source: RuntimeError,
  },
  #[error("")]
  Expression {
    location: CodeRange,
    source: SyntaxError,
  },
}

#[derive(Debug, Error)]
pub enum ForInLoopLogic {
  #[error("")]
  ShouldBreak,
  #[error("")]
  ShouldContinue,
}

#[derive(Debug, Error)]
pub enum CallProtoFn {
  #[error("")]
  StringProtoThisArg,
  #[error("")]
  ArrayProtoThisArg,
  #[error("call dyn value")]
  DynValueProtoThisArg,
}

#[derive(Debug, Error)]
pub enum MethodCall {
  #[error("{0}")]
  Argument(String),
  #[error("")]
  NotFunction,
}

#[derive(Debug, Error)]
pub enum CallGlobalFn {
  #[error("regexp constructor need provide one string argument")]
  RegExpConstructor,
}

#[derive(Debug, Error)]
pub enum RuntimeError {
  #[error("")]
  CallMethodArgs,
  #[error("")]
  CircleInclude(Vec<String>),
  #[error("")]
  CallNonFunction(CodeRange),
  #[error("")]
  InvalidIncludePath,
}

#[derive(Debug, Error)]
pub enum MappedError {
  #[error("")]
  Template {
    source: TemplateError,
    location: CodeRange,
  },
  #[error("")]
  Runtime {
    source: RuntimeError,
    location: CodeRange,
  },
  #[error("")]
  Expression {
    source: SyntaxError,
    location: CodeRange,
  },
}

impl From<(SyntaxError, CodeRange)> for MappedError {
  fn from((source, location): (SyntaxError, CodeRange)) -> Self {
    Self::Expression { source, location }
  }
}

impl From<(TemplateError, CodeRange)> for MappedError {
  fn from((source, location): (TemplateError, CodeRange)) -> Self {
    Self::Template { source, location }
  }
}

impl From<(RuntimeError, CodeRange)> for MappedError {
  fn from((source, location): (RuntimeError, CodeRange)) -> Self {
    Self::Runtime { source, location }
  }
}
