use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParseExpError {
	#[error("")]
	WrontUtf8Character,
}
