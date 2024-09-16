use std::{
  cell::RefCell,
  collections::HashMap,
  convert::TryFrom,
  fs::File,
  io::{Read, Write},
  ops::Deref,
  path::PathBuf,
  rc::Rc,
};

use context::RofContext;
use error::TemplateError;
use func::{
  array::ARRAY_PROTO_FUNCS, date::DATE_PROTO_FUNCS, global::ROF_GLOBAL_FUNCS,
  string::STRING_PROTO_FUNCS, FuncType,
};
use glob::{glob, Pattern};
use notify::{EventKind, RecursiveMode, Watcher};
use tmpl::Template;
use types::{Byte, GenResult};
use utils::{get_absolute_path, get_work_dir};
use value::FuncHandle;

pub type RefTemplate = Rc<Template<'static>>;
thread_local! {
  pub static CACHED_TEMPLATES:  RefCell<HashMap<PathBuf, RefTemplate>> = RefCell::new(HashMap::new());
}

pub mod constants;
#[macro_use]
pub mod context;
pub mod error;
pub mod expr;
pub mod func;
pub mod tmpl;
pub mod types;
pub mod utils;
pub mod value;

pub(crate) fn get_cached_template(tmpl_path: &PathBuf) -> Option<RefTemplate> {
  CACHED_TEMPLATES.with_borrow(|tmpls| tmpls.get(tmpl_path).cloned())
}

pub(crate) fn has_cached_template(tmpl_path: &PathBuf) -> bool {
  CACHED_TEMPLATES.with_borrow_mut(|tmpls| tmpls.contains_key(tmpl_path))
}

pub(crate) fn set_cached_template(tmpl_path: PathBuf, template: RefTemplate) {
  CACHED_TEMPLATES.with_borrow_mut(|tmpls| tmpls.insert(tmpl_path, template));
}

pub(crate) fn remove_cached_template(tmpl_path: &PathBuf) -> bool {
  CACHED_TEMPLATES.with_borrow_mut(|tmpls| tmpls.remove(tmpl_path).is_some())
}

#[derive(Debug, Default)]
pub struct WatchOptions<'a, S: Deref<Target = &'a str>> {
  pub precompile: bool,
  pub exclude: Vec<S>,
  pub include: Vec<S>,
}

#[derive(Default)]
pub struct Rof {
  pub options: RofOptions,
}

#[derive(Debug, Clone)]
pub struct RofOptions {
  pub template_dir: PathBuf,
  pub left_delimiter: String,
  pub right_delimiter: String,
}

impl Default for RofOptions {
  fn default() -> Self {
    RofOptions {
      template_dir: get_work_dir(),
      left_delimiter: String::from("{%"),
      right_delimiter: String::from("%}"),
    }
  }
}

impl Rof {
  /// Create a new Rof Template Engine
  pub fn new(mut options: RofOptions) -> Self {
    if !options.template_dir.is_absolute() {
      options.template_dir = get_absolute_path(options.template_dir, &get_work_dir());
    }
    Rof { options }
  }
  /// render
  pub fn render<T: Into<PathBuf>, W: Write>(
    &self,
    tmpl_file: T,
    mut ctx: RofContext,
    buffer: &mut W,
  ) -> GenResult<()> {
    let tmpl_file: PathBuf = get_absolute_path(tmpl_file, &self.options.template_dir);
    let (template, code) = Rof::parse_template(&tmpl_file, &self.options)?;
    ctx.set_rof_options(self.options.clone());
    ctx.set_template_path(tmpl_file);
    template.render(&mut ctx, buffer, &code)
  }
  /// register function
  pub fn reg_fn(fn_type: FuncType, name: &'static str, func: FuncHandle) {
    match fn_type {
      FuncType::Global => ROF_GLOBAL_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
      FuncType::ArrayProto => ARRAY_PROTO_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
      FuncType::StringProto => STRING_PROTO_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
      FuncType::DateProto => DATE_PROTO_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
    };
  }
  /// render code
  pub fn render_code<C: AsRef<[Byte]> + ?Sized, W: Write>(
    &self,
    code: &C,
    mut ctx: RofContext,
    buffer: &mut W,
  ) -> GenResult<()> {
    let template = Rof::parse_code(code, &self.options)?;
    template.render(&mut ctx, buffer, code)
  }

  pub fn watch<'a, S: Deref<Target = &'a str>>(
    &self,
    options: &WatchOptions<'a, S>,
  ) -> GenResult<()> {
    // root directory
    let root_dir = &self.options.template_dir;
    // precompile
    let precompile = options.precompile;
    // set paths need to watch
    let include_paths = if !options.include.is_empty() {
      let mut glob_path_list = Vec::with_capacity(options.include.len());
      for pat in &options.include {
        let cur_pattern = root_dir.join(pat.deref());
        let glob_path = glob(&cur_pattern.display().to_string())?;
        glob_path_list.push(glob_path);
      }
      glob_path_list
    } else {
      let glob_root_path = root_dir.join("**/*.*");
      vec![glob(&glob_root_path.display().to_string())?]
    };
    // create a watcher
    let rof_options = self.options.clone();
    let mut watcher =
      notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| match res {
        Ok(event) => {
          // compile template when files change
          match event.kind {
            EventKind::Modify(_) => {
              for cur_path in &event.paths {
                if has_cached_template(cur_path) {
                  // remove template cache
                  remove_cached_template(cur_path);
                  // compile again
                  if let Err(e) = Rof::parse_template(cur_path, &rof_options) {
                    println!("parse template file '{:?}' error:{}", cur_path, e);
                  }
                }
              }
            }
            EventKind::Remove(_) => {
              for cur_path in &event.paths {
                remove_cached_template(cur_path);
              }
            }
            _ => {
              // ignore other kinds of file changes
            }
          }
        }
        Err(e) => {}
      })?;
    // check if has exclude files
    if !options.exclude.is_empty() {
      // create exclude patterns
      let mut exclude = Vec::with_capacity(options.exclude.len());
      for pat in &options.exclude {
        let pat = Pattern::new(pat.as_ref())?;
        exclude.push(pat);
      }
      // add watch files, exclude files match the patter in exclude option
      for cur_path in include_paths {
        for cur_file in cur_path.into_iter() {
          let cur_file = cur_file?;
          let cur_file_relative_path = cur_file.strip_prefix(root_dir)?;
          let should_exclude = exclude
            .iter()
            .any(|pat| pat.matches(&cur_file_relative_path.display().to_string()));
          if !should_exclude {
            watcher.watch(&cur_file, RecursiveMode::NonRecursive)?;
            // pre compile files
            if precompile {
              // compile the template file
              Rof::parse_template(&cur_file, &self.options)?;
            }
          }
        }
      }
    } else {
      // watch all file match the include glob
      for cur_path in include_paths {
        for cur_file in cur_path.into_iter() {
          let cur_file = cur_file?;
          watcher.watch(&cur_file, RecursiveMode::NonRecursive)?;
          // pre compile
          if precompile {
            // compile the template file
            Rof::parse_template(&cur_file, &self.options)?;
          }
        }
      }
    }
    Ok(())
  }

  // parse template
  pub(crate) fn parse_template(
    abs_tmpl_file: &PathBuf,
    options: &RofOptions,
  ) -> GenResult<(RefTemplate, Vec<Byte>)> {
    // read the template file
    // cache the template
    let mut code = vec![];
    let mut file = File::open(abs_tmpl_file)?;
    file.read_to_end(&mut code)?;
    if let Some(template) = get_cached_template(abs_tmpl_file) {
      // template from cache
      Ok((template, code))
    } else {
      // generate the template
      let template = Rof::parse_code(&code, options)?;
      let template = Rc::new(template.into_owned());
      let result = template.clone();
      set_cached_template(abs_tmpl_file.clone(), template);
      Ok((result, code))
    }
  }
  // parse code
  pub(crate) fn parse_code<'s, C: AsRef<[Byte]> + ?Sized>(
    code: &'s C,
    options: &RofOptions,
  ) -> GenResult<Template<'s>> {
    Template::try_from((code.as_ref(), options, false)).map_err(|e| {
      if let Some(cur_e) = e.downcast_ref::<TemplateError>() {
        cur_e.dump(code.as_ref());
      }
      e
    })
  }
}
