use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseExpError {
	#[error("")]
	WrontUtf8Character,
	#[error("{0}")]
	InvalidNumberDigits(String),
	#[error("{0}")]
	UnrecognizedToken(String),
	#[error("{0}")]
	UnmatchedOperator(String),
	#[error("{0}")]
	UnexpectedOperator(String),
}
