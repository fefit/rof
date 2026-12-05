use std::fmt::Display;

use crate::types::CodeRange;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum IfElseType {
  #[default]
  If,
  Elseif,
  Else,
}

impl Display for IfElseType {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(match self {
      IfElseType::If => "if",
      IfElseType::Elseif => "elseif",
      IfElseType::Else => "else",
    })
  }
}

#[derive(Debug)]
pub enum EndBlockType {
  If,
  For,
}

impl Display for EndBlockType {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(match self {
      EndBlockType::For => "for",
      EndBlockType::If => "if",
    })
  }
}

#[derive(Debug)]
pub struct EndBlock {
  pub location: CodeRange,
  pub r#type: EndBlockType,
}

impl From<EndBlockType> for EndBlock {
  fn from(r#type: EndBlockType) -> Self {
    EndBlock {
      location: (0, 0),
      r#type,
    }
  }
}

#[derive(Debug)]
pub enum LoopKeyword {
  Break,
  Continue,
}

impl Display for LoopKeyword {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(match self {
      LoopKeyword::Break => "break",
      LoopKeyword::Continue => "continue",
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn display_all_variants() {
    let _ = format!("{}", IfElseType::If);
    let _ = format!("{}", IfElseType::Elseif);
    let _ = format!("{}", IfElseType::Else);
    let _ = format!("{}", EndBlockType::If);
    let _ = format!("{}", EndBlockType::For);
    let _ = format!("{}", LoopKeyword::Break);
    let _ = format!("{}", LoopKeyword::Continue);
  }
}
