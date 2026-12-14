//! Code generation for the [`pystream`](crate::pystream) attribute macro.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Type};

/// Expand a [`DeriveInput`] into the original struct plus `new` and `#[pymethods]` iterator impls.
pub(crate) fn expand(input: DeriveInput, item_ty: Type) -> TokenStream {
    let name = &input.ident;

    quote! {
        #input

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
                _exc_type: &::pyo3::Bound<'_, ::pyo3::PyAny>,
                _exc_val: &::pyo3::Bound<'_, ::pyo3::PyAny>,
                _exc_tb: &::pyo3::Bound<'_, ::pyo3::PyAny>,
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
    }
}
