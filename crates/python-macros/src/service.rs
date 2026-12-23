use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields};

use crate::macros::bail;

/// Generate common service configuration `#[pymethods]` getters (`base`, `name`)
/// for a single-field tuple struct wrapping a service config type.
pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let ident = &input.ident;

    match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {}
            _ => bail!(&input, "expected single-field tuple struct"),
        },
        _ => bail!(&input, "ServiceConfig can only be derived for structs"),
    }

    Ok(quote! {
        #[::pyo3::pymethods]
        impl #ident {
            /// Service base URL.
            #[getter]
            fn base(&self) -> &str {
                self.0.base.as_str()
            }

            /// Optional service name.
            #[getter]
            fn name(&self) -> Option<&str> {
                self.0.name.as_deref()
            }

            /// Maximum number of results returned by a non-stream search request.
            #[getter]
            fn max_search_results(&self) -> usize {
                self.0.max_search_results
            }
        }
    })
}
