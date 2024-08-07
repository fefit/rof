use serde::Serialize;

use crate::types::GenResult;

use super::RofValue;

impl RofValue {
  pub fn from_serde_value<T>(value: &T) -> GenResult<RofValue>
  where
    T: Serialize + ?Sized,
  {
    let json_value = value.serialize()
  }
}
