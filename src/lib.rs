use std::{
  borrow::Borrow,
  cell::RefCell,
  collections::HashMap,
  fs::File,
  io::Read,
  path::PathBuf,
  rc::Rc,
  sync::{Arc, Mutex},
};

use lazy_static::lazy_static;
use tmpl::Template;
use types::{Byte, ByteList, GenResult};

pub type RefTemplate = Rc<Template<'static>>;
thread_local! {
  pub static CACHED_TEMPLATES:  RefCell<HashMap<PathBuf, RefTemplate>> = RefCell::new(HashMap::new());
}

lazy_static! {
  pub static ref ROF_CONFIG: Mutex<Config> = Mutex::new(Config {
    left_delimiter: Some(String::from("{%")),
    right_delimiter: Some(String::from("%}"))
  });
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
  pub base_dir: Option<PathBuf>,
}

#[derive(Default)]
pub struct Config {
  pub left_delimiter: Option<String>,
  pub right_delimiter: Option<String>,
}

impl Rof {
  /// Create a new Rof Template Engine
  pub fn new() -> Self {
    Rof { base_dir: None }
  }
  // parse template
  pub fn parse_template<T: Into<PathBuf>>(tmpl_path: T) -> GenResult<RefTemplate> {
    let tmpl_path: PathBuf = tmpl_path.into();
    if let Some(template) = get_cached_template(&tmpl_path) {
      // template from cache
      Ok(template)
    } else {
      // read the template file
      // cache the template
      let mut file = File::open(&tmpl_path)?;
      let mut code = vec![];
      file.read_to_end(&mut code)?;
      let template = Rof::parse_code(&code)?;
      let template = Rc::new(template.into_owned());
      let result = template.clone();
      set_cached_template(tmpl_path, template);
      Ok(result)
    }
  }
  // parse code
  pub fn parse_code<C: AsRef<[Byte]> + ?Sized>(code: &C) -> GenResult<Template<'_>> {
    Template::try_from(code.as_ref())
  }
}
