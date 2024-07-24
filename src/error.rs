use thiserror::Error;

#[derive(Error, Debug)]
pub enum ExprParseError {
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
  #[error("")]
  UnclosedToken,
  #[error("invalid function call")]
  InvalidFunctionCall,
}

#[derive(Error, Debug)]
pub enum ExprExecError {
  #[error("{0} is not a function")]
  NotFunction(String),
}
