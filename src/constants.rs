use crate::types::Byte;

// global reference
pub const GLOBAL_EMPTY_BYTES: [Byte; 0] = [];
pub const OBJECT_DYNKEY_END_BYTES: [Byte; 1] = [b']'];
pub const OBJECT_STATIC_END_BYTES: [Byte; 3] = [b':', b',', b'}'];
pub const OBJECT_VALUE_END_BYTES: [Byte; 2] = [b',', b'}'];
pub const TEMP_STR_END_BYTES: [Byte; 1] = [b'}'];
pub const ARRAY_END_BYTES: [Byte; 2] = [b',', b']'];
// global bytes
pub const NULL_BYTES: &[u8] = b"null";
pub const UNDEFINED_BYTES: &[u8] = b"undefined";
pub const TRUE_BYTES: &[u8] = b"true";
pub const FALSE_BYTES: &[u8] = b"false";
pub const OBJECT_TOSTRING_BYTES: &[u8] = b"[object Object]";
pub const FUNCTION_TOSTRING_BYTES: &[u8] = b"function(){ [native code] }";
pub const RAW_BLOCK_BYTES: &[u8] = b"raw";
pub const RAW_END_BLOCK_BYTES: &[u8] = b"/raw";
