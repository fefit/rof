use rof::{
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
  if let TypedExpr::Expr(Expression::Binary(BinaryExpression { op, left, right })) = pipe_expr {
    assert!(matches!(op.otype, OperatorType::Pipeline));
  } else {
    panic!("pipe expr parse error");
  }
  Ok(())
}
