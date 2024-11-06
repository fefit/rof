use anyhow::Error;

use crate::{
  context::RofContext,
  error::RuntimeError,
  tmpl::set_include_chain,
  types::GenResult,
  utils::get_absolute_path,
  value::{FuncHandle, RofValue, Value},
  Rof, TmplKey,
};
use std::{borrow::Cow, cell::RefCell, collections::HashMap, io::Write, ops::Deref, rc::Rc};

thread_local! {
  pub static ROF_BUILTIN_FUNCS: RefCell<HashMap<&'static str, FuncHandle>> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    let ifelse_fn = Rc::new(|_: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext, _: &mut dyn Write| -> GenResult<RofValue> {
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
      Rc::new(|_, _, _, _| -> GenResult<RofValue> {
        Ok(RofValue::from(true))
      }),
    );
    // for
    fns.insert("for", Rc::new(|_, mut args, _, _| -> GenResult<RofValue> {
      Ok(args.remove(0))
    }));
    // include
    fns.insert("include", Rc::new(|_, mut args, ctx, output: &mut dyn Write| -> GenResult<RofValue> {
      let location = *ctx.get_position();
      if args.is_empty() {
        return Err(RuntimeError::InvalidIncludePath(location, String::from("the include function must provide a path parameter")).into());
      }
      let first_arg = args.remove(0);
      let is_assign = ctx.get_assign();
      let location = first_arg.location;
      return match first_arg.borrow().deref(){
        Value::String(inc_tmpl_key) => {
          // get info from context
          let rof_options = ctx.get_rof_options().clone();
          let named_tmpl = ctx.get_named_tmpl().clone();
          let parent_tmpl_key = ctx.get_tmpl_key();
          // get current template key
          let named_tmpl_map = named_tmpl.lock().unwrap();
          let (cur_tmpl_key, code) = if let Some(code) = named_tmpl_map.get(inc_tmpl_key){
            (TmplKey::Ident(Cow::Owned(inc_tmpl_key.clone())), Some(code.as_ref()))
          } else {
            let inc_file_path = match &parent_tmpl_key{
              TmplKey::Path(parent_tmpl_path) => {
                 get_absolute_path(inc_tmpl_key, parent_tmpl_path.parent().unwrap())
              }
              TmplKey::Ident(_) => {
                get_absolute_path(inc_tmpl_key, &rof_options.template_dir)
              }
            };
            (TmplKey::Path(Cow::Owned(inc_file_path)), None)
          };
          let static_cur_tmpl_key = cur_tmpl_key.clone().into_owned();
          // check include chains
          set_include_chain(&parent_tmpl_key, &cur_tmpl_key, &location)?;
          // parse the include template file
          let (cur_template, code) = Rof::parse_template(cur_tmpl_key, code, &rof_options).map_err(|mut e: Error| -> Error {
            if let Some(RuntimeError::OpenTemplateFail(code_range, _)) = e.downcast_mut::<RuntimeError>() {
              *code_range = location;
            }
            e
          })?;
          // set the include template file's context
          let mut cur_context = RofContext::new();
          if !args.is_empty(){
            cur_context.set_data(args.remove(0));
          }
          // save template info to context
          cur_context.set_rof_options(rof_options);
          cur_context.set_tmpl_key(static_cur_tmpl_key);
          cur_context.set_named_tmpl(named_tmpl.clone());
          // check if assign
          if is_assign {
            let mut cur_output = vec![];
            // render the include template
            cur_template.render(&mut cur_context, &mut cur_output, code.as_ref())?;
            // return the render value
            Ok(RofValue::from(std::str::from_utf8(&cur_output).unwrap()))
          } else {
            // render the include template
            cur_template.render(&mut cur_context, output, code.as_ref())?;
            // return empty
            Ok(RofValue::undefined())
          }
        },
        _ => Err(RuntimeError::InvalidIncludePath(location, format!("invalid include path parameter: {:?}", first_arg)).into())
      };
    }));
    RefCell::new(fns)
  };
}
