use std::sync::Arc;

use crate::types::CowByteList;

pub struct Variable<'s> {
  pub name: CowByteList<'s>,
}
pub struct Scope<'s> {
  pub vars: Vec<Variable<'s>>,
  pub parent: Option<Arc<Scope<'s>>>,
}
