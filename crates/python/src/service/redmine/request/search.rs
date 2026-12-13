use bugbite::service::redmine::search;
use bugbite::traits::{Merge, RequestTemplate};
use bugbite_python_macros::{PyStreamIter, sync_methods};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::args::{ExistsOrValues, OneOrMany, Strings};
use crate::kwargs::Kwargs;
use crate::service::redmine::{Issue, Redmine, RedmineSync};
use crate::stream::PyStream;
use crate::types::RangeOrValue;

struct Params {
    blocks: Option<ExistsOrValues<u64>>,
    blocked: Option<ExistsOrValues<u64>>,
    relates: Option<ExistsOrValues<u64>>,
    ids: Option<OneOrMany<RangeOrValue<u64>>>,

    status: Option<String>,
    subject: Option<OneOrMany<String>>,
}

impl<'py> TryFrom<Kwargs<'py>> for Params {
    type Error = PyErr;

    fn try_from(mut kw: Kwargs<'py>) -> PyResult<Self> {
        let params = Self {
            blocks: kw.take("blocks")?,
            blocked: kw.take("blocked")?,
            relates: kw.take("relates")?,
            ids: kw.take("id")?,
            status: kw.take("status")?,
            subject: kw.take("subject")?,
        };

        kw.ensure_empty()?;

        Ok(params)
    }
}

impl Merge<Params> for search::Parameters {
    fn merge(&mut self, other: Params) {
        let params = Self {
            blocks: other.blocks.map(Into::into),
            blocked: other.blocked.map(Into::into),
            relates: other.relates.map(Into::into),
            ids: other.ids.map(Into::into),
            status: other.status,
            subject: other.subject.map(Into::into),
            ..Default::default()
        };

        self.merge(params)
    }
}

/// Streaming iterator yielding matching issues from a Redmine search query.
///
/// Supports both asynchronous (`async for`) and synchronous (`for`) iteration.
#[pyclass(module = "bugbite.redmine", frozen)]
#[derive(PyStreamIter)]
pub(crate) struct SearchIter(PyStream<Issue>);

#[sync_methods(RedmineSync)]
#[pymethods]
impl Redmine {
    /// Search for issues matching the given query parameters.
    ///
    /// Args:
    ///     blocks: Issue ID, sequence of IDs, or ``None`` to match issues with
    ///         no blocking relations.
    ///     blocked: Issue ID, sequence of IDs, or ``None`` to match issues that
    ///         are not blocked by any issue.
    ///     relates: Issue ID, sequence of IDs, or ``None`` to match issues with
    ///         no related issues.
    ///     id: Issue ID, range string (e.g. ``"100..200"``), or sequence of
    ///         IDs/ranges.
    ///     status: Issue status filter (e.g. ``"open"``, ``"closed"``, ``"*"``).
    ///     subject: Substring or sequence of substrings to match in the issue
    ///         subject.
    ///
    /// Returns:
    ///     SearchIter: A streaming iterator yielding matching :class:`Issue` objects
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
