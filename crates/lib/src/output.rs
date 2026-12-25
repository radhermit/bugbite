use std::borrow::Cow;
use std::cmp::Ordering;
use std::io::{self, IsTerminal, Write};
use std::sync::LazyLock;

use crossterm::terminal;
use futures_util::{Stream, TryStreamExt, pin_mut};
use itertools::Itertools;
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use crate::traits::RenderSearch;
use crate::utils::is_terminal;

/// Return the terminal width in columns.
///
/// Checks the `COLUMNS` environment variable first, falling back to the
/// detected terminal size or 90 columns if unavailable.
pub fn columns() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|s| s.parse().ok())
        .or_else(|| terminal::size().map(|(cols, _)| cols.into()).ok())
        .unwrap_or(90)
}

// indentation for text-wrapping header field values
pub(crate) static INDENT: LazyLock<String> = LazyLock::new(|| " ".repeat(15));

/// Output message when at least one level of verbosity is enabled.
#[macro_export]
macro_rules! verbose {
    ($dst:expr, $($arg:tt)+) => {
        if tracing::enabled!(tracing::Level::INFO) {
            writeln!($dst, $($arg)+)
        } else {
            Ok(())
        }
    };
}
pub use verbose;

/// Render an item for output to the terminal.
pub trait Render {
    fn render<W: Write + ?Sized>(&self, f: &mut W, width: usize) -> io::Result<()>;
}

/// Implement std::fmt::Display trait for given types using the Render trait.
#[macro_export]
macro_rules! impl_render_display {
    ($($type:ty),+) => {$(
        impl std::fmt::Display for $type {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                let mut buf = vec![];
                Render::render(self, &mut buf, columns()).unwrap();
                let s = String::from_utf8(buf).unwrap();
                s.fmt(f)
            }
        }
    )+};
}
pub(crate) use impl_render_display;

/// Truncate a string to the requested width of graphemes.
pub(crate) fn truncate(data: &str, width: usize) -> Cow<'_, str> {
    if data.len() > width {
        let mut iter = UnicodeSegmentation::graphemes(data, true).take(columns());
        Cow::Owned(iter.join(""))
    } else {
        Cow::Borrowed(data)
    }
}

/// Output an iterable field in truncated list format.
pub(crate) fn truncated_list<W, I>(f: &mut W, name: &str, data: I, width: usize) -> io::Result<()>
where
    W: Write + ?Sized,
    I: IntoIterator,
    I::IntoIter: ExactSizeIterator,
    I::Item: std::fmt::Display,
{
    let mut values = data.into_iter();
    match values.len().cmp(&1) {
        Ordering::Equal => {
            let value = values.next().unwrap();
            let line = format!("{name:<12} : {value}");
            writeln!(f, "{}", truncate(&line, width))?;
        }
        Ordering::Greater => {
            writeln!(f, "{name:<12} :")?;
            for value in values {
                let line = format!("  {value}");
                writeln!(f, "{}", truncate(&line, width))?;
            }
        }
        Ordering::Less => (),
    }

    Ok(())
}

/// Output an iterable field in wrapped CSV format.
pub(crate) fn wrapped_csv<I, W>(f: &mut W, name: &str, data: I, width: usize) -> io::Result<()>
where
    I: IntoIterator,
    I::Item: std::fmt::Display,
    W: Write + ?Sized,
{
    let rendered = data.into_iter().join(", ");
    if !rendered.is_empty() {
        if rendered.len() + 15 <= width {
            writeln!(f, "{name:<12} : {rendered}")?;
        } else {
            let options = textwrap::Options::new(width - 15).subsequent_indent(&INDENT);
            let wrapped = textwrap::wrap(&rendered, &options);
            writeln!(f, "{name:<12} : {}", wrapped.iter().join("\n"))?;
        }
    }
    Ok(())
}

macro_rules! output_field {
    ($f:expr, $name:expr, $value:expr, $width:expr) => {
        if let Some(value) = $value {
            let line = format!("{:<12} : {value}", $name);
            let data = $crate::output::truncate(&line, $width);
            writeln!($f, "{data}")?;
        }
    };
}
pub(crate) use output_field;

macro_rules! output_field_wrapped {
    ($f:expr, $name:expr, $value:expr, $width:expr) => {
        if let Some(value) = $value {
            let options =
                textwrap::Options::new($width - 15).subsequent_indent(&$crate::output::INDENT);
            let mut wrapped = textwrap::wrap(value, &options).into_iter();
            let data = itertools::Itertools::join(&mut wrapped, "\n");
            writeln!($f, "{:<12} : {data}", $name)?;
        }
    };
}
pub(crate) use output_field_wrapped;

pub async fn render_search<I, V, T, W>(
    f: &mut W,
    items: I,
    fields: &[T],
    json: bool,
) -> crate::Result<()>
where
    I: Stream<Item = crate::Result<V>>,
    V: RenderSearch<T> + Serialize,
    W: Write + ?Sized,
{
    let mut count = 0;

    pin_mut!(items);
    while let Some(item) = items.try_next().await? {
        count += 1;
        if json {
            let data = serde_json::to_string(&item).expect("failed serializing item");
            writeln!(f, "{data}")?;
        } else {
            let line = item.render(fields);
            if !line.is_empty() {
                let data = truncate(&line, columns());
                writeln!(f, "{data}")?;
            }
        }
    }

    if count > 0 {
        verbose!(f, " * {count} found")?;
    }

    Ok(())
}

pub fn render_items<'a, I, T, W>(f: &mut W, items: I) -> crate::Result<()>
where
    I: IntoIterator<Item = &'a T>,
    T: Render + 'a,
    W: IsTerminal + Write + ?Sized,
{
    // text wrap width
    let columns = columns();
    let width = if is_terminal!(f) && (50..=90).contains(&columns) {
        columns
    } else {
        90
    };

    for item in items {
        writeln!(f, "{}", "=".repeat(width))?;
        item.render(f, width)?;
    }

    Ok(())
}

/// Format and write non-empty custom field key-value pairs to the output writer.
///
/// Renders scalar values (`String`, `Number`, `Bool`) via [`output_field!`] and
/// string arrays as wrapped comma-separated lists via [`wrapped_csv`], skipping
/// `Null`, empty strings, and empty arrays.
pub(crate) fn output_custom_fields<'a, W, I, K>(
    f: &mut W,
    custom_fields: I,
    width: usize,
) -> io::Result<()>
where
    W: Write + ?Sized,
    I: IntoIterator<Item = (K, &'a serde_json::Value)>,
    K: AsRef<str>,
{
    for (name, value) in custom_fields {
        let name = name.as_ref();
        match value {
            serde_json::Value::String(value) if !value.is_empty() => {
                output_field!(f, name, Some(value), width);
            }
            serde_json::Value::Array(values) => {
                let values: Vec<_> = values.iter().filter_map(|v| v.as_str()).collect();
                if !values.is_empty() {
                    wrapped_csv(f, name, &values, width)?;
                }
            }
            serde_json::Value::Number(value) => {
                output_field!(f, name, Some(value), width);
            }
            serde_json::Value::Bool(value) => {
                output_field!(f, name, Some(value), width);
            }
            _ => (),
        }
    }
    Ok(())
}
