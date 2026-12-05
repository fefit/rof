use super::{
  token::{EscapeCharacter, IdentifierToken, NumberToken, SpacesToken, StringToken, Token},
  Expr,
};
use crate::{
  constants::{
    ARRAY_END_BYTES, GLOBAL_EMPTY_BYTES, OBJECT_DYNKEY_END_BYTES, OBJECT_STATIC_END_BYTES,
    OBJECT_VALUE_END_BYTES, TEMP_STR_END_BYTES,
  },
  error::SyntaxError,
  expr::{
    op::{find_operator_index, OPERATORS},
    token::{ArrayToken, LexicalContent, ObjectToken, TemplateStringToken},
  },
  types::{Byte, GenResult},
  utils::{is_identifier, is_identifier_beginning},
};
use anyhow::Ok;
use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::borrow::Cow;

const NUM_EXIST_DOT: u8 = 0b1;
const NUM_EXIST_EXP: u8 = 0b1 << 1;
// judgement, keep order and step
const SMR_STR_JUDGE: u8 = 1;
const SMR_OP_JUDGE: u8 = 7;
const SMR_JUDGE_ERR: u8 = 8;
pub const SMR_JUDGE_INITIAL: u8 = SMR_STR_JUDGE;
// nest expr
pub const SMR_NEST_EXPR_PARSE: u8 = 10;
// string token
const SMR_STR_PROCESS: u8 = 11;
const SMR_STR_TRANSLATE: u8 = 12;
const SMR_STR_ESC_HEX: u8 = 13;
const SMR_STR_UNI_TYPE_CHECK: u8 = 14;
const SMR_STR_UNICODE_NORMAL: u8 = 15;
const SMR_STR_UNICODE_AWARE: u8 = 16;
const SMR_TEM_STR_PROCESS: u8 = 18;
// number token
const SMR_NUM_PROCESS: u8 = 21;
const SMR_NUM_ZERO_BEGIN: u8 = 22;
const SMR_NUM_MUST_DIGIT: u8 = 23;
const SMR_NUM_FOLLOW_EXP: u8 = 24;
const SMR_NUM_RADIX: u8 = 25;
// space token
const SMR_SPACE_PROCESS: u8 = 31;
// identifier token
const SMR_IDENT_PROCESS: u8 = 41;
// object token
const SMR_OBJ_WAIT_KEY: u8 = 51;
const SMR_OBJ_KEY_END: u8 = 52;
const SMR_OBJ_KEY_COLON: u8 = 53;
const SMR_OBJ_VALUE_END: u8 = 54;
// array token
const SMR_ARR_END: u8 = 61;
// operator token
const SMR_OP_PROCESS: u8 = 71;
// mark bytes
#[derive(Clone, Copy, IntoPrimitive, TryFromPrimitive, Debug)]
#[repr(u8)]
pub enum MarkByte {
  // radix
  NumberBianryRadix = 2,
  NumberOctalRadix = 8,
  NumberHexRadix = 16,
  // number
  NumberIntPart = 21,
  NumberSign = 22,
  NumberDecimalPart = 23,
  NumberExponent = 24,
  // string
  StringDoubleQuote = 34, // b'"'
  StringSingleQuote = 39, // b'\''
}


fn is_radix_digit(mark: u8, byte: u8) -> bool {
  match mark {
    x if x == MarkByte::NumberHexRadix as u8 => byte.is_ascii_hexdigit(),
    x if x == MarkByte::NumberBianryRadix as u8 => byte == b'0' || byte == b'1',
    x if x == MarkByte::NumberOctalRadix as u8 => matches!(byte, b'0'..=b'7'),
    _ => false,
  }
}

pub(crate) fn run_state<'s>(
  expr: &mut Expr<'s>,
  code: &'s [Byte],
  token: &mut Token<'s>,
) -> GenResult<()> {
  match expr.smr_idx {
    SMR_JUDGE_INITIAL => dispatch_initial(expr, code, token),
    SMR_OP_JUDGE => smr_op_judge(expr, code, token),
    SMR_JUDGE_ERR => smr_judge_err(expr, code, token),
    SMR_STR_PROCESS => smr_str_process(expr, code, token),
    SMR_STR_TRANSLATE => smr_str_translate(expr, code, token),
    SMR_STR_ESC_HEX => smr_str_esc_hex(expr, code, token),
    SMR_STR_UNI_TYPE_CHECK => smr_str_uni_type_check(expr, code, token),
    SMR_STR_UNICODE_NORMAL => smr_str_unicode_normal(expr, code, token),
    SMR_STR_UNICODE_AWARE => smr_str_unicode_aware(expr, code, token),
    SMR_TEM_STR_PROCESS => smr_tem_str_process(expr, code, token),
    SMR_NEST_EXPR_PARSE => smr_nest_expr_parse(expr, code, token),
    SMR_NUM_PROCESS => smr_num_process(expr, code, token),
    SMR_NUM_ZERO_BEGIN => smr_num_zero_begin(expr, code, token),
    SMR_NUM_MUST_DIGIT => smr_num_must_digit(expr, code, token),
    SMR_NUM_FOLLOW_EXP => smr_num_follow_exp(expr, code, token),
    SMR_NUM_RADIX => smr_num_radix(expr, code, token),
    SMR_SPACE_PROCESS => smr_space_process(expr, code, token),
    SMR_IDENT_PROCESS => smr_ident_process(expr, code, token),
    SMR_OBJ_WAIT_KEY => smr_obj_wait_key(expr, code, token),
    SMR_OBJ_KEY_END => smr_obj_key_end(expr, code, token),
    SMR_OBJ_KEY_COLON => smr_obj_key_colon(expr, code, token),
    SMR_OBJ_VALUE_END => smr_obj_value_end(expr, code, token),
    SMR_ARR_END => smr_arr_end(expr, code, token),
    SMR_OP_PROCESS => smr_op_process(expr, code, token),
    _ => Err(SyntaxError::UnexpectedToken(expr.cur_idx, vec![expr.cur_byte]).into()),
  }
}

fn dispatch_initial<'s>(
  expr: &mut Expr<'s>,
  code: &'s [Byte],
  token: &mut Token<'s>,
) -> GenResult<()> {
  let byte = expr.cur_byte;
  let cur_idx = expr.cur_idx;
  match byte {
    b'"' | b'\'' => {
      expr.mark_idx = cur_idx + 1;
      expr.mark_byte = byte;
      expr.set_new_token(
        token,
        Token::String(StringToken {
          start_idx: cur_idx,
          end_idx: 0,
          quote: byte,
          segments: vec![],
        }),
        code,
      )?;
      expr.smr_idx = SMR_STR_PROCESS;
      Ok(())
    }
    b'`' => {
      expr.mark_idx = cur_idx + 1;
      expr.set_new_token(
        token,
        Token::TemplateString(TemplateStringToken {
          start_idx: cur_idx,
          end_idx: 0,
          segments: vec![],
          exprs: vec![],
        }),
        code,
      )?;
      expr.smr_idx = SMR_TEM_STR_PROCESS;
      Ok(())
    }
    b'1'..=b'9' => {
      expr.stat = 0;
      expr.mark_byte = MarkByte::NumberIntPart as u8;
      expr.mark_idx = cur_idx;
      expr.set_new_token(
        token,
        Token::Number(NumberToken {
          start_idx: cur_idx,
          ..Default::default()
        }),
        code,
      )?;
      expr.smr_idx = SMR_NUM_PROCESS;
      Ok(())
    }
    b'.'
      if !expr.after_operand && code.get(cur_idx + 1).is_some_and(|b| b.is_ascii_digit()) =>
    {
      expr.stat = NUM_EXIST_DOT;
      expr.mark_byte = MarkByte::NumberDecimalPart as u8;
      expr.mark_idx = cur_idx + 1;
      expr.set_new_token(
        token,
        Token::Number(NumberToken {
          start_idx: cur_idx,
          ..Default::default()
        }),
        code,
      )?;
      expr.smr_idx = SMR_NUM_MUST_DIGIT;
      Ok(())
    }
    b'0' => {
      expr.stat = 0;
      expr.mark_idx = cur_idx;
      expr.set_new_token(
        token,
        Token::Number(NumberToken {
          start_idx: cur_idx,
          ..Default::default()
        }),
        code,
      )?;
      expr.smr_idx = SMR_NUM_ZERO_BEGIN;
      Ok(())
    }
    b if b.is_ascii_whitespace() => {
      expr.set_new_token(
        token,
        Token::Spaces(SpacesToken {
          start_idx: cur_idx,
          content: Cow::Borrowed(&GLOBAL_EMPTY_BYTES),
        }),
        code,
      )?;
      expr.smr_idx = SMR_SPACE_PROCESS;
      Ok(())
    }
    b if is_identifier_beginning(b) => {
      expr.mark_idx = cur_idx;
      expr.set_new_token(
        token,
        Token::Ident(IdentifierToken {
          start_idx: cur_idx,
          ..Default::default()
        }),
        code,
      )?;
      expr.smr_idx = SMR_IDENT_PROCESS;
      Ok(())
    }
    b'{' => {
      if !expr.after_operand {
        expr.set_new_token(
          token,
          Token::Object(ObjectToken {
            start_idx: cur_idx,
            ..Default::default()
          }),
          code,
        )?;
        expr.smr_idx = SMR_OBJ_WAIT_KEY;
        Ok(())
      } else {
        expr.smr_idx = SMR_JUDGE_ERR;
        Err(SyntaxError::UnexpectedToken(cur_idx, vec![b'{']).into())
      }
    }
    b'[' if !expr.after_operand => {
      if expr.is_optional_chaining_pending() {
        expr.smr_idx = SMR_OP_JUDGE;
        smr_op_judge(expr, code, token)
      } else {
        expr.set_new_token(
          token,
          Token::Array(ArrayToken {
            start_idx: cur_idx,
            ..Default::default()
          }),
          code,
        )?;
        expr.set_nest_expr(&ARRAY_END_BYTES, SMR_ARR_END)?;
        Ok(())
      }
    }
    b'}' => {
      expr.smr_idx = SMR_JUDGE_ERR;
      Err(SyntaxError::UnexpectedToken(cur_idx, vec![b'}']).into())
    }
    _ => {
      expr.smr_idx = SMR_OP_JUDGE;
      smr_op_judge(expr, code, token)
    }
  }
}

fn smr_op_judge<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      // operators
      let cur_byte = expr.cur_byte;
      let cur_idx = expr.cur_idx;
      let op_symbols = vec![cur_byte];
      match cur_byte {
        b'(' => {
          // add '('
          expr.end_token(token, code)?;
          expr.validate_alone_keyword(cur_idx, &op_symbols)?;
          expr.add_op_left_round_bracket(code)
        }
        b',' => {
          // add ','
          expr.end_token(token, code)?;
          expr.validate_alone_keyword(cur_idx, &op_symbols)?;
          expr.validate_operator(cur_idx, &op_symbols)?;
          expr.add_op_comma(code)
        }
        b')' => {
          // add ')'
          expr.end_token(token, code)?;
          expr.validate_alone_keyword(cur_idx, &op_symbols)?;
          expr.validate_pair_operator(cur_idx, &op_symbols)?;
          expr.add_op_right_round_bracket(code)
        }
        b']' => {
          // add ']'
          expr.end_token(token, code)?;
          expr.validate_alone_keyword(cur_idx, &op_symbols)?;
          expr.validate_pair_operator(cur_idx, &op_symbols)?;
          expr.add_op_right_square_bracket(code)
        }
        b':' => {
          // add ':'
          expr.end_token(token, code)?;
          expr.validate_alone_keyword(cur_idx, &op_symbols)?;
          expr.validate_operator(cur_idx, &op_symbols)?;
          expr.add_op_colon(code)
        }
        _ => {
          // add other operators
          if let Some(op_idx) = find_operator_index(cur_byte) {
            // mark the index
            expr.mark_idx = expr.cur_idx;
            // cache the operator index
            expr.cache_idx = Some(op_idx);
            // jump to operator
            expr.smr_idx = SMR_OP_PROCESS;
            // return
            Ok(())
          } else {
            // try next handle
            expr.smr_idx += 1;
            expr.process_handle(code, token)
          }
        }
      }
    }

fn smr_judge_err<'s>(expr: &mut Expr<'s>, _code: &'s [Byte], _token: &mut Token<'s>) -> GenResult<()> {
      Err(SyntaxError::UnexpectedToken(expr.cur_idx, vec![expr.cur_byte]).into())
    }

fn smr_str_process<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      if expr.cur_byte == expr.mark_byte {
        let cur_idx = expr.cur_idx;
        // set token end
        token.set_end(cur_idx+1);
        expr.add_content_to_token(code, token, expr.mark_idx, cur_idx, None)?;
        expr.end_token(token, code)?;
        // jump to initial
        expr.smr_idx = SMR_JUDGE_INITIAL;
      } else if expr.cur_byte == b'\\'{
        // translate character
        let mark_idx = expr.mark_idx;
        let cur_idx = expr.cur_idx;
        // add content
        expr.add_content_to_token(code, token, mark_idx, cur_idx, None)?;
        // set utf8 detect
        expr.cache_idx = None;
        expr.mark_idx = cur_idx + 1;
        // jump to translate
        expr.smr_idx = SMR_STR_TRANSLATE;
        expr.smr_cache_idx = SMR_STR_PROCESS;
      }
      Ok(())
    }

fn smr_str_translate<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      match expr.cache_idx{
        Some(idx) => {
          if idx == 1{
            // utf8 character end
            expr.smr_idx = expr.smr_cache_idx;
          } else {
            // utf8 byte queue
            expr.cache_idx = Some(idx - 1);
          }
        }
        None => {
          let cur_byte = expr.cur_byte;
          if (cur_byte >> 3) == 0b11110{
            // 4 bytes character
            expr.cache_idx = Some(3);
          } else if (cur_byte >> 4) == 0b1110 {
            // 3 bytes character
            expr.cache_idx = Some(2);
          } else if (cur_byte >> 5) == 0b110{
            // 2 bytes character
            expr.cache_idx = Some(1);
          } else if cur_byte >> 7 == 0{
            // ascii character
            let cur_idx = expr.cur_idx;
            let next_idx = cur_idx + 1;
            match cur_byte{
              b'n' | b'r' | b't' | b'v' | b'f'  | b'b' | b'0' => {
                expr.add_content_to_token(code, token, cur_idx, next_idx, Some(EscapeCharacter::Char as u8))?;
                expr.smr_idx = expr.smr_cache_idx;
                expr.mark_idx = next_idx;
              },
              b'x' => {
                expr.smr_idx = SMR_STR_ESC_HEX;
                expr.mark_idx = next_idx;
                expr.cache_idx = Some(1);
              },
              b'u' => {
                expr.smr_idx = SMR_STR_UNI_TYPE_CHECK;
              }
              _ => {
                expr.smr_idx = expr.smr_cache_idx;
              }
            };
          } else {
            // wrong utf8
            return Err(SyntaxError::InvalidEncoding(String::from("utf-8"), expr.cur_idx, vec![cur_byte]).into());
          }
        }
      };
      Ok(())
    }

fn smr_str_esc_hex<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
        let cur_byte = expr.cur_byte;
        if cur_byte.is_ascii_hexdigit(){
          if expr.cache_idx.is_some(){
            expr.cache_idx = None;
          } else {
            let next_idx = expr.cur_idx + 1;
            expr.add_content_to_token(code, token, expr.mark_idx, next_idx, Some(EscapeCharacter::Hex as u8))?;
            expr.smr_idx = expr.smr_cache_idx;
            expr.mark_idx = next_idx;
          }
          return Ok(());
        }
        let start_idx = expr.mark_idx - 2;
        Err(SyntaxError::InvalidEncoding(String::from("hex"),start_idx, code[start_idx..expr.cur_idx+1].to_vec()).into())
      }

fn smr_str_uni_type_check<'s>(expr: &mut Expr<'s>, code: &'s [Byte], _token: &mut Token<'s>) -> GenResult<()> {
        let cur_byte = expr.cur_byte;
        if cur_byte == b'{'{
          expr.mark_idx = expr.cur_idx + 1;
          expr.smr_idx = SMR_STR_UNICODE_AWARE;
        } else if cur_byte.is_ascii_hexdigit(){
          expr.mark_idx = expr.cur_idx;
          expr.smr_idx = SMR_STR_UNICODE_NORMAL;
        } else {
          let start_idx = expr.cur_idx -2;
          return Err(SyntaxError::InvalidEncoding(String::from("unicode"), start_idx, code[start_idx..expr.cur_idx+1].to_vec()).into());
        }
        Ok(())
      }

fn smr_str_unicode_normal<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
        let cur_byte = expr.cur_byte;
        if cur_byte.is_ascii_hexdigit(){
          let mark_idx = expr.mark_idx;
          let cur_idx = expr.cur_idx;
          let idx = cur_idx - mark_idx;
          if idx == 3 {
            let next_idx = cur_idx + 1;
            expr.add_content_to_token(code, token, mark_idx, next_idx, Some(EscapeCharacter::Unicode as u8))?;
            expr.mark_idx = next_idx;
            expr.smr_idx = expr.smr_cache_idx;
          }
          Ok(())
        } else {
          let start_idx = expr.mark_idx - 2;
          Err(SyntaxError::InvalidEncoding(String::from("unicode"), start_idx, code[start_idx..expr.cur_idx+1].to_vec()).into())
        }
      }

fn smr_str_unicode_aware<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
        let cur_byte = expr.cur_byte;
        let mark_idx = expr.mark_idx;
        let cur_idx = expr.cur_idx;
        if cur_byte.is_ascii_hexdigit(){
          if cur_idx - mark_idx > 5 {
            let start_idx = mark_idx - 3;
            return Err(SyntaxError::InvalidEncoding(String::from("unicode"), start_idx, code[start_idx..cur_idx+1].to_vec()).into());
          }
        } else if cur_byte == b'}'{
          if cur_idx == mark_idx {
            let start_idx = mark_idx - 3;
            return Err(SyntaxError::InvalidEncoding(String::from("unicode"), start_idx, code[start_idx..cur_idx+1].to_vec()).into());
          }
          expr.add_content_to_token(code, token, mark_idx, cur_idx, Some(EscapeCharacter::Unicode as u8))?;
          expr.mark_idx = cur_idx + 1;
          expr.smr_idx = expr.smr_cache_idx;
        } else {
          let start_idx = mark_idx - 3;
          return Err(SyntaxError::InvalidEncoding(String::from("unicode"), start_idx, code[start_idx..cur_idx+1].to_vec()).into());
        }
        Ok(())
      }

fn smr_tem_str_process<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      if expr.cur_byte == b'`'{
        let cur_idx = expr.cur_idx;
        // set token end index
        token.set_end(cur_idx+1);
        expr.add_content_to_token(code, token, expr.mark_idx, cur_idx, None)?;
        expr.end_token(token, code)?;
        // jump to initial
        expr.smr_idx = SMR_JUDGE_INITIAL;
      } else if expr.cur_byte == b'\\'{
        // translate character
        let mark_idx = expr.mark_idx;
        let cur_idx = expr.cur_idx;
        // add content
        expr.add_content_to_token(code, token, mark_idx, cur_idx, None)?;
        // set utf8 detect
        expr.cache_idx = None;
        expr.mark_idx = cur_idx + 1;
        // jump to translate
        expr.smr_idx = SMR_STR_TRANSLATE;
        expr.smr_cache_idx = SMR_TEM_STR_PROCESS;
      } else if expr.cur_byte == b'$'{
        // save the expr beginning $
        expr.cache_idx = Some(expr.cur_idx);
      } else if expr.cur_byte == b'{'{
        // check if the '{' followed by '$'
        if let Some(cache_idx) = expr.cache_idx{
          if expr.cur_idx == cache_idx + 1{
            // add content
            expr.add_content_to_token(code, token, expr.mark_idx, cache_idx, None)?;
            // set nest expr
            expr.set_nest_expr(&TEMP_STR_END_BYTES, SMR_TEM_STR_PROCESS)?;
          }
          expr.cache_idx = None;
        }
      }
      Ok(())
    }

fn smr_nest_expr_parse<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      let cur_idx = expr.cur_idx;
      let cur_byte = expr.cur_byte;
      if let Some((nest_expr, nest_token)) = &mut expr.nest_expr {
        nest_expr.cur_idx = cur_idx;
        nest_expr.cur_byte = cur_byte;
        if let Err(err) = nest_expr.process_handle(code, nest_token){
          // if byte is '}', then the error must be the last judge step SMR_JUDGE_ERR
          // otherwise if the byte is ',' or ':' or ']', all or them are operator, then the error is SMR_OP_JUDGE
          let last_smr_index = if cur_byte == b'}' { SMR_JUDGE_ERR } else { SMR_OP_JUDGE };
          if !expr.nest_expr_end_bytes.contains(&cur_byte) || nest_expr.smr_idx != last_smr_index {
            return Err(err);
          }
          nest_expr.smr_idx = SMR_JUDGE_INITIAL;
          let smr_cache_idx = expr.smr_cache_idx;
          // check if the end is ok
          // object literal or array literal allow empty items
          let nest_result = nest_expr.end(code, nest_token);
          let mut is_empty_array = false;
          if let Err(e) = nest_result {
            let is_arr_literal_end = smr_cache_idx == SMR_ARR_END;
            if is_arr_literal_end && matches!(e.downcast_ref::<SyntaxError>(), Some(SyntaxError::Empty)){
              // array literal end
              is_empty_array = true;
            } else {
              return Err(e);
            }
          }
          // next index
          let next_idx = cur_idx + 1;
          if !is_empty_array {
            // set the expr in nested
            let cur_expr = expr.pop_nest_expr()?;
            // add content
            let (start_idx, end_idx) = cur_expr.get_pos();
            token.add_content(LexicalContent::Expression(cur_expr), Some(cur_byte)).map_err(|_|{
              SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec())
            })?;
          } else {
            // reset the nest expr
            expr.nest_expr = None;
          }
          // set end of the expr if meet the end symbol
          if let Some(end_byte) = token.end_symbol(){
            if end_byte == cur_byte {
              token.set_end(next_idx);
              expr.end_token(token, code)?;
            }
          }
          // continue the expr parsing
          expr.smr_idx = smr_cache_idx;
          expr.mark_idx = next_idx;
          expr.mark_byte = cur_byte;
        }
        // return
        return Ok(());
      }
      Err(SyntaxError::UnexpectedToken(cur_idx, vec![cur_byte]).into())
    }

fn smr_num_process<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      let cur_byte = expr.cur_byte;
      let cur_stat = expr.stat;
      if cur_byte.is_ascii_digit() {
        // continue when byte is digit
      } else {
        let mark_idx = expr.mark_idx;
        let cur_idx = expr.cur_idx;
        // match byte
        match cur_byte {
          b'_' => {
            // jump to must digit
            expr.smr_idx = SMR_NUM_MUST_DIGIT;
          }
          b'.' if (cur_stat & NUM_EXIST_DOT) == 0 => {
            // float numbers
            expr.add_content_to_token(code, token, mark_idx, cur_idx, Some(expr.mark_byte))?;
            expr.mark_byte = MarkByte::NumberDecimalPart as u8;
            // set mark index
            expr.mark_idx = cur_idx + 1;
            // set can not be dot again
            expr.stat = cur_stat | NUM_EXIST_DOT;
            // jump to must digit
            expr.smr_idx = SMR_NUM_MUST_DIGIT;
          }
          b'e' | b'E' if (cur_stat & NUM_EXIST_EXP) == 0 => {
            // exponent
            expr.add_content_to_token(code, token, mark_idx, cur_idx, Some(expr.mark_byte))?;
            expr.mark_byte = MarkByte::NumberExponent as u8;
            // set mark index
            expr.mark_idx = cur_idx + 1;
            // set can not be exponent again
            expr.stat = cur_stat | NUM_EXIST_EXP;
            // jump to exponent match
            expr.smr_idx = SMR_NUM_FOLLOW_EXP;
          }
          _ => {
            // set token end index
            token.set_end(cur_idx);
            // add content to token
            expr.add_content_to_token(code, token, mark_idx, cur_idx, Some(expr.mark_byte))?;
            expr.end_token(token, code)?;
            // jump to initial match
            expr.smr_idx = SMR_JUDGE_INITIAL;
            expr.process_handle(code, token)?;
          }
        };
      }
      Ok(())
    }

fn smr_num_zero_begin<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      let cur_idx = expr.cur_idx;
      let cur_byte = expr.cur_byte;
      // check if float number
      match cur_byte {
        b'.' => {
          // float number
          expr.mark_byte = MarkByte::NumberDecimalPart as u8;
          expr.mark_idx = cur_idx + 1;
          // add content
          expr.add_content_to_token(code, token, cur_idx - 1, cur_idx, Some(MarkByte::NumberIntPart as u8))?;
          // set can not be dot again
          expr.stat |= NUM_EXIST_DOT;
          // must digit number
          expr.smr_idx = SMR_NUM_MUST_DIGIT;
        }
        b'x' | b'X' => {
          // mark the radix
          let next_idx = cur_idx + 1;
          expr.mark_byte = MarkByte::NumberHexRadix as u8;
          expr.mark_idx = next_idx;
          // add content
          expr.add_content_to_token(code, token, cur_idx, next_idx, Some(expr.mark_byte))?;
          // set stat and jump to radix number
          expr.stat = 1;
          expr.smr_idx = SMR_NUM_RADIX;
        }
        b'b' | b'B' => {
          // mark the radix
          let next_idx = cur_idx + 1;
          expr.mark_byte = MarkByte::NumberBianryRadix as u8;
          expr.mark_idx = next_idx;
          // add content
          expr.add_content_to_token(code, token, cur_idx, next_idx, Some(expr.mark_byte))?;
          // set stat and jump to radix number
          expr.stat = 1;
          expr.smr_idx = SMR_NUM_RADIX;
        }
        b'o' | b'O' => {
          // mark the radix
          let next_idx = cur_idx + 1;
          expr.mark_byte = MarkByte::NumberOctalRadix as u8;
          expr.mark_idx = next_idx;
          // add content
          expr.add_content_to_token(code, token, cur_idx, next_idx, Some(expr.mark_byte))?;
          // set stat and jump to radix number
          expr.stat = 1;
          expr.smr_idx = SMR_NUM_RADIX;
        }
        b'e' | b'E' => {
          // exponent
          expr.mark_byte = MarkByte::NumberExponent as u8;
          expr.mark_idx = cur_idx+1;
          // set can not be exponent/dot again and jump to exponent
          expr.stat |= NUM_EXIST_DOT | NUM_EXIST_EXP;
          expr.smr_idx = SMR_NUM_FOLLOW_EXP;
        }
        _ => {
          // only number zero 0
          token.set_end(cur_idx);
          expr.add_content_to_token(code, token, cur_idx - 1, cur_idx, Some(MarkByte::NumberIntPart as u8))?;
          expr.end_token(token, code)?;
          // back to initial
          expr.smr_idx = SMR_JUDGE_INITIAL;
          expr.process_handle(code, token)?;
        }
      };
      Ok(())
    }

fn smr_num_must_digit<'s>(expr: &mut Expr<'s>, _code: &'s [Byte], _token: &mut Token<'s>) -> GenResult<()> {
      // digit
      if expr.cur_byte.is_ascii_digit() {
        // continue number match
        expr.smr_idx = SMR_NUM_PROCESS;
        // return
        Ok(())
      } else {
        // return error when not digit
        Err(SyntaxError::UnexpectedToken(expr.cur_idx, vec![expr.cur_byte]).into())
      }
    }

fn smr_num_follow_exp<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      // digit
      if expr.cur_byte.is_ascii_digit() {
        let cur_idx = expr.cur_idx;
        // always add sign
        expr.add_content_to_token(code, token, cur_idx, cur_idx+1, Some(MarkByte::NumberSign as u8))?;
        // continue number match
        expr.smr_idx = SMR_NUM_PROCESS;
        // return
        Ok(())
      } else {
        // sign
        if matches!(expr.cur_byte, b'-' | b'+') {
          let cur_idx = expr.cur_idx;
          let next_idx = cur_idx + 1;
          // exponent sign
          expr.add_content_to_token(code, token, cur_idx, next_idx, Some(MarkByte::NumberSign as u8))?;
          // update mark index
          expr.mark_idx = next_idx;
          // jump to must digit
          expr.smr_idx = SMR_NUM_MUST_DIGIT;
          // return
          return Ok(());
        }
        Err(SyntaxError::UnexpectedToken(expr.cur_idx, vec![expr.cur_byte]).into())
      }
    }

fn smr_num_radix<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      if is_radix_digit(expr.mark_byte, expr.cur_byte) {
        // current is radix number
        // allow fllowed by '_'
        expr.stat = 0;
        // return
        Ok(())
      } else if expr.stat == 0 {
        // previous byte is radix number
        if expr.cur_byte == b'_'{
          // next byte must be radix number
          expr.stat = 1;
          // return
          Ok(())
        } else {
          // end of the number
          let cur_idx = expr.cur_idx;
          // set token end index
          token.set_end(cur_idx);
          expr.add_content_to_token(code, token, expr.mark_idx, cur_idx, Some(MarkByte::NumberIntPart as u8))?;
          expr.end_token(token, code)?;
          // back to the initial match
          expr.smr_idx = SMR_JUDGE_INITIAL;
          expr.process_handle(code, token)
        }
      } else {
        Err(SyntaxError::UnexpectedToken(expr.cur_idx, vec![expr.cur_byte]).into())
      }
    }

fn smr_space_process<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      // check if whitespace
      if expr.cur_byte.is_ascii_whitespace() {
        // just continue
        Ok(())
      } else {
        // the space is end
        expr.add_content_to_token(code, token, expr.mark_idx, expr.cur_idx, None)?;
        // back to the initial
        expr.smr_idx = SMR_JUDGE_INITIAL;
        expr.process_handle(code, token)
      }
    }

fn smr_ident_process<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      // if not identifier
      if is_identifier(expr.cur_byte) {
        // just continue
        Ok(())
      } else {
        // add identifier token
        token.set_end(expr.cur_idx);
        expr.add_content_to_token(code, token, expr.mark_idx, expr.cur_idx, None)?;
        expr.end_token(token, code)?;
        // back to the initial match
        expr.smr_idx = SMR_JUDGE_INITIAL;
        expr.process_handle(code, token)
      }
    }

fn smr_obj_wait_key<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      // object key
      let cur_byte = expr.cur_byte;
      if cur_byte == b'}' {
        // end of the object
        token.set_end(expr.cur_idx + 1);
        expr.smr_idx = SMR_JUDGE_INITIAL;
        Ok(())
      } else if cur_byte.is_ascii_whitespace() {
        Ok(())
      } else {
        expr.mark_idx = expr.cur_idx;
        // set nest expr
        let smr_cache_idx = SMR_OBJ_KEY_END;
        if cur_byte == b'['{
          // dynamic key
          expr.set_nest_expr(&OBJECT_DYNKEY_END_BYTES, smr_cache_idx)?;
          Ok(())
        } else {
          // static key
          expr.set_nest_expr(&OBJECT_STATIC_END_BYTES, smr_cache_idx)?;
          expr.process_handle(code, token)
        }
      }
    }

fn smr_obj_key_end<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      // object key end
      let mark_byte = expr.mark_byte;
      if mark_byte == b']'{
        expr.smr_idx = SMR_OBJ_KEY_COLON;
      } else if mark_byte == b','{
        expr.smr_idx = SMR_OBJ_WAIT_KEY;
      } else if mark_byte == b'}'{
        expr.smr_idx = SMR_JUDGE_INITIAL;
      } else if mark_byte == b':'{
        // object value
        expr.set_nest_expr(&OBJECT_VALUE_END_BYTES, SMR_OBJ_VALUE_END)?;
      } else {
        return Err(SyntaxError::UnexpectedToken(expr.mark_idx, vec![mark_byte]).into());
      }
      expr.process_handle(code, token)
    }

fn smr_obj_key_colon<'s>(expr: &mut Expr<'s>, _code: &'s [Byte], _token: &mut Token<'s>) -> GenResult<()> {
      // object dynamic key end
      let cur_byte = expr.cur_byte;
      if cur_byte == b':'{
        // the key is end
        expr.set_nest_expr(&OBJECT_VALUE_END_BYTES, SMR_OBJ_VALUE_END)?;
        // start the value parse
        return Ok(());
      }
      if cur_byte.is_ascii_whitespace(){
        // ignore whitespaces
        return Ok(())
      }
      Err(SyntaxError::UnexpectedToken(expr.cur_idx, vec![cur_byte]).into())
    }

fn smr_obj_value_end<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      // object value end
      let mark_byte = expr.mark_byte;
      if mark_byte == b','{
        expr.smr_idx = SMR_OBJ_WAIT_KEY;
      } else if mark_byte == b'}' {
        // jump initial
        expr.smr_idx = SMR_JUDGE_INITIAL;
      } else {
        return Err(SyntaxError::UnexpectedToken(expr.mark_idx, vec![mark_byte]).into());
      }
      expr.process_handle(code, token)
    }

fn smr_arr_end<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      let mark_byte = expr.mark_byte;
      if mark_byte == b',' {
        // array item end
        expr.set_nest_expr(&ARRAY_END_BYTES, SMR_ARR_END)?;
      } else if mark_byte == b']' {
        // back to the initial
        expr.smr_idx = SMR_JUDGE_INITIAL;
      } else {
        return Err(SyntaxError::UnexpectedToken(expr.mark_idx, vec![mark_byte]).into());
      }
      expr.process_handle(code, token)
    }

fn smr_op_process<'s>(expr: &mut Expr<'s>, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
      let op_idx = expr.cache_idx.expect("operator index must exist");
      let cur_op = &OPERATORS[op_idx];
      let mark_idx = expr.mark_idx;
      if !cur_op.last {
        let cur_byte = expr.cur_byte;
        let cur_idx = expr.cur_idx;
        let len = cur_idx - mark_idx;
        let cur_op_symbols = &cur_op.symbols;
        let first_byte = cur_op_symbols[0];
        for (idx, op) in OPERATORS[op_idx..].iter().enumerate(){
          let symbols = &op.symbols;
          if symbols[0] != first_byte {
            break;
          }
          let prefix_ok = len == 1 || cur_op_symbols[1..len] == op.symbols[1..len];
          if symbols.len() > len && symbols[len] == cur_byte && (idx == 0 || prefix_ok){
            // if match the next operators
            if idx != 0 {
              expr.cache_idx = Some(op_idx + idx);
            }
            // just return
            return Ok(());
          }
        }
        // not found an operator match current byte
        if cur_op_symbols.len() != len {
          // the operator is not ended
          return Err(SyntaxError::UnexpectedToken(mark_idx, code[mark_idx..cur_idx+1].to_vec()).into());
        }
      }
      expr.end_token(token, code)?;
      expr.validate_alone_keyword(mark_idx, &cur_op.symbols)?;
      expr.push_operator(cur_op, mark_idx, code)?;
      expr.smr_idx = SMR_JUDGE_INITIAL;
      expr.process_handle(code, token)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::expr::{token::Token, Expr};

  #[test]
  fn radix_and_unknown_state() {
    assert!(is_radix_digit(MarkByte::NumberHexRadix as u8, b'a'));
    assert!(is_radix_digit(MarkByte::NumberBianryRadix as u8, b'1'));
    assert!(!is_radix_digit(MarkByte::NumberBianryRadix as u8, b'2'));
    assert!(is_radix_digit(MarkByte::NumberOctalRadix as u8, b'7'));
    assert!(!is_radix_digit(MarkByte::NumberOctalRadix as u8, b'8'));
    assert!(!is_radix_digit(0, b'1'));
    let mut expr = Expr::new();
    expr.smr_idx = 250;
    expr.cur_byte = b'x';
    let mut token = Token::default();
    assert!(run_state(&mut expr, b"x", &mut token).is_err());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_OP_JUDGE;
    expr.cur_byte = b'>';
    expr.cur_idx = 0;
    let _ = run_state(&mut expr, b">>>", &mut Token::default());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_STR_TRANSLATE;
    expr.cache_idx = Some(1);
    expr.smr_cache_idx = SMR_STR_PROCESS;
    expr.cur_byte = 0x80;
    let _ = run_state(&mut expr, b"\x80", &mut Token::default());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_STR_TRANSLATE;
    expr.cache_idx = Some(3);
    expr.cur_byte = 0x80;
    let _ = run_state(&mut expr, b"\x80\x80\x80", &mut Token::default());

    for &lead in &[0xF0u8, 0xE0, 0xC2] {
      let mut expr = Expr::new();
      expr.smr_idx = SMR_STR_TRANSLATE;
      expr.cache_idx = None;
      expr.cur_idx = 0;
      expr.cur_byte = lead;
      let code = [lead, 0x80, 0x80, 0x80];
      let _ = run_state(&mut expr, &code, &mut Token::default());
    }

    let mut expr = Expr::new();
    expr.smr_idx = SMR_JUDGE_ERR;
    expr.cur_idx = 0;
    expr.cur_byte = b'!';
    let _ = run_state(&mut expr, b"!", &mut Token::default());

    expr.after_operand = true;
    let mut ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b'"';
    expr.cur_idx = 0;
    expr.smr_idx = SMR_JUDGE_INITIAL;
    let _ = dispatch_initial(&mut expr, b"\"", &mut ident);
    expr.after_operand = true;
    ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b'`';
    let _ = dispatch_initial(&mut expr, b"`", &mut ident);
    expr.after_operand = true;
    ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b'2';
    let _ = dispatch_initial(&mut expr, b"2", &mut ident);
    expr.after_operand = true;
    ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b'0';
    let _ = dispatch_initial(&mut expr, b"0", &mut ident);
    expr.after_operand = true;
    ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b' ';
    let _ = dispatch_initial(&mut expr, b" ", &mut ident);
    expr.after_operand = true;
    ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b'z';
    let _ = dispatch_initial(&mut expr, b"z", &mut ident);
    expr.after_operand = false;
    ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b'{';
    let _ = dispatch_initial(&mut expr, b"{", &mut ident);
    expr.after_operand = false;
    ident = Token::Ident(IdentifierToken::default());
    expr.cur_byte = b'[';
    let _ = dispatch_initial(&mut expr, b"[", &mut ident);

    let mut expr = Expr::new();
    expr.smr_idx = SMR_OBJ_KEY_END;
    expr.mark_byte = b'x';
    expr.cur_byte = b'x';
    let _ = run_state(&mut expr, b"x", &mut Token::default());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_OBJ_KEY_COLON;
    expr.cur_byte = b' ';
    expr.cur_idx = 0;
    let _ = run_state(&mut expr, b" ", &mut Token::default());
    expr.cur_byte = b'x';
    let _ = run_state(&mut expr, b"x", &mut Token::default());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_OBJ_VALUE_END;
    expr.mark_byte = b';';
    expr.cur_byte = b';';
    let _ = run_state(&mut expr, b";", &mut Token::default());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_ARR_END;
    expr.mark_byte = b';';
    expr.cur_byte = b';';
    let _ = run_state(&mut expr, b";", &mut Token::default());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_NEST_EXPR_PARSE;
    expr.nest_expr = None;
    expr.cur_byte = b'}';
    expr.cur_idx = 0;
    let _ = run_state(&mut expr, b"}", &mut Token::default());

    let mut expr = Expr::new();
    expr.smr_idx = SMR_OP_PROCESS;
    expr.cache_idx = find_operator_index(b'&');
    expr.mark_idx = 0;
    expr.cur_idx = 1;
    expr.cur_byte = b'x';
    let _ = run_state(&mut expr, b"&x", &mut Token::default());
  }
}
