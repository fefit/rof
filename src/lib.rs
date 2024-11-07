use std::{
  borrow::Cow,
  cell::RefCell,
  collections::HashMap,
  convert::TryFrom,
  fs::File,
  io::{Read, Write},
  path::{Path, PathBuf},
  rc::Rc,
  sync::{Arc, Mutex},
};

use chrono::Local;
use context::RofContext;
use error::{RuntimeError, TemplateError};
#[cfg(feature = "dev")]
use glob::Pattern;
use lazy_static::lazy_static;
#[cfg(feature = "dev")]
use notify::{
  event::{DataChange, ModifyKind, RemoveKind, RenameMode},
  EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};
#[cfg(feature = "dev")]
use std::{sync::mpsc, thread};
use tmpl::Template;
use types::{Byte, GenResult, LocalDateTime, SyncMut, SyncNamedTmpl};
use utils::{get_absolute_path, get_work_dir};

pub type RefTemplate = Rc<Template<'static>>;
pub type RefCode = Rc<Vec<Byte>>;

#[cfg(feature = "dev")]
lazy_static! {
  pub static ref TMPL_NOTIFY_DATA: SyncMut<HashMap<PathBuf, (bool, LocalDateTime)>> =
    Arc::new(Mutex::new(HashMap::new()));
}

thread_local! {
  pub static CACHED_TEMPLATES:  RefCell<HashMap<TmplKey<'static>, (RefTemplate, RefCode, LocalDateTime)>> = RefCell::new(HashMap::new());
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

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub enum TmplKey<'a> {
  Path(Cow<'a, PathBuf>),
  Ident(Cow<'a, str>),
}

impl<'a> TmplKey<'a> {
  pub(crate) fn into_owned(self) -> TmplKey<'static> {
    match self {
      TmplKey::Path(file_path) => TmplKey::Path(Cow::Owned(file_path.into_owned())),
      TmplKey::Ident(name) => TmplKey::Ident(Cow::Owned(name.into_owned())),
    }
  }
}

impl<'a> ToString for TmplKey<'a> {
  fn to_string(&self) -> String {
    match self {
      TmplKey::Ident(name) => format!("[code template]{}", name),
      TmplKey::Path(file_path) => format!("[file template]{}", file_path.display()),
    }
  }
}

impl<'a> From<&'a PathBuf> for TmplKey<'a> {
  fn from(file_path: &'a PathBuf) -> Self {
    TmplKey::Path(Cow::Borrowed(file_path))
  }
}

impl<'a> From<PathBuf> for TmplKey<'a> {
  fn from(file_path: PathBuf) -> Self {
    TmplKey::Path(Cow::Owned(file_path))
  }
}

impl<'a> From<&'a str> for TmplKey<'a> {
  fn from(name: &'a str) -> Self {
    TmplKey::Ident(Cow::Borrowed(name))
  }
}

impl<'a> From<String> for TmplKey<'a> {
  fn from(name: String) -> Self {
    TmplKey::Ident(Cow::Owned(name))
  }
}

pub(crate) fn get_cached_template(
  tmpl_key: &TmplKey<'_>,
) -> Option<(RefTemplate, RefCode, LocalDateTime)> {
  // remove cached templates
  #[cfg(feature = "dev")]
  CACHED_TEMPLATES.with_borrow_mut(|tmpls| {
    let notify_data = TMPL_NOTIFY_DATA.lock().unwrap();
    let mut removed_tmpls = vec![];
    for (tmpl_key, (_, _, cached_time)) in tmpls.iter() {
      if let TmplKey::Path(file_path) = tmpl_key {
        for (changed_file_path, (maybe_folder, changed_time)) in notify_data.iter() {
          let is_match = if *maybe_folder {
            file_path.starts_with(changed_file_path)
          } else {
            file_path.as_path() == changed_file_path.as_path()
          };
          if is_match && cached_time.timestamp() <= changed_time.timestamp() {
            removed_tmpls.push(tmpl_key.clone());
          }
        }
      }
    }
    tmpls.retain(|tmpl_key, _| !removed_tmpls.contains(&tmpl_key));
  });
  CACHED_TEMPLATES.with_borrow(|tmpls| tmpls.get(tmpl_key).cloned())
}

pub(crate) fn set_cached_template<'a, T: Into<TmplKey<'a>>>(
  tmpl_key: T,
  tmpl_data: (RefTemplate, RefCode),
) {
  let tmpl_key: TmplKey = tmpl_key.into();
  let tmpl_key = tmpl_key.into_owned();
  CACHED_TEMPLATES
    .with_borrow_mut(|tmpls| tmpls.insert(tmpl_key, (tmpl_data.0, tmpl_data.1, Local::now())));
}

#[cfg(feature = "dev")]
#[derive(Debug, Default)]
pub struct WatchOptions {
  pub(crate) excludes: Vec<String>,
}

#[cfg(feature = "dev")]
impl WatchOptions {
  /// create a watch options builder
  pub fn builder() -> WatchOptionsBuilder {
    WatchOptionsBuilder::default()
  }
}

#[cfg(feature = "dev")]
#[derive(Default)]
pub struct WatchOptionsBuilder {
  watch_options: WatchOptions,
}

#[cfg(feature = "dev")]
impl WatchOptionsBuilder {
  /// exclude certain files that you do not want to be watched by using glob syntax.
  pub fn add_exclude<S: ToString>(self, exclude: S) -> Self {
    let mut watch_options = self.watch_options;
    watch_options.excludes.push(exclude.to_string());
    Self { watch_options }
  }
  /// return the configed watch options
  pub fn build(self) -> WatchOptions {
    self.watch_options
  }
}

#[derive(Default, Clone)]
pub struct Rof {
  pub options: Arc<RofOptions>,
  pub(crate) named_tmpl: SyncNamedTmpl,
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
    Rof {
      options: Arc::new(options),
      named_tmpl: Arc::new(Mutex::new(HashMap::new())),
    }
  }
  /// register a code template
  pub fn add_template<C: AsRef<[Byte]> + ?Sized>(
    &mut self,
    tmpl_name: &str,
    code: &C,
  ) -> GenResult<&mut Self> {
    self
      .named_tmpl
      .lock()
      .unwrap()
      .insert(tmpl_name.to_string(), code.as_ref().to_vec());
    Rof::parse_template(TmplKey::from(tmpl_name), Some(code.as_ref()), &self.options)?;
    Ok(self)
  }

  /// render a template file
  pub fn render<'a, T: Into<TmplKey<'a>>, W: Write>(
    &self,
    tmpl_key: T,
    mut ctx: RofContext,
    buffer: &mut W,
  ) -> GenResult<()> {
    let tmpl_key = match tmpl_key.into() {
      TmplKey::Path(file_path) => {
        let abs_file_path = if file_path.is_absolute() {
          file_path
        } else {
          let abs_tmpl_file = get_absolute_path(file_path.as_ref(), &self.options.template_dir);
          Cow::Owned(abs_tmpl_file)
        };
        TmplKey::Path(abs_file_path)
      }
      name => name,
    };
    let cur_tmpl_key = tmpl_key.clone().into_owned();
    let (template, code) = Rof::parse_template(tmpl_key, None, &self.options)?;
    ctx.set_rof_options(self.options.clone());
    ctx.set_tmpl_key(cur_tmpl_key);
    ctx.set_named_tmpl(self.named_tmpl.clone());
    template.render(&mut ctx, buffer, code.as_ref())
  }
  // /// register function
  // pub fn reg_fn(fn_type: FuncType, name: &'static str, func: FuncHandle) {
  //   match fn_type {
  //     FuncType::Global => ROF_GLOBAL_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
  //     FuncType::ArrayProto => ARRAY_PROTO_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
  //     FuncType::StringProto => STRING_PROTO_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
  //     FuncType::DateProto => DATE_PROTO_FUNCS.with_borrow_mut(|map| map.insert(name, func)),
  //   };
  // }
  /// render code
  pub fn render_code<C: AsRef<[Byte]> + ?Sized, W: Write>(
    &self,
    code: &C,
    mut ctx: RofContext,
    buffer: &mut W,
  ) -> GenResult<()> {
    let template = Rof::parse_code(code, &self.options, None)?;
    template.render(&mut ctx, buffer, code)
  }

  /// watch the template file's changing and compile
  #[cfg(feature = "dev")]
  pub fn watch(&self, options: &WatchOptions) -> GenResult<()> {
    // root directory
    let template_dir = &self.options.template_dir;
    // check if has excludes
    let is_exclude_path: Box<dyn Fn(&Path) -> bool + Send> = if options.excludes.is_empty() {
      Box::new(|_: &Path| -> bool { false })
    } else {
      // create excludes patterns
      let mut excludes = Vec::with_capacity(options.excludes.len());
      let base_dir = template_dir.clone();
      for pat in &options.excludes {
        let pat = Pattern::new(pat.as_ref())?;
        excludes.push(pat);
      }
      Box::new(move |cur_path: &Path| -> bool {
        let cur_file = cur_path.strip_prefix(&base_dir).unwrap();
        excludes
          .iter()
          .any(|pat| pat.matches(&cur_file.display().to_string()))
      })
    };
    // create the watcher
    let (tx, rx) = mpsc::channel();
    let mut watcher = RecommendedWatcher::new(tx, Default::default())?;
    // watch the root dir
    watcher.watch(template_dir, RecursiveMode::Recursive)?;
    // watch the file change
    thread::spawn(move || {
      for res in rx {
        match res {
          Ok(event) => {
            println!("event:{:?}", event);
            // compile template when files change
            match event.kind {
              EventKind::Modify(modify_kind) => {
                match modify_kind {
                  ModifyKind::Data(DataChange::Content) => {
                    // change file data
                    for cur_path in event.paths {
                      if !is_exclude_path(&cur_path) {
                        println!("Recompile the template file:{:?}", &cur_path);
                        TMPL_NOTIFY_DATA
                          .lock()
                          .unwrap()
                          .insert(cur_path, (false, Local::now()));
                      }
                    }
                  }
                  ModifyKind::Name(RenameMode::From) => {
                    // remove the cached template
                    for cur_path in event.paths {
                      TMPL_NOTIFY_DATA
                        .lock()
                        .unwrap()
                        .insert(cur_path, (true, Local::now()));
                    }
                  }
                  _ => {}
                };
              }
              EventKind::Remove(remove_kind) => {
                match remove_kind {
                  RemoveKind::File => {
                    // remove the files
                    for cur_path in event.paths {
                      if !is_exclude_path(&cur_path) {
                        println!("Remove the template file: {:?}", &cur_path);
                        TMPL_NOTIFY_DATA
                          .lock()
                          .unwrap()
                          .insert(cur_path, (false, Local::now()));
                      }
                    }
                  }
                  RemoveKind::Folder => {
                    // remove templates under the folder
                    for cur_path in event.paths {
                      TMPL_NOTIFY_DATA
                        .lock()
                        .unwrap()
                        .insert(cur_path, (true, Local::now()));
                    }
                  }
                  _ => {}
                };
              }
              _ => {
                // ignore other kinds of file changes
              }
            }
          }
          Err(e) => {
            println!("watch error: {}", e);
          }
        }
      }
    });
    Ok(())
  }

  // parse template
  pub(crate) fn parse_template(
    tmpl_key: TmplKey<'_>,
    static_code: Option<&[Byte]>,
    options: &RofOptions,
  ) -> GenResult<(RefTemplate, RefCode)> {
    if let Some(cached_template) = get_cached_template(&tmpl_key) {
      // template from cache
      Ok((cached_template.0, cached_template.1))
    } else {
      // read the template file
      // cache the template
      let (code, opt_file_path) = if let Some(code) = static_code {
        (code.to_vec(), None)
      } else {
        match &tmpl_key {
          TmplKey::Ident(_) => {
            unreachable!("when template is a code template, must supply the code")
          }
          TmplKey::Path(abs_tmpl_file) => {
            let abs_tmpl_file = abs_tmpl_file.to_path_buf();
            let mut code = vec![];
            let mut file = File::open(&abs_tmpl_file).map_err(|e| {
              RuntimeError::OpenTemplateFail(
                (0, 0),
                format!("can't open template file {:?}:{}", &abs_tmpl_file, e),
              )
            })?;
            file.read_to_end(&mut code).map(|e| {
              RuntimeError::OpenTemplateFail(
                (0, 0),
                format!("read template file {:?} content fail:{}", &abs_tmpl_file, e),
              )
            })?;
            (code, Some(abs_tmpl_file))
          }
        }
      };
      // generate the template
      let template = Rof::parse_code(&code, options, opt_file_path.as_ref())?;
      let template = Rc::new(template.into_owned());
      let result = template.clone();
      let code = Rc::new(code);
      set_cached_template(tmpl_key, (template, code.clone()));
      Ok((result, code))
    }
  }
  // parse code
  pub(crate) fn parse_code<'s, C: AsRef<[Byte]> + ?Sized>(
    code: &'s C,
    options: &RofOptions,
    opt_file_path: Option<&PathBuf>,
  ) -> GenResult<Template<'s>> {
    Template::try_from((code.as_ref(), options, false, opt_file_path)).inspect_err(|e| {
      if let Some(cur_e) = e.downcast_ref::<TemplateError>() {
        cur_e.report(code.as_ref(), opt_file_path);
      }
    })
  }
}
