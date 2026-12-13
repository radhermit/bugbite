use bugbite::service::bugzilla::search;
use bugbite::traits::{Merge, RequestTemplate};
use bugbite_python_macros::{PyStreamIter, sync_methods};
use indexmap::IndexMap;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::args::{ExistsOrValues, OneOrMany, Strings};
use crate::kwargs::Kwargs;
use crate::service::bugzilla::{Bug, Bugzilla, BugzillaSync};
use crate::stream::PyStream;
use crate::types::RangeOrValue;

/// Python wrapper for `search::Match` (also accepts plain strings via `FromPyObject`).
struct Match(search::Match);

impl<'a, 'py> FromPyObject<'a, 'py> for Match {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        let value: String = ob.extract()?;
        Ok(Self(search::Match::from(value)))
    }
}

impl From<Match> for search::Match {
    fn from(m: Match) -> Self {
        m.0
    }
}

struct Params {
    ids: Option<OneOrMany<RangeOrValue<i64>>>,
    summary: Option<OneOrMany<Match>>,
    custom_fields: Option<IndexMap<String, ExistsOrValues<Match>>>,
}

impl<'py> TryFrom<Kwargs<'py>> for Params {
    type Error = PyErr;

    fn try_from(mut kw: Kwargs<'py>) -> PyResult<Self> {
        let params = Self {
            ids: kw.take("id")?,
            summary: kw.take("summary")?,
            custom_fields: kw.take_prefixed("cf_")?,
        };

        kw.ensure_empty()?;

        Ok(params)
    }
}

impl Merge<Params> for search::Parameters {
    fn merge(&mut self, other: Params) {
        let params = Self {
            ids: other.ids.map(|ids| {
                Vec::<search::RangeOrValue<i64>>::from(ids)
                    .into_iter()
                    .map(|r| search::ExistsOrValues::Values(vec![r]))
                    .collect()
            }),
            summary: other.summary.map(Into::into),
            custom_fields: other
                .custom_fields
                .map(|fields| fields.into_iter().map(|(k, v)| (k, v.into())).collect()),
            ..Default::default()
        };

        self.merge(params)
    }
}

/// Streaming iterator yielding matching bugs from a Bugzilla search query.
///
/// Supports both asynchronous (`async for`) and synchronous (`for`) iteration.
#[pyclass(module = "bugbite.bugzilla", frozen)]
#[derive(PyStreamIter)]
pub(crate) struct SearchIter(PyStream<Bug>);

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Search for bugs matching the given query parameters.
    ///
    /// Args:
    ///     id: Bug ID, range string (e.g. ``"100..200"``), or sequence of IDs/ranges.
    ///     summary: Substring or match expression, or a sequence of expressions
    ///         combined with logical ``AND``.
    ///     **kwargs: Custom fields prefixed with ``cf_`` accepting a string,
    ///         a sequence of strings, or ``None`` to match unset fields.
    ///
    /// Returns:
    ///     SearchIter: A streaming iterator yielding matching :class:`Bug` objects
    ///     that supports both ``async for`` and synchronous ``for`` iteration.
    #[pyo3(signature = (**kwargs))]
    fn search(&self, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<SearchIter> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let template: Option<Strings> = kwargs.take("template")?;
        let params = Params::try_from(kwargs)?;

        let mut request = self.0.search();

        // merge attributes from templates
        if let Some(values) = template {
            for value in values {
                request.load_template(&value)?;
            }
        }

        // function parameters override template
        request.params.merge(params);

        Ok(SearchIter::new(request.stream()))
    }
}
