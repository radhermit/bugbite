//! Code generation for the [`PyStreamIter`](crate::derive_py_stream_iter) derive macro.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, GenericArgument, PathArguments, Result, Type};

use crate::macros::bail;

/// Expand a [`DeriveInput`] into `new` and `#[pymethods]` sync/async iterator implementations.
pub(crate) fn expand(input: DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let item_ty = extract_stream_item_type(&input)?;

    Ok(quote! {
        impl #name {
            /// Create a new iterator wrapping the given async stream.
            pub(crate) fn new<S, U, E>(stream: S) -> Self
            where
                S: ::futures_util::Stream<Item = ::std::result::Result<U, E>>
                    + ::std::marker::Send
                    + 'static,
                U: ::std::convert::Into<#item_ty>,
                E: ::std::convert::Into<::pyo3::PyErr>,
            {
                Self(crate::stream::PyStream::new(stream))
            }
        }

        #[::pyo3::pymethods]
        impl #name {
            fn __aiter__(slf: ::pyo3::PyRef<'_, Self>) -> ::pyo3::PyRef<'_, Self> {
                slf
            }

            fn __anext__<'py>(
                &self,
                py: ::pyo3::Python<'py>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                self.0.anext(py)
            }

            fn __iter__(slf: ::pyo3::PyRef<'_, Self>) -> ::pyo3::PyRef<'_, Self> {
                slf
            }

            fn __next__(&self, py: ::pyo3::Python<'_>) -> ::pyo3::PyResult<#item_ty> {
                self.0.next(py)
            }

            fn __enter__(slf: ::pyo3::PyRef<'_, Self>) -> ::pyo3::PyRef<'_, Self> {
                slf
            }

            fn __exit__(
                &self,
                py: ::pyo3::Python<'_>,
                _exc_type: &::pyo3::Bound<'_, ::pyo3::PyAny>,
                _exc_val: &::pyo3::Bound<'_, ::pyo3::PyAny>,
                _exc_tb: &::pyo3::Bound<'_, ::pyo3::PyAny>,
            ) {
                self.0.close(py);
            }

            fn __aenter__<'py>(
                slf: ::pyo3::PyRef<'py, Self>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                let py = slf.py();
                let obj: ::pyo3::Py<Self> = slf.into();
                ::pyo3_async_runtimes::tokio::future_into_py(py, async move { Ok(obj) })
            }

            fn __aexit__<'py>(
                &self,
                py: ::pyo3::Python<'py>,
                _exc_type: &::pyo3::Bound<'py, ::pyo3::PyAny>,
                _exc_val: &::pyo3::Bound<'py, ::pyo3::PyAny>,
                _exc_tb: &::pyo3::Bound<'py, ::pyo3::PyAny>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                self.0.aclose(py)
            }

            /// Close the stream early and release underlying network resources.
            fn close(&self, py: ::pyo3::Python<'_>) {
                self.0.close(py);
            }

            /// Asynchronously close the stream early and release underlying network resources.
            fn aclose<'py>(
                &self,
                py: ::pyo3::Python<'py>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                self.0.aclose(py)
            }
        }
    })
}

/// Extract the inner item type `T` from a single-field tuple struct wrapping `PyStream<T>`.
fn extract_stream_item_type(input: &DeriveInput) -> Result<&Type> {
    if let Data::Struct(data_struct) = &input.data
        && let Fields::Unnamed(fields) = &data_struct.fields
        && fields.unnamed.len() == 1
        && let Some(field) = fields.unnamed.first()
        && let Type::Path(type_path) = &field.ty
        && let Some(segment) = type_path.path.segments.last()
        && segment.ident == "PyStream"
        && let PathArguments::AngleBracketed(args) = &segment.arguments
        && args.args.len() == 1
        && let Some(GenericArgument::Type(ty)) = args.args.first()
    {
        return Ok(ty);
    }

    bail!(input, "PyStreamIter requires a PyStream<T> tuple struct");
}
