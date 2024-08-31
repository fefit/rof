use rof::Rof;
fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

#[test]
fn test_ifelse() {
  let rof = Rof::new(Default::default());
  // rof.render_code(code, ctx, buffer)
}
