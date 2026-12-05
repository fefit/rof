use rof::{
  convert::{FromRofArg, IntoRofRet},
  rof_ctx,
  types::GenResult,
  value::{
    impls::{BitNot, Iterable, Pow, StrictEq, StrictNotEq, TypeOf, UnaryPlus, Ushr},
    RofStr, RofValue,
  },
};
use std::{collections::BTreeMap, ops::{BitAnd, BitOr, BitXor, Shl, Shr}, sync::Arc};

fn n(v: i64) -> RofValue {
  RofValue::from(v)
}
fn f(v: f64) -> RofValue {
  RofValue::from(v)
}

#[test]
fn arithmetic_and_bitwise_ops() {
  assert_eq!((n(1) + n(2)).to_string(), "3");
  assert_eq!((n(1) + f(2.5)).to_string(), "3.5");
  assert_eq!((f(1.5) + n(2)).to_string(), "3.5");
  assert_eq!((f(1.5) + f(2.5)).to_string(), "4");
  assert_eq!((RofValue::from("a") + n(1)).to_string(), "a1");
  assert_eq!((n(1) + RofValue::from("a")).to_string(), "1a");
  assert_eq!((RofValue::from("a") + RofValue::from("b")).to_string(), "ab");
  assert_eq!((n(5) - n(2)).to_string(), "3");
  assert_eq!((n(5) - f(1.5)).to_string(), "3.5");
  assert_eq!((f(5.5) - n(2)).to_string(), "3.5");
  assert_eq!((f(5.5) - f(1.0)).to_string(), "4.5");
  assert_eq!((n(3) * n(4)).to_string(), "12");
  assert_eq!((n(3) * f(1.5)).to_string(), "4.5");
  assert_eq!((f(1.5) * n(2)).to_string(), "3");
  assert_eq!((f(1.5) * f(2.0)).to_string(), "3");
  assert_eq!((n(5) / n(2)).to_string(), "2.5");
  assert_eq!((n(5) / f(2.0)).to_string(), "2.5");
  assert_eq!((f(5.0) / n(2)).to_string(), "2.5");
  assert_eq!((f(5.0) / f(2.0)).to_string(), "2.5");
  assert_eq!((n(7) % n(4)).to_string(), "3");
  assert_eq!((n(7) % f(4.0)).to_string(), "3");
  assert_eq!((f(7.5) % n(4)).to_string(), "3.5");
  assert_eq!((f(7.5) % f(2.0)).to_string(), "1.5");
  assert_eq!(n(2).pow(n(3)).to_string(), "8");
  assert_eq!(n(2).pow(n(-1)).to_string(), "0.5");
  assert_eq!(n(4).pow(f(0.5)).to_string(), "2");
  assert_eq!(f(2.0).pow(n(3)).to_string(), "8");
  assert_eq!(f(2.0).pow(f(3.0)).to_string(), "8");
  assert_eq!((-n(3)).to_string(), "-3");
  assert_eq!((-f(1.5)).to_string(), "-1.5");
  assert_eq!(n(3).unary_plus().to_string(), "3");
  assert_eq!(f(1.5).unary_plus().to_string(), "1.5");
  assert_eq!((!n(0)).to_string(), "true");
  assert_eq!(n(5).bitand(n(3)).to_string(), "1");
  assert_eq!(n(5).bitand(f(3.0)).to_string(), "1");
  assert_eq!(f(5.0).bitand(n(3)).to_string(), "1");
  assert_eq!(f(5.0).bitand(f(3.0)).to_string(), "1");
  assert_eq!(n(5).bitor(n(2)).to_string(), "7");
  assert_eq!(n(5).bitor(f(2.0)).to_string(), "7");
  assert_eq!(f(5.0).bitor(n(2)).to_string(), "7");
  assert_eq!(f(5.0).bitor(f(2.0)).to_string(), "7");
  assert_eq!(n(5).bitxor(n(1)).to_string(), "4");
  assert_eq!(n(5).bitxor(f(1.0)).to_string(), "4");
  assert_eq!(f(5.0).bitxor(n(1)).to_string(), "4");
  assert_eq!(f(5.0).bitxor(f(1.0)).to_string(), "4");
  assert_eq!(n(1).shl(n(3)).to_string(), "8");
  assert_eq!(n(1).shl(f(3.0)).to_string(), "8");
  assert_eq!(f(1.0).shl(n(3)).to_string(), "8");
  assert_eq!(f(1.0).shl(f(3.0)).to_string(), "8");
  assert_eq!(n(8).shr(n(2)).to_string(), "2");
  assert_eq!(n(8).shr(f(2.0)).to_string(), "2");
  assert_eq!(f(8.0).shr(n(2)).to_string(), "2");
  assert_eq!(f(8.0).shr(f(2.0)).to_string(), "2");
  assert_eq!(n(8).ushr(n(1)).to_string(), "4");
  assert_eq!(n(8).ushr(f(1.0)).to_string(), "4");
  assert_eq!(f(8.0).ushr(n(1)).to_string(), "4");
  assert_eq!(f(8.0).ushr(f(1.0)).to_string(), "4");
  assert_eq!(n(0).bitnot().to_string(), "-1");
  assert_eq!(f(0.0).bitnot().to_string(), "-1");
  assert!(n(1) == n(1));
  assert!(n(1) == f(1.0));
  assert!(f(1.0) == n(1));
  assert!(RofValue::from("1") == n(1));
  assert!(n(1) == RofValue::from("1"));
  assert!(n(2) > n(1));
  assert!(RofValue::from("b") > RofValue::from("a"));
  assert!(n(1).strict_eq(&n(1)));
  assert!(!n(1).strict_eq(&RofValue::from("1")));
  assert!(n(1).strict_not_eq(&n(2)));
  assert_eq!(RofValue::null().to_string(), "null");
  assert_eq!(RofValue::undefined().to_string(), "undefined");
  assert!(RofValue::from(true) == n(1));
  assert!(n(1) == RofValue::from(true));
}

#[test]
fn convert_roundtrip() -> GenResult<()> {
  let mut ctx = rof_ctx!();
  assert_eq!(
    i64::from_rof_arg(Some(&7i64.into_rof_ret(&mut ctx)?), &ctx)?,
    7
  );
  assert_eq!(
    f64::from_rof_arg(Some(&1.5f64.into_rof_ret(&mut ctx)?), &ctx)?,
    1.5
  );
  assert!(bool::from_rof_arg(Some(&true.into_rof_ret(&mut ctx)?), &ctx)?);
  assert_eq!(
    String::from_rof_arg(Some(&"hi".into_rof_ret(&mut ctx)?), &ctx)?,
    "hi"
  );
  assert_eq!(
    RofStr::from_rof_arg(Some(&RofStr::from("k").into_rof_ret(&mut ctx)?), &ctx)?.as_str(),
    "k"
  );
  let arc: Arc<str> = Arc::from("z");
  assert_eq!(
    Arc::<str>::from_rof_arg(Some(&arc.into_rof_ret(&mut ctx)?), &ctx)?.as_ref(),
    "z"
  );
  assert_eq!(
    usize::from_rof_arg(Some(&3usize.into_rof_ret(&mut ctx)?), &ctx)?,
    3
  );
  let _ = 3i32.into_rof_ret(&mut ctx)?;
  let none: Option<i64> = None;
  assert!(Option::<i64>::from_rof_arg(Some(&none.into_rof_ret(&mut ctx)?), &ctx)?.is_none());
  assert!(Option::<i64>::from_rof_arg(None, &ctx)?.is_none());
  assert_eq!(
    Option::<i64>::from_rof_arg(Some(&n(4)), &ctx)?,
    Some(4)
  );
  let items = vec![1i64, 2];
  let arr = items.into_rof_ret(&mut ctx)?;
  assert_eq!(Vec::<i64>::from_rof_arg(Some(&arr), &ctx)?, vec![1, 2]);
  let mut map = BTreeMap::new();
  map.insert("a".to_string(), 1i64);
  let obj = map.into_rof_ret(&mut ctx)?;
  assert!(obj.is_true());
  let unit = ().into_rof_ret(&mut ctx)?;
  assert!(unit.is_nullish() || unit.to_string() == "undefined");
  let ok: GenResult<i64> = Ok(9);
  assert_eq!(ok.into_rof_ret(&mut ctx)?.to_string(), "9");
  assert!(i64::from_rof_arg(None, &ctx).is_err());
  assert!(i64::from_rof_arg(Some(&RofValue::from("nope")), &ctx).is_err());
  assert!(Vec::<i64>::from_rof_arg(Some(&n(1)), &ctx).is_err());
  let cloned = RofValue::from_rof_arg(Some(&n(1)), &ctx)?;
  assert_eq!(cloned.to_string(), "1");
  Ok(())
}

#[test]
fn iterable_and_json_edges() -> GenResult<()> {
  assert_eq!(n(1).type_of(), "number");
  assert!(RofValue::from(vec![n(1)]).is_iterable());
  assert!(!n(1).is_iterable());
  let rof = rof::Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    "{%json_stringify({a:1, b: 'x', c: true, d: null, e: [1]})%}",
    rof_ctx!(),
    &mut buf,
  )?;
  let out = std::str::from_utf8(&buf).unwrap();
  assert!(out.contains("\"a\":1"));
  Ok(())
}
