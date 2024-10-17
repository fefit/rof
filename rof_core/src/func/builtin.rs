use anyhow::Error;
use lazy_static::lazy_static;
use parking_lot::{Mutex, RwLock};

use crate::{
  context::RofContext,
  error::RuntimeError,
  tmpl::set_include_chain,
  types::{GenResult, SyncFuncs},
  utils::get_absolute_path,
  value::{FuncHandle, RofValue, Value},
  Rof,
};
use std::{cell::RefCell, collections::HashMap, io::Write, ops::Deref, path::PathBuf, sync::Arc};

lazy_static! {
  pub static ref ROF_BUILTIN_FUNCS: SyncFuncs = {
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
        return Err(RuntimeError::InvalidIncludePath(location, String::from("the include function must provide a path parameter")).into());
      }
      let first_arg = args.remove(0);
      let is_assign = ctx.get_assign();
      let location = first_arg.location;
      return match first_arg.inner_value.lock().deref(){
        Value::String(file_path) => {
          // get info from context
          let rof_options = ctx.get_rof_options().clone();
          let parent_tmpl_file = ctx.get_template_path().clone();
          let template_names = ctx.get_template_names();
          // paths
          let cur_tmpl_file = if template_names.lock().contains(file_path){
            PathBuf::from(file_path)
          } else {
            get_absolute_path(file_path, parent_tmpl_file.parent().unwrap())
          };
          // check include chains
          set_include_chain(&parent_tmpl_file, &cur_tmpl_file, &location)?;
          // parse the include template file
          let (cur_template, code) = Rof::parse_template(&cur_tmpl_file, None, &rof_options).map_err(|mut e: Error| -> Error {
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
          cur_context.set_template_path(cur_tmpl_file);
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
    Arc::new(RwLock::new(fns))
  };
}
