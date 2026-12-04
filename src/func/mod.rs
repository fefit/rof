pub mod array;
pub mod builtin;
pub mod date;
pub mod global;
pub mod object;
pub mod registry;
pub mod string;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuncType {
  Global,
  StringProto,
  ArrayProto,
  ObjectProto,
  DateProto,
}
