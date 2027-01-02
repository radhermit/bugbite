use std::fmt;
use std::str::FromStr;

use itertools::Itertools;
use serde_with::{DeserializeFromStr, SerializeDisplay};
use winnow::combinator::{alt, eof, separated};
use winnow::error::{StrContext, StrContextValue};
use winnow::prelude::*;
use winnow::token::take_while;

use crate::Error;
use crate::traits::Parse;

use super::MaybeStdinVec;

/// Either a boolean existence check (`true`/`false`) or a comma-separated list of values.
#[derive(DeserializeFromStr, SerializeDisplay, Debug, PartialEq, Eq, Clone)]
pub enum ExistsOrValues<T> {
    /// Whether the field exists (`true` or 'false').
    Exists(bool),
    /// One or more comma-separated field values.
    Values(Vec<T>),
}

impl<T> ExistsOrValues<MaybeStdinVec<T>> {
    /// Flattens nested [`MaybeStdinVec`] items into a single [`Vec<T>`].
    pub fn flatten(self) -> ExistsOrValues<T> {
        match self {
            Self::Exists(value) => ExistsOrValues::Exists(value),
            Self::Values(values) => ExistsOrValues::Values(values.into_iter().flatten().collect()),
        }
    }
}

impl<T> ExistsOrValues<T>
where
    T: FromStr<Err: std::error::Error + Send + Sync + 'static>,
{
    /// Parses a single non-empty comma-delimited item using [`FromStr`].
    fn parse_item(input: &mut &str) -> ModalResult<T> {
        take_while(1.., |c| c != ',')
            .try_map(T::from_str)
            .parse_next(input)
    }
}

impl<T> Parse for ExistsOrValues<T>
where
    T: FromStr<Err: std::error::Error + Send + Sync + 'static>,
{
    fn parse(input: &mut &str) -> ModalResult<Self> {
        alt((
            ("true", eof).map(|_| Self::Exists(true)),
            ("false", eof).map(|_| Self::Exists(false)),
            separated(1.., Self::parse_item, ',').map(Self::Values),
        ))
        .context(StrContext::Expected(StrContextValue::Description(
            "boolean ('true' or 'false') or comma-separated values",
        )))
        .parse_next(input)
    }
}

impl<T> FromStr for ExistsOrValues<T>
where
    T: FromStr<Err: std::error::Error + Send + Sync + 'static>,
{
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        Self::parse_str(s)
            .map_err(|e| Error::InvalidValue(format!("invalid exists or values: {s}:\n{e}")))
    }
}

impl<T: fmt::Display> fmt::Display for ExistsOrValues<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Exists(value) => value.fmt(f),
            Self::Values(values) => values.iter().join(",").fmt(f),
        }
    }
}

#[cfg(test)]
impl<T> ExistsOrValues<T> {
    fn values<I: IntoIterator<Item = T>>(items: I) -> Self {
        Self::Values(items.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse() {
        // invalid for both numeric and string types
        for s in ["", ",", "a,,b"] {
            assert!(ExistsOrValues::<u32>::from_str(s).is_err());
            assert!(ExistsOrValues::<String>::from_str(s).is_err());
        }

        // invalid item type for u32, valid for String
        assert!(ExistsOrValues::<u32>::from_str("1,abc,3").is_err());
        assert_eq!(
            ExistsOrValues::<String>::from_str("1,abc,3").unwrap(),
            ExistsOrValues::values(["1", "abc", "3"].map(Into::into))
        );

        // Boolean existence variants
        assert_eq!(
            ExistsOrValues::<u32>::from_str("true").unwrap(),
            ExistsOrValues::Exists(true)
        );
        assert_eq!(
            ExistsOrValues::<u32>::from_str("false").unwrap(),
            ExistsOrValues::Exists(false)
        );

        // Single and comma-separated values
        assert_eq!(
            ExistsOrValues::<u32>::from_str("42").unwrap(),
            ExistsOrValues::values([42])
        );
        assert_eq!(
            ExistsOrValues::<u32>::from_str("1,2,3").unwrap(),
            ExistsOrValues::values([1, 2, 3])
        );

        // Comma-separated "true,false" falls back to Values instead of partial Exists match
        assert_eq!(
            ExistsOrValues::<String>::from_str("true,false").unwrap(),
            ExistsOrValues::values(["true", "false"].map(Into::into))
        );
    }

    #[test]
    fn display() {
        assert_eq!(ExistsOrValues::<u32>::Exists(true).to_string(), "true");
        assert_eq!(ExistsOrValues::<u32>::Exists(false).to_string(), "false");
        assert_eq!(ExistsOrValues::values([42]).to_string(), "42");
        assert_eq!(ExistsOrValues::values([1, 2, 3]).to_string(), "1,2,3");
    }

    #[test]
    fn flatten() {
        // Exists variant passes through unchanged
        let exists: ExistsOrValues<MaybeStdinVec<u32>> = ExistsOrValues::Exists(true);
        assert_eq!(exists.flatten(), ExistsOrValues::Exists(true));

        // Values variant flattens nested MaybeStdinVec items into a single Vec
        let values: ExistsOrValues<MaybeStdinVec<u32>> = "1,2,3".parse().unwrap();
        assert_eq!(values.flatten(), ExistsOrValues::values([1, 2, 3]));
    }
}
