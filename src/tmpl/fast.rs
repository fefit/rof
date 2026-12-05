use crate::{
  types::{CodeRange, GenResult},
  utils::is_identifier_beginning,
  value::{ConstValue, ContextValue, ContextValueExecutor, FastOp, RofStr},
};

use super::{
  code::Emitter,
  node::{IfElseType, LoopKeyword},
  path::{CompiledPath, StrMethod},
};

pub(crate) fn try_fast_emit(
  emit: &mut Emitter<'_>,
  seg: &[u8],
  location: CodeRange,
) -> Option<GenResult<()>> {
  let seg = trim_ws(seg);
  if seg.is_empty() {
    return None;
  }
  match seg {
    b"else" => {
      return Some(emit.emit_if(ContextValueExecutor::default(), IfElseType::Else, location));
    }
    b"break" => return Some(emit.emit_loop_kw(LoopKeyword::Break, location)),
    b"continue" => return Some(emit.emit_loop_kw(LoopKeyword::Continue, location)),
    _ => {}
  }
  if let Some(exec) = parse_for_in(seg, location) {
    emit.emit_for(exec);
    return Some(Ok(()));
  }
  if let Some(inner) = parse_keyword_inner(seg, b"if") {
    if let Some(exec) = parse_cond(inner, location) {
      return Some(emit.emit_if(exec, IfElseType::If, location));
    }
    return None;
  }
  if let Some(inner) = parse_keyword_inner(seg, b"elseif") {
    if let Some(exec) = parse_cond(inner, location) {
      return Some(emit.emit_if(exec, IfElseType::Elseif, location));
    }
    return None;
  }
  if let Some((name, data)) = parse_include(seg, location) {
    emit.emit_include(name, data, location);
    return Some(Ok(()));
  }
  if let Some((path, method)) = parse_method(seg, location) {
    emit.emit_write_method(path, method);
    return Some(Ok(()));
  }
  if let Some(exec) = parse_bin(seg, location) {
    emit.emit_output(exec, false);
    return Some(Ok(()));
  }
  if let Some(exec) = parse_path(seg, location) {
    emit.emit_output(exec, false);
    return Some(Ok(()));
  }
  None
}

fn parse_cond(inner: &[u8], location: CodeRange) -> Option<ContextValueExecutor> {
  parse_bin(inner, location).or_else(|| parse_path(inner, location))
}

fn parse_keyword_inner<'a>(seg: &'a [u8], kw: &[u8]) -> Option<&'a [u8]> {
  let rest = strip_prefix_ident(seg, kw)?;
  let rest = trim_start(rest);
  if rest.first() != Some(&b'(') || rest.last() != Some(&b')') {
    return None;
  }
  Some(trim_ws(&rest[1..rest.len() - 1]))
}

fn parse_for_in(seg: &[u8], location: CodeRange) -> Option<ContextValueExecutor> {
  let rest = strip_prefix_ident(seg, b"for")?;
  let rest = trim_start(rest);
  if rest.first() != Some(&b'(') || rest.last() != Some(&b')') {
    return None;
  }
  let inner = trim_ws(&rest[1..rest.len() - 1]);
  let (name, rest) = take_ident(inner)?;
  let rest = trim_start(rest);
  let rest = strip_prefix_ident(rest, b"in")?;
  let rest = trim_start(rest);
  let target = parse_path(rest, location)?;
  Some(
    (
      ContextValue::ForIn {
        names: std::sync::Arc::from(vec![bytes_to_rofstr(name)]),
        target: Box::new(target),
      },
      location,
    )
      .into(),
  )
}

fn parse_include(
  seg: &[u8],
  location: CodeRange,
) -> Option<(RofStr, Option<ContextValueExecutor>)> {
  let rest = strip_prefix_ident(seg, b"include")?;
  let rest = trim_start(rest);
  if rest.first() != Some(&b'(') || rest.last() != Some(&b')') {
    return None;
  }
  let inner = trim_ws(&rest[1..rest.len() - 1]);
  let (name, rest) = take_string(inner)?;
  let rest = trim_start(rest);
  if rest.is_empty() {
    return Some((name, None));
  }
  if rest.first() != Some(&b',') {
    return None;
  }
  let rest = trim_ws(&rest[1..]);
  let data = parse_path(rest, location)?;
  Some((name, Some(data)))
}

fn parse_method(seg: &[u8], location: CodeRange) -> Option<(CompiledPath, StrMethod)> {
  let (first, mut keys, rest) = take_path(seg)?;
  let rest = trim_ws(rest);
  if rest.first() != Some(&b'(') || rest.last() != Some(&b')') {
    return None;
  }
  if !trim_ws(&rest[1..rest.len() - 1]).is_empty() {
    return None;
  }
  let method_name = keys.pop()?;
  let method = match method_name {
    b"trim" => StrMethod::Trim,
    b"trimStart" => StrMethod::TrimStart,
    b"trimEnd" => StrMethod::TrimEnd,
    _ => return None,
  };
  let exec = path_to_exec(first, &keys, location)?;
  CompiledPath::from_exec(&exec).map(|path| (path, method))
}

fn parse_bin(seg: &[u8], location: CodeRange) -> Option<ContextValueExecutor> {
  let (first, keys, rest) = take_path(seg)?;
  let rest = trim_start(rest);
  let (op, rest) = take_op(rest)?;
  let rest = trim_start(rest);
  let left = path_to_exec(first, &keys, location)?;
  let right = parse_path(rest, location).or_else(|| parse_number(rest, location))?;
  Some(
    (
      ContextValue::Bin {
        op,
        left: Box::new(left),
        right: Box::new(right),
      },
      location,
    )
      .into(),
  )
}

fn parse_number(seg: &[u8], location: CodeRange) -> Option<ContextValueExecutor> {
  let s = trim_ws(seg);
  if s.is_empty() {
    return None;
  }
  let t = std::str::from_utf8(s).ok()?;
  let value = if let Ok(n) = t.parse::<i64>() {
    ConstValue::Int(n)
  } else {
    let n = t.parse::<f64>().ok()?;
    if n.is_nan() {
      return None;
    }
    ConstValue::Float(n)
  };
  Some((ContextValue::Const(value), location).into())
}

fn parse_path(seg: &[u8], location: CodeRange) -> Option<ContextValueExecutor> {
  let (first, keys, rest) = take_path(seg)?;
  if !trim_ws(rest).is_empty() {
    return None;
  }
  path_to_exec(first, &keys, location)
}

type PathTake<'a> = (&'a [u8], Vec<&'a [u8]>, &'a [u8]);

fn take_path(seg: &[u8]) -> Option<PathTake<'_>> {
  let (first, mut rest) = take_ident(seg)?;
  let mut keys: Vec<&[u8]> = Vec::new();
  loop {
    rest = trim_start(rest);
    if rest.first() != Some(&b'.') {
      break;
    }
    rest = &rest[1..];
    rest = trim_start(rest);
    let (key, next) = take_ident(rest)?;
    keys.push(key);
    rest = next;
  }
  Some((first, keys, rest))
}

fn path_to_exec(
  first: &[u8],
  keys: &[&[u8]],
  location: CodeRange,
) -> Option<ContextValueExecutor> {
  if first == b"$" {
    return Some(match keys {
      [] => (ContextValue::Root, location).into(),
      [key] => (
        ContextValue::RootField {
          key: bytes_to_rofstr(key),
          optional: false,
          key_range: location,
        },
        location,
      )
        .into(),
      [head, tail @ ..] => {
        let mut value = ContextValue::RootField {
          key: bytes_to_rofstr(head),
          optional: false,
          key_range: location,
        };
        for key in tail {
          value = ContextValue::Field {
            object: Box::new((value, location).into()),
            key: bytes_to_rofstr(key),
            optional: false,
            key_range: location,
          };
        }
        (value, location).into()
      }
    });
  }
  let head = ident_head(first)?;
  Some(match keys {
    [] => (head, location).into(),
    [key, tail @ ..] => {
      let mut value = ContextValue::Field {
        object: Box::new((head, location).into()),
        key: bytes_to_rofstr(key),
        optional: false,
        key_range: location,
      };
      for key in tail {
        value = ContextValue::Field {
          object: Box::new((value, location).into()),
          key: bytes_to_rofstr(key),
          optional: false,
          key_range: location,
        };
      }
      (value, location).into()
    }
  })
}

fn ident_head(bytes: &[u8]) -> Option<ContextValue> {
  match bytes {
    b"true" => Some(ContextValue::Const(ConstValue::Bool(true))),
    b"false" => Some(ContextValue::Const(ConstValue::Bool(false))),
    b"null" => Some(ContextValue::Const(ConstValue::Null)),
    b"undefined" => Some(ContextValue::Const(ConstValue::Undefined)),
    b"if" | b"for" | b"include" | b"else" | b"elseif" | b"break" | b"continue" => None,
    other => Some(ContextValue::Ident(bytes_to_rofstr(other))),
  }
}

fn take_op(seg: &[u8]) -> Option<(FastOp, &[u8])> {
  if seg.len() >= 3 {
    match &seg[..3] {
      b"===" => return Some((FastOp::StrictEq, &seg[3..])),
      b"!==" => return Some((FastOp::StrictNe, &seg[3..])),
      _ => {}
    }
  }
  if seg.len() >= 2 {
    match &seg[..2] {
      b"==" => return Some((FastOp::Eq, &seg[2..])),
      b"!=" => return Some((FastOp::Ne, &seg[2..])),
      b">=" => return Some((FastOp::Ge, &seg[2..])),
      b"<=" => return Some((FastOp::Le, &seg[2..])),
      _ => {}
    }
  }
  match seg.first() {
    Some(b'+') => Some((FastOp::Add, &seg[1..])),
    Some(b'-') => Some((FastOp::Sub, &seg[1..])),
    Some(b'*') => Some((FastOp::Mul, &seg[1..])),
    Some(b'/') => Some((FastOp::Div, &seg[1..])),
    Some(b'%') => Some((FastOp::Rem, &seg[1..])),
    Some(b'>') => Some((FastOp::Gt, &seg[1..])),
    Some(b'<') => Some((FastOp::Lt, &seg[1..])),
    _ => None,
  }
}

fn take_string(seg: &[u8]) -> Option<(RofStr, &[u8])> {
  let quote = *seg.first()?;
  if quote != b'"' && quote != b'\'' {
    return None;
  }
  let mut i = 1;
  while i < seg.len() {
    if seg[i] == b'\\' {
      return None;
    }
    if seg[i] == quote {
      let inner = std::str::from_utf8(&seg[1..i]).ok()?;
      return Some((RofStr::from(inner), &seg[i + 1..]));
    }
    i += 1;
  }
  None
}

fn strip_prefix_ident<'a>(seg: &'a [u8], ident: &[u8]) -> Option<&'a [u8]> {
  if seg.len() < ident.len() || &seg[..ident.len()] != ident {
    return None;
  }
  let rest = &seg[ident.len()..];
  if rest.first().copied().map(crate::utils::is_identifier) == Some(true) {
    return None;
  }
  Some(rest)
}

fn take_ident(seg: &[u8]) -> Option<(&[u8], &[u8])> {
  if seg.is_empty() || !is_identifier_beginning(seg[0]) {
    return None;
  }
  let mut i = 1;
  while i < seg.len() && crate::utils::is_identifier(seg[i]) {
    i += 1;
  }
  Some((&seg[..i], &seg[i..]))
}

fn trim_ws(seg: &[u8]) -> &[u8] {
  trim_end(trim_start(seg))
}

fn trim_start(seg: &[u8]) -> &[u8] {
  let i = seg
    .iter()
    .position(|b| !b.is_ascii_whitespace())
    .unwrap_or(seg.len());
  &seg[i..]
}

fn trim_end(seg: &[u8]) -> &[u8] {
  let i = seg
    .iter()
    .rposition(|b| !b.is_ascii_whitespace())
    .map(|i| i + 1)
    .unwrap_or(0);
  &seg[..i]
}

fn bytes_to_rofstr(bytes: &[u8]) -> RofStr {
  RofStr::from(std::str::from_utf8(bytes).unwrap())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::escape::AutoEscape;
  use crate::tmpl::code::Emitter;

  #[test]
  fn fast_parse_edges() {
    let mut emit = Emitter::new(None, AutoEscape::None);
    assert!(try_fast_emit(&mut emit, b"   ", (0, 0)).is_none());
    assert!(try_fast_emit(&mut emit, b"else", (0, 0)).unwrap().is_err());
    assert!(try_fast_emit(&mut emit, b"break", (0, 0)).unwrap().is_err());
    assert!(try_fast_emit(&mut emit, b"continue", (0, 0)).unwrap().is_err());
    assert!(try_fast_emit(&mut emit, b"if()", (0, 0)).is_none());
    assert!(try_fast_emit(&mut emit, b"elseif()", (0, 0)).is_none());
    assert!(parse_number(b"", (0, 0)).is_none());
    assert!(parse_number(b"nan", (0, 0)).is_none());
    assert!(parse_number(b"1.25", (0, 0)).is_some());
    assert!(take_string(b"abc").is_none());
    assert!(take_string(b"\"a\\b\"").is_none());
    assert!(take_string(b"\"unclosed").is_none());
    assert!(strip_prefix_ident(b"includeX", b"include").is_none());
    assert!(strip_prefix_ident(b"inc", b"include").is_none());
    assert!(parse_include(b"include(\"x\"", (0, 0)).is_none());
    assert!(parse_include(b"include(\"x\" 1)", (0, 0)).is_none());
    assert!(take_op(b"").is_none());
    assert!(take_ident(b"").is_none());
    let _ = try_fast_emit(&mut emit, b"include('p.rof', $.a)", (0, 0));
    let _ = try_fast_emit(&mut emit, b"n >= 1", (0, 0));
    let _ = try_fast_emit(&mut emit, b"n <= 1", (0, 0));
    let _ = try_fast_emit(&mut emit, b"n < 1", (0, 0));
    let _ = try_fast_emit(&mut emit, b"n == 1", (0, 0));
    let _ = try_fast_emit(&mut emit, b"n != 1", (0, 0));
    let _ = try_fast_emit(&mut emit, b"n === 1", (0, 0));
    let _ = try_fast_emit(&mut emit, b"n !== 1", (0, 0));
  }
}
