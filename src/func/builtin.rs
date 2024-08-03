use crate::{
  context::Context,
  expr::typed::KeywordType,
  value::{FuncHandle, RofValue, Value},
  Rof,
};
use path_absolutize::Absolutize;
use std::{collections::HashMap, ops::Deref, rc::Rc};

thread_local! {
  pub static ROF_BUILTIN_FUNCS: HashMap<&'static str, FuncHandle> = {
    let mut fns: HashMap<&'static str, FuncHandle> = HashMap::new();
    let ifelse_fn = Rc::new(|_: &Option<RofValue>, args: Vec<RofValue>, _: &mut Context|{
      if let Some(last_arg) = args.last(){
        return RofValue::from(last_arg.is_true());
      }
      RofValue::from(false)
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
      Rc::new(|_: &Option<RofValue>, _: Vec<RofValue>, _|{
        RofValue::from(true)
      }),
    );
    // for
    fns.insert("for", Rc::new(|_: &Option<RofValue>, mut args: Vec<RofValue>, _|{
      args.remove(0)
    }));
    // include
    fns.insert("include", Rc::new(|_: &Option<RofValue>, mut args: Vec<RofValue>, ctx: &mut Context|{
      match args.remove(0).borrow().deref(){
        Value::String(file_path) => {
          let rof_options = ctx.get_rof_options();
          let inc_tmpl_file = rof_options.template_dir.as_ref().unwrap().join(file_path).absolutize().expect("can't get include file path").to_path_buf();
          let cur_template = Rof::parse_template(inc_tmpl_file, rof_options).unwrap();
          let mut cur_context = Context::new();
          if !args.is_empty(){
            cur_context.set_data(args.remove(0));
          }
          let data = cur_template.render(&mut cur_context).unwrap();
          ctx.set_include_data(data);
          RofValue::from(Value::Keyword(KeywordType::Include))
        },
        _ => panic!("unexpected include file path")
      }
    }));

    fns
  };
}
