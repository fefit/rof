use thiserror::Error;

#[derive(Error, Debug)]
pub enum ExprParseError {
  #[error("")]
  Empty,
  #[error("wrong utf8 charcter")]
  WrontUtf8Character,
  #[error("")]
  InvalidStringEscapeSequence,
  #[error("invalid number {0}")]
  InvalidNumberDigits(String),
  #[error("unrecognized {0}")]
  UnrecognizedToken(String),
  #[error("unmatched operator {0}")]
  UnmatchedOperator(String),
  #[error("unexpected operator {0}")]
  UnexpectedOperator(String),
  #[error("unexpected token {0}")]
  UnexpectedToken(String),
  #[error("unclosed token {0}")]
  UnclosedToken(String),
  #[error("invalid function call")]
  InvalidFunctionCall,
  #[error("{0} can only used for statement")]
  InvalidKeyword(String),
  #[error("{0}")]
  InvalidStatement(String),
  #[error("")]
  InvalidObjectValue,
}

#[derive(Error, Debug)]
pub enum ExprExecError {
  #[error("{0} is not a function")]
  NotFunction(String),
}

#[derive(Debug, Error)]
pub enum TemplateError {
  #[error("")]
  UnpairdLeftDelimiter,
  #[error("")]
  CircleInclude,
  #[error("")]
  UnkownEndBlock,
  #[error("")]
  EmptyExpression,
  #[error("unexpected loop keyword")]
  UnexpectedLoopKeyword,
  #[error("unmatched elseif/else block")]
  UnmatchedIfElseBlock,
  #[error("unexpected /if block")]
  UnexpectedIfEndBlock,
  #[error("no for block but found the /for")]
  UnmatchedForBlock,
  #[error("unexpected /for block")]
  UnexpectedForEndBlock,
}

#[derive(Debug, Error)]
pub enum ForInLoopLogic {
  #[error("")]
  ShouldBreak,
  #[error("")]
  ShouldContinue,
}
