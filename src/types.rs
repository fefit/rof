use std::borrow::Cow;

use anyhow::Result as AnyhowResult;
pub type Byte = u8;
pub type ByteList = Vec<Byte>;
pub type RefByteList<'a> = &'a [Byte];
pub type CowByteList<'a> = Cow<'a, [Byte]>;
pub type Vec2Indexs = (usize, usize);
pub type GenResult<T> = AnyhowResult<T>;

pub type CodeRange = (usize, usize);
