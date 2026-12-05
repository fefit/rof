use serde::{
  ser::{
    self, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleStruct, SerializeTupleVariant,
  },
  Serialize,
};
use std::ops::Deref;

use crate::error::ValueSerializeError;

use super::{RofDateTime, RofObject, RofStr, RofValue, Value};

#[derive(Debug, Default)]
pub struct RofSerializer {}

impl ser::Serializer for &mut RofSerializer {
  // return types
  type Ok = RofValue;
  type Error = ValueSerializeError;
  // types serializer
  type SerializeSeq = RofArraySerializer;
  type SerializeTuple = RofTupleSerializer;
  type SerializeTupleStruct = RofTupleStructSerializer;
  type SerializeTupleVariant = RofTupleVariantSerializer;
  type SerializeMap = RofMapSerializer;
  type SerializeStruct = RofStructSerializer;
  type SerializeStructVariant = RofStructVariantSerializer;

  #[inline]
  fn serialize_bool(self, v: bool) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(v))
  }

  #[inline]
  fn serialize_i8(self, v: i8) -> Result<Self::Ok, Self::Error> {
    self.serialize_i64(v as i64)
  }

  #[inline]
  fn serialize_u8(self, v: u8) -> Result<Self::Ok, Self::Error> {
    self.serialize_i64(v as i64)
  }

  #[inline]
  fn serialize_i16(self, v: i16) -> Result<Self::Ok, Self::Error> {
    self.serialize_i64(v as i64)
  }

  #[inline]
  fn serialize_u16(self, v: u16) -> Result<Self::Ok, Self::Error> {
    self.serialize_i64(v as i64)
  }

  #[inline]
  fn serialize_i32(self, v: i32) -> Result<Self::Ok, Self::Error> {
    self.serialize_i64(v as i64)
  }

  #[inline]
  fn serialize_u32(self, v: u32) -> Result<Self::Ok, Self::Error> {
    self.serialize_i64(v as i64)
  }

  #[inline]
  fn serialize_i64(self, v: i64) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(v))
  }

  #[inline]
  fn serialize_u64(self, v: u64) -> Result<Self::Ok, Self::Error> {
    self.serialize_i64(v as i64)
  }

  #[inline]
  fn serialize_f32(self, v: f32) -> Result<Self::Ok, Self::Error> {
    self.serialize_f64(v as f64)
  }

  #[inline]
  fn serialize_f64(self, v: f64) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(v))
  }

  #[inline]
  fn serialize_char(self, v: char) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(v))
  }

  #[inline]
  fn serialize_str(self, v: &str) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(RofStr::from_uninterned(v)))
  }

  #[inline]
  fn serialize_bytes(self, v: &[u8]) -> Result<Self::Ok, Self::Error> {
    let v = std::str::from_utf8(v).map_err(|_| ValueSerializeError::InvalidBytes)?;
    self.serialize_str(v)
  }

  #[inline]
  fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
    self.serialize_unit()
  }

  #[inline]
  fn serialize_some<V>(self, v: &V) -> Result<Self::Ok, Self::Error>
  where
    V: Serialize + ?Sized,
  {
    v.serialize(self)
  }

  #[inline]
  fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::null())
  }

  #[inline]
  fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
    self.serialize_unit()
  }

  #[inline]
  fn serialize_unit_variant(
    self,
    _name: &'static str,
    _variant_index: u32,
    variant: &'static str,
  ) -> Result<Self::Ok, Self::Error> {
    self.serialize_str(variant)
  }

  #[inline]
  fn serialize_newtype_struct<T>(
    self,
    _name: &'static str,
    value: &T,
  ) -> Result<Self::Ok, Self::Error>
  where
    T: ?Sized + Serialize,
  {
    value.serialize(self)
  }

  #[inline]
  fn serialize_newtype_variant<T>(
    self,
    _name: &'static str,
    _variant_index: u32,
    variant: &'static str,
    value: &T,
  ) -> Result<Self::Ok, Self::Error>
  where
    T: ?Sized + Serialize,
  {
    Ok(RofValue::from(RofObject::from_pairs([(
      RofStr::from_static(variant),
      RofValue::from_ser(value)?,
    )])))
  }

  #[inline]
  fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
    Ok(RofArraySerializer {
      arr: Vec::with_capacity(len.unwrap_or(0)),
    })
  }

  #[inline]
  fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, Self::Error> {
    Ok(RofTupleSerializer {
      arr: Vec::with_capacity(len),
    })
  }

  #[inline]
  fn serialize_tuple_struct(
    self,
    _name: &'static str,
    len: usize,
  ) -> Result<Self::SerializeTupleStruct, Self::Error> {
    Ok(RofTupleStructSerializer {
      arr: Vec::with_capacity(len),
    })
  }

  #[inline]
  fn serialize_tuple_variant(
    self,
    _name: &'static str,
    _variant_index: u32,
    variant: &'static str,
    len: usize,
  ) -> Result<Self::SerializeTupleVariant, Self::Error> {
    Ok(RofTupleVariantSerializer {
      arr: Vec::with_capacity(len),
      name: variant,
    })
  }

  #[inline]
  fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
    Ok(RofMapSerializer {
      obj: Vec::with_capacity(len.unwrap_or(0)),
      opt_key: None,
    })
  }

  #[inline]
  fn serialize_struct(
    self,
    _name: &'static str,
    len: usize,
  ) -> Result<Self::SerializeStruct, Self::Error> {
    Ok(RofStructSerializer {
      obj: Vec::with_capacity(len),
    })
  }

  #[inline]
  fn serialize_struct_variant(
    self,
    _name: &'static str,
    _variant_index: u32,
    variant: &'static str,
    _len: usize,
  ) -> Result<Self::SerializeStructVariant, Self::Error> {
    Ok(RofStructVariantSerializer {
      obj: Vec::new(),
      name: variant,
    })
  }
}

/** array */
pub struct RofArraySerializer {
  arr: Vec<RofValue>,
}

impl SerializeSeq for RofArraySerializer {
  type Ok = RofValue;
  type Error = ValueSerializeError;
  fn serialize_element<T>(&mut self, value: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    self.arr.push(RofValue::from_ser(value)?);
    Ok(())
  }
  fn end(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(self.arr))
  }
}

/* tuple serializer */
pub struct RofTupleSerializer {
  arr: Vec<RofValue>,
}

impl SerializeTuple for RofTupleSerializer {
  type Ok = RofValue;
  type Error = ValueSerializeError;
  fn serialize_element<T>(&mut self, value: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    self.arr.push(RofValue::from_ser(value)?);
    Ok(())
  }
  fn end(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(self.arr))
  }
}

/** tuple struct */
pub struct RofTupleStructSerializer {
  arr: Vec<RofValue>,
}

impl SerializeTupleStruct for RofTupleStructSerializer {
  type Ok = RofValue;
  type Error = ValueSerializeError;
  fn serialize_field<T>(&mut self, value: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    self.arr.push(RofValue::from_ser(value)?);
    Ok(())
  }
  fn end(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(self.arr))
  }
}

/** RofTupleVariantSerializer */
pub struct RofTupleVariantSerializer {
  arr: Vec<RofValue>,
  name: &'static str,
}

impl SerializeTupleVariant for RofTupleVariantSerializer {
  type Ok = RofValue;
  type Error = ValueSerializeError;
  fn serialize_field<T>(&mut self, value: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    self.arr.push(RofValue::from_ser(value)?);
    Ok(())
  }
  fn end(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(RofObject::from_pairs([(
      RofStr::from_static(self.name),
      RofValue::from(self.arr),
    )])))
  }
}

/** map serializer */
pub struct RofMapSerializer {
  obj: Vec<(RofStr, RofValue)>,
  opt_key: Option<RofStr>,
}

impl SerializeMap for RofMapSerializer {
  type Ok = RofValue;
  type Error = ValueSerializeError;
  fn serialize_key<T>(&mut self, key: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    let cur_key = RofValue::from_ser(key)?;
    self.opt_key = match cur_key.borrow().deref() {
      Value::String(s) => Some(s.clone()),
      _ => return Err(ValueSerializeError::InvalidObjectKey),
    };
    Ok(())
  }
  fn serialize_value<T>(&mut self, value: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    let key = std::mem::take(&mut self.opt_key).unwrap_or_default();
    self.obj.push((key, RofValue::from_ser(value)?));
    Ok(())
  }
  fn end(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(RofObject::from_vec(self.obj)))
  }
}

/**/
pub struct RofStructSerializer {
  obj: Vec<(RofStr, RofValue)>,
}

impl SerializeStruct for RofStructSerializer {
  type Ok = RofValue;
  type Error = ValueSerializeError;
  fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    self.obj.push((RofStr::from_static(key), RofValue::from_ser(value)?));
    Ok(())
  }
  fn end(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(RofObject::from_vec(self.obj)))
  }
}

pub struct RofStructVariantSerializer {
  obj: Vec<(RofStr, RofValue)>,
  name: &'static str,
}

impl SerializeStructVariant for RofStructVariantSerializer {
  type Ok = RofValue;
  type Error = ValueSerializeError;
  fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), Self::Error>
  where
    T: ?Sized + Serialize,
  {
    self.obj.push((RofStr::from_static(key), RofValue::from_ser(value)?));
    Ok(())
  }
  fn end(self) -> Result<Self::Ok, Self::Error> {
    Ok(RofValue::from(RofObject::from_pairs([(
      RofStr::from_static(self.name),
      RofValue::from(RofObject::from_vec(self.obj)),
    )])))
  }
}

impl Serialize for RofDateTime {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: ser::Serializer,
  {
    self.0.serialize(serializer)
  }
}

/** rof value method */
impl RofValue {
  pub fn from_ser<T>(value: &T) -> Result<RofValue, ValueSerializeError>
  where
    T: Serialize + ?Sized,
  {
    value.serialize(&mut RofSerializer {})
  }
}
