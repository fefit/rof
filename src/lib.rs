use std::{
  borrow::Borrow,
  cell::RefCell,
  collections::HashMap,
  env::current_dir,
  fs::File,
  io::Read,
  path::{Path, PathBuf},
  rc::Rc,
  sync::{Arc, Mutex},
};

use context::Context;
use lazy_static::lazy_static;
use path_absolutize::Absolutize;
use tmpl::Template;
use types::{Byte, ByteList, GenResult};

pub type RefTemplate = Rc<Template<'static>>;
thread_local! {
  pub static CACHED_TEMPLATES:  RefCell<HashMap<PathBuf, RefTemplate>> = RefCell::new(HashMap::new());
}

pub mod constants;
pub mod context;
pub mod error;
pub mod expr;
pub mod func;
pub mod tmpl;
pub mod types;
pub mod utils;
pub mod value;

pub(crate) fn get_cached_template(pathbuf: &PathBuf) -> Option<RefTemplate> {
  CACHED_TEMPLATES.with_borrow(|tmpls| tmpls.get(pathbuf).cloned())
}

pub(crate) fn set_cached_template(pathbuf: PathBuf, template: RefTemplate) {
  CACHED_TEMPLATES.with_borrow_mut(|tmpls| tmpls.insert(pathbuf, template));
}

#[derive(Default)]
pub struct Rof {
  pub options: RofOptions,
}

#[derive(Debug, Default, Clone)]
pub struct RofOptions<T: Into<PathBuf> = PathBuf> {
  pub template_dir: Option<T>,
  pub left_delimiter: Option<String>,
  pub right_delimiter: Option<String>,
}

impl Rof {
  /// Create a new Rof Template Engine
  pub fn new(mut options: RofOptions) -> Self {
    let get_template_dir_error =
      "Rof get current work directory failed, you should set an absolute root directory for it.";
    if let Some(template_dir) = &options.template_dir {
      if !template_dir.is_absolute() {
        options.template_dir = Some(
          template_dir
            .absolutize()
            .expect(get_template_dir_error)
            .to_path_buf(),
        );
      }
    } else {
      options.template_dir = Some(
        Path::new(".")
          .absolutize()
          .expect(get_template_dir_error)
          .to_path_buf(),
      );
    }
    if options.left_delimiter.is_some() && options.right_delimiter.is_some() {
      // user defined delimiter
    } else {
      options.left_delimiter = Some(String::from("{%"));
      options.right_delimiter = Some(String::from("%}"));
    }
    Rof { options }
  }
  /// render
  pub fn render<T: Into<PathBuf>>(&self, tmpl_file: T, mut ctx: Context) -> GenResult<Vec<Byte>> {
    let template = Rof::parse_template(tmpl_file, &self.options)?;
    let rof_options = RofOptions {
      template_dir: Some(template.path.join("..").absolutize().unwrap().to_path_buf()),
      ..self.options.clone()
    };
    ctx.set_rof_options(rof_options);
    template.render(&mut ctx)
  }

  // parse template
  pub(crate) fn parse_template<T: Into<PathBuf>>(
    tmpl_file: T,
    options: &RofOptions,
  ) -> GenResult<RefTemplate> {
    let mut tmpl_file: PathBuf = tmpl_file.into();
    if !tmpl_file.is_absolute() {
      tmpl_file = options
        .template_dir
        .as_ref()
        .unwrap()
        .join(tmpl_file)
        .absolutize()
        .expect("")
        .to_path_buf();
    }
    if let Some(template) = get_cached_template(&tmpl_file) {
      // template from cache
      Ok(template)
    } else {
      // read the template file
      // cache the template
      let mut file = File::open(&tmpl_file)?;
      let mut code = vec![];
      file.read_to_end(&mut code)?;
      let mut options = options.clone();
      options.template_dir = Some(tmpl_file.clone());
      let template = Rof::parse_code(&code, options)?;
      let template = Rc::new(template.into_owned());
      let result = template.clone();
      set_cached_template(tmpl_file, template);
      Ok(result)
    }
  }
  // parse code
  pub(crate) fn parse_code<C: AsRef<[Byte]> + ?Sized>(
    code: &C,
    options: RofOptions,
  ) -> GenResult<Template<'_>> {
    Template::try_from((code.as_ref(), options))
  }
}
