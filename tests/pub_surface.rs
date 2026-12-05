use rof::{
  expr::{
    lexer::MarkByte,
    op::OP_PAREN_FNCALL,
    token::{
      is_space_token, set_escape_bytes_value, ArrayToken, EscapeCharacter, IdentifierToken,
      LexicalContent, NumberRadix, NumberToken, ObjectToken, OperatorToken, SpacesToken,
      StringToken, TemplateStringToken, Token,
    },
  },
  rof_ctx,
  tmpl::node::EndBlockType,
  types::GenResult,
  utils::{
    detect_if_endblock, digits_to_number, find_bytes_pos_in, fix_array_index, get_absolute_path,
    get_code_line_col, get_work_dir, is_equal_bytes, is_equal_bytes_trimed, is_identifier,
    is_identifier_beginning, str_to_number_value,
  },
  value::{
    extend::{ForRange, RegExp, SafeOutput},
    impls::{Iterable, ToNumber},
    RofValue,
  },
  Rof,
};
#[cfg(feature = "dev")]
use rof::RofOptions;
use std::{
  borrow::Cow,
  convert::TryFrom,
  path::Path,
};
#[cfg(feature = "dev")]
use std::{
  fs,
  path::PathBuf,
  time::{Duration, SystemTime, UNIX_EPOCH},
};

#[cfg(feature = "dev")]
fn unique_dir() -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos();
  let dir = std::env::temp_dir().join(format!("rof-pub-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn inspect_token(token: &mut Token) {
  let _ = token.get_start_index();
  let _ = token.get_end_index();
  let _ = token.get_pos();
  let _ = token.end_symbol();
  let _ = token.is_end();
  let _ = token.bytes();
  let _ = token.r#type();
  token.set_end(8);
  let _ = is_space_token(token);
}

#[test]
fn utils_and_tokens_are_exercised() -> GenResult<()> {
  assert!(is_identifier_beginning(b'_'));
  assert!(is_identifier(b'9'));
  assert_eq!(digits_to_number(b"1_f", 16).0, 31.0);
  assert_eq!(find_bytes_pos_in(b"abc", b""), Some(0));
  assert_eq!(find_bytes_pos_in(b"abc", b"b"), Some(1));
  assert_eq!(str_to_number_value("").to_string(), "0");
  assert!(str_to_number_value("Infinity").as_f64().unwrap().is_infinite());
  assert!(str_to_number_value("-Infinity").as_f64().unwrap().is_infinite());
  assert_eq!(str_to_number_value("12").to_string(), "12");
  assert_eq!(str_to_number_value("  12 ").to_string(), "12");
  assert_eq!(str_to_number_value("0x10").to_string(), "16");
  assert_eq!(str_to_number_value("1.5").to_string(), "1.5");
  assert!(str_to_number_value("nope").as_f64().unwrap().is_nan());
  assert_eq!(fix_array_index(&RofValue::from(1i64), 4), 1);
  assert_eq!(fix_array_index(&RofValue::from(-1i64), 4), 3);
  assert_eq!(fix_array_index(&RofValue::from(-10i64), 4), 0);
  assert_eq!(fix_array_index(&RofValue::from(99i64), 4), 4);
  assert_eq!(fix_array_index(&RofValue::from(<f64>::NAN), 4), 0);
  assert_eq!(fix_array_index(&RofValue::from(1.9), 4), 1);
  assert_eq!(fix_array_index(&RofValue::from("x"), 4), 0);
  let region = get_code_line_col(b"a\r\nb\nc", 6);
  assert_eq!(format!("{:?}", region), "[line:3,col:2]");
  assert!(is_equal_bytes(b"ab", b"ab"));
  assert!(!is_equal_bytes(b"ab", b"a"));
  assert!(is_equal_bytes_trimed(b"  raw  ", b"raw"));
  assert!(!is_equal_bytes_trimed(b"rawx", b"raw"));
  assert!(!is_equal_bytes_trimed(b" raw", b"rawx"));
  let abs = get_absolute_path("/tmp/x", Path::new("/"));
  assert!(abs.is_absolute());
  let rel = get_absolute_path("x", Path::new("/tmp"));
  assert!(rel.is_absolute());
  let _ = get_work_dir();

  let _ = detect_if_endblock(b" /if ", || (0, 1))?;
  let _ = detect_if_endblock(b" /for ", || (0, 1))?;
  let _ = detect_if_endblock(b"   ", || (0, 1));
  let _ = detect_if_endblock(b" /iff", || (0, 1));
  let _ = detect_if_endblock(b" /if x", || (0, 1));
  let _ = detect_if_endblock(b"x", || (0, 1))?;
  let _ = detect_if_endblock(b" /", || (0, 1));
  let _ = format!("{:?}", EndBlockType::If);

  let mut spaces = Token::Spaces(SpacesToken {
    start_idx: 0,
    content: Cow::Borrowed(b"  "),
  });
  inspect_token(&mut spaces);

  let mut ident = Token::Ident(IdentifierToken {
    start_idx: 0,
    content: Cow::Borrowed(b"true"),
  });
  inspect_token(&mut ident);
  let _ = Token::Ident(IdentifierToken {
    start_idx: 0,
    content: Cow::Borrowed(b"false"),
  })
  .into_expr();
  for kw in [
    &b"null"[..],
    b"undefined",
    b"break",
    b"continue",
    b"if",
    b"elseif",
    b"else",
    b"for",
    b"include",
    b"foo",
  ] {
    let _ = Token::Ident(IdentifierToken {
      start_idx: 0,
      content: Cow::Borrowed(kw),
    })
    .into_expr();
  }

  let mut number = Token::Number(NumberToken {
    start_idx: 0,
    end_idx: 1,
    radix: NumberRadix::Decimal,
    int: Cow::Borrowed(b"12"),
    decimal: Some(Cow::Borrowed(b"5")),
    exponent: Some((true, Cow::Borrowed(b"2"))),
  });
  inspect_token(&mut number);
  let _ = Token::Number(NumberToken {
    start_idx: 0,
    end_idx: 4,
    radix: NumberRadix::Decimal,
    int: Cow::Borrowed(b"12"),
    decimal: Some(Cow::Borrowed(b"5")),
    exponent: Some((true, Cow::Borrowed(b"2"))),
  })
  .into_expr();
  let _ = NumberRadix::Hex.radix();
  let _ = NumberRadix::Binary.radix();
  let _ = NumberRadix::Octal.radix();
  let _ = NumberRadix::Decimal.radix();
  let _ = Token::Number(NumberToken {
    start_idx: 0,
    end_idx: 2,
    radix: NumberRadix::Hex,
    int: Cow::Borrowed(b"ff"),
    decimal: None,
    exponent: None,
  })
  .into_expr();

  let mut string = Token::String(StringToken {
    start_idx: 0,
    end_idx: 3,
    quote: b'"',
    segments: vec![(EscapeCharacter::None, Cow::Borrowed(b"hi"))],
  });
  inspect_token(&mut string);
  let _ = string.into_expr();

  let mut tmpl = Token::TemplateString(TemplateStringToken {
    start_idx: 0,
    end_idx: 2,
    segments: vec![],
    exprs: vec![],
  });
  inspect_token(&mut tmpl);

  let mut object = Token::Object(ObjectToken::default());
  inspect_token(&mut object);
  let mut array = Token::Array(ArrayToken::default());
  inspect_token(&mut array);
  let mut op = Token::Op(OperatorToken::new(&OP_PAREN_FNCALL, 0, false));
  inspect_token(&mut op);

  let mut s = String::new();
  set_escape_bytes_value(&mut s, &(EscapeCharacter::None, Cow::Borrowed(b"ab")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, Cow::Borrowed(b"n")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, Cow::Borrowed(b"r")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, Cow::Borrowed(b"t")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, Cow::Borrowed(b"0")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, Cow::Borrowed(b"v")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, Cow::Borrowed(b"f")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Char, Cow::Borrowed(b"b")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Hex, Cow::Borrowed(b"41")));
  set_escape_bytes_value(&mut s, &(EscapeCharacter::Unicode, Cow::Borrowed(b"0041")));
  set_escape_bytes_value(
    &mut s,
    &(EscapeCharacter::AwareUnicode, Cow::Borrowed(b"41")),
  );

  let mut num = Token::Number(NumberToken::default());
  num.add_content(
    LexicalContent::Bytes(b"10"),
    Some(MarkByte::NumberIntPart as u8),
  )?;
  num.add_content(
    LexicalContent::Bytes(b"25"),
    Some(MarkByte::NumberDecimalPart as u8),
  )?;
  num.add_content(
    LexicalContent::Bytes(b"-"),
    Some(MarkByte::NumberSign as u8),
  )?;
  num.add_content(
    LexicalContent::Bytes(b"1"),
    Some(MarkByte::NumberExponent as u8),
  )?;
  let _ = num.add_content(
    LexicalContent::Bytes(b""),
    Some(MarkByte::NumberHexRadix as u8),
  );
  let mut num = Token::Number(NumberToken::default());
  let _ = num.add_content(
    LexicalContent::Bytes(b""),
    Some(MarkByte::NumberBianryRadix as u8),
  );
  let mut num = Token::Number(NumberToken::default());
  let _ = num.add_content(
    LexicalContent::Bytes(b""),
    Some(MarkByte::NumberOctalRadix as u8),
  );
  let mut ident = Token::Ident(IdentifierToken::default());
  ident.add_content(LexicalContent::Bytes(b"abc"), None)?;
  let mut string = Token::String(StringToken::default());
  string.add_content(LexicalContent::Bytes(b"hi"), None)?;
  let mut tmpl = Token::TemplateString(TemplateStringToken::default());
  tmpl.add_content(LexicalContent::Bytes(b"x"), None)?;
  let expr = Token::Ident(IdentifierToken {
    start_idx: 0,
    content: Cow::Borrowed(b"true"),
  })
  .into_expr();
  tmpl.add_content(LexicalContent::Expression(expr), None)?;
  let _ = tmpl.into_expr();
  let mut array = Token::Array(ArrayToken::default());
  let expr = Token::Ident(IdentifierToken {
    start_idx: 0,
    content: Cow::Borrowed(b"true"),
  })
  .into_expr();
  array.add_content(LexicalContent::Expression(expr), None)?;
  let _ = array.into_expr();
  let mut spaces = Token::default();
  spaces.add_content(LexicalContent::Bytes(b" "), None)?;

  let re = RegExp::try_from("a+")?;
  assert!(!re.is_iterable());
  assert!(re.as_iterator().is_none());
  let _ = format!("{}", re);
  let _ = re.to_number();
  let range = ForRange::new((1.0, 4.0, 1.0));
  let _ = format!("{}", range);
  let _ = range.to_number();
  let _ = ForRange::default();
  let safe = SafeOutput(RofValue::from("<b>"));
  let _ = format!("{}", safe);
  let _ = safe.to_number();
  Ok(())
}

fn extra_globals_render(code: &str) -> Result<String, String> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  match rof.render_code(code, rof_ctx!(), &mut buf) {
    Ok(()) => Ok(String::from_utf8(buf).unwrap()),
    Err(e) => Err(e.to_string()),
  }
}

#[test]
fn extra_globals_and_dates() {
  for code in [
    r#"{% range(1.5, 4) %}"#,
    r#"{% range(1, 4.5) %}"#,
    r#"{% range(1.5, 4.5, 0.5) %}"#,
    r#"{% date(0, "utc") %}"#,
    r#"{% date(0, "+0800") %}"#,
    r#"{% object_keys({a:1}) %}"#,
    r#"{% object_values({a:1}) %}"#,
    r#"{% object_parse("{a:1}") %}"#,
    r#"{% json_stringify(date()) %}"#,
    r#"{% (1) %}"#,
    r#"{% true ? 1 : (2, 3) %}"#,
    r#"{% range("a", "b") %}"#,
    r#"{% range(1, 2, "x") %}"#,
    r#"{% object_parse("{", 7) %}"#,
  ] {
    extra_globals_render(code).unwrap_or_else(|e| panic!("{:?} => {}", code, e));
  }
  for code in [
    r#"{% re(1) %}"#,
    r#"{% date(0, 1) %}"#,
    r#"{% date("not-a-date") %}"#,
    r#"{% date(true) %}"#,
  ] {
    assert!(
      extra_globals_render(code).is_err(),
      "expected error for {:?}",
      code
    );
  }
}

#[cfg(feature = "dev")]
#[test]
fn watch_consumes_file_events() -> GenResult<()> {
  let dir = fs::canonicalize(unique_dir()).unwrap();
  fs::create_dir_all(dir.join("scratch")).unwrap();
  fs::write(dir.join("page.rof"), b"one")?;
  let mut empty = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  empty.watch(&rof::WatchOptions::default())?;
  drop(empty);
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  let options = rof::WatchOptions::builder()
    .add_exclude("*.tmp")
    .add_exclude("scratch/*")
    .build();
  rof.watch(&options)?;
  let mut buf = vec![];
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  fs::write(dir.join("page.tmp"), b"tmp")?;
  fs::write(dir.join("scratch").join("x.rof"), b"x")?;
  fs::write(dir.join("page.rof"), b"two")?;
  std::thread::sleep(Duration::from_millis(400));
  buf.clear();
  let _ = rof.render("page.rof", rof_ctx!(), &mut buf);
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}
