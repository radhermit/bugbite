use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields};

use crate::macros::bail;

/// Generate `from_dict` and `to_dict` `#[pymethods]` for a newtype struct wrapping
/// a `serde`-compatible inner type.
pub(crate) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let ident = &input.ident;

    let inner_ty = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => &fields.unnamed[0].ty,
            _ => bail!(&input, "expected single-field tuple struct"),
        },
        _ => bail!(&input, "DictSerde can only be derived for structs"),
    };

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
