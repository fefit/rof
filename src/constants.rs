use crate::types::Vec2Indexs;
/** state runner constants */
pub const STAT_INITIAL_IDX: usize = 0;
pub const STAT_STRING_IDX: usize = 1;
pub const STAT_SPACE_IDX: usize = 2;
pub const STAT_NUMBER_IDX: usize = 3;
pub const STAT_IDENTIFIER_IDX: usize = 4;
pub const STAT_OPERATOR_IDX: usize = 5;
pub const INITIAL_RUNNER_POS: Vec2Indexs = (STAT_INITIAL_IDX, 0);
/** state for number parsing */
pub const NUM_CANBE_UNDER: u8 = 0b1;
pub const NUM_CANBE_DOT: u8 = 0b1 << 1;
pub const NUM_CANBE_EXP: u8 = 0b1 << 2;
