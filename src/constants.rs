use crate::types::Byte;

// global reference
pub const GLOBAL_EMPTY_BYTES: [Byte; 0] = [];
pub const OBJECT_DYNKEY_END_BYTES: [Byte; 1] = [b']'];
pub const OBJECT_STATIC_END_BYTES: [Byte; 3] = [b':', b',', b'}'];
pub const OBJECT_VALUE_END_BYTES: [Byte; 2] = [b',', b'}'];
pub const TEMP_STR_END_BYTES: [Byte; 1] = [b'}'];
pub const ARRAY_END_BYTES: [Byte; 2] = [b',', b']'];
