use std::collections::HashMap;
use std::io::Write;
use std::ops::Deref;
use std::sync::Arc;

use crate::{
  context::{LoopState, RofContext},
  error::{RuntimeError, TemplateError},
  types::{CodeRange, GenResult},
  value::{
    impls::TypeOf, ContextValue, ContextValueExecutor, FastOp, RofStr, RofValue, Value,
  },
};

use super::{
  node::{EndBlock, IfElseType, LoopKeyword},
  path::{self, CompiledPath, Operand, PathBase, StrMethod},
  Template,
};

#[derive(Clone, Debug)]
pub(crate) enum Instr {
  Nop,
  Text(CodeRange),
  TextSrc {
    source: Arc<[u8]>,
    range: CodeRange,
  },
  WriteRoot {
    key: RofStr,
    optional: bool,
    key_range: CodeRange,
  },
  WriteIdent {
    name: RofStr,
    loc: CodeRange,
  },
  WriteIdentField {
    name: RofStr,
    key: RofStr,
    optional: bool,
    key_range: CodeRange,
  },
  WriteLoopIdent {
    depth: u8,
    slot: u8,
  },
  WriteLoopField {
    depth: u8,
    slot: u8,
    key: RofStr,
    optional: bool,
    key_range: CodeRange,
  },
  WritePath(CompiledPath),
  WritePathMethod {
    path: CompiledPath,
    method: StrMethod,
  },
  WriteBin {
    op: FastOp,
    left: Operand,
    right: Operand,
  },
  Output {
    exec: ContextValueExecutor,
    include: bool,
  },
  Include {
    name: RofStr,
    data: Option<ContextValueExecutor>,
    loc: CodeRange,
  },
  IncludeTmpl {
    template: Arc<Template>,
    name: RofStr,
    data: Option<ContextValueExecutor>,
    loc: CodeRange,
  },
  Assign {
    exec: ContextValueExecutor,
  },
  Jump {
    to: u32,
  },
  JumpIfFalse {
    exec: ContextValueExecutor,
    to: u32,
  },
  JumpIfFalsePath {
    path: CompiledPath,
    to: u32,
  },
  JumpIfFalseLoopField {
    depth: u8,
    slot: u8,
    key: RofStr,
    optional: bool,
    to: u32,
  },
  JumpIfFalseBin {
    op: FastOp,
    left: Operand,
    right: Operand,
    to: u32,
  },
  PushScope,
  PopScope,
  LoopSetup {
    names: Arc<[RofStr]>,
    target: ContextValueExecutor,
    empty_to: u32,
  },
  LoopSetupPath {
    names: Arc<[RofStr]>,
    path: CompiledPath,
    empty_to: u32,
  },
  LoopNext {
    empty_to: u32,
    clear_scope: bool,
    bind_key: bool,
    bind_index: bool,
  },
  LoopEnd,
}

enum Frame {
  If {
    kind: IfElseType,
    jif: usize,
    push_ip: usize,
    end_jumps: Vec<usize>,
    then_closed: bool,
    needs_scope: bool,
    location: CodeRange,
  },
  For {
    setup: usize,
    next: usize,
    push_ip: usize,
    names: Arc<[RofStr]>,
    breaks: Vec<usize>,
    continues: Vec<usize>,
    needs_scope: bool,
    location: CodeRange,
  },
}

pub(crate) struct Emitter<'a> {
  code: Vec<Instr>,
  frames: Vec<Frame>,
  pub has_include: bool,
  pub needs_attach: bool,
  pub allow_dynamic_include: bool,
  named: Option<&'a HashMap<RofStr, Arc<Template>>>,
  parent_escape: crate::escape::AutoEscape,
}

pub(crate) struct EmitResult {
  pub code: Vec<Instr>,
  pub has_include: bool,
  pub needs_attach: bool,
  pub is_linear: bool,
}

impl<'a> Emitter<'a> {
  pub fn new(
    named: Option<&'a HashMap<RofStr, Arc<Template>>>,
    parent_escape: crate::escape::AutoEscape,
  ) -> Self {
    Self {
      code: Vec::new(),
      frames: Vec::new(),
      has_include: false,
      needs_attach: false,
      allow_dynamic_include: false,
      named,
      parent_escape,
    }
  }

  pub fn finish(self) -> GenResult<EmitResult> {
    if let Some(frame) = self.frames.last() {
      let (kind, location) = match frame {
        Frame::If { location, .. } => ("if", *location),
        Frame::For { location, .. } => ("for", *location),
      };
      return Err(TemplateError::UnclosedBlock(kind, location).into());
    }
    let has_include = self.has_include;
    let needs_attach = self.needs_attach || has_include;
    let code = compact_nops(self.code);
    let is_linear = code.iter().all(|instr| {
      matches!(
        instr,
        Instr::Text(_)
          | Instr::TextSrc { .. }
          | Instr::WriteRoot { .. }
          | Instr::WriteIdent { .. }
          | Instr::WriteIdentField { .. }
          | Instr::WritePath(_)
          | Instr::WritePathMethod { .. }
          | Instr::WriteBin { .. }
          | Instr::Output { .. }
          | Instr::Include { .. }
          | Instr::IncludeTmpl { .. }
      )
    });
    Ok(EmitResult {
      code,
      has_include,
      needs_attach,
      is_linear,
    })
  }

  pub fn emit_text(&mut self, location: CodeRange) {
    if location.0 < location.1 {
      self.code.push(Instr::Text(location));
    }
  }

  pub fn emit_output(&mut self, exec: ContextValueExecutor, include: bool) {
    if include || exec.has_include_call() {
      self.has_include = true;
      self.needs_attach = true;
    }
    if exec.may_assign() {
      self.mark_scope();
    }
    if !include && self.specialize_output(&exec) {
      return;
    }
    if !include && self.exec_needs_attach(&exec) {
      self.needs_attach = true;
    }
    self.code.push(Instr::Output { exec, include });
  }

  pub fn emit_include(
    &mut self,
    name: RofStr,
    data: Option<ContextValueExecutor>,
    loc: CodeRange,
  ) {
    if let Some(data) = data.as_ref() {
      if data.may_assign() {
        self.mark_scope();
      }
    }
    if let Some(child) = self.named.and_then(|m| m.get(name.as_str())) {
      if self.try_inline_include(child, data.as_ref()) {
        return;
      }
      if child.needs_attach {
        self.needs_attach = true;
      }
      self.code.push(Instr::IncludeTmpl {
        template: child.clone(),
        name,
        data,
        loc,
      });
      return;
    }
    self.has_include = true;
    self.needs_attach = true;
    self.code.push(Instr::Include { name, data, loc });
  }

  fn try_inline_include(
    &mut self,
    child: &Template,
    data: Option<&ContextValueExecutor>,
  ) -> bool {
    if !self.frames.is_empty() || child.has_include {
      return false;
    }
    if self.code.iter().any(|instr| matches!(instr, Instr::Assign { .. })) {
      return false;
    }
    if child.auto_escape != self.parent_escape {
      return false;
    }
    let share_root = matches!(
      data,
      Some(exec) if matches!(exec.value, ContextValue::Root)
    );
    if !share_root {
      return false;
    }
    if child.code.iter().any(|instr| {
      matches!(
        instr,
        Instr::Assign { .. } | Instr::Include { .. } | Instr::IncludeTmpl { .. }
      )
    }) {
      return false;
    }
    let offset = self.code.len() as u32;
    let source = child.source.clone();
    self.code.extend(
      child
        .code
        .iter()
        .map(|instr| shift_instr(instr, offset, &source)),
    );
    if child.needs_attach {
      self.needs_attach = true;
    }
    true
  }

  pub fn emit_write_method(&mut self, path: CompiledPath, method: StrMethod) {
    if let PathBase::Ident(name) = &path.base {
      if !self.is_loop_var(name.as_str()) {
        self.needs_attach = true;
      }
    }
    self.code.push(Instr::WritePathMethod { path, method });
  }

  pub fn emit_assign(&mut self, exec: ContextValueExecutor) {
    self.mark_scope();
    if exec.has_include_call() {
      self.has_include = true;
      self.needs_attach = true;
    } else if self.exec_needs_attach(&exec) {
      self.needs_attach = true;
    }
    self.code.push(Instr::Assign { exec });
  }

  pub fn emit_if(
    &mut self,
    exec: ContextValueExecutor,
    kind: IfElseType,
    location: CodeRange,
  ) -> GenResult<()> {
    if !matches!(kind, IfElseType::If) {
      if let Some(Frame::If {
        kind: IfElseType::Else,
        ..
      }) = self.frames.last()
      {
        return Err(TemplateError::UnexpectedIfStatementFeature(kind, location).into());
      }
      self.finish_then(kind, location)?;
    }
    if self.exec_needs_attach(&exec) {
      self.needs_attach = true;
    }
    self.start_if(exec, kind, location);
    Ok(())
  }

  pub fn emit_loop_kw(&mut self, kw: LoopKeyword, location: CodeRange) -> GenResult<()> {
    let idx = self.code.len();
    self.code.push(Instr::Jump { to: 0 });
    for frame in self.frames.iter_mut().rev() {
      if let Frame::For {
        breaks, continues, ..
      } = frame
      {
        match kw {
          LoopKeyword::Break => breaks.push(idx),
          LoopKeyword::Continue => continues.push(idx),
        }
        return Ok(());
      }
    }
    Err(TemplateError::UnexpectedLoopKeyword(kw, location).into())
  }

  pub fn emit_end_if(&mut self, end: EndBlock) -> GenResult<()> {
    let mut closed_if = false;
    while let Some(Frame::If {
      kind,
      jif,
      push_ip,
      mut end_jumps,
      then_closed,
      needs_scope,
      ..
    }) = self.pop_if()
    {
      if !then_closed {
        self.close_then(jif, push_ip, needs_scope, &mut end_jumps);
      }
      let end_ip = self.code.len() as u32;
      for idx in end_jumps {
        if let Instr::Jump { to } = &mut self.code[idx] {
          *to = end_ip;
        }
      }
      if matches!(kind, IfElseType::If) {
        closed_if = true;
        break;
      }
    }
    if closed_if {
      Ok(())
    } else {
      Err(TemplateError::UnexpectedEndBlock(end).into())
    }
  }

  pub fn emit_end_for(&mut self, end: EndBlock) -> GenResult<()> {
    let Some(Frame::For {
      setup,
      next,
      push_ip,
      breaks,
      continues,
      needs_scope,
      ..
    }) = self.pop_for()
    else {
      return Err(TemplateError::UnexpectedEndBlock(end).into());
    };
    self.code.push(Instr::Jump { to: next as u32 });
    let loop_end = self.code.len() as u32;
    self.code.push(Instr::LoopEnd);
    let after_loop = if needs_scope {
      let pop_ip = self.code.len() as u32;
      self.code.push(Instr::PopScope);
      pop_ip
    } else {
      self.code[push_ip] = Instr::Nop;
      self.code.len() as u32
    };
    match &mut self.code[setup] {
      Instr::LoopSetup { empty_to, .. } | Instr::LoopSetupPath { empty_to, .. } => {
        *empty_to = after_loop;
      }
      _ => {}
    }
    if let Instr::LoopNext {
      empty_to,
      clear_scope,
      ..
    } = &mut self.code[next]
    {
      *empty_to = after_loop;
      *clear_scope = needs_scope;
    }
    for idx in breaks {
      if let Instr::Jump { to } = &mut self.code[idx] {
        *to = loop_end;
      }
    }
    for idx in continues {
      if let Instr::Jump { to } = &mut self.code[idx] {
        *to = next as u32;
      }
    }
    Ok(())
  }

  pub fn emit_for(&mut self, exec: ContextValueExecutor) {
    let location = exec.get_pos();
    if self.exec_needs_attach(&exec) {
      self.needs_attach = true;
    }
    let mut needs_scope = exec.may_assign();
    let (names, target) = match exec.into_for_in() {
      Ok(pair) => pair,
      Err(exec) => {
        needs_scope = needs_scope || exec.may_assign();
        (Arc::from(Vec::<RofStr>::new()), exec)
      }
    };
    let push_ip = self.code.len();
    self.code.push(Instr::PushScope);
    let setup = self.code.len();
    if !names.is_empty() {
      if let Some(path) = CompiledPath::from_exec(&target) {
        self.code.push(Instr::LoopSetupPath {
          names: names.clone(),
          path,
          empty_to: 0,
        });
      } else {
        self.code.push(Instr::LoopSetup {
          names: names.clone(),
          target,
          empty_to: 0,
        });
      }
    } else {
      self.code.push(Instr::LoopSetup {
        names: names.clone(),
        target,
        empty_to: 0,
      });
    }
    let next = self.code.len();
    let (bind_key, bind_index) = if names.is_empty() {
      (true, true)
    } else {
      (names.len() >= 2, names.len() >= 3)
    };
    self.code.push(Instr::LoopNext {
      empty_to: 0,
      clear_scope: true,
      bind_key,
      bind_index,
    });
    self.frames.push(Frame::For {
      setup,
      next,
      push_ip,
      names,
      breaks: Vec::new(),
      continues: Vec::new(),
      needs_scope,
      location,
    });
  }

  fn specialize_output(&mut self, exec: &ContextValueExecutor) -> bool {
    if let Some((op, left, right)) = path::compiled_bin(exec) {
      let left = self.specialize_operand(left);
      let right = self.specialize_operand(right);
      self.mark_operand_attach(&left);
      self.mark_operand_attach(&right);
      self.code.push(Instr::WriteBin { op, left, right });
      return true;
    }
    if let Some(compiled) = CompiledPath::from_exec(exec) {
      return self.push_write_path(compiled);
    }
    false
  }

  fn push_write_path(&mut self, path: CompiledPath) -> bool {
    match (&path.base, path.keys.as_ref()) {
      (PathBase::Root, []) => false,
      (PathBase::Root, [key]) => {
        self.code.push(Instr::WriteRoot {
          key: key.clone(),
          optional: path.optional,
          key_range: path.loc,
        });
        true
      }
      (PathBase::Ident(name), []) => {
        if let Some((depth, slot)) = self.loop_var_slot(name.as_str()) {
          self.code.push(Instr::WriteLoopIdent { depth, slot });
          return true;
        }
        self.needs_attach = true;
        self.code.push(Instr::WriteIdent {
          name: name.clone(),
          loc: path.loc,
        });
        true
      }
      (PathBase::Ident(name), [key]) => {
        if let Some((depth, slot)) = self.loop_var_slot(name.as_str()) {
          self.code.push(Instr::WriteLoopField {
            depth,
            slot,
            key: key.clone(),
            optional: path.optional,
            key_range: path.loc,
          });
          return true;
        }
        self.needs_attach = true;
        self.code.push(Instr::WriteIdentField {
          name: name.clone(),
          key: key.clone(),
          optional: path.optional,
          key_range: path.loc,
        });
        true
      }
      (PathBase::Ident(name), _) => {
        if !self.is_loop_var(name.as_str()) {
          self.needs_attach = true;
        }
        self.code.push(Instr::WritePath(path));
        true
      }
      (PathBase::Root, _) => {
        self.code.push(Instr::WritePath(path));
        true
      }
    }
  }

  fn mark_operand_attach(&mut self, operand: &Operand) {
    if let Operand::Path(path) = operand {
      if let PathBase::Ident(name) = &path.base {
        if !self.is_loop_var(name.as_str()) {
          self.needs_attach = true;
        }
      }
    }
  }

  fn specialize_operand(&self, operand: Operand) -> Operand {
    let Operand::Path(path) = operand else {
      return operand;
    };
    match (&path.base, path.keys.as_ref()) {
      (PathBase::Ident(name), keys) => {
        if let Some((depth, slot)) = self.loop_var_slot(name.as_str()) {
          match keys {
            [] => {
              return Operand::LoopSlot {
                depth,
                slot,
                key: None,
                optional: path.optional,
              };
            }
            [key] => {
              return Operand::LoopSlot {
                depth,
                slot,
                key: Some(key.clone()),
                optional: path.optional,
              };
            }
            _ => {}
          }
        }
        Operand::Path(path)
      }
      _ => Operand::Path(path),
    }
  }

  fn loop_var_slot(&self, name: &str) -> Option<(u8, u8)> {
    let mut depth = 0u8;
    for frame in self.frames.iter().rev() {
      if let Frame::For { names, .. } = frame {
        if names.first().map(|n| n.as_str() == name).unwrap_or(false) {
          return Some((depth, 0));
        }
        if names.get(1).map(|n| n.as_str() == name).unwrap_or(false) {
          return Some((depth, 1));
        }
        if names.get(2).map(|n| n.as_str() == name).unwrap_or(false) {
          return Some((depth, 2));
        }
        depth = depth.saturating_add(1);
      }
    }
    None
  }

  fn start_if(&mut self, exec: ContextValueExecutor, kind: IfElseType, location: CodeRange) {
    let needs_scope = exec.may_assign();
    let push_ip = self.code.len();
    self.code.push(Instr::PushScope);
    let jif = if matches!(kind, IfElseType::Else) {
      usize::MAX
    } else {
      let jif = self.code.len();
      if !self.push_jif(&exec) {
        self.code.push(Instr::JumpIfFalse { exec, to: 0 });
      }
      jif
    };
    self.frames.push(Frame::If {
      kind,
      jif,
      push_ip,
      end_jumps: Vec::new(),
      then_closed: false,
      needs_scope,
      location,
    });
  }

  fn finish_then(&mut self, kind: IfElseType, location: CodeRange) -> GenResult<()> {
    match self.frames.last() {
      Some(Frame::If { then_closed, .. }) if !*then_closed => {}
      _ => {
        return Err(TemplateError::UnexpectedIfStatementFeature(kind, location).into())
      }
    }
    if let Frame::If {
      jif,
      push_ip,
      needs_scope,
      end_jumps,
      ..
    } = self.frames.last_mut().unwrap()
    {
      let jif = *jif;
      let push_ip = *push_ip;
      let needs_scope = *needs_scope;
      let mut jumps = mem_take(end_jumps);
      self.close_then(jif, push_ip, needs_scope, &mut jumps);
      if let Frame::If {
        end_jumps,
        then_closed: closed,
        ..
      } = self.frames.last_mut().unwrap()
      {
        *end_jumps = jumps;
        *closed = true;
      }
    }
    Ok(())
  }

  fn close_then(
    &mut self,
    jif: usize,
    push_ip: usize,
    needs_scope: bool,
    end_jumps: &mut Vec<usize>,
  ) {
    let has_jif = jif != usize::MAX;
    if needs_scope {
      self.code.push(Instr::PopScope);
    } else {
      self.code[push_ip] = Instr::Nop;
    }
    let jmp = self.code.len();
    self.code.push(Instr::Jump { to: 0 });
    let else_ip = self.code.len() as u32;
    if has_jif {
      patch_jif_to(&mut self.code[jif], else_ip);
    }
    end_jumps.push(jmp);
    if needs_scope && has_jif {
      self.code.push(Instr::PopScope);
    }
  }

  fn mark_scope(&mut self) {
    if let Some(frame) = self.frames.last_mut() {
      match frame {
        Frame::If { needs_scope, .. } | Frame::For { needs_scope, .. } => {
          *needs_scope = true;
        }
      }
    }
  }

  fn is_loop_var(&self, name: &str) -> bool {
    self.loop_var_slot(name).is_some()
  }

  fn exec_needs_attach(&self, exec: &ContextValueExecutor) -> bool {
    match &exec.value {
      ContextValue::Const(_)
      | ContextValue::Root
      | ContextValue::RootField { .. }
      | ContextValue::Pipe
      | ContextValue::Keyword(_) => false,
      ContextValue::Ident(name) => !self.is_loop_var(name.as_str()),
      ContextValue::Field { object, .. } => self.exec_needs_attach(object.as_ref()),
      ContextValue::ForIn { target, .. } => self.exec_needs_attach(target.as_ref()),
      ContextValue::Bin { left, right, .. } => {
        self.exec_needs_attach(left.as_ref()) || self.exec_needs_attach(right.as_ref())
      }
      ContextValue::Tape(_) | ContextValue::Dynamic(_) => true,
    }
  }

  fn push_jif(&mut self, exec: &ContextValueExecutor) -> bool {
    if let Some((op, left, right)) = path::compiled_bin(exec) {
      let left = self.specialize_operand(left);
      let right = self.specialize_operand(right);
      self.mark_operand_attach(&left);
      self.mark_operand_attach(&right);
      self.code.push(Instr::JumpIfFalseBin {
        op,
        left,
        right,
        to: 0,
      });
      return true;
    }
    if let Some(path) = CompiledPath::from_exec(exec) {
      if matches!((&path.base, path.keys.as_ref()), (PathBase::Root, [])) {
        return false;
      }
      if let (PathBase::Ident(name), [key]) = (&path.base, path.keys.as_ref()) {
        if let Some((depth, slot)) = self.loop_var_slot(name.as_str()) {
          self.code.push(Instr::JumpIfFalseLoopField {
            depth,
            slot,
            key: key.clone(),
            optional: path.optional,
            to: 0,
          });
          return true;
        }
      }
      if let PathBase::Ident(name) = &path.base {
        if !self.is_loop_var(name.as_str()) {
          self.needs_attach = true;
        }
      }
      self.code.push(Instr::JumpIfFalsePath { path, to: 0 });
      return true;
    }
    false
  }

  fn pop_if(&mut self) -> Option<Frame> {
    match self.frames.last() {
      Some(Frame::If { .. }) => self.frames.pop(),
      _ => None,
    }
  }

  fn pop_for(&mut self) -> Option<Frame> {
    match self.frames.last() {
      Some(Frame::For { .. }) => self.frames.pop(),
      _ => None,
    }
  }
}

fn mem_take<T: Default>(slot: &mut T) -> T {
  std::mem::take(slot)
}

fn shift_instr(instr: &Instr, offset: u32, source: &Arc<[u8]>) -> Instr {
  match instr {
    Instr::Text(range) => Instr::TextSrc {
      source: source.clone(),
      range: *range,
    },
    Instr::TextSrc { source, range } => Instr::TextSrc {
      source: source.clone(),
      range: *range,
    },
    Instr::Jump { to } => Instr::Jump { to: to + offset },
    Instr::JumpIfFalse { exec, to } => Instr::JumpIfFalse {
      exec: exec.clone(),
      to: to + offset,
    },
    Instr::JumpIfFalsePath { path, to } => Instr::JumpIfFalsePath {
      path: path.clone(),
      to: to + offset,
    },
    Instr::JumpIfFalseLoopField {
      depth,
      slot,
      key,
      optional,
      to,
    } => Instr::JumpIfFalseLoopField {
      depth: *depth,
      slot: *slot,
      key: key.clone(),
      optional: *optional,
      to: to + offset,
    },
    Instr::JumpIfFalseBin {
      op,
      left,
      right,
      to,
    } => Instr::JumpIfFalseBin {
      op: *op,
      left: left.clone(),
      right: right.clone(),
      to: to + offset,
    },
    Instr::LoopSetup {
      names,
      target,
      empty_to,
    } => Instr::LoopSetup {
      names: names.clone(),
      target: target.clone(),
      empty_to: empty_to + offset,
    },
    Instr::LoopSetupPath {
      names,
      path,
      empty_to,
    } => Instr::LoopSetupPath {
      names: names.clone(),
      path: path.clone(),
      empty_to: empty_to + offset,
    },
    Instr::LoopNext {
      empty_to,
      clear_scope,
      bind_key,
      bind_index,
    } => Instr::LoopNext {
      empty_to: empty_to + offset,
      clear_scope: *clear_scope,
      bind_key: *bind_key,
      bind_index: *bind_index,
    },
    other => other.clone(),
  }
}

fn patch_jif_to(instr: &mut Instr, else_ip: u32) {
  match instr {
    Instr::JumpIfFalse { to, .. }
    | Instr::JumpIfFalsePath { to, .. }
    | Instr::JumpIfFalseLoopField { to, .. }
    | Instr::JumpIfFalseBin { to, .. } => *to = else_ip,
    _ => {}
  }
}

fn compact_nops(code: Vec<Instr>) -> Vec<Instr> {
  if !code.iter().any(|instr| matches!(instr, Instr::Nop)) {
    return code;
  }
  let mut map = vec![0u32; code.len()];
  let mut out = Vec::with_capacity(code.len());
  for (i, instr) in code.into_iter().enumerate() {
    map[i] = out.len() as u32;
    if !matches!(instr, Instr::Nop) {
      out.push(instr);
    }
  }
  let end = out.len() as u32;
  let remap = |to: u32| {
    let idx = to as usize;
    if idx >= map.len() {
      end
    } else {
      map[idx]
    }
  };
  for instr in &mut out {
    match instr {
      Instr::Jump { to } => *to = remap(*to),
      Instr::JumpIfFalse { to, .. }
      | Instr::JumpIfFalsePath { to, .. }
      | Instr::JumpIfFalseLoopField { to, .. }
      | Instr::JumpIfFalseBin { to, .. } => *to = remap(*to),
      Instr::LoopSetup { empty_to, .. } | Instr::LoopSetupPath { empty_to, .. } => {
        *empty_to = remap(*empty_to)
      }
      Instr::LoopNext { empty_to, .. } => *empty_to = remap(*empty_to),
      _ => {}
    }
  }
  out
}

pub(crate) fn run<W: Write>(
  code: &[Instr],
  source: &[u8],
  ctx: &mut RofContext,
  writer: &mut W,
) -> GenResult<()> {
  let mut ip = 0usize;
  while ip < code.len() {
    match &code[ip] {
      Instr::Nop => ip += 1,
      Instr::Text(range) => {
        writer.write_all(&source[range.0..range.1])?;
        ip += 1;
      }
      Instr::TextSrc {
        source: src,
        range,
      } => {
        writer.write_all(&src[range.0..range.1])?;
        ip += 1;
      }
      Instr::WriteRoot {
        key,
        optional,
        key_range,
      } => {
        write_root_field(ctx, key, *optional, *key_range, writer)?;
        ip += 1;
      }
      Instr::WriteIdent { name, loc } => {
        write_ident(ctx, name, *loc, writer)?;
        ip += 1;
      }
      Instr::WriteIdentField {
        name,
        key,
        optional,
        key_range,
      } => {
        write_ident_field(ctx, name, key, *optional, *key_range, writer)?;
        ip += 1;
      }
      Instr::WriteLoopIdent { depth, slot } => {
        write_loop_ident(ctx, *depth, *slot, writer)?;
        ip += 1;
      }
      Instr::WriteLoopField {
        depth,
        slot,
        key,
        optional,
        key_range,
      } => {
        write_loop_field(ctx, *depth, *slot, key, *optional, *key_range, writer)?;
        ip += 1;
      }
      Instr::WritePath(path) => {
        path.write(ctx, writer)?;
        ip += 1;
      }
      Instr::WritePathMethod { path, method } => {
        path::write_method(ctx, path, *method, writer)?;
        ip += 1;
      }
      Instr::WriteBin { op, left, right } => {
        path::write_bin(ctx, *op, left, right, writer)?;
        ip += 1;
      }
      Instr::Output { exec, include } => {
        if *include {
          exec.exec(ctx, &mut super::DynWriter(writer))?;
        } else {
          exec.write_output(ctx, writer, ctx.auto_escape)?;
        }
        ip += 1;
      }
      Instr::Include { name, data, loc } => {
        let child_data = include_arg(ctx, writer, data.as_ref())?;
        ctx.render_include(name.as_str(), child_data, *loc, writer)?;
        ip += 1;
      }
      Instr::IncludeTmpl {
        template,
        name,
        data,
        loc,
      } => {
        let child_data = include_arg(ctx, writer, data.as_ref())?;
        ctx.render_include_tmpl(name, template, child_data, *loc, writer)?;
        ip += 1;
      }
      Instr::Assign { exec } => {
        let w: &mut dyn Write = writer;
        ctx.set_assign(true);
        let assigned = exec.exec(ctx, w);
        ctx.set_assign(false);
        assigned?;
        ip += 1;
      }
      Instr::Jump { to } => ip = *to as usize,
      Instr::JumpIfFalse { exec, to } => {
        let w: &mut dyn Write = writer;
        if exec.is_true(ctx, w)? {
          ip += 1;
        } else {
          ip = *to as usize;
        }
      }
      Instr::JumpIfFalsePath { path, to } => {
        if path.is_true(ctx)? {
          ip += 1;
        } else {
          ip = *to as usize;
        }
      }
      Instr::JumpIfFalseLoopField {
        depth,
        slot,
        key,
        optional,
        to,
      } => {
        let flag = ctx
          .loop_slot_ref(*depth, *slot)
          .and_then(|obj| obj.field_is_true(key.as_str(), *optional))
          .unwrap_or(false);
        if flag {
          ip += 1;
        } else {
          ip = *to as usize;
        }
      }
      Instr::JumpIfFalseBin {
        op,
        left,
        right,
        to,
      } => {
        if path::bin_is_true(ctx, *op, left, right)? {
          ip += 1;
        } else {
          ip = *to as usize;
        }
      }
      Instr::PushScope => {
        ctx.push_scope();
        ip += 1;
      }
      Instr::PopScope => {
        ctx.pop_scope();
        ip += 1;
      }
      Instr::LoopSetup {
        names,
        target,
        empty_to,
      } => {
        let w: &mut dyn Write = writer;
        let (names, target_val) = if names.is_empty() {
          match unpack_for_args(&target.exec(ctx, w)?) {
            Some(pair) => pair,
            None => {
              ip = *empty_to as usize;
              continue;
            }
          }
        } else {
          (names.clone(), target.exec(ctx, w)?)
        };
        match start_for_loop(ctx, names, target_val)? {
          Some(()) => ip += 1,
          None => ip = *empty_to as usize,
        }
      }
      Instr::LoopSetupPath {
        names,
        path,
        empty_to,
      } => {
        let target_val = path.load(ctx)?;
        match start_for_loop(ctx, names.clone(), target_val)? {
          Some(()) => ip += 1,
          None => ip = *empty_to as usize,
        }
      }
      Instr::LoopNext {
        empty_to,
        clear_scope,
        bind_key,
        bind_index,
      } => {
        let next = ctx.loop_stack.last_mut().and_then(|st| st.iter.next());
        if let Some((value, key, index)) = next {
          if *clear_scope {
            if let Some(scope) = ctx.scopes.last_mut() {
              scope.clear();
            }
          }
          if let Some(st) = ctx.loop_stack.last_mut() {
            st.value = value;
            if *bind_key {
              st.key = key.into_value();
            }
            if *bind_index {
              st.index_val = RofValue::from(index);
            }
          }
          ip += 1;
        } else {
          ctx.loop_stack.pop();
          ip = *empty_to as usize;
        }
      }
      Instr::LoopEnd => {
        ctx.loop_stack.pop();
        ip += 1;
      }
    }
  }
  Ok(())
}

pub(crate) fn run_linear<W: Write>(
  code: &[Instr],
  source: &[u8],
  ctx: &mut RofContext,
  writer: &mut W,
) -> GenResult<()> {
  for instr in code {
    match instr {
      Instr::Text(range) => writer.write_all(&source[range.0..range.1])?,
      Instr::TextSrc {
        source: src,
        range,
      } => writer.write_all(&src[range.0..range.1])?,
      Instr::WriteRoot {
        key,
        optional,
        key_range,
      } => write_root_field(ctx, key, *optional, *key_range, writer)?,
      Instr::WriteIdent { name, loc } => write_ident(ctx, name, *loc, writer)?,
      Instr::WriteIdentField {
        name,
        key,
        optional,
        key_range,
      } => write_ident_field(ctx, name, key, *optional, *key_range, writer)?,
      Instr::WritePath(path) => path.write(ctx, writer)?,
      Instr::WritePathMethod { path, method } => {
        path::write_method(ctx, path, *method, writer)?
      }
      Instr::WriteBin { op, left, right } => path::write_bin(ctx, *op, left, right, writer)?,
      Instr::Output { exec, include } => {
        if *include {
          exec.exec(ctx, &mut super::DynWriter(writer))?;
        } else {
          exec.write_output(ctx, writer, ctx.auto_escape)?;
        }
      }
      Instr::Include { name, data, loc } => {
        let child_data = include_arg(ctx, writer, data.as_ref())?;
        ctx.render_include(name.as_str(), child_data, *loc, writer)?;
      }
      Instr::IncludeTmpl {
        template,
        name,
        data,
        loc,
      } => {
        let child_data = include_arg(ctx, writer, data.as_ref())?;
        ctx.render_include_tmpl(name, template, child_data, *loc, writer)?;
      }
      _ => unreachable!("non-linear instruction in run_linear"),
    }
  }
  Ok(())
}

fn write_loop_ident<W: Write>(
  ctx: &RofContext,
  depth: u8,
  slot: u8,
  writer: &mut W,
) -> GenResult<()> {
  let mode = ctx.auto_escape;
  if let Some(value) = ctx.loop_slot_ref(depth, slot) {
    value.write_rendered(writer, mode)?;
  }
  Ok(())
}

fn write_loop_field<W: Write>(
  ctx: &mut RofContext,
  depth: u8,
  slot: u8,
  key: &RofStr,
  optional: bool,
  key_range: CodeRange,
  writer: &mut W,
) -> GenResult<()> {
  let mode = ctx.auto_escape;
  let Some(obj) = ctx.loop_slot_ref(depth, slot).cloned() else {
    return Ok(());
  };
  if optional && obj.is_nullish() {
    return Ok(());
  }
  if let Some(written) = obj.write_object_field(key.as_str(), writer, mode) {
    return written.map_err(Into::into);
  }
  ctx.set_position(key_range);
  obj.write_named(key.as_str(), writer, mode, ctx)
}

#[inline]
fn write_root_field<W: Write>(
  ctx: &mut RofContext,
  key: &RofStr,
  optional: bool,
  key_range: CodeRange,
  writer: &mut W,
) -> GenResult<()> {
  if optional && ctx.data.is_nullish() {
    return Ok(());
  }
  if let Some(written) = ctx
    .data
    .write_object_field(key.as_str(), writer, ctx.auto_escape)
  {
    return written.map_err(Into::into);
  }
  ctx.set_position(key_range);
  let data = ctx.data.clone();
  data.write_named(key.as_str(), writer, ctx.auto_escape, ctx)
}

#[inline]
fn write_ident<W: Write>(
  ctx: &mut RofContext,
  name: &RofStr,
  loc: CodeRange,
  writer: &mut W,
) -> GenResult<()> {
  if ctx.write_ident(name.as_str(), writer, ctx.auto_escape)? {
    Ok(())
  } else {
    ctx.set_position(loc);
    Err(RuntimeError::UndefinedVariable(loc, name.to_string()).into())
  }
}

fn start_for_loop(
  ctx: &mut RofContext,
  names: Arc<[RofStr]>,
  target_val: RofValue,
) -> GenResult<Option<()>> {
  if target_val.is_nullish() {
    return Ok(None);
  }
  if let Some(iter) = target_val.iter_entries() {
    ctx.loop_stack.push(LoopState {
      names,
      iter,
      value: RofValue::undefined(),
      key: RofValue::undefined(),
      index_val: RofValue::undefined(),
    });
    return Ok(Some(()));
  }
  Err(
    RuntimeError::InvalidArgument(
      *ctx.get_position(),
      format!(
        "for-in expects an array, object, string, or range, got {}",
        target_val.type_of()
      ),
    )
    .into(),
  )
}

#[inline]
fn write_ident_field<W: Write>(
  ctx: &mut RofContext,
  name: &RofStr,
  key: &RofStr,
  optional: bool,
  key_range: CodeRange,
  writer: &mut W,
) -> GenResult<()> {
  if ctx.write_ident_field(name.as_str(), key.as_str(), optional, writer, ctx.auto_escape)? {
    Ok(())
  } else {
    ctx.set_position(key_range);
    Err(RuntimeError::UndefinedVariable(key_range, name.to_string()).into())
  }
}

fn include_arg<W: Write>(
  ctx: &mut RofContext,
  writer: &mut W,
  data: Option<&ContextValueExecutor>,
) -> GenResult<Option<RofValue>> {
  match data {
    None => Ok(Some(RofValue::undefined())),
    Some(exec) if matches!(exec.value, ContextValue::Root) => Ok(None),
    Some(exec) => {
      let w: &mut dyn Write = writer;
      Ok(Some(exec.exec(ctx, w)?))
    }
  }
}

fn unpack_for_args(args: &RofValue) -> Option<(Arc<[RofStr]>, RofValue)> {
  match args.borrow().deref() {
    Value::Array(for_arr) if !for_arr.is_empty() => {
      let names: Vec<RofStr> = for_arr[..for_arr.len() - 1]
        .iter()
        .map(|item| item.to_key())
        .collect();
      let target = for_arr.last().cloned().unwrap();
      Some((Arc::from(names), target))
    }
    _ => None,
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::value::ConstValue;

  #[test]
  fn unpack_shift_and_patch() {
    assert!(unpack_for_args(&RofValue::from(1i64)).is_none());
    assert!(unpack_for_args(&RofValue::from(Vec::<RofValue>::new())).is_none());
    let packed = RofValue::from(vec![RofValue::from("v"), RofValue::from(vec![1i64])]);
    let (names, target) = unpack_for_args(&packed).unwrap();
    assert_eq!(names.len(), 1);
    assert!(target.is_array());

    let src: Arc<[u8]> = Arc::from(&b"hi"[..]);
    let _ = shift_instr(&Instr::Text((0, 2)), 4, &src);
    let _ = shift_instr(
      &Instr::TextSrc {
        source: src.clone(),
        range: (0, 2),
      },
      4,
      &src,
    );
    let _ = shift_instr(&Instr::Jump { to: 1 }, 4, &src);
    let exec: ContextValueExecutor = (ContextValue::Const(ConstValue::Bool(true)), (0, 0)).into();
    let _ = shift_instr(
      &Instr::JumpIfFalse {
        exec: exec.clone(),
        to: 1,
      },
      4,
      &src,
    );
    let path = path::CompiledPath {
      base: path::PathBase::Root,
      keys: Arc::from(vec![RofStr::from("n")]),
      optional: false,
      loc: (0, 0),
    };
    let _ = shift_instr(
      &Instr::JumpIfFalsePath {
        path: path.clone(),
        to: 1,
      },
      4,
      &src,
    );
    let _ = shift_instr(
      &Instr::JumpIfFalseBin {
        op: FastOp::Gt,
        left: path::Operand::Const(ConstValue::Int(1)),
        right: path::Operand::Const(ConstValue::Int(0)),
        to: 1,
      },
      4,
      &src,
    );
    let _ = shift_instr(
      &Instr::LoopSetup {
        names: Arc::from(vec![RofStr::from("v")]),
        target: exec.clone(),
        empty_to: 1,
      },
      4,
      &src,
    );
    let _ = shift_instr(
      &Instr::LoopNext {
        empty_to: 1,
        clear_scope: true,
        bind_key: true,
        bind_index: true,
      },
      4,
      &src,
    );
    let _ = shift_instr(
      &Instr::LoopSetupPath {
        names: Arc::from(vec![RofStr::from("v")]),
        path: path.clone(),
        empty_to: 1,
      },
      4,
      &src,
    );
    let _ = shift_instr(
      &Instr::JumpIfFalseLoopField {
        depth: 0,
        slot: 0,
        key: RofStr::from("n"),
        optional: false,
        to: 1,
      },
      4,
      &src,
    );
    let _ = shift_instr(
      &Instr::WriteLoopIdent { depth: 0, slot: 0 },
      4,
      &src,
    );
    let _ = shift_instr(
      &Instr::WriteLoopField {
        depth: 0,
        slot: 0,
        key: RofStr::from("n"),
        optional: false,
        key_range: (0, 0),
      },
      4,
      &src,
    );
    let _ = shift_instr(&Instr::Nop, 4, &src);
    let mut jif = Instr::JumpIfFalse {
      exec,
      to: 0,
    };
    patch_jif_to(&mut jif, 9);
    patch_jif_to(&mut Instr::Nop, 1);
    let compacted = compact_nops(vec![Instr::Nop, Instr::Text((0, 1)), Instr::Jump { to: 0 }]);
    assert!(!compacted.is_empty());

    let mut ctx = crate::rof_ctx!({ n: 1 });
    let mut buf = vec![];
    write_loop_ident(&ctx, 0, 0, &mut buf).unwrap();
    write_loop_field(&mut ctx, 0, 0, &RofStr::from("n"), true, (0, 0), &mut buf).unwrap();

    run(&[Instr::Nop, Instr::Text((0, 2))], b"hi", &mut ctx, &mut buf).unwrap();
    let empty_for = Instr::LoopSetup {
      names: Arc::from(Vec::<RofStr>::new()),
      target: (ContextValue::Const(ConstValue::Int(1)), (0, 0)).into(),
      empty_to: 1,
    };
    run(&[empty_for, Instr::Text((0, 2))], b"hi", &mut ctx, &mut buf).unwrap();
    let packed_for = Instr::LoopSetup {
      names: Arc::from(Vec::<RofStr>::new()),
      target: (
        ContextValue::from(crate::value::exec_handle(|_, _| {
          RofValue::from_str("[\"v\", [1]]", None)
        })),
        (0, 0),
      )
        .into(),
      empty_to: 3,
    };
    run(
      &[
        packed_for,
        Instr::LoopNext {
          empty_to: 3,
          clear_scope: false,
          bind_key: true,
          bind_index: true,
        },
        Instr::LoopEnd,
        Instr::Text((0, 2)),
      ],
      b"hi",
      &mut ctx,
      &mut buf,
    )
    .ok();
    let miss = path::CompiledPath {
      base: path::PathBase::Root,
      keys: Arc::from(vec![RofStr::from("missing")]),
      optional: false,
      loc: (0, 0),
    };
    run(
      &[
        Instr::LoopSetupPath {
          names: Arc::from(vec![RofStr::from("v")]),
          path: miss,
          empty_to: 1,
        },
        Instr::Text((0, 2)),
      ],
      b"hi",
      &mut ctx,
      &mut buf,
    )
    .unwrap();
    ctx.loop_stack.push(crate::context::LoopState {
      names: Arc::from(vec![RofStr::from("v")]),
      iter: RofValue::from(vec![1i64]).iter_entries().unwrap(),
      value: RofValue::null(),
      key: RofValue::undefined(),
      index_val: RofValue::undefined(),
    });
    write_loop_field(&mut ctx, 0, 0, &RofStr::from("n"), true, (0, 0), &mut buf).unwrap();
    ctx.loop_stack[0].value = RofValue::from(1i64);
    write_loop_field(&mut ctx, 0, 0, &RofStr::from("n"), false, (0, 0), &mut buf).unwrap();
    ctx.loop_stack.clear();

    let mut emit = Emitter::new(None, crate::escape::AutoEscape::None);
    let dyn_exec: ContextValueExecutor = (
      ContextValue::from(crate::value::exec_handle(|_, _| Ok(RofValue::from(1i64)))),
      (0, 0),
    )
      .into();
    emit.emit_include(RofStr::from("x.rof"), Some(dyn_exec), (0, 0));
    emit.emit_for((ContextValue::Const(ConstValue::Int(1)), (0, 0)).into());
    let for_in: ContextValueExecutor = (
      ContextValue::ForIn {
        names: Arc::from(vec![RofStr::from("v")]),
        target: Box::new((ContextValue::Const(ConstValue::Int(1)), (0, 0)).into()),
      },
      (0, 0),
    )
      .into();
    emit.emit_for(for_in);
    let nested = Operand::Path(path::CompiledPath {
      base: path::PathBase::Ident(RofStr::from("v")),
      keys: Arc::from(vec![RofStr::from("a"), RofStr::from("b")]),
      optional: false,
      loc: (0, 0),
    });
    let _ = emit.specialize_operand(nested);
    let mut named = HashMap::new();
    named.insert(
      RofStr::from("child"),
      Arc::new(Template {
        file_path: None,
        source: Arc::from(&b"x"[..]),
        auto_escape: crate::escape::AutoEscape::None,
        code: vec![Instr::Assign {
          exec: (ContextValue::Const(ConstValue::Int(1)), (0, 0)).into(),
        }],
        has_include: false,
        needs_attach: true,
        is_linear: true,
      }),
    );
    let mut emit2 = Emitter::new(Some(&named), crate::escape::AutoEscape::None);
    let root_data: ContextValueExecutor = (ContextValue::Root, (0, 0)).into();
    emit2.emit_include(RofStr::from("child"), Some(root_data), (0, 0));
    let mut attach_named = HashMap::new();
    attach_named.insert(
      RofStr::from("plain"),
      Arc::new(Template {
        file_path: None,
        source: Arc::from(&b"Hi"[..]),
        auto_escape: crate::escape::AutoEscape::None,
        code: vec![Instr::Text((0, 2))],
        has_include: false,
        needs_attach: true,
        is_linear: true,
      }),
    );
    let mut emit3 = Emitter::new(Some(&attach_named), crate::escape::AutoEscape::None);
    let root_data: ContextValueExecutor = (ContextValue::Root, (0, 0)).into();
    emit3.emit_include(RofStr::from("plain"), Some(root_data), (0, 0));
  }

  #[test]
  #[should_panic(expected = "non-linear")]
  fn run_linear_rejects_jump() {
    let mut ctx = crate::rof_ctx!();
    let mut buf = vec![];
    run_linear(&[Instr::Jump { to: 0 }], b"", &mut ctx, &mut buf).unwrap();
  }
}
