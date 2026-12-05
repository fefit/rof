use std::sync::{Arc, OnceLock};
use crate::{
  context::RofContext,
  escape::AutoEscape,
  error::RuntimeError,
  types::GenResult,
  value::{impls::TypeOf, FuncHandle, RofValue, Value},
};
use std::{collections::HashMap, io::Write, ops::Deref};

pub fn builtin_funcs() -> &'static HashMap<&'static str, FuncHandle> {
  static FUNCS: OnceLock<HashMap<&'static str, FuncHandle>> = OnceLock::new();
  FUNCS.get_or_init(|| {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    let ifelse_fn = Arc::new(|_: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext, _: &mut dyn Write| -> GenResult<RofValue> {
      if let Some(last_arg) = args.last(){
        return Ok(RofValue::from(last_arg.is_true()));
      }
      Ok(RofValue::from(false))
    }) as FuncHandle;
    // if method
    fns.insert(
      "if",
      ifelse_fn.clone(),
    );
    // elseif method
    fns.insert(
      "elseif",
      ifelse_fn.clone(),
    );
    // else
    fns.insert(
      "else",
      Arc::new(|_, _, _, _| -> GenResult<RofValue> {
        Ok(RofValue::from(true))
      }),
    );
    // for
    fns.insert("for", Arc::new(|_, mut args, _, _| -> GenResult<RofValue> {
      Ok(args.remove(0))
    }));
    // include
    fns.insert("include", Arc::new(|_, mut args, ctx, output: &mut dyn Write| -> GenResult<RofValue> {
      let location = *ctx.get_position();
      if args.is_empty() {
        return Err(RuntimeError::InvalidIncludePath(location, crate::error::arg_expects("include", "a path")).into());
      }
      let first_arg = args.remove(0);
      let is_assign = ctx.get_assign();
      let location = first_arg.location;
      let path_type = first_arg.type_of();
      return match first_arg.borrow().deref(){
        Value::String(inc_tmpl_key) => {
          let child_data = if args.is_empty() {
            RofValue::undefined()
          } else {
            args.remove(0)
          };
          if is_assign {
            let cur_tmpl_key = ctx.checked_include_key(inc_tmpl_key.as_str(), location)?;
            ctx.enter_template(cur_tmpl_key.clone(), location)?;
            let cur_template = match ctx.resolve_template(cur_tmpl_key.clone()) {
              Ok(template) => template,
              Err(mut e) => {
                ctx.leave_template();
                if let Some(RuntimeError::OpenTemplateFail(code_range, _)) = e.downcast_mut::<RuntimeError>() {
                  *code_range = location;
                }
                return Err(e);
              }
            };
            let result = ctx.run_isolated(cur_tmpl_key, Some(child_data), |child| {
              let mut cur_output = vec![];
              cur_template.render(child, &mut cur_output).map(|_| {
                let captured = RofValue::from(std::str::from_utf8(&cur_output).unwrap());
                if cur_template.auto_escape == AutoEscape::Html {
                  captured.into_safe()
                } else {
                  captured
                }
              })
            });
            ctx.leave_template();
            result
          } else {
            ctx
              .render_include(
                inc_tmpl_key.as_str(),
                Some(child_data),
                location,
                &mut crate::tmpl::DynWriter(output),
              )
              .map(|_| RofValue::undefined())
          }
        },
        _ => Err(RuntimeError::InvalidIncludePath(
          location,
          crate::error::arg_expects_got("include", "a string path", path_type),
        ).into())
      };
    }));
    fns
  })
}
