use std::error::Error;
pub type Byte = u8;
pub type ByteList = Vec<Byte>;
pub type Vec2Indexs = (usize, usize);
pub type GenResult<T> = Result<T, Box<dyn Error + Send + Sync>>;
