use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, Ident, Type};

use crate::macros::bail;

/// Extract the struct identifier and single unnamed field type from a tuple newtype derive input.
fn extract_newtype<'a>(
    input: &'a DeriveInput,
    macro_name: &str,
) -> syn::Result<(&'a Ident, &'a Type)> {
    let ident = &input.ident;
    let inner_ty = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => &fields.unnamed[0].ty,
            _ => bail!(input, "expected single-field tuple struct"),
        },
        _ => bail!(input, "{macro_name} can only be derived for structs"),
    };
    Ok((ident, inner_ty))
}

/// Generate `from_dict` `#[pymethods]` for a newtype struct wrapping
/// a `serde::de::DeserializeOwned` inner type.
pub(crate) fn expand_from_dict(input: DeriveInput) -> syn::Result<TokenStream> {
    let (ident, inner_ty) = extract_newtype(&input, "FromDict")?;

    Ok(quote! {
        #[::pyo3::pymethods]
        impl #ident {
            /// Construct an instance from a Python dictionary and/or keyword arguments.
            #[staticmethod]
            #[pyo3(signature = (data = None, /, **kwargs))]
            fn from_dict(
                data: Option<&::pyo3::Bound<'_, ::pyo3::types::PyDict>>,
                kwargs: Option<&::pyo3::Bound<'_, ::pyo3::types::PyDict>>,
            ) -> ::pyo3::PyResult<Self> {
                let inner: #inner_ty = match (data, kwargs) {
                    (Some(d), None) => ::pythonize::depythonize(d),
                    (None, Some(kw)) => ::pythonize::depythonize(kw),
                    (Some(d), Some(kw)) => {
                        let merged = d.copy()?;
                        merged.update(kw.as_mapping())?;
                        ::pythonize::depythonize(&merged)
                    }
                    (None, None) => {
                        return Err(::pyo3::exceptions::PyTypeError::new_err(
                            "from_dict() requires a dict argument or keyword arguments",
                        ));
                    }
                }
                .map_err(|e| ::pyo3::exceptions::PyValueError::new_err(e.to_string()))?;

                Ok(Self(inner))
            }
        }
    })
}

/// Generate `to_dict` `#[pymethods]` for a newtype struct wrapping
/// a `serde::Serialize` inner type.
pub(crate) fn expand_to_dict(input: DeriveInput) -> syn::Result<TokenStream> {
    let (ident, _) = extract_newtype(&input, "ToDict")?;

    Ok(quote! {
        #[::pyo3::pymethods]
        impl #ident {
            /// Return a dictionary representation of the object's attributes.
            fn to_dict<'py>(
                &self,
                py: ::pyo3::Python<'py>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::types::PyDict>> {
                let obj = ::pythonize::pythonize(py, &self.0)
                    .map_err(|e| ::pyo3::exceptions::PyValueError::new_err(e.to_string()))?;
                Ok(obj.cast_into()?)
            }
        }
    })
}
