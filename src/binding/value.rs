use std::collections::HashMap;

use crate::types::CowByteList;
/** Value */
pub enum Value<'s> {
  Array(JsArray<'s>),
  Object(JsObject<'s>),
  String(JsString<'s>),
  Boolean(JsBoolean),
  Null(JsNull),
  Undefined(JsUndefined),
}

/** Array */
pub struct JsArray<'s>(Vec<Box<Value<'s>>>);

/** Object */
pub struct JsObject<'s>(HashMap<CowByteList<'s>, Value<'s>>);

/** String */
pub struct JsString<'s>(Vec<CowByteList<'s>>);

/** Number */
pub struct JsNumber(f64);

/** Boolean */
pub struct JsBoolean(bool);

/** Null */
pub struct JsNull;

/** Undefined */
pub struct JsUndefined;
