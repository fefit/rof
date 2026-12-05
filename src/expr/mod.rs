use std::{borrow::Cow, sync::Mutex};

use lazy_static::lazy_static;
use lexer::SMR_NEST_EXPR_PARSE;

use self::{
  lexer::{run_state, SMR_JUDGE_INITIAL},
  op::{Operator, OperatorType, OPERATORS, OP_COLON, OP_IN, OP_PAREN_FNCALL, OP_PAREN_GROUP},
  token::{is_space_token, LexicalContent, OperatorToken, SpacesToken, Token, TokenType},
  typed::{
    Assignment, BinaryExpression, ConditionalExpression, Expression, ExpressionGroups,
    FunctionCall, Keyword, KeywordType, MemberVisitor, ObjectVisitor, TypedExpr, UnaryExpression,
  },
};
use crate::{
  constants::GLOBAL_EMPTY_BYTES,
  error::SyntaxError,
  types::{Byte, CodeRange, GenResult},
};
// mod
pub mod code;
pub mod lexer;
pub mod op;
pub mod token;
pub mod typed;

pub type OpStackPopHandle = Box<dyn Fn(&'static Operator) -> Result<bool, ()> + Send + Sync>;

lazy_static! {
  // expr options
  static ref GLOBAL_EXPR_OPTIONS: Mutex<ExprOptions> = Mutex::new(ExprOptions::default());
  // ')' group operator
  static ref OP_RIGHT_PAREN_POP_HANDLE: OpStackPopHandle = {
    Box::new(|op: &Operator|{
      // find matched operator
      if op.symbols[0] == b'('{
        return Ok(false);
      }
      // unmatched pair
      if op.pair {
        return Err(());
      }
      // pop all operators
      Ok(true)
    })
  };
  // ',' sequence operator
  static ref OP_COMMA_POP_HANDLE: OpStackPopHandle = {
    Box::new(|op: &Operator|{
      // find matched operator
      if op.pair {
        return Ok(false);
      }
      // pop all operators
      Ok(true)
    })
  };
  // ']' computed member access operator
  static ref OP_RIGHT_SQUARE_BRACKET_POP_HANDLE: OpStackPopHandle = {
    Box::new(|op: &Operator|{
      // find matched operator
      if matches!(op.otype, OperatorType::ComputedMemberAccess){
        return Ok(false);
      }
      // unmatched pair
      if op.pair {
        return Err(());
      }
      // pop all operators until '['
      Ok(!matches!(op.otype, OperatorType::ComputedMemberAccess))
    })
  };
  // '(' function call operator
  static ref OP_FUNCTION_CALL_POP_HANDLE: OpStackPopHandle = {
    let func_call_op_priority = OP_PAREN_FNCALL.priority;
    Box::new(move |op: &Operator|{
      // stop on pair operator
      if op.pair {
        return Ok(false);
      }
      // until operator's priority less than or equal
      Ok(func_call_op_priority <= op.priority)
    })
  };
  // ':' conditional operator
  static ref OP_COLON_POP_HANDLE: OpStackPopHandle = {
    let op_colon_priority = OP_COLON.priority;
    Box::new(move |op: &Operator|{
      // find the match operator
      if matches!(op.otype, OperatorType::Conditional){
        return Ok(false);
      }
      // unmatched pair
      if op.pair {
        return Err(());
      }
      // until operator's priority less than or equal
      Ok(op_colon_priority <= op.priority)
    })
  };
  //  'in' operator
  static ref OP_IN_POP_HANDLE: OpStackPopHandle = {
    let op_in_priorty = OP_IN.priority;
    Box::new(move |op: &Operator|{
      if op.pair {
        return Ok(false);
      }
      // until operator's priority less than or equal
      Ok(op_in_priorty <= op.priority)
    })
  };
}

#[derive(Debug, Default)]
pub struct ExprOptions {
  pub no_assign: bool,
  pub strict_equal: bool,
  pub no_conditional: bool,
}

/**
 * Expr
 */
#[derive(Debug)]
pub struct Expr<'s> {
  // after operand
  pub must_keyword_alone: bool,
  pub must_keyword_fn: bool,
  pub must_for_in: bool,
  pub must_arrow_fn: bool,
  pub after_operand: bool,
  pub is_wait_end: bool,
  pub smr_idx: u8,
  pub smr_cache_idx: u8,
  pub stat: u8,
  pub mark_idx: usize,
  pub cur_idx: usize,
  pub mark_byte: Byte,
  pub cur_byte: Byte,
  pub cache_idx: Option<usize>,
  pub arrow_mark_range: Option<CodeRange>,
  pub nest_expr: Option<(Box<Expr<'s>>, Token<'s>)>,
  pub nest_expr_end_bytes: &'static [Byte],
  pub nest_depth: u16,
  pub queue: Vec<TypedExpr<'s>>,
  pub op_token_stack: Vec<OperatorToken>,
}

impl<'s> Default for Expr<'s> {
  fn default() -> Self {
    Expr::new()
  }
}

impl<'s> Expr<'s> {
  pub fn new() -> Self {
    Expr {
      must_keyword_alone: false,
      must_keyword_fn: false,
      must_for_in: false,
      must_arrow_fn: false,
      after_operand: false,
      is_wait_end: false,
      stat: 0,
      cur_idx: 0,
      mark_idx: 0,
      cache_idx: None,
      arrow_mark_range: None,
      cur_byte: b'\0',
      mark_byte: b'\0',
      smr_idx: SMR_JUDGE_INITIAL,
      smr_cache_idx: SMR_JUDGE_INITIAL,
      nest_expr: None,
      nest_expr_end_bytes: &GLOBAL_EMPTY_BYTES,
      nest_depth: 0,
      queue: vec![],
      op_token_stack: vec![],
    }
  }
  // jump initial
  #[inline]
  fn jump_initial_match(&mut self) {
    self.smr_idx = SMR_JUDGE_INITIAL;
  }

  #[inline]
  fn validate_pair_operator(&mut self, start_idx: usize, symbols: &[Byte]) -> GenResult<()> {
    if !self.after_operand {
      if let Some(op_token) = self.op_token_stack.last() {
        if op_token.op.pair {
          return Ok(());
        }
      }
      return Err(SyntaxError::UnexpectedToken(start_idx, symbols.to_vec()).into());
    }
    Ok(())
  }

  #[inline]
  fn validate_alone_keyword(&self, start_idx: usize, symbols: &[Byte]) -> GenResult<()> {
    if self.must_keyword_alone {
      return Err(SyntaxError::UnexpectedToken(start_idx, symbols.to_vec()).into());
    }
    Ok(())
  }

  #[inline]
  fn validate_operator(&mut self, start_idx: usize, symbols: &[Byte]) -> GenResult<()> {
    if !self.after_operand {
      return Err(SyntaxError::UnexpectedToken(start_idx, symbols.to_vec()).into());
    }
    Ok(())
  }

  // end the previous token
  #[inline]
  fn end_token(&mut self, token: &mut Token<'s>, code: &'s [Byte]) -> GenResult<()> {
    self.set_new_token(
      token,
      Token::Spaces(SpacesToken {
        start_idx: self.cur_idx,
        content: Cow::Borrowed(&GLOBAL_EMPTY_BYTES),
      }),
      code,
    )
  }

  // set new token
  #[inline]
  fn set_new_token(
    &mut self,
    prev_token: &mut Token<'s>,
    new_token: Token<'s>,
    code: &'s [Byte],
  ) -> GenResult<()> {
    // use new token replace previous token
    let prev_token = std::mem::replace(prev_token, new_token);
    if !is_space_token(&prev_token) {
      // push previous token to queue
      self.add_to_queue(prev_token, code)
    } else {
      Ok(())
    }
  }

  #[inline]
  fn set_nest_expr(&mut self, end_bytes: &'static [Byte], judge_smr_idx: u8) -> GenResult<()> {
    if self.nest_depth >= 32 {
      return Err(SyntaxError::UnexpectedToken(self.cur_idx, vec![self.cur_byte]).into());
    }
    let mut inner = Expr::new();
    inner.nest_depth = self.nest_depth + 1;
    self.nest_expr = Some((Box::new(inner), Token::default()));
    self.smr_idx = SMR_NEST_EXPR_PARSE;
    self.smr_cache_idx = judge_smr_idx;
    self.nest_expr_end_bytes = end_bytes;
    Ok(())
  }

  #[inline]
  fn pop_nest_expr(&mut self) -> GenResult<TypedExpr<'s>> {
    std::mem::take(&mut self.nest_expr).unwrap().0.typed()
  }

  // add token to queue
  #[inline]
  fn add_to_queue(&mut self, prev_token: Token<'s>, code: &'s [Byte]) -> GenResult<()> {
    if !is_space_token(&prev_token) {
      if self.must_keyword_alone {
        let (start_idx, end_idx) = prev_token.get_pos();
        return Err(
          SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec()).into(),
        );
      }
      if self.after_operand {
        if matches!(prev_token.r#type(), TokenType::Ident) && prev_token.bytes() == b"in" {
          let op_token = OperatorToken::new(&OP_IN, prev_token.get_start_index(), false);
          return self.add_op_in(op_token, code);
        }
        let (start_idx, end_idx) = prev_token.get_pos();
        return Err(
          SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec()).into(),
        );
      }
      let typed_expr = prev_token.into_expr();
      if let TypedExpr::Keyword(kw) = &typed_expr {
        if !kw.is_nullish() {
          // `include(...)` is a call that may appear on the RHS of assignment.
          if !self.queue.is_empty() && !matches!(kw.r#type, KeywordType::Include) {
            let (start_idx, end_idx) = typed_expr.get_pos();
            return Err(
              SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec()).into(),
            );
          }
          if kw.must_alone() {
            self.must_keyword_alone = true;
          } else if kw.must_fn() && self.queue.is_empty() {
            self.must_keyword_fn = true;
            self.must_for_in = matches!(kw.r#type, KeywordType::For);
          }
        }
      }
      self.after_operand = true;
      self.queue.push(typed_expr);
    }
    Ok(())
  }

  // add content to token
  #[inline]
  fn add_content_to_token(
    &mut self,
    code: &'s [Byte],
    token: &mut Token<'s>,
    start_idx: usize,
    end_idx: usize,
    content_type: Option<u8>,
  ) -> GenResult<()> {
    if start_idx != end_idx {
      token.add_content(
        LexicalContent::Bytes(&code[start_idx..end_idx]),
        content_type,
      )?;
    };
    Ok(())
  }

  // process current byte
  #[inline]
  fn process_handle(&mut self, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
    run_state(self, code, token)
  }

  #[inline]
  fn add_op_left_round_bracket(&mut self, code: &'s [Byte]) -> GenResult<()> {
    let mut is_optional = false;
    let mut is_fn = true;
    let op: &Operator = if self.after_operand {
      &OP_PAREN_FNCALL
    } else if self.is_fixed_optional_op() {
      is_optional = true;
      &OP_PAREN_FNCALL
    } else {
      // group operator
      // has the highest oprand priority
      is_fn = false;
      &OP_PAREN_GROUP
    };
    // when is function, should pop operator stack
    if is_fn {
      let _ = self.pop_op_stack_eles(&OP_FUNCTION_CALL_POP_HANDLE, false, code)?;
    }
    self
      .op_token_stack
      .push(OperatorToken::new(op, self.cur_idx, is_optional));
    self.after_operand = false;
    self.jump_initial_match();
    Ok(())
  }

  #[inline]
  fn add_op_right_square_bracket(&mut self, code: &'s [Byte]) -> GenResult<()> {
    if !self.pop_op_stack_eles(&OP_RIGHT_SQUARE_BRACKET_POP_HANDLE, true, code)? {
      return Err(SyntaxError::UnexpectedToken(self.cur_idx, vec![b']']).into());
    }
    self.after_operand = true;
    self.jump_initial_match();
    Ok(())
  }

  #[inline]
  fn add_op_right_round_bracket(&mut self, code: &'s [Byte]) -> GenResult<()> {
    if !self.pop_op_stack_eles(&OP_RIGHT_PAREN_POP_HANDLE, true, code)? {
      return Err(SyntaxError::UnexpectedToken(self.cur_idx, vec![b')']).into());
    }
    self.after_operand = true;
    self.jump_initial_match();
    Ok(())
  }

  #[inline]
  fn add_op_colon(&mut self, code: &'s [Byte]) -> GenResult<()> {
    loop {
      if !self.pop_op_stack_eles(&OP_COLON_POP_HANDLE, false, code)? {
        return Err(SyntaxError::UnexpectedToken(self.cur_idx, vec![b':']).into());
      }
      let already_colon = self
        .op_token_stack
        .last()
        .map(|op| matches!(op.op.otype, OperatorType::Conditional) && op.flag)
        .unwrap_or(false);
      if already_colon {
        let op_token = self.op_token_stack.pop().unwrap();
        self.add_op_to_output(op_token, code)?;
        continue;
      }
      if let Some(top) = self.op_token_stack.last_mut() {
        if matches!(top.op.otype, OperatorType::Conditional) {
          top.flag = true;
          break;
        }
      }
      return Err(SyntaxError::UnexpectedToken(self.cur_idx, vec![b':']).into());
    }
    self.after_operand = false;
    self.jump_initial_match();
    Ok(())
  }

  #[inline]
  fn add_op_comma(&mut self, code: &'s [Byte]) -> GenResult<()> {
    if !self.pop_op_stack_eles(&OP_COMMA_POP_HANDLE, false, code)? {
      return Err(SyntaxError::UnexpectedToken(self.cur_idx, vec![b',']).into());
    }
    self.after_operand = false;
    self.jump_initial_match();
    Ok(())
  }

  #[inline]
  fn add_op_in(&mut self, op_token: OperatorToken, code: &'s [Byte]) -> GenResult<()> {
    let _ = self.pop_op_stack_eles(&OP_IN_POP_HANDLE, false, code)?;
    self.op_token_stack.push(op_token);
    self.after_operand = false;
    self.jump_initial_match();
    Ok(())
  }

  #[inline]
  fn pop_op_stack_eles(
    &mut self,
    pop_handle: &OpStackPopHandle,
    pop_stop: bool,
    code: &'s [Byte],
  ) -> GenResult<bool> {
    let mut found = false;
    while let Some(op_token) = self.op_token_stack.last() {
      let need_pop = pop_handle(op_token.op).map_err(|_| {
        SyntaxError::UnexpectedToken(op_token.start_idx, op_token.op.symbols.to_vec())
      })?;
      if need_pop {
        let op_token = self.op_token_stack.pop().unwrap();
        self.add_op_to_output(op_token, code)?;
      } else {
        if pop_stop {
          let op_token = self.op_token_stack.pop().unwrap();
          self.add_op_to_output(op_token, code)?;
        }
        found = true;
        break;
      }
    }
    Ok(found)
  }

  #[inline]
  fn get_pipeline_op_token(&mut self) -> Option<&mut OperatorToken> {
    self
      .op_token_stack
      .iter_mut()
      .rev()
      .find(|op_token| matches!(op_token.op.otype, OperatorType::Pipeline))
  }

  #[inline]
  fn is_fixed_pipeline_topic_op(&mut self, op: &Operator) -> bool {
    if matches!(op.otype, OperatorType::Remainder) {
      if let Some(pipe_op) = self.get_pipeline_op_token() {
        pipe_op.flag = true;
        let end_idx = self.cur_idx;
        self.after_operand = true;
        self.queue.push(TypedExpr::Keyword(Keyword {
          start_idx: end_idx - 1,
          end_idx,
          r#type: KeywordType::PipeTopic,
        }));
        self.jump_initial_match();
        return true;
      }
    }
    false
  }

  #[inline]
  fn is_optional_chaining_pending(&self) -> bool {
    self
      .op_token_stack
      .last()
      .is_some_and(|op| matches!(op.op.otype, OperatorType::OptionalChaining))
  }

  #[inline]
  fn is_fixed_optional_op(&mut self) -> bool {
    if self.is_optional_chaining_pending() {
      self.op_token_stack.pop();
      return true;
    }
    false
  }

  #[inline]
  fn push_operator(
    &mut self,
    mut op: &'static Operator,
    start_idx: usize,
    code: &'s [Byte],
  ) -> GenResult<()> {
    // judge operator
    // not allowed assignment
    let expr_options = GLOBAL_EXPR_OPTIONS.lock().unwrap();
    if op.assign && expr_options.no_assign {
      return Err(SyntaxError::UnexpectedToken(start_idx, op.symbols.to_vec()).into());
    }
    // not allowed non strict equal
    if expr_options.strict_equal
      && matches!(op.otype, OperatorType::Equality | OperatorType::Inequality)
    {
      return Err(SyntaxError::UnexpectedToken(start_idx, op.symbols.to_vec()).into());
    }
    // not allowed conditional operator
    if expr_options.no_conditional && matches!(op.otype, OperatorType::Conditional) {
      return Err(SyntaxError::UnexpectedToken(start_idx, op.symbols.to_vec()).into());
    }
    // check if empty group
    if self.must_arrow_fn {
      if matches!(op.otype, OperatorType::Arrow) {
        self.must_arrow_fn = false;
      } else {
        return Err(SyntaxError::UnexpectedToken(start_idx, op.symbols.to_vec()).into());
      }
    }
    let op_idx = self.cache_idx.expect("operator index must set");
    let op_token_stack = &mut self.op_token_stack;
    let mut optional_flag = false;
    if self.after_operand {
      // fix amibiguous operator
      // ** unary plus -> addition
      // ** prefix increment -> postfix increment
      // ** the same for '-' & '--'
      if op.amiguity {
        op = &OPERATORS[op_idx + 1];
      }
      // after operand should binary operator
      if op.unary {
        if matches!(
          op.otype,
          OperatorType::PostfixIncrement | OperatorType::PostfixDecrement
        ) {
          // only ++ and -- are allowed
          // but continuous mixed ++/-- are not allowed
          if let Some(last_op) = op_token_stack.last() {
            if matches!(
              last_op.op.otype,
              OperatorType::PostfixIncrement
                | OperatorType::PostfixDecrement
                | OperatorType::PrefixIncrement
                | OperatorType::PrefixDecrement
            ) {
              return Err(
                SyntaxError::UnexpectedToken(last_op.start_idx, last_op.op.symbols.to_vec()).into(),
              );
            }
          }
        } else {
          // wrong unary operators
          return Err(SyntaxError::UnexpectedToken(start_idx, op.symbols.to_vec()).into());
        }
      } else {
        // binary operator/or conditional
        self.after_operand = false;
      }
    } else {
      // after binary operator, only allow unary operators
      if !op.unary {
        // fix pipeline topic
        if self.is_fixed_pipeline_topic_op(op) {
          return Ok(());
        } else if matches!(op.otype, OperatorType::ComputedMemberAccess)
          && self.is_fixed_optional_op()
        {
          optional_flag = true;
        } else {
          return Err(SyntaxError::UnexpectedToken(start_idx, op.symbols.to_vec()).into());
        }
      }
    }
    let cur_priority = op.priority;
    let pop_handle: OpStackPopHandle = if op.rtl {
      Box::new(move |op| {
        // stop when meet pair op
        if op.pair {
          return Ok(false);
        }
        // pop operator which's priority greater than
        Ok(op.priority > cur_priority)
      })
    } else {
      Box::new(move |op| {
        // stop when meet pair op
        if op.pair {
          return Ok(false);
        }
        // pop operator which's priority greater than or equal
        Ok(op.priority >= cur_priority)
      })
    };
    // pop operators
    let _ = self.pop_op_stack_eles(&pop_handle, false, code)?;
    // add current operator
    self
      .op_token_stack
      .push(OperatorToken::new(op, self.mark_idx, optional_flag));
    // return
    Ok(())
  }

  #[inline]
  fn add_op_to_output(&mut self, op_token: OperatorToken, code: &'s [Byte]) -> GenResult<()> {
    let op = op_token.op;
    let op_start_idx = op_token.start_idx;
    if op.unary {
      if let Some(cur_expr) = self.queue.pop() {
        if op.assign
          && !matches!(
            &cur_expr,
            TypedExpr::Ident(_) | TypedExpr::ObjectVisitor(_) | TypedExpr::MemberVisitor(_)
          )
        {
          // wrong unary
          return Err(SyntaxError::UnexpectedToken(op_start_idx, op.symbols.to_vec()).into());
        }
        self
          .queue
          .push(TypedExpr::Expr(Expression::Unary(UnaryExpression {
            op,
            start_idx: op_start_idx,
            right: Box::new(cur_expr),
          })));
        return Ok(());
      }
    } else {
      let is_optional = matches!(op.otype, OperatorType::Conditional);
      let output_count = self.queue.len();
      if is_optional {
        // conditional expression
        // must have 3 operands at least
        if output_count >= 3 {
          let mut operands = self.queue.split_off(output_count - 3);
          let right_expr = operands.pop().unwrap();
          let left_expr = operands.pop().unwrap();
          let cond_expr = operands.pop().unwrap();
          if cond_expr.get_start_index() < op_start_idx
            && left_expr.get_start_index() > op_start_idx
          {
            self
              .queue
              .push(TypedExpr::Expr(Expression::Cond(ConditionalExpression {
                op,
                left: Box::new(left_expr),
                right: Box::new(right_expr),
                cond: Box::new(cond_expr),
              })));
            return Ok(());
          }
        }
      } else {
        match &op.otype {
          OperatorType::FunctionCall => {
            let mut args: Vec<TypedExpr<'_>> = vec![];
            while let Some(typed_expr) = self.queue.pop() {
              if typed_expr.get_start_index() < op_start_idx {
                args.reverse();
                self.queue.push(TypedExpr::Fn(FunctionCall {
                  optional: op_token.flag,
                  anonymous: false,
                  end_idx: self.cur_idx,
                  name: Box::new(typed_expr),
                  args,
                }));
                return Ok(());
              } else {
                args.push(typed_expr);
              }
            }
            return Err(
              SyntaxError::UnexpectedToken(
                op_start_idx,
                code[op_start_idx..self.cur_idx + 1].to_vec(),
              )
              .into(),
            );
          }
          OperatorType::Group => {
            // groups
            let mut group_items_count: usize = 0;
            for typed_expr in self.queue.iter().rev() {
              if typed_expr.get_start_index() > op_start_idx {
                group_items_count += 1;
              } else {
                break;
              }
            }
            if group_items_count == 0 {
              // empty round bracket pair
              let end_idx = self.cur_idx;
              self.must_arrow_fn = true;
              self.arrow_mark_range = Some((op_start_idx, end_idx));
              self.queue.push(TypedExpr::Groups(ExpressionGroups {
                groups: vec![],
                start_idx: op_start_idx,
                end_idx,
              }));
            } else {
              // groups
              let groups = self.queue.split_off(self.queue.len() - group_items_count);
              self.queue.push(TypedExpr::Groups(ExpressionGroups {
                groups,
                start_idx: op_start_idx,
                end_idx: self.cur_idx,
              }))
            }
            return Ok(());
          }
          OperatorType::ComputedMemberAccess => {
            // computed member
            let mut groups: Vec<TypedExpr<'_>> = vec![];
            while let Some(typed_expr) = self.queue.pop() {
              if typed_expr.get_start_index() > op_start_idx {
                groups.push(typed_expr);
              } else {
                let optional = op_token.flag;
                match groups.len() {
                  0 => {
                    // wrong
                  }
                  1 => {
                    self.queue.push(TypedExpr::MemberVisitor(MemberVisitor {
                      optional,
                      end_idx: self.cur_idx,
                      object: Box::new(typed_expr),
                      key: Box::new(groups.pop().unwrap()),
                    }));
                    return Ok(());
                  }
                  _ => {
                    groups.reverse();
                    self.queue.push(TypedExpr::MemberVisitor(MemberVisitor {
                      optional,
                      end_idx: self.cur_idx,
                      object: Box::new(typed_expr),
                      key: Box::new(TypedExpr::Groups(ExpressionGroups {
                        groups,
                        start_idx: op_start_idx,
                        end_idx: self.cur_idx - 1,
                      })),
                    }));
                    return Ok(());
                  }
                };
              }
            }
            return Err(SyntaxError::UnexpectedToken(op_start_idx, op.symbols.to_vec()).into());
          }
          op_type => {
            if output_count >= 2 {
              // judge if pipeline opeartor
              if matches!(op_type, OperatorType::Pipeline) && !op_token.flag {
                return Err(SyntaxError::UnexpectedToken(op_start_idx, op.symbols.to_vec()).into());
              }
              let mut operands = self.queue.split_off(output_count - 2);
              let right_expr = operands.pop().unwrap();
              let left_expr = operands.pop().unwrap();
              // binary expression
              if left_expr.get_start_index() < op_start_idx
                && right_expr.get_start_index() > op_start_idx
              {
                let typed_expr = if op.assign {
                  match &left_expr {
                    TypedExpr::Ident(_) | TypedExpr::MemberVisitor(_) => {
                      // ident and member access
                    }
                    TypedExpr::ObjectVisitor(obj) => {
                      // object
                      if obj.optional {
                        let (start_idx, end_idx) = left_expr.get_pos();
                        return Err(
                          SyntaxError::UnexpectedToken(
                            start_idx,
                            code[start_idx..end_idx].to_vec(),
                          )
                          .into(),
                        );
                      }
                    }
                    _ => {
                      let (start_idx, end_idx) = left_expr.get_pos();
                      return Err(
                        SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec())
                          .into(),
                      );
                    }
                  };
                  // = assign
                  TypedExpr::Assign(Assignment {
                    op,
                    left: Box::new(left_expr),
                    right: Box::new(right_expr),
                  })
                } else if matches!(op_type, OperatorType::Arrow) {
                  // arrow function
                  let start_idx = left_expr.get_start_index();
                  let mut params = match left_expr {
                    TypedExpr::Groups(group_expr) => {
                      let mut cur_params = vec![];
                      for group in group_expr.groups {
                        if let TypedExpr::Ident(_) = group {
                          cur_params.push(group);
                        } else {
                          let (start_idx, end_idx) = group.get_pos();
                          return Err(
                            SyntaxError::UnexpectedToken(
                              start_idx,
                              code[start_idx..end_idx].to_vec(),
                            )
                            .into(),
                          );
                        }
                      }
                      cur_params
                    }
                    TypedExpr::Ident(_) => {
                      vec![left_expr]
                    }
                    _ => {
                      return Err(
                        SyntaxError::UnexpectedToken(op_token.start_idx, b"=>".to_vec()).into(),
                      )
                    }
                  };
                  let end_idx = right_expr.get_end_index();
                  params.push(right_expr);
                  TypedExpr::Fn(FunctionCall {
                    anonymous: true,
                    optional: false,
                    end_idx,
                    name: Box::new(TypedExpr::Keyword(Keyword {
                      r#type: KeywordType::Undefined,
                      start_idx,
                      end_idx: start_idx,
                    })),
                    args: params,
                  })
                } else {
                  let is_optional_chaining = matches!(op_type, OperatorType::OptionalChaining);
                  if is_optional_chaining || matches!(op_type, OperatorType::MemberAccess) {
                    // ?. or ., keywords are allowed to used for object field
                    let key = match right_expr {
                      TypedExpr::Ident(ident) => ident.to_string(),
                      TypedExpr::Keyword(kw) => {
                        if matches!(kw.r#type, KeywordType::PipeTopic) {
                          return Err(
                            SyntaxError::UnexpectedToken(
                              kw.start_idx,
                              kw.to_string().as_bytes().to_vec(),
                            )
                            .into(),
                          );
                        }
                        kw.r#type.to_string()
                      }
                      TypedExpr::Bool(bl) => bl.to_string(),
                      _ => {
                        let (start_idx, end_idx) = right_expr.get_pos();
                        return Err(
                          SyntaxError::UnexpectedToken(
                            start_idx,
                            code[start_idx..end_idx].to_vec(),
                          )
                          .into(),
                        );
                      }
                    };
                    TypedExpr::ObjectVisitor(ObjectVisitor {
                      object: Box::new(left_expr),
                      key,
                      optional: is_optional_chaining,
                      end_idx: self.cur_idx,
                    })
                  } else {
                    // others
                    TypedExpr::Expr(Expression::Binary(BinaryExpression {
                      op,
                      left: Box::new(left_expr),
                      right: Box::new(right_expr),
                    }))
                  }
                };
                self.queue.push(typed_expr);
                return Ok(());
              }
            }
          }
        };
      }
    }
    // unexpected operator
    Err(SyntaxError::UnexpectedToken(op_start_idx, op.symbols.to_vec()).into())
  }
  /// parse
  pub fn parse<C: AsRef<[Byte]> + ?Sized>(&mut self, code: &'s C) -> GenResult<()> {
    let ref_code = code.as_ref();
    let mut token = Token::default();
    for (idx, &byte) in ref_code.iter().enumerate() {
      self.cur_byte = byte;
      self.cur_idx = idx;
      self.process_handle(ref_code, &mut token)?;
    }
    self.end(ref_code, &mut token)
  }

  #[cfg(test)]
  pub(crate) fn with_expr_options<R>(opts: ExprOptions, f: impl FnOnce() -> R) -> R {
    let prev = {
      let mut g = GLOBAL_EXPR_OPTIONS.lock().unwrap();
      std::mem::replace(&mut *g, opts)
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    *GLOBAL_EXPR_OPTIONS.lock().unwrap() = prev;
    match result {
      Ok(r) => r,
      Err(p) => std::panic::resume_unwind(p),
    }
  }

  pub(crate) fn end(&mut self, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
    // if last token has an end symbol(string/template string)
    // but it's not end, the token is unclosed
    if token.end_symbol().is_some() && !token.is_end() {
      self.is_wait_end = true;
      let start_idx = token.get_start_index();
      return Err(
        SyntaxError::UnexpectedToken(token.get_start_index(), code[start_idx..].to_vec()).into(),
      );
    }
    self.cur_idx += 1;
    self.cur_byte = b' ';
    self.process_handle(code, token)?;
    // pop all operators
    while let Some(op_token) = self.op_token_stack.pop() {
      if op_token.op.pair {
        return Err(
          SyntaxError::UnexpectedToken(op_token.start_idx, op_token.op.symbols.to_vec()).into(),
        );
      }
      self.add_op_to_output(op_token, code)?;
    }
    // check if has empty group
    if self.must_arrow_fn {
      let (start_idx, end_idx) = self.arrow_mark_range.unwrap();
      return Err(
        SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec()).into(),
      );
    }
    match self.queue.len() {
      0 => Err(SyntaxError::Empty.into()),
      1 => {
        let cur_expr = &self.queue[0];
        if self.must_keyword_fn {
          match cur_expr {
            TypedExpr::Fn(fn_expr) => {
              if !fn_expr.args.is_empty() {
                if self.must_for_in {
                  // for
                  if fn_expr.args.len() == 1 && fn_expr.args[0].is_valid_for_in() {
                    return Ok(());
                  }
                } else {
                  // if/elseif/else/include
                  return Ok(());
                }
              }
              let (start_idx, end_idx) = cur_expr.get_pos();
              Err(SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec()).into())
            }
            _ => {
              let (start_idx, end_idx) = cur_expr.get_pos();
              Err(SyntaxError::UnexpectedToken(start_idx, code[start_idx..end_idx].to_vec()).into())
            }
          }
        } else {
          Ok(())
        }
      }
      _ => {
        let unclosed = &self.queue[1];
        let start_idx = unclosed.get_start_index();
        Err(SyntaxError::UnexpectedToken(start_idx, code[start_idx..].to_vec()).into())
      }
    }
  }

  pub fn typed(mut self) -> GenResult<TypedExpr<'s>> {
    Ok(self.queue.remove(0))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::expr::op::{OperatorType, OPERATORS};

  fn parse_ok(code: &str) -> bool {
    let mut expr = Expr::new();
    expr.parse(code).is_ok()
  }

  fn parse_err(code: &str) -> bool {
    let mut expr = Expr::new();
    expr.parse(code).is_err()
  }

  #[test]
  fn parse_success_and_errors() {
    for code in [
      "1+2",
      "a in b",
      "(a,b)=>a+b",
      "()=>1",
      "a[1]",
      "{a:1,b:2}",
      "{[k]:1}",
      "`hi ${1}`",
      "obj.if",
      "obj.true",
      "obj.null",
      "a?.[0]",
      "a?.()",
      "xs |> f(%)",
      "for(v in xs)",
      "for((v,k) in xs)",
      "for((v,k,i) in xs)",
      "include('x')",
      "h = include('x')",
      "1 2",
      "1 if",
      "()",
      "1=>2",
      "(1)=>x",
      "1=2",
      "++1",
      "1++ ++",
      "if",
      "for",
      "for x",
      "a[]",
      "a[1,2,3]",
      "1 |> 2",
      "a.1",
      "else x",
      "a?.b = 1",
      "a[1+2]",
      "(1:2)",
      "1+2 in xs",
      "a?.()",
      "true\"x\"",
      "1\"x\"",
      "obj.%",
      "xs |> %.x",
      "1!",
      "a[b+c*d]",
      "foo(1+2)",
      "(1,2,3)",
      "1 ? 2 : 3 ? 4 : 5",
      "true ? false ? 1 : 2 : 3",
      "[1,2,3]",
      "{[k]:1, a: 2}",
      "{[k] : 1}",
      "{a:1,}",
      "{a:1;}",
      "[1;]",
      "{[1] 2}",
      "1,2,3",
    ] {
      let _ = parse_ok(code);
      let _ = parse_err(code);
    }
    Expr::with_expr_options(ExprOptions { no_assign: true, ..Default::default() }, || {
      assert!(parse_err("a=1"));
    });
    Expr::with_expr_options(
      ExprOptions {
        strict_equal: true,
        ..Default::default()
      },
      || {
        assert!(parse_err("a==1"));
        assert!(parse_err("a!=1"));
      },
    );
    Expr::with_expr_options(
      ExprOptions {
        no_conditional: true,
        ..Default::default()
      },
      || {
        assert!(parse_err("a?b:c"));
      },
    );
    let mut two = Expr::new();
    two.queue.push(TypedExpr::Bool(crate::expr::typed::BooleanLiteral {
      value: true,
      start_idx: 0,
      end_idx: 1,
    }));
    two.queue.push(TypedExpr::Bool(crate::expr::typed::BooleanLiteral {
      value: false,
      start_idx: 2,
      end_idx: 3,
    }));
    let _ = two.end(b"ab", &mut Token::default());
    let mut expr = Expr::new();
    expr.op_token_stack.push(crate::expr::token::OperatorToken::new(
      &crate::expr::op::OP_PAREN_FNCALL,
      0,
      false,
    ));
    let _ = expr.add_op_to_output(
      crate::expr::token::OperatorToken::new(&crate::expr::op::OP_PAREN_FNCALL, 0, false),
      b"()",
    );
    let mut expr = Expr::new();
    expr.after_operand = false;
    expr.op_token_stack.push(crate::expr::token::OperatorToken::new(
      &crate::expr::op::OP_PAREN_GROUP,
      0,
      false,
    ));
    expr.validate_pair_operator(1, b")").unwrap();
    let mut expr = Expr::new();
    expr.add_to_queue(Token::default(), b" ").unwrap();
    let mut token = Token::String(crate::expr::token::StringToken {
      start_idx: 0,
      end_idx: 0,
      quote: b'"',
      segments: vec![],
    });
    expr.add_content_to_token(b"ab", &mut token, 0, 2, None).unwrap();
    let mut expr = Expr::new();
    expr.after_operand = false;
    expr.cache_idx = crate::expr::op::find_operator_index(b'[');
    // optional chaining then computed member
    let opt_idx = OPERATORS.iter().position(|op| matches!(op.otype, OperatorType::OptionalChaining));
    if let Some(i) = opt_idx {
      let mut expr = Expr::new();
      expr.after_operand = false;
      expr.op_token_stack.push(crate::expr::token::OperatorToken::new(&OPERATORS[i], 0, false));
      expr.cache_idx = crate::expr::op::find_operator_index(b'[');
      let _ = expr.push_operator(&OPERATORS[expr.cache_idx.unwrap()], 1, b"a?.[0]");
    }
    assert!(parse_err("()+1"));
    assert!(parse_ok("xs |> %.x"));
    assert!(parse_err("(1"));
    assert!(parse_err("a[1"));
    assert!(parse_err("foo("));
    assert!(parse_ok("null?.[0]"));
    assert!(parse_ok("a?.[0]"));
    assert!(parse_ok(".5"));
    assert!(parse_ok(".5e2"));
    let _ = Expr::default();
  }

  #[test]
  #[should_panic(expected = "boom")]
  fn with_expr_options_propagates_panic() {
    Expr::with_expr_options(ExprOptions::default(), || panic!("boom"));
  }
}
