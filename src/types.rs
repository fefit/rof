use anyhow::Result as AnyhowResult;
pub type Byte = u8;
pub type ByteList = Vec<Byte>;
pub type Vec2Indexs = (usize, usize);
pub type GenResult<T> = AnyhowResult<T>;
