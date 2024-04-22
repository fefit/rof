use super::{
  keyword::match_js_keyword,
  op::Operator,
  typed::{
    BooleanLiteral, Identifier, Keyword, NumberLiteral, NumberValue, StringLiteral, TypedExpr,
  },
  Expr,
};
use crate::{
  constants::GLOBAL_EMPTY_BYTES,
  error::ExprParseError,
  types::{Byte, CowByteList, GenResult},
  utils::digits_to_number,
};
use anyhow::Ok;
use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::{borrow::Cow, collections::HashMap, fmt::Debug};

pub enum TokenType {
  String,
  Number,
  Ident,
  Spaces,
  Op,
}

pub type Token<'s> = Box<dyn IToken<'s>>;
pub enum LexicalContent<'s> {
  Bytes(&'s [Byte]),
  Expression(Expr<'s>),
}
pub trait IToken<'s>: Debug + 's {
  fn set_end(
    &mut self,
    _expr: &mut Expr<'s>,
    _content_type: Option<u8>,
    _code: &'s [Byte],
  ) -> GenResult<()> {
    Ok(())
  }
  fn is_end(&self) -> bool {
    false
  }
  fn r#type(&self) -> TokenType;
  fn add_content(
    &mut self,
    _content: LexicalContent<'s>,
    _content_type: Option<u8>,
  ) -> GenResult<()> {
    Ok(())
  }
  fn into_expr(self: Box<Self>) -> TypedExpr<'s>;
}

#[inline]
pub fn is_space_token(token: &Token) -> bool {
  matches!(token.r#type(), TokenType::Spaces)
}

#[derive(Debug)]
pub struct OperatorToken {
  pub start_idx: usize,
  pub op: &'static Operator,
}

impl OperatorToken {
  pub fn new(op: &'static Operator, start_idx: usize) -> Self {
    OperatorToken { start_idx, op }
  }
}

impl<'s> IToken<'s> for OperatorToken {
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    unreachable!("space token should not appear in expression")
  }
  fn r#type(&self) -> TokenType {
    TokenType::Op
  }
}

#[derive(Default, Debug)]
pub struct SpacesToken<'s> {
  pub start_idx: usize,
  pub content: CowByteList<'s>,
}

impl<'s> IToken<'s> for SpacesToken<'s> {
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    unreachable!("space token should not appear in expression")
  }
  fn r#type(&self) -> TokenType {
    TokenType::Spaces
  }
}

/**
 * IdentifierToken
 */
#[derive(Default, Debug)]
pub struct IdentifierToken<'s> {
  pub start_idx: usize,
  pub content: CowByteList<'s>,
}

impl<'s> IToken<'s> for IdentifierToken<'s> {
  fn add_content(&mut self, content: LexicalContent<'s>, _: Option<u8>) -> GenResult<()> {
    self.content = match content {
      LexicalContent::Bytes(bytes) => Cow::Borrowed(bytes),
      _ => unreachable!(""),
    };
    Ok(())
  }
  fn r#type(&self) -> TokenType {
    TokenType::Ident
  }
  fn is_end(&self) -> bool {
    !self.content.is_empty()
  }
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    let start_idx = self.start_idx;
    let end_idx = start_idx + self.content.len();
    match &self.content[..] {
      b"true" => TypedExpr::Bool(BooleanLiteral {
        start_idx,
        end_idx,
        value: true,
      }),
      b"false" => TypedExpr::Bool(BooleanLiteral {
        start_idx,
        end_idx,
        value: false,
      }),
      b"null" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::Null,
      }),
      b"undefined" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::Undefined,
      }),
      b"break" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::Break,
      }),
      b"continue" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::Continue,
      }),
      bytes => {
        if let Some(kw) = match_js_keyword(bytes) {
          TypedExpr::Keyword(Keyword {
            start_idx,
            end_idx,
            r#type: super::typed::KeywordType::Other(kw),
          })
        } else {
          TypedExpr::Ident(Identifier {
            start_idx,
            end_idx,
            value: self.content,
          })
        }
      }
    }
  }
}

/**
 * NumberToken
 */
#[derive(Debug, Default)]
pub enum NumberRadix {
  #[default]
  Decimal,
  Binary,
  Octal,
  Hex,
}

impl NumberRadix {
  pub fn radix(&self) -> u32 {
    match self {
      NumberRadix::Decimal => 10,
      NumberRadix::Hex => 16,
      NumberRadix::Binary => 2,
      NumberRadix::Octal => 8,
    }
  }
}

#[derive(Debug, Default)]
pub struct NumberToken<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub radix: NumberRadix,
  pub int: CowByteList<'s>,
  pub decimal: Option<CowByteList<'s>>,
  pub exponent: Option<(bool, CowByteList<'s>)>,
}

#[derive(Clone, Copy, IntoPrimitive, TryFromPrimitive)]
#[repr(u8)]
pub enum NumberContentType {
  Int = 1,
  Decimal = 2,
  Sign = 3,
  Exponent = 4,
  BinaryRadix = 5,
  OctalRadix = 6,
  HexRadix = 7,
}

impl NumberContentType {
  pub fn validate(&self, is_empty: bool) -> GenResult<()> {
    use NumberContentType::*;
    if is_empty {
      match self {
        Int => Err(
          ExprParseError::InvalidNumberDigits(String::from(
            "no valid digits found for number integer",
          ))
          .into(),
        ),
        Decimal => Err(
          ExprParseError::InvalidNumberDigits(String::from(
            "no valid digits found for number decimal",
          ))
          .into(),
        ),
        Exponent => Err(
          ExprParseError::InvalidNumberDigits(String::from(
            "no valid digits found for number exponent",
          ))
          .into(),
        ),
        _ => Ok(()),
      }
    } else {
      Ok(())
    }
  }
}

impl<'s> IToken<'s> for NumberToken<'s> {
  fn add_content(
    &mut self,
    content: LexicalContent<'s>,
    content_type: Option<u8>,
  ) -> GenResult<()> {
    let content_type =
      content_type.expect("number token call the `add_content` must pass a content type parameter");
    let content_type = NumberContentType::try_from(content_type).expect("wrong content_type");
    let content = match content {
      LexicalContent::Bytes(bytes) => bytes,
      _ => unreachable!(""),
    };
    content_type.validate(content.is_empty())?;
    match content_type {
      NumberContentType::Int => {
        self.int = Cow::Borrowed(content);
      }
      NumberContentType::Decimal => {
        self.decimal = Some(Cow::Borrowed(content));
      }
      NumberContentType::Sign => {
        self.exponent = Some((content[0] == b'-', Cow::Borrowed(&GLOBAL_EMPTY_BYTES)));
      }
      NumberContentType::Exponent => {
        if let Some(exp) = &mut self.exponent {
          exp.1 = Cow::Borrowed(content);
        }
      }
      // hex radix
      NumberContentType::HexRadix => {
        self.radix = NumberRadix::Hex;
      }
      // binary radix
      NumberContentType::BinaryRadix => {
        self.radix = NumberRadix::Binary;
      }
      // octal radix
      NumberContentType::OctalRadix => {
        self.radix = NumberRadix::Octal;
      }
    };
    Ok(())
  }
  // type
  fn r#type(&self) -> TokenType {
    TokenType::Number
  }
  // into expr
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    let (is_int, value) = match &self.radix {
      NumberRadix::Decimal => {
        // integer part
        let mut value = digits_to_number(&self.int, 10).0;
        let mut is_int = true;
        // decimal part
        if let Some(dc) = &self.decimal {
          let (decimal, exp) = digits_to_number(dc, 10);
          value += decimal / f64::powi(10.0, exp);
          is_int = false;
        }
        // exponent
        if let Some((negative, exp_digits)) = &self.exponent {
          let mut exp = digits_to_number(exp_digits, 10).0 as i32;
          let negative = *negative;
          if negative {
            is_int = false;
            exp *= -1;
          }
          value *= f64::powi(10.0, exp);
        }
        (is_int, value)
      }
      number_radix => {
        let value = digits_to_number(&self.int, number_radix.radix()).0;
        (true, value)
      }
    };
    TypedExpr::Number(NumberLiteral {
      value: if is_int {
        NumberValue::Int(value as i64)
      } else {
        NumberValue::Float(value)
      },
      start_idx: self.start_idx,
      end_idx: self.end_idx,
    })
  }
  // set end index
  fn set_end(
    &mut self,
    expr: &mut Expr<'s>,
    content_type: Option<u8>,
    _code: &'s [Byte],
  ) -> GenResult<()> {
    self.end_idx = expr.cur_idx;
    Ok(())
  }
}

/**
 * StringToken
 */
#[derive(Default, Debug)]
pub struct StringToken<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub quote: Byte,
  pub segments: Vec<CowByteList<'s>>,
}

impl<'s> IToken<'s> for StringToken<'s> {
  fn set_end(
    &mut self,
    expr: &mut Expr<'s>,
    content_type: Option<u8>,
    code: &'s [Byte],
  ) -> GenResult<()> {
    let is_end = content_type.is_some() || expr.mark_byte == expr.cur_byte;
    if is_end {
      let cur_idx = expr.cur_idx;
      self.end_idx = cur_idx + 1;
      expr.add_content_to_token(code, &mut self, expr.mark_idx, cur_idx, None);
      return Ok(());
    }
    Err(ExprParseError::UnclosedToken.into())
  }
  fn add_content(&mut self, content: LexicalContent<'s>, _: Option<u8>) -> GenResult<()> {
    if let LexicalContent::Bytes(bytes) = content {
      self.segments.push(Cow::Borrowed(bytes));
    }
    Ok(())
  }
  fn r#type(&self) -> TokenType {
    TokenType::String
  }
  fn is_end(&self) -> bool {
    self.end_idx > self.start_idx
  }
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    TypedExpr::String(*self)
  }
}

/**
 * TemplateStringToken
 */
#[derive(Default, Debug)]
pub struct TemplateStringToken<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub segments: Vec<CowByteList<'s>>,
  pub exprs: Vec<(usize, Expr<'s>)>,
}

impl<'s> IToken<'s> for TemplateStringToken<'s> {
  fn set_end(
    &mut self,
    expr: &mut Expr<'s>,
    content_type: Option<u8>,
    code: &'s [Byte],
  ) -> GenResult<()> {
    let is_end =
      content_type.is_some() || (expr.mark_byte == expr.cur_byte && expr.nest_expr.is_none());
    if is_end {
      let cur_idx = expr.cur_idx;
      self.end_idx = cur_idx + 1;
      expr.add_content_to_token(code, &mut self, expr.mark_idx, cur_idx, None);
      return Ok(());
    }
    self.end_idx = expr.cur_idx;
    Ok(())
  }
  fn add_content(&mut self, content: LexicalContent<'s>, _: Option<u8>) -> GenResult<()> {
    match content {
      LexicalContent::Bytes(bytes) => self.segments.push(Cow::Borrowed(bytes)),
      LexicalContent::Expression(expr) => self.exprs.push((self.segments.len(), expr)),
    };
    Ok(())
  }
  fn r#type(&self) -> TokenType {
    TokenType::String
  }
  fn is_end(&self) -> bool {
    self.end_idx > self.start_idx
  }
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    TypedExpr::TemplateString(*self)
  }
}

/**
 * OpToken
 */
pub struct OpToken {
  pub op: &'static Operator,
  pub unary: bool,
}
