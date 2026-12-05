use super::{
  lexer::MarkByte,
  op::Operator,
  typed::{BooleanLiteral, Identifier, Keyword, NumberLiteral, NumberValue, Object, TypedExpr},
};
use crate::{
  constants::GLOBAL_EMPTY_BYTES,
  error::SyntaxError,
  types::{Byte, CodeRange, CowByteList, GenResult},
  utils::{byte_to_number, digits_to_number},
};
use anyhow::Ok;
use num_enum::TryFromPrimitive;
use std::{borrow::Cow, convert::TryFrom, fmt::Debug};

pub enum TokenType {
  String,
  Number,
  Ident,
  Spaces,
  Object,
  Array,
  Op,
}

#[derive(Debug)]
pub enum Token<'s> {
  Spaces(SpacesToken<'s>),
  String(StringToken<'s>),
  TemplateString(TemplateStringToken<'s>),
  Number(NumberToken<'s>),
  Ident(IdentifierToken<'s>),
  Object(ObjectToken<'s>),
  Array(ArrayToken<'s>),
  Op(OperatorToken),
}

impl<'s> Default for Token<'s> {
  fn default() -> Self {
    Token::Spaces(SpacesToken::default())
  }
}

impl<'s> Token<'s> {
  pub fn get_start_index(&self) -> usize {
    match self {
      Token::Spaces(t) => t.start_idx,
      Token::String(t) => t.start_idx,
      Token::TemplateString(t) => t.start_idx,
      Token::Number(t) => t.start_idx,
      Token::Ident(t) => t.start_idx,
      Token::Object(t) => t.start_idx,
      Token::Array(t) => t.start_idx,
      Token::Op(t) => t.start_idx,
    }
  }
  pub fn get_end_index(&self) -> usize {
    match self {
      Token::Spaces(t) => t.start_idx + t.content.len(),
      Token::String(t) => t.end_idx,
      Token::TemplateString(t) => t.end_idx,
      Token::Number(t) => t.end_idx,
      Token::Ident(t) => t.start_idx + t.content.len(),
      Token::Object(t) => t.end_idx,
      Token::Array(t) => t.end_idx,
      Token::Op(t) => t.start_idx + t.op.symbols.len(),
    }
  }
  pub fn get_pos(&self) -> CodeRange {
    (self.get_start_index(), self.get_end_index())
  }
  pub fn set_end(&mut self, end_idx: usize) {
    match self {
      Token::String(t) => t.end_idx = end_idx,
      Token::TemplateString(t) => t.end_idx = end_idx,
      Token::Number(t) => t.end_idx = end_idx,
      Token::Object(t) => t.end_idx = end_idx,
      Token::Array(t) => t.end_idx = end_idx,
      Token::Ident(_) => {}
      Token::Spaces(_) | Token::Op(_) => {}
    }
  }
  pub fn end_symbol(&self) -> Option<Byte> {
    match self {
      Token::String(t) => Some(t.quote),
      Token::TemplateString(_) => Some(b'`'),
      Token::Object(_) => Some(b'}'),
      Token::Array(_) => Some(b']'),
      _ => None,
    }
  }
  pub fn is_end(&self) -> bool {
    match self {
      Token::Spaces(_) => true,
      Token::String(t) => t.end_idx > t.start_idx,
      Token::TemplateString(t) => t.end_idx > t.start_idx,
      Token::Ident(t) => !t.content.is_empty(),
      Token::Object(t) => t.end_idx > t.start_idx,
      Token::Array(t) => t.end_idx > t.start_idx,
      Token::Number(_) | Token::Op(_) => false,
    }
  }
  pub fn bytes(&self) -> &[u8] {
    match self {
      Token::Ident(t) => &t.content,
      _ => &[],
    }
  }
  pub fn r#type(&self) -> TokenType {
    match self {
      Token::Spaces(_) => TokenType::Spaces,
      Token::String(_) | Token::TemplateString(_) => TokenType::String,
      Token::Number(_) => TokenType::Number,
      Token::Ident(_) => TokenType::Ident,
      Token::Object(_) => TokenType::Object,
      Token::Array(_) => TokenType::Array,
      Token::Op(_) => TokenType::Op,
    }
  }
  pub fn add_content(
    &mut self,
    content: LexicalContent<'s>,
    content_type: Option<u8>,
  ) -> GenResult<()> {
    match self {
      Token::Ident(t) => t.add_content(content, content_type),
      Token::Number(t) => t.add_content(content, content_type),
      Token::String(t) => t.add_content(content, content_type),
      Token::TemplateString(t) => t.add_content(content, content_type),
      Token::Object(t) => t.add_content(content, content_type),
      Token::Array(t) => t.add_content(content, content_type),
      Token::Spaces(_) | Token::Op(_) => Ok(()),
    }
  }
  pub fn into_expr(self) -> TypedExpr<'s> {
    match self {
      Token::Ident(t) => t.into_expr(),
      Token::Number(t) => t.into_expr(),
      Token::String(t) => t.into_expr(),
      Token::TemplateString(t) => t.into_expr(),
      Token::Object(t) => t.into_expr(),
      Token::Array(t) => t.into_expr(),
      Token::Spaces(_) | Token::Op(_) => {
        unreachable!("space token should not appear in expression")
      }
    }
  }
}

pub enum LexicalContent<'s> {
  Bytes(&'s [Byte]),
  Expression(TypedExpr<'s>),
}

#[inline]
pub fn is_space_token(token: &Token) -> bool {
  matches!(token, Token::Spaces(_))
}

#[derive(Debug)]
pub struct OperatorToken {
  pub flag: bool,
  pub start_idx: usize,
  pub op: &'static Operator,
}

impl OperatorToken {
  pub fn new(op: &'static Operator, start_idx: usize, flag: bool) -> Self {
    OperatorToken {
      start_idx,
      op,
      flag,
    }
  }
}


#[derive(Default, Debug)]
pub struct SpacesToken<'s> {
  pub start_idx: usize,
  pub content: CowByteList<'s>,
}


/**
 * IdentifierToken
 */
#[derive(Default, Debug)]
pub struct IdentifierToken<'s> {
  pub start_idx: usize,
  pub content: CowByteList<'s>,
}

impl<'s> IdentifierToken<'s> {
  fn add_content(&mut self, content: LexicalContent<'s>, _: Option<u8>) -> GenResult<()> {
    self.content = match content {
      LexicalContent::Bytes(bytes) => Cow::Borrowed(bytes),
      _ => unreachable!(""),
    };
    Ok(())
  }
  fn into_expr(self) -> TypedExpr<'s> {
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
      b"if" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::If,
      }),
      b"elseif" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::Elseif,
      }),
      b"else" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::Else,
      }),
      b"for" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::For,
      }),
      b"include" => TypedExpr::Keyword(Keyword {
        start_idx,
        end_idx,
        r#type: super::typed::KeywordType::Include,
      }),
      _ => TypedExpr::Ident(Identifier {
        start_idx,
        end_idx,
        value: self.content,
      }),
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

impl<'s> NumberToken<'s> {
  fn add_content(
    &mut self,
    content: LexicalContent<'s>,
    content_type: Option<u8>,
  ) -> GenResult<()> {
    let content_type = content_type
      .expect("number token call the `add_content` must pass the content type parameter");
    let content_type = MarkByte::try_from(content_type).expect("wrong content_type parameter");
    let content = match content {
      LexicalContent::Bytes(bytes) => bytes,
      _ => unreachable!("number token only accept bytes content"),
    };
    match content_type {
      MarkByte::NumberIntPart => {
        self.int = Cow::Borrowed(content);
      }
      MarkByte::NumberDecimalPart => {
        self.decimal = Some(Cow::Borrowed(content));
      }
      MarkByte::NumberSign => {
        self.exponent = Some((content[0] == b'-', Cow::Borrowed(&GLOBAL_EMPTY_BYTES)));
      }
      MarkByte::NumberExponent => {
        if let Some(exp) = &mut self.exponent {
          exp.1 = Cow::Borrowed(content);
        }
      }
      // hex radix
      MarkByte::NumberHexRadix => {
        self.radix = NumberRadix::Hex;
      }
      // binary radix
      MarkByte::NumberBianryRadix => {
        self.radix = NumberRadix::Binary;
      }
      // octal radix
      MarkByte::NumberOctalRadix => {
        self.radix = NumberRadix::Octal;
      }
      // unexpected content_type
      _ => unreachable!("unexpected content_type parameter in NumberToken"),
    };
    Ok(())
  }
  fn into_expr(self) -> TypedExpr<'s> {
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
          if *negative {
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
}

/**
 * StringToken
 */
#[derive(Default, Debug)]
pub struct StringToken<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub quote: Byte,
  pub segments: Vec<(EscapeCharacter, CowByteList<'s>)>,
}

#[derive(Debug, Default, TryFromPrimitive)]
#[repr(u8)]
pub enum EscapeCharacter {
  #[default]
  None,
  Char,
  Hex,
  Unicode,
  AwareUnicode,
}

pub fn set_escape_bytes_value(target: &mut String, escape_bytes: &(EscapeCharacter, CowByteList)) {
  let (esc_type, bytes) = escape_bytes;
  match esc_type {
    EscapeCharacter::None => {
      target.push_str(std::str::from_utf8(bytes).unwrap());
    }
    EscapeCharacter::Char => {
      let ch = match bytes[0] {
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'0' => '\0',
        b'v' => '\u{000b}',
        b'f' => '\u{000c}',
        b'b' => '\u{0008}',
        _ => unreachable!(),
      };
      target.push(ch);
    }
    EscapeCharacter::Hex => {
      let ch = (byte_to_number(bytes[0]) << 4) + byte_to_number(bytes[1]);
      target.push(ch as char);
    }
    EscapeCharacter::Unicode | EscapeCharacter::AwareUnicode => {
      let mut ch: u32 = 0;
      for (index, &byte) in bytes.iter().rev().enumerate() {
        let v = byte_to_number(byte) as u32;
        ch += v << (4 * index);
      }
      target.push(char::from_u32(ch).unwrap());
    }
  }
}

impl<'s> StringToken<'s> {
  fn add_content(&mut self, content: LexicalContent<'s>, escape_type: Option<u8>) -> GenResult<()> {
    if let LexicalContent::Bytes(bytes) = content {
      self.segments.push((
        escape_type
          .map(|esc| EscapeCharacter::try_from(esc).unwrap())
          .unwrap_or(EscapeCharacter::None),
        Cow::Borrowed(bytes),
      ));
    }
    Ok(())
  }
  fn into_expr(self) -> TypedExpr<'s> {
    TypedExpr::String(self)
  }
}

/**
 * TemplateStringToken
 */
#[derive(Default, Debug)]
pub struct TemplateStringToken<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub segments: Vec<(EscapeCharacter, CowByteList<'s>)>,
  pub exprs: Vec<(usize, TypedExpr<'s>)>,
}

impl<'s> TemplateStringToken<'s> {
  fn add_content(&mut self, content: LexicalContent<'s>, escape_type: Option<u8>) -> GenResult<()> {
    match content {
      LexicalContent::Bytes(bytes) => self.segments.push((
        escape_type
          .map(|esc| EscapeCharacter::try_from(esc).unwrap())
          .unwrap_or(EscapeCharacter::None),
        Cow::Borrowed(bytes),
      )),
      LexicalContent::Expression(expr) => self.exprs.push((self.segments.len(), expr)),
    };
    Ok(())
  }
  fn into_expr(self) -> TypedExpr<'s> {
    TypedExpr::TemplateString(self)
  }
}

impl<'s> TemplateStringToken<'s> {
  pub fn get_expr_index(&self, index: usize) -> Option<usize> {
    self.exprs.get(index).map(|expr| expr.0)
  }
}

#[derive(Default, Debug)]
pub struct ObjectToken<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub key: Option<TypedExpr<'s>>,
  pub value: Vec<(TypedExpr<'s>, TypedExpr<'s>)>,
}

impl<'s> ObjectToken<'s> {
  fn add_content(&mut self, content: LexicalContent<'s>, end_byte: Option<u8>) -> GenResult<()> {
    match content {
      LexicalContent::Bytes(bytes) => {
        unreachable!("unexpected object key or value bytes:{:?}", bytes)
      }
      LexicalContent::Expression(expr) => {
        if self.key.is_some() {
          let key = std::mem::take(&mut self.key).unwrap();
          self.value.push((key, expr));
        } else {
          let end_byte = end_byte.unwrap();
          let is_key = end_byte == b':';
          let is_computed_key = end_byte == b']';
          if is_computed_key {
            self.key = Some(expr);
          } else if is_key {
            let key = match expr {
              TypedExpr::String(_) => expr,
              TypedExpr::Ident(ident) => TypedExpr::String(StringToken {
                start_idx: ident.start_idx,
                end_idx: ident.end_idx,
                quote: b'"',
                segments: vec![(EscapeCharacter::None, ident.value.clone())],
              }),
              TypedExpr::Bool(bl) => TypedExpr::String(StringToken {
                start_idx: bl.start_idx,
                end_idx: bl.end_idx,
                quote: b'"',
                segments: vec![(
                  EscapeCharacter::None,
                  Cow::Owned(bl.to_string().as_bytes().to_vec()),
                )],
              }),
              TypedExpr::Keyword(kw) => TypedExpr::String(StringToken {
                start_idx: kw.start_idx,
                end_idx: kw.end_idx,
                quote: b'"',
                segments: vec![(
                  EscapeCharacter::None,
                  Cow::Owned(kw.to_string().as_bytes().to_vec()),
                )],
              }),
              TypedExpr::Number(num) => TypedExpr::String(StringToken {
                start_idx: num.start_idx,
                end_idx: num.end_idx,
                quote: b'"',
                segments: vec![(
                  EscapeCharacter::None,
                  Cow::Owned(num.to_string().as_bytes().to_vec()),
                )],
              }),
              TypedExpr::Array(arr) if arr.items.len() == 1 => arr.items.into_iter().next().unwrap(),
              _ => return Err(SyntaxError::UnexpectedToken(expr.get_start_index(), vec![]).into()),
            };
            self.key = Some(key);
          } else if let TypedExpr::Ident(ident) = &expr {
            let kv = (
              TypedExpr::String(StringToken {
                start_idx: ident.start_idx,
                end_idx: ident.end_idx,
                quote: b'"',
                segments: vec![(EscapeCharacter::None, ident.value.clone())],
              }),
              expr,
            );
            self.value.push(kv);
          } else {
            return Err(SyntaxError::UnexpectedToken(expr.get_start_index(), vec![]).into());
          }
        }
        Ok(())
      }
    }
  }
  fn into_expr(self) -> TypedExpr<'s> {
    TypedExpr::Object(Object {
      fields: self.value,
      start_idx: self.start_idx,
      end_idx: self.end_idx,
    })
  }
}

/**
 * ArrayToken
 */
pub type Array<'s> = ArrayToken<'s>;

#[derive(Debug, Default)]
pub struct ArrayToken<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub items: Vec<TypedExpr<'s>>,
}

impl<'s> ArrayToken<'s> {
  fn add_content(&mut self, content: LexicalContent<'s>, _: Option<u8>) -> GenResult<()> {
    match content {
      LexicalContent::Bytes(bytes) => unreachable!("unexpected array item bytes:{:?}", bytes),
      LexicalContent::Expression(expr) => {
        self.items.push(expr);
      }
    };
    Ok(())
  }
  fn into_expr(self) -> TypedExpr<'s> {
    TypedExpr::Array(self)
  }
}
/**
 * OpToken
 */
pub struct OpToken {
  pub op: &'static Operator,
  pub unary: bool,
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::expr::lexer::MarkByte;
  use crate::expr::typed::{BooleanLiteral, NumberLiteral, NumberValue};

  #[test]
  #[should_panic(expected = "space token")]
  fn spaces_into_expr_panics() {
    let _ = Token::default().into_expr();
  }

  #[test]
  #[should_panic]
  fn ident_rejects_expression_content() {
    let mut ident = IdentifierToken::default();
    let expr = TypedExpr::Bool(BooleanLiteral {
      value: true,
      start_idx: 0,
      end_idx: 4,
    });
    ident
      .add_content(LexicalContent::Expression(expr), None)
      .unwrap();
  }

  #[test]
  #[should_panic(expected = "number token only accept bytes")]
  fn number_rejects_expression_content() {
    let mut num = NumberToken::default();
    let expr = TypedExpr::Bool(BooleanLiteral {
      value: true,
      start_idx: 0,
      end_idx: 4,
    });
    num
      .add_content(LexicalContent::Expression(expr), Some(MarkByte::NumberIntPart as u8))
      .unwrap();
  }

  #[test]
  #[should_panic(expected = "unexpected content_type")]
  fn number_rejects_string_mark() {
    let mut num = NumberToken::default();
    num
      .add_content(
        LexicalContent::Bytes(b"1"),
        Some(MarkByte::StringDoubleQuote as u8),
      )
      .unwrap();
  }

  #[test]
  #[should_panic]
  fn object_rejects_bytes_content() {
    let mut obj = ObjectToken::default();
    obj
      .add_content(LexicalContent::Bytes(b"a"), Some(b':'))
      .unwrap();
  }

  #[test]
  #[should_panic]
  fn array_rejects_bytes_content() {
    let mut arr = ArrayToken::default();
    arr
      .add_content(LexicalContent::Bytes(b"a"), None)
      .unwrap();
  }

  #[test]
  #[should_panic]
  fn escape_char_rejects_unknown() {
    let mut s = String::new();
    set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, std::borrow::Cow::Borrowed(&b"z"[..])));
  }

  #[test]
  fn object_key_from_literals_and_invalid() {
    let mut obj = ObjectToken::default();
    obj
      .add_content(
        LexicalContent::Expression(TypedExpr::Number(NumberLiteral {
          value: NumberValue::Float(1.5),
          start_idx: 0,
          end_idx: 3,
        })),
        Some(b':'),
      )
      .unwrap();
    obj
      .add_content(
        LexicalContent::Expression(TypedExpr::Bool(BooleanLiteral {
          value: true,
          start_idx: 4,
          end_idx: 8,
        })),
        Some(b','),
      )
      .unwrap();
    let _ = format!(
      "{}",
      NumberLiteral {
        value: NumberValue::Float(1.25),
        start_idx: 0,
        end_idx: 4,
      }
    );
    let mut obj2 = ObjectToken::default();
    assert!(obj2
      .add_content(
        LexicalContent::Expression(TypedExpr::Array(ArrayToken::default())),
        Some(b':'),
      )
      .is_err());
    let mut s = StringToken {
      start_idx: 0,
      end_idx: 1,
      quote: b'"',
      segments: vec![],
    };
    s.add_content(
      LexicalContent::Expression(TypedExpr::Bool(BooleanLiteral {
        value: true,
        start_idx: 0,
        end_idx: 1,
      })),
      None,
    )
    .unwrap();
  }
}
