use crate::types::Byte;

pub fn is_identifier_beginning(byte: Byte) -> bool {
	byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

pub fn is_identifier(byte: Byte) -> bool {
	byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

pub fn digits_to_number(digits: &[Byte], radix: u64) -> u64 {
	let mut value = 0_u64;
	for (index, &digit_byte) in digits.iter().rev().enumerate() {
		value += ((digit_byte - 48) as u64) * u64::pow(radix, index as u32);
	}
	value
}
