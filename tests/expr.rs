use rof::{
  error::SyntaxError,
  expr::{
    op::OperatorType,
    typed::{BinaryExpression, Expression, TypedExpr},
    Expr,
  },
  types::GenResult,
};

#[test]
fn test_pipe_operator() -> GenResult<()> {
  let mut expr = Expr::new();
  assert!(expr.parse(r#"a |> b(%)"#).is_ok());
  let pipe_expr = expr.typed();
  assert!(pipe_expr.is_ok());
  let pipe_expr = pipe_expr?;
  if let TypedExpr::Expr(Expression::Binary(BinaryExpression { op, left: _, right: _ })) = pipe_expr {
    assert!(matches!(op.otype, OperatorType::Pipeline));
    Ok(())
  } else {
    Err(SyntaxError::UnexpectedToken(0, vec![]).into())
  }
}

#[test]
fn test_expr_assign() -> GenResult<()> {
  // expr1
  let mut expr = Expr::new();
  let expr_result = expr.parse(r#"a["b"] = 1"#);
  assert!(expr_result.is_ok());
  let assign_expr = expr.typed();
  assert!(assign_expr.is_ok());
  // expr 2
  let mut expr = Expr::new();
  let expr_result = expr.parse(r#"a.b = 1"#);
  assert!(expr_result.is_ok());
  let assign_expr = expr.typed();
  assert!(assign_expr.is_ok());
  // expr 3
  let mut expr = Expr::new();
  let expr_result = expr.parse(r#"1/2 + 3.2*3>=10.1"#);
  assert!(expr_result.is_ok());
  let typed_expr = expr.typed();
  assert!(typed_expr.is_ok());
  Ok(())
}
