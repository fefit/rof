pub mod array;
pub mod builtin;
pub mod date;
pub mod global;
pub mod string;
pub enum FuncType {
  Global,
  StringProto,
  ArrayProto,
  DateProto,
}
