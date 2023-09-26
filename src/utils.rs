use crate::types::Byte;

pub fn is_identifier_beginning(byte: Byte) -> bool {
	byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

pub fn is_identifier(byte: Byte) -> bool {
	byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}
