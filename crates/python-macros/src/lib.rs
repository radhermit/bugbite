//! Procedural macros for `bugbite` Python bindings.

use proc_macro::TokenStream;
use syn::{DeriveInput, Ident, ItemImpl, ItemStruct, Path, Type, parse_macro_input};

mod dict;
mod macros;
mod service;
mod stream;
mod sync;

/// Derive `from_dict(data)` `#[pymethods]` for a newtype wrapper
/// whose inner type implements `serde::de::DeserializeOwned`.
#[proc_macro_derive(FromDict)]
pub fn derive_from_dict(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    dict::expand_from_dict(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive `to_dict()` `#[pymethods]` for a newtype wrapper
/// whose inner type implements `serde::Serialize`.
#[proc_macro_derive(ToDict)]
pub fn derive_to_dict(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    dict::expand_to_dict(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derive common service configuration getters (`base`, `name`) as `#[pymethods]`
/// for a newtype wrapper around a service config struct.
///
/// Expects the inner type to expose `base: url::Url` and `name: Option<String>` fields.
#[proc_macro_derive(ServiceConfig)]
pub fn derive_service_config(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    service::expand(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generate a synchronous PyO3 client wrapper struct and bidirectional conversion methods.
///
/// Applied to a tuple newtype `#[pyclass]` struct (e.g. `#[sync_client(BugzillaSync)]`),
/// this attribute forwards `#[pyclass(...)]` and `#[derive(...)]` attributes and emits:
/// - `<SyncIdent>(<InnerType>)`
/// - `<AsyncIdent>::to_sync(&self) -> <SyncIdent>`
/// - `<SyncIdent>::to_async(&self) -> <AsyncIdent>`
#[proc_macro_attribute]
pub fn sync_client(attr: TokenStream, item: TokenStream) -> TokenStream {
    let sync_ident = parse_macro_input!(attr as Ident);
    let async_struct = parse_macro_input!(item as ItemStruct);
    sync::expand_client(sync_ident, async_struct)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates a synchronous counterpart `#[pyclass]` struct for a sub-client wrapper.
///
/// Place this attribute **above** `#[pyclass(...)]` on the async sub-client struct.
/// It clones the struct definition and `#[pyclass]` attributes onto the given sync
/// identifier while replacing any doc comments with a synchronous wrapper docstring.
///
/// # Example
///
/// ```ignore
/// /// Sub-client for Bugzilla comments.
/// #[sync_subclient(CommentClientSync)]
/// #[pyclass(module = "bugbite.bugzilla", frozen)]
/// pub(crate) struct CommentClient(bugzilla::comment::Client);
/// ```
#[proc_macro_attribute]
pub fn sync_subclient(attr: TokenStream, item: TokenStream) -> TokenStream {
    let sync_ident = parse_macro_input!(attr as Ident);
    let async_struct = parse_macro_input!(item as ItemStruct);
    sync::expand_subclient(sync_ident, async_struct)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generates a synchronous `#[pymethods]` twin for an async PyO3 client `impl` block.
///
/// Place this attribute **above** `#[pymethods]`:
///
/// ```ignore
/// #[bugbite_python_macros::sync_methods(BugzillaSync)]
/// #[pymethods]
/// impl Bugzilla { ... }
/// ```
///
/// # Behavior
/// - Emits the original `#[pymethods] impl AsyncType` block unchanged.
/// - Emits a matching `#[pymethods] impl SyncType` block with identical docstrings,
///   `#[pyo3(...)]` attributes, and parameter signatures.
/// - Methods returning `PyResult<Bound<'py, PyAny>>` have their return type rewritten
///   to `PyResult<Py<PyAny>>` and their trailing `future_into_py(py, fut)` call replaced
///   with `crate::block_on_py(py, fut)`.
/// - Constructors (`#[new]`, `#[classmethod]`) and synchronous methods/getters are
///   cloned unchanged.
#[proc_macro_attribute]
pub fn sync_methods(attr: TokenStream, item: TokenStream) -> TokenStream {
    let sync_ident = parse_macro_input!(attr as Path);
    let async_impl = parse_macro_input!(item as ItemImpl);
    sync::expand_methods(sync_ident, async_impl)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Generate synchronous and asynchronous Python iterator methods for a `PyStream<T>` newtype.
///
/// Expects the yielded Python item type as its attribute argument (`#[pystream(Bug)]`)
/// on a single-field tuple struct wrapping `crate::stream::PyStream<T>`. Generates
/// `Self::new(stream)` along with Python `__aiter__`, `__anext__`, `__iter__`, `__next__`,
/// `__enter__`, `__exit__`, `__aenter__`, `__aexit__`, `close`, and `aclose` methods.
///
/// # Example
///
/// ```ignore
/// #[pystream(Bug)]
/// #[pyclass(module = "bugbite.bugzilla", frozen)]
/// pub(crate) struct SearchIter(PyStream<Bug>);
/// ```
#[proc_macro_attribute]
pub fn pystream(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item_ty = parse_macro_input!(attr as Type);
    let input = parse_macro_input!(item as DeriveInput);
    stream::expand(input, item_ty).into()
}
