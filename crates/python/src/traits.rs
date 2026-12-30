use std::fmt::Debug;

/// Format a Rust value as a Python-compatible `repr` string.
pub(crate) trait PyRepr {
    /// Return a string representation formatted using Python syntax (e.g. `None` for `Option::None`).
    fn py_repr(&self) -> String;
}

impl<T: Debug> PyRepr for Option<T> {
    fn py_repr(&self) -> String {
        match self {
            Some(v) => format!("{v:?}"),
            None => "None".to_string(),
        }
    }
}

impl PyRepr for bool {
    fn py_repr(&self) -> String {
        if *self {
            "True".to_string()
        } else {
            "False".to_string()
        }
    }
}
