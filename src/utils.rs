use crate::types::Byte;

pub fn is_identifier_beginning(byte: Byte) -> bool {
	matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$')
}

pub fn is_identifier(byte: Byte) -> bool {
	matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$')
}
