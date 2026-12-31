use bugbite::service::bugzilla::create::Parameters;
use bugbite::traits::{Merge, RequestSend};
use bugbite_python_macros::sync_methods;
use indexmap::IndexMap;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::{OneOrMany, Strings};
use crate::kwargs::Kwargs;
use crate::service::bugzilla::types::{BugRef, CustomFieldValue, FlagChange};
use crate::service::bugzilla::{Bugzilla, BugzillaSync};

struct Params {
    alias: Option<Strings>,
    assignee: Option<String>,
    blocks: Option<OneOrMany<BugRef>>,
    cc: Option<Strings>,
    component: Option<String>,
    depends: Option<OneOrMany<BugRef>>,
    description: Option<String>,
    flags: Option<OneOrMany<FlagChange>>,
    groups: Option<Strings>,
    keywords: Option<Strings>,
    os: Option<String>,
    platform: Option<String>,
    priority: Option<String>,
    product: Option<String>,
    qa: Option<String>,
    resolution: Option<String>,
    see_also: Option<Strings>,
    severity: Option<String>,
    status: Option<String>,
    summary: Option<String>,
    target: Option<String>,
    url: Option<String>,
    version: Option<String>,
    whiteboard: Option<String>,
    custom_fields: IndexMap<String, CustomFieldValue>,
}

impl<'py> TryFrom<Kwargs<'py>> for Params {
    type Error = PyErr;

    fn try_from(mut kw: Kwargs<'py>) -> PyResult<Self> {
        let mut custom_fields: IndexMap<String, CustomFieldValue> =
            kw.take("custom_fields")?.unwrap_or_default();
        if let Some(cf_kwargs) = kw.take_prefixed("cf_")? {
            custom_fields.extend(cf_kwargs);
        }

        let params = Self {
            alias: kw.take("alias")?,
            assignee: kw.take("assignee")?,
            blocks: kw.take("blocks")?,
            cc: kw.take("cc")?,
            component: kw.take("component")?,
            depends: kw.take("depends")?,
            description: kw.take("description")?,
            flags: kw.take("flags")?,
            groups: kw.take("groups")?,
            keywords: kw.take("keywords")?,
            os: kw.take("os")?,
            platform: kw.take("platform")?,
            priority: kw.take("priority")?,
            product: kw.take("product")?,
            qa: kw.take("qa")?,
            resolution: kw.take("resolution")?,
            see_also: kw.take("see_also")?,
            severity: kw.take("severity")?,
            status: kw.take("status")?,
            summary: kw.take("summary")?,
            target: kw.take("target")?,
            url: kw.take("url")?,
            version: kw.take("version")?,
            whiteboard: kw.take("whiteboard")?,
            custom_fields,
        };

        kw.ensure_empty()?;

        Ok(params)
    }
}

impl Merge<Params> for Parameters {
    fn merge(&mut self, other: Params) {
        let params = Self {
            alias: other.alias.map(Into::into),
            assignee: other.assignee,
            blocks: other.blocks.map(Into::into),
            cc: other.cc.map(Into::into),
            component: other.component,
            depends: other.depends.map(Into::into),
            description: other.description,
            flags: other.flags.map(Into::into),
            groups: other.groups.map(Into::into),
            keywords: other.keywords.map(Into::into),
            os: other.os,
            platform: other.platform,
            priority: other.priority,
            product: other.product,
            qa: other.qa,
            resolution: other.resolution,
            see_also: other.see_also.map(Into::into),
            severity: other.severity,
            status: other.status,
            summary: other.summary,
            target: other.target,
            url: other.url,
            version: other.version,
            whiteboard: other.whiteboard,
            custom_fields: other
                .custom_fields
                .into_iter()
                .map(|(k, v)| (k, v.into()))
                .collect(),
        };

        self.merge(params)
    }
}

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Create a new bug.
    ///
    /// Keyword Args:
    ///     alias (str | list[str], optional): Unique alias or sequence of aliases for the bug.
    ///     assignee (str, optional): Login name of the user to assign the bug to.
    ///     blocks (int | list[int], optional): Bug ID(s) that this bug blocks.
    ///     cc (str | list[str], optional): User login name(s) to add to the CC list.
    ///     component (str, optional): Name of a valid component within the target product.
    ///     depends (int | list[int], optional): Bug ID(s) that this bug depends on.
    ///     description (str, optional): Initial detailed description (first comment) of the bug.
    ///     flags (str | list[str], optional): Flag change(s) to apply (e.g. ``"review+"`` or ``"needinfo?"``).
    ///     groups (str | list[str], optional): Group name(s) to put the bug into.
    ///     keywords (str | list[str], optional): Keyword(s) to attach to the bug.
    ///     os (str, optional): Operating system (e.g. ``"Linux"``, ``"All"``).
    ///     platform (str, optional): Hardware platform (e.g. ``"All"``, ``"PC"``).
    ///     priority (str, optional): Priority level (e.g. ``"Normal"``, ``"High"``).
    ///     product (str, optional): Name of the product the bug is being filed against.
    ///     qa (str, optional): Login name of the QA contact for the bug.
    ///     resolution (str, optional): Initial resolution if creating a closed bug (e.g. ``"FIXED"``).
    ///     see_also (str | list[str], optional): External URL(s) or bug reference(s) to link.
    ///     severity (str, optional): Severity level (e.g. ``"normal"``, ``"major"``, ``"enhancement"``).
    ///     status (str, optional): Initial bug status (defaults to the server's default status).
    ///     summary (str, optional): Brief one-line summary of the bug.
    ///     target (str, optional): Target milestone for the bug.
    ///     url (str, optional): URL associated with the bug.
    ///     version (str, optional): Product version the bug was found in.
    ///     whiteboard (str, optional): Status whiteboard text.
    ///     load_template (str | os.PathLike | list[str | os.PathLike], optional): Load parameters from TOML template file(s).
    ///     save_template (str | os.PathLike, optional): Save request parameters to a TOML template file.
    ///     custom_fields (Mapping[str, str | int | Sequence[str] | None], optional):
    ///         Mapping of custom field names (internal ``cf_*`` IDs or case-insensitive
    ///         display names) to values.
    ///     cf_* (str | int | Sequence[str] | None, optional): Custom field values
    ///         accepting a string, integer, sequence of strings, or ``None`` to clear fields.
    ///
    /// Returns:
    ///     int: The newly created bug ID.
    #[pyo3(signature = (**kwargs))]
    fn create<'py>(
        &self,
        py: Python<'py>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let mut request = self.0.create();

        // load parameters from templates
        let template = kwargs.take_templates(&mut request)?;

        // function parameters override template
        let params = Params::try_from(kwargs)?;
        request.params.merge(params);

        // save template if requested
        if let Some(template) = template {
            template.save(&request)?;
        }

        future_into_py(py, async move {
            let id = request.send().await?;
            Ok(id)
        })
    }
}
