use std::path::PathBuf;

use crate::{expr::Expr, types::CowByteList};

use super::scope::Scope;

pub struct Html<'s> {
  pub code: CowByteList<'s>,
  pub start_idx: usize,
  pub end_idx: usize,
}
pub struct IfStatement<'s> {
  pub ld_idx: usize,
  pub rd_idx: usize,
  pub kw_idx: usize,
  pub expr_idx: usize,
  pub expr: Expr<'s>,
  pub feature: Box<IfFeature<'s>>,
  pub next: Box<Segment<'s>>,
}

/** elseif/else features */
pub enum IfFeature<'s> {
  Elseif(ElseIfStatement<'s>),
  Else(ElseStatement<'s>),
}

/** elseif */
pub struct ElseIfStatement<'s> {
  pub ld_idx: usize,
  pub rd_idx: usize,
  pub kw_idx: usize,
  pub expr_idx: usize,
  pub expr: Expr<'s>,
  pub feature: Box<IfFeature<'s>>,
  pub next: Box<Segment<'s>>,
}

/** else */
pub struct ElseStatement<'s> {
  pub next: Box<Segment<'s>>,
  pub ld_idx: usize,
  pub rd_idx: usize,
  pub kw_idx: usize,
}

/** for loop */
pub struct ForLoopStatement<'s> {
  pub ld_idx: usize,
  pub rd_idx: usize,
  pub kw_idx: usize,
  pub init_idx: usize,
  pub cond_idx: usize,
  pub step_idx: usize,
  pub init: Expr<'s>,
  pub cond: Expr<'s>,
  pub step: Expr<'s>,
  pub next: Box<Segment<'s>>,
}

/** for in */
pub struct ForInStatement<'s> {
  pub ld_idx: usize,
  pub rd_idx: usize,
  pub kw_idx: usize,
  pub item_idx: usize,
  pub object_idx: usize,
  pub object: Expr<'s>,
  pub item: Expr<'s>,
  pub next: Box<Segment<'s>>,
}
pub enum Statement<'s> {
  If(IfStatement<'s>),
  Elseif(ElseIfStatement<'s>),
  Else(ElseStatement<'s>),
  ForLoop(ForLoopStatement<'s>),
  ForIn(ForInStatement<'s>),
}

/**
 * Code segment
 */
pub enum Segment<'s> {
  Html(Html<'s>),
  Statement(Statement<'s>),
  Assign(Assignment<'s>),
  Output(Output<'s>),
  Tmpl(Template<'s>),
  Null,
}

/**
 * Assignment
 */
pub struct Assignment<'s> {
  pub ld_idx: usize,
  pub rd_idx: usize,
  pub expr_idx: usize,
  pub expr: Expr<'s>,
  pub next: Box<Segment<'s>>,
}

/**
 * Output
 */
pub struct Output<'s> {
  pub ld_idx: usize,
  pub rd_idx: usize,
  pub expr_idx: usize,
  pub expr: Expr<'s>,
  pub next: Box<Segment<'s>>,
}

/**
 * template
 */
pub struct Template<'s> {
  pub path: PathBuf,
  pub root_node: Box<Segment<'s>>,
  pub scope: Scope<'s>,
}
