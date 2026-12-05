pub mod array;
pub mod builtin;
pub mod date;
pub mod global;
pub mod object;
pub mod registry;
pub mod string;

/// Which table a custom function belongs to.
///
/// ```
/// use rof::{func::FuncType, rof_ctx, value::RofValue, Rof};
///
/// let mut rof = Rof::new(Default::default());
/// rof.register_method(FuncType::ArrayProto, "head", |this, _, _| {
///   Ok(this.get_index(0).unwrap_or_else(RofValue::undefined))
/// });
/// let mut buf = Vec::new();
/// rof.render_code("{%[7, 8].head()%}", rof_ctx!(), &mut buf)?;
/// assert_eq!(&buf, b"7");
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuncType {
  /// `{%name(args)%}`
  Global,
  /// `{%"text".name()%}`
  StringProto,
  /// `{%[1, 2].name()%}`
  ArrayProto,
  /// `{%{a: 1}.name()%}`
  ObjectProto,
  /// `{%date().name()%}`
  DateProto,
}
