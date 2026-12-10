use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Expr, ExprCall, Ident, ImplItem, ImplItemFn, ItemImpl, ItemStruct, Path, Stmt};

/// Generate a synchronous PyO3 client wrapper struct and bidirectional conversion methods.
pub(crate) fn expand_client(
    sync_ident: Ident,
    async_struct: ItemStruct,
) -> syn::Result<TokenStream> {
    let async_ident = &async_struct.ident;
    let vis = &async_struct.vis;

    // Forward #[pyclass(...)], #[derive(...)], etc., skipping #[doc]
    let forwarded_attrs: Vec<_> = async_struct
        .attrs
        .iter()
        .filter(|attr| !attr.path().is_ident("doc"))
        .collect();

    let syn::Fields::Unnamed(fields) = &async_struct.fields else {
        return Err(syn::Error::new_spanned(
            &async_struct,
            "expected a tuple struct",
        ));
    };
    let Some(inner_field) = fields.unnamed.first() else {
        return Err(syn::Error::new_spanned(
            &async_struct,
            "expected at least one field",
        ));
    };
    let inner_ty = &inner_field.ty;
    let sync_doc = format!("Synchronous wrapper for `{async_ident}`.");

    Ok(quote! {
        #async_struct

        #[doc = #sync_doc]
        #(#forwarded_attrs)*
        #vis struct #sync_ident(#inner_ty);

        #[::pyo3::pymethods]
        impl #async_ident {
            /// Whether this client class executes requests asynchronously.
            #[classattr]
            const IS_ASYNC: bool = true;

            /// Whether this client executes requests asynchronously.
            #[getter]
            pub fn is_async(&self) -> bool {
                true
            }

            /// Return a synchronous client backed by the same underlying connection.
            pub fn to_sync(&self) -> #sync_ident {
                #sync_ident(self.0.clone())
            }

            pub fn __aenter__<'py>(
                slf: ::pyo3::PyRef<'py, Self>,
                py: ::pyo3::Python<'py>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                let slf = slf.into_pyobject(py)?.unbind();
                ::pyo3_async_runtimes::tokio::future_into_py(py, async move { Ok(slf) })
            }

            pub fn __aexit__<'py>(
                &self,
                py: ::pyo3::Python<'py>,
                _exc_type: ::pyo3::Bound<'py, ::pyo3::PyAny>,
                _exc_val: ::pyo3::Bound<'py, ::pyo3::PyAny>,
                _exc_tb: ::pyo3::Bound<'py, ::pyo3::PyAny>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                ::pyo3_async_runtimes::tokio::future_into_py(py, async move { Ok(false) })
            }

            pub fn __repr__(&self) -> String {
                use ::bugbite::traits::WebClient as _; // adjust path if needed
                format!("<{}('{}')>", stringify!(#async_ident), self.0.base_url())
            }

            pub fn __str__(&self) -> String {
                self.0.to_string()
            }
        }

        #[::pyo3::pymethods]
        impl #sync_ident {
            /// Whether this client class executes requests asynchronously.
            #[classattr]
            const IS_ASYNC: bool = false;

            /// Whether this client executes requests asynchronously.
            #[getter]
            pub fn is_async(&self) -> bool {
                false
            }

            /// Return an asynchronous client backed by the same underlying connection.
            pub fn to_async(&self) -> #async_ident {
                #async_ident(self.0.clone())
            }

            pub fn __enter__(slf: ::pyo3::PyRef<'_, Self>) -> ::pyo3::PyRef<'_, Self> {
                slf
            }

            pub fn __exit__(
                &self,
                _exc_type: ::pyo3::Bound<'_, ::pyo3::PyAny>,
                _exc_val: ::pyo3::Bound<'_, ::pyo3::PyAny>,
                _exc_tb: ::pyo3::Bound<'_, ::pyo3::PyAny>,
            ) -> bool {
                false
            }

            pub fn __repr__(&self) -> String {
                use ::bugbite::traits::WebClient as _; // adjust path if needed
                format!("<{}('{}')>", stringify!(#sync_ident), self.0.base_url())
            }

            pub fn __str__(&self) -> String {
                self.0.to_string()
            }
        }
    })
}

/// Generate synchronous `#[pymethods]` wrappers from an `async` `#[pymethods]` `impl` block.
pub(crate) fn expand_methods(sync_ident: Path, async_impl: ItemImpl) -> syn::Result<TokenStream> {
    let mut sync_impl = async_impl.clone();
    *sync_impl.self_ty = syn::parse_quote!(#sync_ident);

    for item in &mut sync_impl.items {
        if let ImplItem::Fn(method) = item {
            if returns_py_bound(method) {
                transform_async_method(method)?;
            } else {
                transform_subclient_factory(method);
            }
        }
    }

    Ok(quote! {
        #async_impl
        #sync_impl
    })
}

/// Returns `true` for async methods returning `PyResult<Bound<'py, PyAny>>`.
fn returns_py_bound(method: &ImplItemFn) -> bool {
    method
        .sig
        .output
        .to_token_stream()
        .to_string()
        .contains("Bound")
}

/// Rewrites `-> PyResult<Bound<'py, PyAny>>` to `-> PyResult<Py<PyAny>>` and replaces
/// the trailing `future_into_py(py, fut)` call with a blocking runtime execution helper.
fn transform_async_method(method: &mut ImplItemFn) -> syn::Result<()> {
    method.sig.output = syn::parse_quote!(-> ::pyo3::PyResult<::pyo3::Py<::pyo3::PyAny>>);

    let Some(Stmt::Expr(Expr::Call(ExprCall { func, .. }), None)) = method.block.stmts.last_mut()
    else {
        return Err(syn::Error::new_spanned(
            &method.sig,
            "async method in #[sync_methods] must end with `future_into_py(py, fut)`",
        ));
    };

    let Expr::Path(expr_path) = &mut **func else {
        return Err(syn::Error::new_spanned(
            func,
            "async method in #[sync_methods] must end with `future_into_py(py, fut)`",
        ));
    };

    if !expr_path
        .path
        .segments
        .last()
        .is_some_and(|seg| seg.ident == "future_into_py")
    {
        return Err(syn::Error::new_spanned(
            expr_path,
            "async method in #[sync_methods] must end with `future_into_py(py, fut)`",
        ));
    }

    **func = syn::parse_quote!({
        fn __block_on_py<F, T>(
            py: ::pyo3::Python<'_>,
            fut: F,
        ) -> ::pyo3::PyResult<::pyo3::Py<::pyo3::PyAny>>
        where
            F: ::std::future::Future<Output = ::pyo3::PyResult<T>> + ::std::marker::Send,
            T: for<'py> ::pyo3::IntoPyObject<'py> + ::std::marker::Send,
        {
            use ::pyo3::IntoPyObjectExt;
            let val = py.detach(|| ::pyo3_async_runtimes::tokio::get_runtime().block_on(fut))?;
            val.into_py_any(py)
        }
        __block_on_py
    });

    Ok(())
}

/// If a synchronous method returns a `*Client` sub-client (e.g. `CommentClient`),
/// rewrite its return type to `*ClientSync` and construct `#sync_type(self.0.clone())`.
fn transform_subclient_factory(method: &mut syn::ImplItemFn) {
    let syn::ReturnType::Type(_, ty) = &mut method.sig.output else {
        return;
    };
    let syn::Type::Path(type_path) = ty.as_mut() else {
        return;
    };
    let Some(last_seg) = type_path.path.segments.last_mut() else {
        return;
    };

    let name = last_seg.ident.to_string();
    if name.ends_with("Client") {
        last_seg.ident = syn::Ident::new(&format!("{name}Sync"), last_seg.ident.span());
        let sync_type = type_path.clone();
        method.block = syn::parse_quote!({
            #sync_type(self.0.clone())
        });
    }
}

/// Generate a synchronous PyO3 subclient wrapper struct.
pub(crate) fn expand_subclient(
    sync_ident: Ident,
    async_struct: ItemStruct,
) -> syn::Result<TokenStream> {
    let mut sync_struct = async_struct.clone();
    sync_struct.ident = sync_ident;
    sync_struct
        .attrs
        .retain(|attr| !attr.path().is_ident("doc"));

    let sync_doc = format!("Synchronous sub-client for `{}`.", async_struct.ident);

    Ok(quote! {
        #async_struct

        #[doc = #sync_doc]
        #sync_struct
    })
}
