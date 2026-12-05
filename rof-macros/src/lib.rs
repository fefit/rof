use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
  parse::{Parse, ParseStream},
  parse_macro_input, Data, DeriveInput, FnArg, Ident, ItemFn, LitStr, Token, Type,
};

struct FunctionArgs {
  name: Option<String>,
}

impl Parse for FunctionArgs {
  fn parse(input: ParseStream) -> syn::Result<Self> {
    if input.is_empty() {
      return Ok(Self { name: None });
    }
    let ident: Ident = input.parse()?;
    if ident == "name" {
      input.parse::<Token![=]>()?;
      let lit: LitStr = input.parse()?;
      Ok(Self {
        name: Some(lit.value()),
      })
    } else {
      Err(input.error("expected `name = \"...\"`"))
    }
  }
}

struct MethodArgs {
  ty: proc_macro2::TokenStream,
  name: Option<String>,
}

impl Parse for MethodArgs {
  fn parse(input: ParseStream) -> syn::Result<Self> {
    let ident: Ident = input.parse()?;
    let ty = match ident.to_string().to_ascii_lowercase().as_str() {
      "string" | "stringproto" => quote!(::rof::func::FuncType::StringProto),
      "array" | "arrayproto" => quote!(::rof::func::FuncType::ArrayProto),
      "object" | "objectproto" => quote!(::rof::func::FuncType::ObjectProto),
      "date" | "dateproto" => quote!(::rof::func::FuncType::DateProto),
      other => {
        return Err(syn::Error::new(
          ident.span(),
          format!("unknown method target '{other}', expected string/array/object/date"),
        ))
      }
    };
    let mut name = None;
    if input.parse::<Token![,]>().is_ok() {
      let key: Ident = input.parse()?;
      if key != "name" {
        return Err(input.error("expected `name = \"...\"`"));
      }
      input.parse::<Token![=]>()?;
      let lit: LitStr = input.parse()?;
      name = Some(lit.value());
    }
    Ok(Self { ty, name })
  }
}

fn type_is(ty: &Type, names: &[&str]) -> bool {
  match ty {
    Type::Path(path) => path
      .path
      .segments
      .last()
      .map(|seg| names.iter().any(|name| seg.ident == *name))
      .unwrap_or(false),
    _ => false,
  }
}

fn is_ctx_type(ty: &Type) -> bool {
  match ty {
    Type::Reference(reference) => type_is(&reference.elem, &["RofContext"]),
    _ => false,
  }
}

fn is_rof_value_slice(ty: &Type) -> bool {
  if let Type::Reference(reference) = ty {
    if let Type::Slice(slice) = &*reference.elem {
      return type_is(&slice.elem, &["RofValue"]);
    }
  }
  false
}

fn is_rof_value_vec(ty: &Type) -> bool {
  if let Type::Path(path) = ty {
    if let Some(seg) = path.path.segments.last() {
      if seg.ident == "Vec" {
        if let syn::PathArguments::AngleBracketed(args) = &seg.arguments {
          if let Some(syn::GenericArgument::Type(inner)) = args.args.first() {
            return type_is(inner, &["RofValue"]);
          }
        }
      }
    }
  }
  false
}

fn is_rof_value(ty: &Type) -> bool {
  match ty {
    Type::Reference(reference) => type_is(&reference.elem, &["RofValue"]),
    other => type_is(other, &["RofValue"]),
  }
}

fn expand_fn(item: ItemFn, func_ty: proc_macro2::TokenStream, name: String, is_method: bool) -> TokenStream {
  let vis = &item.vis;
  let sig = &item.sig;
  let ident = &sig.ident;
  let wrapper = format_ident!("__rof_wrap_{}", ident);
  let mut call_args = Vec::new();
  let mut prelude = Vec::new();
  let mut arg_index = 0usize;
  let mut saw_this = false;

  for input in &sig.inputs {
    let FnArg::Typed(pat_ty) = input else {
      return syn::Error::new_spanned(input, "ROF functions cannot be methods with self")
        .to_compile_error()
        .into();
    };
    let ty = &*pat_ty.ty;
    if is_ctx_type(ty) {
      call_args.push(quote!(ctx));
      continue;
    }
    if is_method && !saw_this {
      saw_this = true;
      if is_rof_value(ty) {
        prelude.push(quote! {
          let __rof_this = match this.as_ref() {
            Some(value) => value,
            None => {
              return Err(::rof::error::RuntimeError::UnexpectedThis(
                (0, 0),
                String::from("missing method target"),
              )
              .into());
            }
          };
        });
        if let Type::Reference(_) = ty {
          call_args.push(quote!(__rof_this));
        } else {
          call_args.push(quote!(__rof_this.clone()));
        }
      } else {
        prelude.push(quote! {
          let __rof_this = match this.as_ref() {
            Some(value) => ::rof::FromRofArg::from_rof_arg(Some(value), ctx)?,
            None => {
              return Err(::rof::error::RuntimeError::UnexpectedThis(
                (0, 0),
                String::from("missing method target"),
              )
              .into());
            }
          };
        });
        call_args.push(quote!(__rof_this));
      }
      continue;
    }
    if is_rof_value_slice(ty) {
      call_args.push(quote!(args.as_slice()));
      continue;
    }
    if is_rof_value_vec(ty) {
      call_args.push(quote!(args.clone()));
      continue;
    }
    let idx = arg_index;
    arg_index += 1;
    let tmp = format_ident!("__rof_arg_{}", idx);
    prelude.push(quote! {
      let #tmp = ::rof::FromRofArg::from_rof_arg(args.get(#idx), ctx)?;
    });
    call_args.push(quote!(#tmp));
  }

  let block = &item.block;
  let attrs = &item.attrs;
  let expanded = quote! {
    #(#attrs)*
    #vis #sig #block

    fn #wrapper(
      this: &Option<::rof::value::RofValue>,
      args: Vec<::rof::value::RofValue>,
      ctx: &mut ::rof::context::RofContext,
      _output: &mut dyn ::std::io::Write,
    ) -> ::rof::types::GenResult<::rof::value::RofValue> {
      let _ = this;
      let _ = args;
      #(#prelude)*
      let __rof_ret = #ident(#(#call_args),*);
      ::rof::IntoRofRet::into_rof_ret(__rof_ret, ctx)
    }

    ::rof::__inventory::submit! {
      ::rof::RegisteredFn {
        ty: #func_ty,
        name: #name,
        ptr: #wrapper,
      }
    }
  };
  expanded.into()
}

/// Register a global template function collected by `Rof::new` / `Rof::html`.
///
/// Rename with `#[rof::function(name = "join_all")]`. Argument types implement
/// `FromRofArg`; the return type implements `IntoRofRet`.
///
/// Runnable examples live on the `rof` crate (`cargo doc -p rof --open`).
///
/// ```ignore
/// use rof::value::RofValue;
///
/// #[rof::function]
/// fn concat_all(args: &[RofValue]) -> String {
///   args.iter().map(|v| v.to_string()).collect()
/// }
/// ```
#[proc_macro_attribute]
pub fn function(attr: TokenStream, item: TokenStream) -> TokenStream {
  let args = parse_macro_input!(attr as FunctionArgs);
  let item = parse_macro_input!(item as ItemFn);
  let name = args.name.unwrap_or_else(|| item.sig.ident.to_string());
  expand_fn(item, quote!(::rof::func::FuncType::Global), name, false)
}

/// Register a prototype method on `string`, `array`, `object`, or `date`.
///
/// The first argument is `this`. Optional `name = "..."` renames the method.
///
/// ```ignore
/// #[rof::method(string)]
/// fn reverse(this: String) -> String {
///   this.chars().rev().collect()
/// }
///
/// #[rof::method(array, name = "sum")]
/// fn sum(this: Vec<i64>) -> i64 {
///   this.iter().sum()
/// }
/// ```
#[proc_macro_attribute]
pub fn method(attr: TokenStream, item: TokenStream) -> TokenStream {
  let args = parse_macro_input!(attr as MethodArgs);
  let item = parse_macro_input!(item as ItemFn);
  let name = args.name.unwrap_or_else(|| item.sig.ident.to_string());
  expand_fn(item, args.ty, name, true)
}

/// Map a named-field struct to a template object (`FromRofArg` + `IntoRofRet`).
///
/// Use it as a `#[rof::function]` argument or return value.
///
/// ```ignore
/// #[derive(rof::RofType)]
/// struct Point {
///   x: i64,
///   y: i64,
/// }
///
/// #[rof::function]
/// fn hypot(p: Point) -> i64 {
///   p.x * p.x + p.y * p.y
/// }
/// ```
#[proc_macro_derive(RofType)]
pub fn derive_rof_type(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);
  let name = &input.ident;
  let Data::Struct(data) = &input.data else {
    return syn::Error::new_spanned(&input.ident, "RofType can only be derived for structs")
      .to_compile_error()
      .into();
  };
  let mut from_fields = Vec::new();
  let mut into_inserts = Vec::new();
  for field in &data.fields {
    let Some(ident) = &field.ident else {
      return syn::Error::new_spanned(&data.fields, "RofType requires named fields")
        .to_compile_error()
        .into();
    };
    let ty = &field.ty;
    let key = ident.to_string();
    from_fields.push(quote! {
      #ident: <#ty as ::rof::FromRofArg>::from_rof_arg(object.get(#key), ctx)?,
    });
    into_inserts.push(quote! {
      object.insert(::rof::value::RofStr::from(#key), ::rof::IntoRofRet::into_rof_ret(self.#ident, ctx)?);
    });
  }
  quote! {
    impl ::rof::FromRofArg for #name {
      fn from_rof_arg(
        arg: Option<&::rof::value::RofValue>,
        ctx: &::rof::context::RofContext,
      ) -> ::rof::types::GenResult<Self> {
        let value = <::rof::value::RofValue as ::rof::FromRofArg>::from_rof_arg(arg, ctx)?;
        let object = match &*value.borrow() {
          ::rof::value::Value::Object(obj) => obj.clone(),
          _ => {
            return Err(::rof::error::RuntimeError::InvalidArgument(
              *ctx.get_position(),
              format!("expected object, but got {}", value),
            )
            .into());
          }
        };
        Ok(Self {
          #(#from_fields)*
        })
      }
    }
    impl ::rof::IntoRofRet for #name {
      fn into_rof_ret(self, ctx: &mut ::rof::context::RofContext) -> ::rof::types::GenResult<::rof::value::RofValue> {
        let mut object = ::rof::value::RofObject::default();
        #(#into_inserts)*
        Ok(::rof::value::RofValue::from(object))
      }
    }
  }
  .into()
}
