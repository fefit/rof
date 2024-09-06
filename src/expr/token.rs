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

pub type Token<'s> = Box<dyn IToken<'s>>;
pub enum LexicalContent<'s> {
  Bytes(&'s [Byte]),
  Expression(TypedExpr<'s>),
}
pub trait IToken<'s>: Debug + 's {
  fn get_start_index(&self) -> usize;
  fn get_end_index(&self) -> usize;
  fn get_pos(&self) -> CodeRange {
    (self.get_start_index(), self.get_end_index())
  }
  fn set_end(&mut self, _end_idx: usize) {}
  fn end_symbol(&self) -> Option<Byte> {
    None
  }
  fn is_end(&self) -> bool {
    false
  }
  fn bytes(&self) -> &[u8] {
    &[]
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

impl<'s> IToken<'s> for OperatorToken {
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    unreachable!("space token should not appear in expression")
  }
  fn r#type(&self) -> TokenType {
    TokenType::Op
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.start_idx + self.op.symbols.len()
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
  fn is_end(&self) -> bool {
    true
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.start_idx + self.content.len()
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
  fn bytes(&self) -> &[u8] {
    &self.content
  }
  fn is_end(&self) -> bool {
    !self.content.is_empty()
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.start_idx + self.content.len()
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

impl<'s> IToken<'s> for NumberToken<'s> {
  fn add_content(
    &mut self,
    content: LexicalContent<'s>,
    content_type: Option<u8>,
  ) -> GenResult<()> {
    let content_type = content_type
      .expect("number token call the `add_content` must pass the content type parameter");
    let content_type = MarkByte::try_from(content_type).expect("wrong content_type parameter");
    println!("增加content_type:{:?}", content_type);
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
  // type
  fn r#type(&self) -> TokenType {
    TokenType::Number
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.end_idx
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
        println!("self.int:{:?}", self.int);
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
  fn set_end(&mut self, end_idx: usize) {
    self.end_idx = end_idx;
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

impl<'s> IToken<'s> for StringToken<'s> {
  fn set_end(&mut self, end_idx: usize) {
    self.end_idx = end_idx;
  }
  fn is_end(&self) -> bool {
    self.end_idx > self.start_idx
  }
  fn end_symbol(&self) -> Option<Byte> {
    Some(self.quote)
  }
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
  fn r#type(&self) -> TokenType {
    TokenType::String
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.end_idx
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
  pub segments: Vec<(EscapeCharacter, CowByteList<'s>)>,
  pub exprs: Vec<(usize, TypedExpr<'s>)>,
}

impl<'s> IToken<'s> for TemplateStringToken<'s> {
  fn set_end(&mut self, end_idx: usize) {
    self.end_idx = end_idx;
  }
  fn is_end(&self) -> bool {
    self.end_idx > self.start_idx
  }
  fn end_symbol(&self) -> Option<Byte> {
    Some(b'`')
  }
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
  fn r#type(&self) -> TokenType {
    TokenType::String
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.end_idx
  }
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    TypedExpr::TemplateString(*self)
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

impl<'s> IToken<'s> for ObjectToken<'s> {
  fn set_end(&mut self, end_idx: usize) {
    self.end_idx = end_idx;
  }
  fn is_end(&self) -> bool {
    self.end_idx > self.start_idx
  }
  fn end_symbol(&self) -> Option<Byte> {
    Some(b'}')
  }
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
          if is_key {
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
  fn r#type(&self) -> TokenType {
    TokenType::Object
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.end_idx
  }
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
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

impl<'s> IToken<'s> for ArrayToken<'s> {
  fn set_end(&mut self, end_idx: usize) {
    self.end_idx = end_idx;
  }
  fn is_end(&self) -> bool {
    self.end_idx > self.start_idx
  }
  fn end_symbol(&self) -> Option<Byte> {
    Some(b']')
  }
  fn add_content(&mut self, content: LexicalContent<'s>, _: Option<u8>) -> GenResult<()> {
    match content {
      LexicalContent::Bytes(bytes) => unreachable!("unexpected array item bytes:{:?}", bytes),
      LexicalContent::Expression(expr) => {
        self.items.push(expr);
      }
    };
    Ok(())
  }
  fn r#type(&self) -> TokenType {
    TokenType::Array
  }
  fn get_start_index(&self) -> usize {
    self.start_idx
  }
  fn get_end_index(&self) -> usize {
    self.end_idx
  }
  fn into_expr(self: Box<Self>) -> TypedExpr<'s> {
    TypedExpr::Array(*self)
  }
}
/**
 * OpToken
 */
pub struct OpToken {
  pub op: &'static Operator,
  pub unary: bool,
}
