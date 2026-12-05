//! JavaScript-like template engine for Rust.
//!
//! Configure a [`Rof`] with `&mut self`, then share [`std::sync::Arc<Rof>`] across
//! threads. Each render owns its [`RofContext`] / [`RofValue`] tree (`!Send`).
//!
//! Guides: [English](https://github.com/fefit/rof/blob/main/docs/en/README.md)
//! ([examples](https://github.com/fefit/rof/blob/main/docs/en/examples.md),
//! [custom functions](https://github.com/fefit/rof/blob/main/docs/en/custom.md))
//! · [中文](https://github.com/fefit/rof/blob/main/docs/zh/README.md)
//!
//! # Quick start
//!
//! ```
//! use rof::{rof_ctx, Rof};
//!
//! let mut rof = Rof::html();
//! rof.add_template("hello", "Hello {%$.name%}")?;
//! let mut buf = Vec::new();
//! rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
//! assert_eq!(std::str::from_utf8(&buf)?, "Hello Ada");
//! # Ok::<(), anyhow::Error>(())
//! ```
//!
//! [`rof_ctx!`] builds `$`. [`Rof::render_code`] skips naming a template:
//!
//! ```
//! use rof::{rof_ctx, Rof};
//!
//! let rof = Rof::new(Default::default());
//! let mut buf = Vec::new();
//! rof.render_code(
//!   "{%$.items.filter(x => x.ok).map(x => x.name).join(', ')%}",
//!   rof_ctx!({ items: [{ name: "pen", ok: true }, { name: "skip", ok: false }] }),
//!   &mut buf,
//! )?;
//! assert_eq!(std::str::from_utf8(&buf)?, "pen");
//! # Ok::<(), anyhow::Error>(())
//! ```
//!
//! # Custom functions and type methods
//!
//! [`Rof::register_fn`] adds a global. [`Rof::register_method`] adds a method on
//! [`func::FuncType::StringProto`], [`func::FuncType::ArrayProto`],
//! [`func::FuncType::ObjectProto`], or [`func::FuncType::DateProto`]. Same name
//! shadows the builtin. Registrations stay on this engine (copy-on-write after
//! [`Clone`]).
//!
//! ```
//! use rof::{func::FuncType, rof_ctx, value::RofValue, Rof};
//!
//! let mut rof = Rof::new(Default::default());
//! rof
//!   .register_fn("upper", |args, _| {
//!     Ok(RofValue::from(
//!       args.first().map(|v| v.to_string().to_uppercase()).unwrap_or_default(),
//!     ))
//!   })
//!   .register_method(FuncType::StringProto, "shout", |this, _, _| {
//!     Ok(RofValue::from(format!("{}!", this.as_str().unwrap_or_default())))
//!   });
//! let mut buf = Vec::new();
//! rof.render_code(r#"{%upper("ada")%} {%"ok".shout()%}"#, rof_ctx!(), &mut buf)?;
//! assert_eq!(std::str::from_utf8(&buf)?, "ADA ok!");
//! # Ok::<(), anyhow::Error>(())
//! ```
//!
//! # Proc macros and `RofType`
//!
//! [`function`] / [`method`] are collected by [`Rof::new`] / [`Rof::html`].
//! [`RofType`] maps a named-field struct to a template object so it can be a
//! function argument or return value.
//!
//! ```
//! use rof::value::RofValue;
//!
//! #[rof::function]
//! fn concat_all(args: &[RofValue]) -> String {
//!   args.iter().map(|v| v.to_string()).collect()
//! }
//!
//! #[rof::method(array, name = "sum")]
//! fn sum(this: Vec<i64>) -> i64 {
//!   this.iter().sum()
//! }
//!
//! #[derive(rof::RofType)]
//! struct Point {
//!   x: i64,
//!   y: i64,
//! }
//!
//! #[rof::function]
//! fn hypot(p: Point) -> i64 {
//!   p.x * p.x + p.y * p.y
//! }
//!
//! fn main() -> anyhow::Result<()> {
//!   let rof = rof::Rof::new(Default::default());
//!   let mut buf = Vec::new();
//!   rof.render_code(
//!     r#"{%concat_all(1, "x")%} {%[2, 3].sum()%} {%hypot({ x: 3, y: 4 })%}"#,
//!     rof::rof_ctx!(),
//!     &mut buf,
//!   )?;
//!   assert_eq!(std::str::from_utf8(&buf)?, "1x 5 25");
//!   Ok(())
//! }
//! ```

use std::{
  collections::HashMap,
  fmt::{Debug, Display},
  fs::{self, File},
  io::{Read, Write},
  path::{Path, PathBuf},
  sync::{Arc, OnceLock},
};

use error::{RuntimeError, TemplateError};
use func::{
  registry::{wrap_global, wrap_method, FuncRegistry},
  FuncType,
};
#[cfg(feature = "dev")]
use glob::Pattern;
#[cfg(feature = "dev")]
use notify::{
  event::RemoveKind, EventKind, RecursiveMode, Watcher,
};
#[cfg(feature = "dev")]
use std::{sync::mpsc, thread};
use tmpl::{store::TemplateStore, Template};
use types::{Byte, GenResult};
use utils::{get_absolute_path, get_work_dir};

pub use context::RofContext;
pub use value::{RofStr, RofValue};

pub type RefTemplate = Arc<Template>;

#[cfg(feature = "dev")]
struct WatchRuntime;

pub mod constants;
#[macro_use]
pub mod context;
pub mod convert;
pub mod escape;
pub mod error;
pub mod expr;
pub mod func;
pub mod tmpl;
pub mod types;
pub mod utils;
pub mod value;

#[doc(hidden)]
pub use inventory as __inventory;
pub use convert::{FromRofArg, IntoRofRet};
pub use escape::{AutoEscape, TemplateOptions};
pub use func::registry::RegisteredFn;
#[doc(inline)]
pub use rof_macros::{function, method, RofType};

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub enum TmplKey {
  Path(Arc<PathBuf>),
  Ident(RofStr),
}

impl Display for TmplKey {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      TmplKey::Ident(name) => write!(f, "[code template]{}", name),
      TmplKey::Path(file_path) => write!(f, "[file template]{}", file_path.display()),
    }
  }
}

impl From<&PathBuf> for TmplKey {
  fn from(file_path: &PathBuf) -> Self {
    TmplKey::Path(Arc::new(file_path.clone()))
  }
}

impl From<PathBuf> for TmplKey {
  fn from(file_path: PathBuf) -> Self {
    TmplKey::Path(Arc::new(file_path))
  }
}

impl From<&Path> for TmplKey {
  fn from(file_path: &Path) -> Self {
    TmplKey::Path(Arc::new(file_path.to_path_buf()))
  }
}

impl From<&str> for TmplKey {
  fn from(name: &str) -> Self {
    TmplKey::Ident(RofStr::from(name))
  }
}

impl From<String> for TmplKey {
  fn from(name: String) -> Self {
    TmplKey::Ident(RofStr::from(name))
  }
}

impl From<RofStr> for TmplKey {
  fn from(name: RofStr) -> Self {
    TmplKey::Ident(name)
  }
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

#[cfg(feature = "dev")]
fn watch_path_is_excluded(path: &Path, base: &Path, excludes: &[Pattern]) -> bool {
  let cur_file = match path.strip_prefix(base) {
    Ok(path) => path,
    Err(_) => return false,
  };
  excludes
    .iter()
    .any(|pat| pat.matches(&cur_file.display().to_string()))
}

#[cfg(feature = "dev")]
fn watch_kind_invalidates(kind: EventKind) -> bool {
  matches!(
    kind,
    EventKind::Modify(_) | EventKind::Remove(_) | EventKind::Create(_)
  )
}

#[cfg(feature = "dev")]
fn apply_watch_event(
  store: &TemplateStore,
  res: Result<notify::Event, notify::Error>,
  is_exclude_path: &(dyn Fn(&Path) -> bool + Send + Sync),
) {
  if let Ok(event) = res {
    if !watch_kind_invalidates(event.kind) {
      return;
    }
    let kind_is_dir = matches!(event.kind, EventKind::Remove(RemoveKind::Folder));
    for path in event.paths {
      if is_exclude_path(path.as_path()) {
        continue;
      }
      let is_dir = kind_is_dir || path.is_dir();
      store.invalidate_path(path, is_dir);
    }
  }
}

/// Compiled template engine.
///
/// Configure with `&mut self` (`add_template`, `register_*`, `watch`), then share
/// [`std::sync::Arc<Rof>`]. Do not share [`RofContext`] / [`RofValue`] (`!Send`).
///
/// ```
/// use rof::{rof_ctx, Rof};
///
/// let mut rof = Rof::html();
/// rof.add_template("hi", "Hi {%$.name%}")?;
/// let mut buf = Vec::new();
/// rof.render("hi", rof_ctx!({ name: "Ada" }), &mut buf)?;
/// assert_eq!(&buf, b"Hi Ada");
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Clone)]
pub struct Rof {
  pub options: Arc<RofOptions>,
  pub(crate) templates: Arc<HashMap<RofStr, Arc<Template>>>,
  pub(crate) template_opts: Arc<HashMap<TmplKey, TemplateOptions>>,
  pub(crate) store: Arc<TemplateStore>,
  pub(crate) funcs: FuncRegistry,
  pub(crate) delim_ld: RofStr,
  pub(crate) delim_rd: RofStr,
  #[cfg(feature = "dev")]
  pub(crate) watch: Option<Arc<WatchRuntime>>,
}

impl Default for Rof {
  fn default() -> Self {
    Self::new(RofOptions::default())
  }
}

impl Debug for Rof {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Rof").finish_non_exhaustive()
  }
}

#[derive(Debug, Clone)]
pub struct RofOptions {
  pub template_dir: PathBuf,
  pub left_delimiter: String,
  pub right_delimiter: String,
  /// Default output escaping for templates that do not set their own mode.
  /// Off by default so non-HTML templates stay unchanged.
  /// HTML apps should use [`Rof::html`] or [`RofOptions::html`].
  pub auto_escape: AutoEscape,
  /// Compile every file under `template_dir` at engine construction.
  /// Off by default because the default directory is the process working dir.
  pub preload: bool,
  /// Allow `{%include(expr)%}` where the name is not a string literal.
  ///
  /// Off by default. Literal `{%include("card")%}` and captured
  /// `{%html = include("card")%}` always work. File includes are still
  /// confined to [`RofOptions::template_dir`].
  pub allow_dynamic_include: bool,
  /// Print codespan diagnostics to stderr on compile/render failure.
  /// Off by default so web servers do not get ANSI dumps in their logs.
  pub report_errors: bool,
}

impl Default for RofOptions {
  fn default() -> Self {
    RofOptions {
      template_dir: get_work_dir(),
      left_delimiter: String::from("{%"),
      right_delimiter: String::from("%}"),
      auto_escape: AutoEscape::None,
      preload: false,
      allow_dynamic_include: false,
      report_errors: false,
    }
  }
}

impl RofOptions {
  /// Defaults with [`AutoEscape::Html`]. Other fields match [`Default`].
  pub fn html() -> Self {
    Self {
      auto_escape: AutoEscape::Html,
      ..Default::default()
    }
  }
}

impl Rof {
  /// Create an engine. Default [`RofOptions::auto_escape`] is [`AutoEscape::None`].
  ///
  /// HTML apps should use [`Rof::html`] instead. `#[rof::function]` / `#[rof::method]`
  /// in this binary are collected here.
  pub fn new(mut options: RofOptions) -> Self {
    if !options.template_dir.is_absolute() {
      options.template_dir = get_absolute_path(options.template_dir, &get_work_dir());
    }
    let mut rof = Self::empty();
    rof.templates = Arc::new(HashMap::new());
    rof.template_opts = Arc::new(HashMap::new());
    rof.store = Arc::new(TemplateStore::default());
    rof.delim_ld = RofStr::from(options.left_delimiter.as_str());
    rof.delim_rd = RofStr::from(options.right_delimiter.as_str());
    rof.funcs = FuncRegistry::with_inventory();
    let preload = options.preload;
    rof.options = Arc::new(options);
    if preload {
      let _ = rof.preload();
    }
    rof
  }
  /// HTML-oriented engine: [`AutoEscape::Html`] with otherwise default options.
  ///
  /// [`Rof::new`] still defaults to [`AutoEscape::None`]. Static text is never
  /// escaped; `{%safe(html)%}` marks trusted markup.
  ///
  /// ```
  /// use rof::{rof_ctx, Rof};
  ///
  /// let mut rof = Rof::html();
  /// rof.add_template("t", "{%$.x%}|{%safe($.x)%}")?;
  /// let mut buf = Vec::new();
  /// rof.render("t", rof_ctx!({ x: "<em>" }), &mut buf)?;
  /// assert_eq!(std::str::from_utf8(&buf)?, "&lt;em&gt;|<em>");
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn html() -> Self {
    Self::new(RofOptions::html())
  }
  pub(crate) fn empty() -> Self {
    static ENGINE: OnceLock<Rof> = OnceLock::new();
    ENGINE
      .get_or_init(|| Rof {
        options: Arc::new(RofOptions {
          template_dir: PathBuf::new(),
          left_delimiter: String::from("{%"),
          right_delimiter: String::from("%}"),
          auto_escape: AutoEscape::None,
          preload: false,
          allow_dynamic_include: false,
          report_errors: false,
        }),
        templates: Arc::new(HashMap::new()),
        template_opts: Arc::new(HashMap::new()),
        store: Arc::new(TemplateStore::default()),
        funcs: FuncRegistry::default(),
        delim_ld: RofStr::from("{%"),
        delim_rd: RofStr::from("%}"),
        #[cfg(feature = "dev")]
        watch: None,
      })
      .clone()
  }
  /// Collect functions registered by `#[rof::function]` / `#[rof::method]`.
  pub fn discover(&mut self) -> &mut Self {
    self.funcs.discover();
    self
  }
  /// Register a global function, e.g. `{%upper("ada")%}`.
  ///
  /// Closures must be `Send + Sync + 'static`. They live in this engine's frozen
  /// table; clone then `register_*` copy-on-writes and leaves the old `Arc<Rof>`
  /// unchanged. Same name shadows a builtin.
  ///
  /// ```
  /// use rof::{rof_ctx, value::RofValue, Rof};
  ///
  /// let mut rof = Rof::new(Default::default());
  /// rof.register_fn("upper", |args, _| {
  ///   Ok(RofValue::from(
  ///     args.first().map(|v| v.to_string().to_uppercase()).unwrap_or_default(),
  ///   ))
  /// });
  /// let mut buf = Vec::new();
  /// rof.render_code(r#"{%upper("ada")%}"#, rof_ctx!(), &mut buf)?;
  /// assert_eq!(&buf, b"ADA");
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn register_fn<N, F>(&mut self, name: N, func: F) -> &mut Self
  where
    N: Into<String>,
    F: Fn(&[RofValue], &mut RofContext) -> GenResult<RofValue> + Send + Sync + 'static,
  {
    self
      .funcs
      .insert(FuncType::Global, name.into(), wrap_global(func));
    self
  }
  /// Register a prototype method, e.g. `{%"abc".reverse()%}`.
  ///
  /// Use [`FuncType::StringProto`], [`FuncType::ArrayProto`],
  /// [`FuncType::ObjectProto`] or [`FuncType::DateProto`]. The first closure
  /// argument is `this`.
  ///
  /// ```
  /// use rof::{func::FuncType, rof_ctx, value::RofValue, Rof};
  ///
  /// let mut rof = Rof::new(Default::default());
  /// rof.register_method(FuncType::StringProto, "reverse", |this, _, _| {
  ///   Ok(RofValue::from(
  ///     this.as_str().map(|s| s.chars().rev().collect::<String>()).unwrap_or_default(),
  ///   ))
  /// });
  /// let mut buf = Vec::new();
  /// rof.render_code(r#"{%"rof".reverse()%}"#, rof_ctx!(), &mut buf)?;
  /// assert_eq!(&buf, b"for");
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn register_method<N, F>(&mut self, ty: FuncType, name: N, func: F) -> &mut Self
  where
    N: Into<String>,
    F: Fn(&RofValue, &[RofValue], &mut RofContext) -> GenResult<RofValue> + Send + Sync + 'static,
  {
    self.funcs.insert(ty, name.into(), wrap_method(func));
    self
  }
  /// Register a named code template using the engine default escape mode.
  ///
  /// ```
  /// use rof::{rof_ctx, Rof};
  ///
  /// let mut rof = Rof::new(Default::default());
  /// rof.add_template("hi", "Hi {%$.name%}")?;
  /// let mut buf = Vec::new();
  /// rof.render("hi", rof_ctx!({ name: "Ada" }), &mut buf)?;
  /// assert_eq!(&buf, b"Hi Ada");
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn add_template<C: AsRef<[Byte]> + ?Sized>(
    &mut self,
    tmpl_name: &str,
    code: &C,
  ) -> GenResult<&mut Self> {
    self.add_template_with(tmpl_name, code, TemplateOptions::default())
  }

  /// Register a named code template with per-template options (e.g. HTML escape).
  ///
  /// See [`AutoEscape`] and [`TemplateOptions`] for a mail-vs-HTML example.
  pub fn add_template_with<C: AsRef<[Byte]> + ?Sized>(
    &mut self,
    tmpl_name: &str,
    code: &C,
    options: TemplateOptions,
  ) -> GenResult<&mut Self> {
    let name = RofStr::from(tmpl_name);
    let key = TmplKey::Ident(name.clone());
    let source: Arc<[u8]> = Arc::from(code.as_ref());
    let auto_escape = self.resolved_escape(Some(&key), Some(&options));
    let template = self.compile_source(source, None, auto_escape)?;
    Arc::make_mut(&mut self.template_opts).insert(key, options);
    Arc::make_mut(&mut self.templates).insert(name, Arc::new(template));
    Ok(self)
  }

  /// Compile a template file into the engine cache using the engine default escape mode.
  pub fn add_file_template<P: AsRef<Path>>(&mut self, path: P) -> GenResult<&mut Self> {
    self.add_file_template_with(path, TemplateOptions::default())
  }

  /// Compile a template file into the engine cache with per-template options.
  pub fn add_file_template_with<P: AsRef<Path>>(
    &mut self,
    path: P,
    options: TemplateOptions,
  ) -> GenResult<&mut Self> {
    let key = self.normalize_key(TmplKey::from(path.as_ref()));
    Arc::make_mut(&mut self.template_opts).insert(key.clone(), options);
    let template = Arc::new(self.compile_template(&key)?);
    self.store.insert_file(key, template);
    Ok(self)
  }

  /// Override compile options for a named or file template.
  ///
  /// File templates already in cache are dropped so the next render recompiles.
  pub fn set_template_options<T: Into<TmplKey>>(
    &mut self,
    key: T,
    options: TemplateOptions,
  ) -> &mut Self {
    let key = self.normalize_key(key.into());
    Arc::make_mut(&mut self.template_opts).insert(key.clone(), options);
    self.store.remove_file(&key);
    self
  }

  /// Drop cached file templates so the next render reads them from disk again.
  pub fn clear_file_cache(&self) {
    self.store.clear_files();
  }

  /// Compile every file under `template_dir` into the file cache.
  ///
  /// Off by default on [`RofOptions::preload`] because the default directory is
  /// the process working dir.
  pub fn preload(&self) -> GenResult<&Self> {
    self.preload_dir(&self.options.template_dir)?;
    Ok(self)
  }

  fn preload_dir(&self, dir: &Path) -> GenResult<()> {
    let entries = match fs::read_dir(dir) {
      Ok(entries) => entries,
      Err(_) => return Ok(()),
    };
    for entry in entries {
      let path = entry?.path();
      if path.is_dir() {
        self.preload_dir(&path)?;
      } else {
        let key = self.normalize_key(TmplKey::from(path.as_path()));
        let _ = self.get_or_compile_file(&key)?;
      }
    }
    Ok(())
  }

  /// Render a named template or a file path.
  ///
  /// Named keys come from [`Rof::add_template`]. Paths resolve against
  /// [`RofOptions::template_dir`]. Bind data with [`crate::rof_ctx`] (or reuse a tree
  /// via [`Rof::render_value`]).
  ///
  /// ```
  /// use rof::{rof_ctx, Rof};
  ///
  /// let mut rof = Rof::new(Default::default());
  /// rof.add_template("sum", "{%$.a + $.b%}")?;
  /// let mut buf = Vec::new();
  /// rof.render("sum", rof_ctx!({ a: 1, b: 2 }), &mut buf)?;
  /// assert_eq!(&buf, b"3");
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn render<T: Into<TmplKey>, W: Write>(
    &self,
    tmpl_key: T,
    mut ctx: RofContext,
    buffer: &mut W,
  ) -> GenResult<()> {
    let key = tmpl_key.into();
    if let TmplKey::Ident(name) = &key {
      if let Some(template) = self.templates.get(name.as_str()) {
        return self.render_named(template.as_ref(), name, ctx, buffer);
      }
    }
    let tmpl_key = self.normalize_key(key);
    ctx.set_tmpl_key(tmpl_key.clone());
    ctx.attach_render(self, true);
    ctx.enter_template(tmpl_key.clone(), (0, 0))?;
    let template = match ctx.resolve_template(tmpl_key) {
      Ok(template) => template,
      Err(err) => {
        ctx.leave_template();
        return Err(err);
      }
    };
    let result = template.render(&mut ctx, buffer);
    ctx.leave_template();
    result
  }

  fn render_named<W: Write>(
    &self,
    template: &Template,
    name: &RofStr,
    mut ctx: RofContext,
    buffer: &mut W,
  ) -> GenResult<()> {
    if template.has_include {
      ctx.attach_render(self, true);
      let key = TmplKey::Ident(name.clone());
      ctx.set_tmpl_key(key.clone());
      ctx.enter_template(key, (0, 0))?;
      let result = template.render(&mut ctx, buffer);
      ctx.leave_template();
      return result;
    }
    if template.needs_attach {
      ctx.attach_render(self, false);
    }
    template.render(&mut ctx, buffer)
  }

  /// Render using an existing [`RofValue`] as `$`, without serde reconstruction.
  /// Clone the value (cheap `Rc` bump) to render the same tree more than once.
  ///
  /// ```
  /// use rof::{rof_ctx, Rof};
  ///
  /// let mut rof = Rof::new(Default::default());
  /// rof.add_template("hi", "Hi {%$.name%}")?;
  /// let ctx = rof_ctx!({ name: "Ada" });
  /// let data = ctx.data().clone();
  /// let mut buf = Vec::new();
  /// rof.render_value("hi", data, &mut buf)?;
  /// assert_eq!(&buf, b"Hi Ada");
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn render_value<T: Into<TmplKey>, W: Write>(
    &self,
    tmpl_key: T,
    data: RofValue,
    buffer: &mut W,
  ) -> GenResult<()> {
    self.render(tmpl_key, RofContext::from(data), buffer)
  }

  /// Render a code string using the engine default escape mode.
  ///
  /// ```
  /// use rof::{rof_ctx, Rof};
  ///
  /// let rof = Rof::new(Default::default());
  /// let mut buf = Vec::new();
  /// rof.render_code("{%1 + 2%} {%$.name%}", rof_ctx!({ name: "Ada" }), &mut buf)?;
  /// assert_eq!(std::str::from_utf8(&buf)?, "3 Ada");
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn render_code<C: AsRef<[Byte]> + ?Sized, W: Write>(
    &self,
    code: &C,
    ctx: RofContext,
    buffer: &mut W,
  ) -> GenResult<()> {
    self.render_code_with(code, ctx, buffer, TemplateOptions::default())
  }

  /// Render a code string with per-render template options.
  pub fn render_code_with<C: AsRef<[Byte]> + ?Sized, W: Write>(
    &self,
    code: &C,
    mut ctx: RofContext,
    buffer: &mut W,
    options: TemplateOptions,
  ) -> GenResult<()> {
    let source: Arc<[u8]> = Arc::from(code.as_ref());
    let auto_escape = self.resolved_escape(None, Some(&options));
    let hash = TemplateStore::hash_code(&source, auto_escape);
    let template = if let Some(cached) = self.store.get_code(hash) {
      cached
    } else {
      let compiled = Arc::new(self.compile_source(source, None, auto_escape)?);
      self.store.insert_code(hash, compiled.clone());
      compiled
    };
    if template.has_include || template.needs_attach {
      ctx.attach_render(self, template.has_include);
    }
    template.render(&mut ctx, buffer)
  }

  /// Render a code string from an existing `RofValue` as `$`.
  pub fn render_code_value<C: AsRef<[Byte]> + ?Sized, W: Write>(
    &self,
    code: &C,
    data: RofValue,
    buffer: &mut W,
  ) -> GenResult<()> {
    self.render_code(code, RofContext::from(data), buffer)
  }

  /// Watch the template directory. File changes mark matching cache entries
  /// stale so the next render recompiles from disk. The watcher is stored on
  /// this `Rof` snapshot and shared with its clones.
  #[cfg(feature = "dev")]
  pub fn watch(&mut self, options: &WatchOptions) -> GenResult<&mut Self> {
    if self.watch.is_some() {
      return Ok(self);
    }
    let template_dir = self.options.template_dir.clone();
    let is_exclude_path: Box<dyn Fn(&Path) -> bool + Send + Sync> = if options.excludes.is_empty()
    {
      Box::new(|_: &Path| -> bool { false })
    } else {
      let mut excludes = Vec::with_capacity(options.excludes.len());
      let base_dir = template_dir.clone();
      for pat in &options.excludes {
        let pat = Pattern::new(pat.as_ref())?;
        excludes.push(pat);
      }
      Box::new(move |cur_path: &Path| -> bool {
        watch_path_is_excluded(cur_path, &base_dir, &excludes)
      })
    };
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(tx)?;
    watcher.watch(&template_dir, RecursiveMode::Recursive)?;
    let store = self.store.clone();
    thread::spawn(move || {
      let _keep_watcher = watcher;
      for res in rx {
        apply_watch_event(&store, res, is_exclude_path.as_ref());
      }
    });
    self.watch = Some(Arc::new(WatchRuntime));
    Ok(self)
  }

  pub(crate) fn has_named_template(&self, name: &str) -> bool {
    self.templates.contains_key(name)
  }

  pub(crate) fn get_named_template(&self, key: &TmplKey) -> Option<Arc<Template>> {
    match key {
      TmplKey::Ident(name) => self.templates.get(name).cloned(),
      TmplKey::Path(_) => None,
    }
  }

  pub(crate) fn get_or_compile_file(&self, key: &TmplKey) -> GenResult<Arc<Template>> {
    if let Some(template) = self.store.get_file(key) {
      return Ok(template);
    }
    let template = Arc::new(self.compile_template(key)?);
    self.store.insert_file(key.clone(), template.clone());
    Ok(template)
  }

  fn resolved_escape(
    &self,
    key: Option<&TmplKey>,
    override_opts: Option<&TemplateOptions>,
  ) -> AutoEscape {
    if let Some(opts) = override_opts {
      if let Some(mode) = opts.auto_escape {
        return mode;
      }
    }
    if let Some(key) = key {
      if let Some(opts) = self.template_opts.get(key) {
        if let Some(mode) = opts.auto_escape {
          return mode;
        }
      }
    }
    self.options.auto_escape
  }

  pub(crate) fn normalize_key(&self, tmpl_key: TmplKey) -> TmplKey {
    match tmpl_key {
      TmplKey::Path(file_path) => {
        if file_path.is_absolute() {
          TmplKey::Path(file_path)
        } else {
          TmplKey::from(get_absolute_path(
            file_path.as_ref(),
            &self.options.template_dir,
          ))
        }
      }
      TmplKey::Ident(name) => {
        if self.templates.contains_key(name.as_str()) {
          TmplKey::Ident(name)
        } else {
          TmplKey::from(get_absolute_path(
            name.as_str(),
            &self.options.template_dir,
          ))
        }
      }
    }
  }

  pub(crate) fn compile_source(
    &self,
    source: Arc<[u8]>,
    opt_file_path: Option<&PathBuf>,
    auto_escape: AutoEscape,
  ) -> GenResult<Template> {
    Template::compile(
      source.clone(),
      &self.options,
      opt_file_path,
      auto_escape,
      Some(&self.templates),
    )
    .inspect_err(|e| {
      if self.options.report_errors {
        if let Some(cur_e) = e.downcast_ref::<TemplateError>() {
          cur_e.report(&source, opt_file_path);
        }
      }
    })
  }

  pub(crate) fn compile_template(&self, key: &TmplKey) -> GenResult<Template> {
    match key {
      TmplKey::Ident(name) => Err(
        RuntimeError::OpenTemplateFail(
          (0, 0),
          format!("can't open template '{}'", name),
        )
        .into(),
      ),
      TmplKey::Path(abs_tmpl_file) => {
        let mut code = vec![];
        let mut file = File::open(abs_tmpl_file.as_path()).map_err(|e| {
          RuntimeError::OpenTemplateFail(
            (0, 0),
            format!("can't open template file {:?}:{}", abs_tmpl_file, e),
          )
        })?;
        file.read_to_end(&mut code).map_err(|e| {
          RuntimeError::OpenTemplateFail(
            (0, 0),
            format!(
              "read template file {:?} content fail:{}",
              abs_tmpl_file, e
            ),
          )
        })?;
        let auto_escape = self.resolved_escape(Some(key), None);
        self.compile_source(
          Arc::from(code.into_boxed_slice()),
          Some(abs_tmpl_file.as_ref()),
          auto_escape,
        )
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::value::RofStr;

  #[test]
  fn empty_engine_is_a_shared_placeholder() {
    let a = Rof::empty();
    let b = Rof::empty();
    assert!(std::sync::Arc::ptr_eq(&a.store, &b.store));
    assert!(std::sync::Arc::ptr_eq(&a.options, &b.options));
    let live = Rof::new(RofOptions::default());
    assert!(!std::sync::Arc::ptr_eq(&live.store, &a.store));
  }

  #[test]
  fn html_constructor_and_dynamic_include_default() {
    assert_eq!(Rof::html().options.auto_escape, AutoEscape::Html);
    assert_eq!(RofOptions::html().auto_escape, AutoEscape::Html);
    assert_eq!(RofOptions::default().auto_escape, AutoEscape::None);
    assert!(!RofOptions::default().allow_dynamic_include);
    assert!(!RofOptions::default().report_errors);
  }

  #[test]
  fn compile_ident_and_relative_dir() {
    let rof = Rof::empty();
    let err = rof
      .compile_template(&TmplKey::Ident(RofStr::from("missing")))
      .unwrap_err();
    let _ = format!("{err}");
    let relative = Rof::new(RofOptions {
      template_dir: PathBuf::from("."),
      ..Default::default()
    });
    assert!(relative.options.template_dir.is_absolute());
    let missing = Rof::new(RofOptions {
      template_dir: PathBuf::from("/rof-no-such-dir-for-preload"),
      preload: true,
      ..Default::default()
    });
    let _ = missing.preload();
    let key = missing.normalize_key(TmplKey::Ident(RofStr::from("x.rof")));
    match key {
      TmplKey::Path(p) => assert!(p.is_absolute()),
      TmplKey::Ident(_) => {}
    }
    let abs = missing.normalize_key(TmplKey::from(PathBuf::from("/tmp/a.rof")));
    let _ = format!("{abs}");
    let dir = std::env::temp_dir().join(format!("rof-dir-tmpl-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let as_dir = dir.join("not-a-file.rof");
    let _ = fs::create_dir_all(&as_dir);
    let err = rof
      .compile_template(&TmplKey::from(as_dir.clone()))
      .unwrap_err();
    let _ = format!("{err}");
    let _ = fs::remove_dir_all(&dir);
  }

  #[cfg(feature = "dev")]
  #[test]
  fn watch_helpers_cover_exclude_and_events() {
    use notify::event::{CreateKind, Event, EventKind as EK, ModifyKind, RemoveKind};
    let store = crate::tmpl::store::TemplateStore::default();
    let base = PathBuf::from("/tmpl");
    let excludes = [Pattern::new("*.tmp").unwrap()];
    assert!(!watch_path_is_excluded(
      Path::new("/other/x.rof"),
      &base,
      &excludes
    ));
    assert!(watch_path_is_excluded(
      Path::new("/tmpl/a.tmp"),
      &base,
      &excludes
    ));
    assert!(!watch_path_is_excluded(
      Path::new("/tmpl/a.rof"),
      &base,
      &excludes
    ));
    assert!(watch_kind_invalidates(EK::Modify(ModifyKind::Any)));
    assert!(watch_kind_invalidates(EK::Create(CreateKind::File)));
    assert!(watch_kind_invalidates(EK::Remove(RemoveKind::File)));
    assert!(!watch_kind_invalidates(EK::Access(notify::event::AccessKind::Any)));
    apply_watch_event(&store, Err(notify::Error::generic("watch")), &|_| false);
    apply_watch_event(
      &store,
      Ok(Event::new(EK::Access(notify::event::AccessKind::Any))),
      &|_| false,
    );
    apply_watch_event(
      &store,
      Ok(Event {
        paths: vec![PathBuf::from("/tmpl/skip.rof")],
        ..Event::new(EK::Create(CreateKind::File))
      }),
      &|_| true,
    );
    apply_watch_event(
      &store,
      Ok(Event {
        paths: vec![PathBuf::from("/tmpl/ok.rof")],
        ..Event::new(EK::Modify(ModifyKind::Any))
      }),
      &|_| false,
    );
    apply_watch_event(
      &store,
      Ok(Event {
        paths: vec![PathBuf::from("/tmpl/dir")],
        ..Event::new(EK::Remove(RemoveKind::Folder))
      }),
      &|_| false,
    );
  }
}
