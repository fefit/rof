use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseExpError {
	#[error("")]
	WrontUtf8Character,
	#[error("{0}")]
	InvalidNumberDigits(String),
}
