use crate::{
  context::RofContext,
  error::RuntimeError,
  expr::typed::KeywordType,
  tmpl::set_include_chain,
  types::GenResult,
  utils::get_absolute_path,
  value::{FuncHandle, RofValue, Value},
  Rof,
};
use std::{cell::RefCell, collections::HashMap, ops::Deref, rc::Rc};

thread_local! {
  pub static ROF_BUILTIN_FUNCS: RefCell<HashMap<&'static str, FuncHandle>> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    let ifelse_fn = Rc::new(|_: &Option<RofValue>, args: Vec<RofValue>, _: &mut RofContext| -> GenResult<RofValue> {
      if let Some(last_arg) = args.last(){
        return Ok(RofValue::from(last_arg.is_true()));
      }
      Ok(RofValue::from(false))
    });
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
      Rc::new(|_: &Option<RofValue>, _: Vec<RofValue>, _| -> GenResult<RofValue> {
        Ok(RofValue::from(true))
      }),
    );
    // for
    fns.insert("for", Rc::new(|_: &Option<RofValue>, mut args: Vec<RofValue>, _| -> GenResult<RofValue> {
      Ok(args.remove(0))
    }));
    // include
    fns.insert("include", Rc::new(|_: &Option<RofValue>, mut args: Vec<RofValue>, ctx: &mut RofContext| -> GenResult<RofValue> {
      match args.remove(0).borrow().deref(){
        Value::String(file_path) => {
          // get info from context
          let rof_options = ctx.get_rof_options().clone();
          let parent_tmpl_file = ctx.get_template_path().clone();
          // paths
          let parent_tmpl_dir = parent_tmpl_file.parent().unwrap();
          let cur_tmpl_file = get_absolute_path(file_path, parent_tmpl_dir);
          // check include chains
          set_include_chain(&parent_tmpl_file, &cur_tmpl_file)?;
          // parse the include template file
          let (cur_template, code) = Rof::parse_template(&cur_tmpl_file, &rof_options)?;
          // set the include template file's context
          let mut cur_context = RofContext::new();
          if !args.is_empty(){
            cur_context.set_data(args.remove(0));
          }
          // save template info to context
          cur_context.set_rof_options(rof_options);
          cur_context.set_template_path(cur_tmpl_file);
          // render the include template
          let mut data = vec![];
          cur_template.render(&mut cur_context, &mut data, &code)?;
          // cache the return data into context
          ctx.set_include_data(data);
          // return a temp value
          Ok(RofValue::from(Value::Keyword(KeywordType::Include)))
        },
        _ => Err(RuntimeError::InvalidIncludePath.into())
      }
    }));
    RefCell::new(fns)
  };
}
