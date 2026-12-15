use std::fmt;
use std::ops::RangeBounds;
use std::str::FromStr;

use base64::prelude::*;
use serde::Serialize;
use serde_with::{DeserializeFromStr, SerializeDisplay, skip_serializing_none};
use strum::{Display, EnumIter, EnumString, IntoEnumIterator, IntoStaticStr};
use winnow::combinator::{alt, opt};
use winnow::error::{
    AddContext, ContextError, ErrMode, FromExternalError, StrContext, StrContextValue,
};
use winnow::prelude::*;
use winnow::token::{rest, take_until};

use crate::Error;
use crate::traits::{Contains, Parse};

/// Raw binary data encoded as Base64.
#[derive(DeserializeFromStr, SerializeDisplay, Default, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Base64(pub(crate) Vec<u8>);

impl FromStr for Base64 {
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        let data = BASE64_STANDARD
            .decode(s)
            .map_err(|e| Error::InvalidValue(format!("failed decoding base64 data: {e}")))?;
        Ok(Self(data))
    }
}

impl fmt::Display for Base64 {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", BASE64_STANDARD.encode(&self.0))
    }
}

impl AsRef<[u8]> for Base64 {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Base64 {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

macro_rules! stringify {
    ($field:expr) => {
        if let Some(value) = $field.as_ref() {
            value.to_string()
        } else {
            "None".to_string()
        }
    };
}
pub(crate) use stringify;

/// Comparison operator symbols (ordered longest-first for prefix matching).
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString, Display, EnumIter, IntoStaticStr)]
pub enum Op {
    #[strum(serialize = "<=")]
    LessOrEqual,
    #[strum(serialize = ">=")]
    GreaterOrEqual,
    #[strum(serialize = "!=")]
    NotEqual,
    #[strum(serialize = "<")]
    Less,
    #[strum(serialize = ">")]
    Greater,
    #[strum(serialize = "=")]
    Equal,
}

impl Op {
    /// Wraps `value` in the corresponding [`RangeOp`] variant.
    pub fn with_value<T: Eq>(self, value: T) -> RangeOp<T> {
        match self {
            Self::Less => RangeOp::Less(value),
            Self::LessOrEqual => RangeOp::LessOrEqual(value),
            Self::Equal => RangeOp::Equal(value),
            Self::NotEqual => RangeOp::NotEqual(value),
            Self::GreaterOrEqual => RangeOp::GreaterOrEqual(value),
            Self::Greater => RangeOp::Greater(value),
        }
    }
}

impl Parse for Op {
    fn parse(input: &mut &str) -> ModalResult<Self> {
        // Save the starting stream position so any error caret points to the beginning of the token.
        let checkpoint = input.checkpoint();

        // Try matching each operator symbol in declaration order (longest symbols first).
        for op in Self::iter() {
            let symbol: &'static str = op.into();
            if let Some(rest) = input.strip_prefix(symbol) {
                // Advance the stream past the matched operator and return the corresponding variant.
                *input = rest;
                return Ok(op);
            }
        }

        // No operator matched: build a backtracking error listing every valid operator symbol.
        let err = ErrMode::Backtrack(ContextError::new());
        Err(Self::iter().fold(err, |acc, op| {
            acc.add_context(
                input,
                &checkpoint,
                StrContext::Expected(StrContextValue::StringLiteral(op.into())),
            )
        }))
    }
}

/// A single value, comparison operator filter, or range interval.
#[derive(DeserializeFromStr, SerializeDisplay, Debug, PartialEq, Eq, Clone)]
pub enum RangeOrValue<T: Eq> {
    /// A single-bound comparison filter (e.g., `<=1w`, `>10`).
    RangeOp(RangeOp<T>),
    /// A bounded or unbounded range interval (e.g., `1..5`, `..10`).
    Range(Range<T>),
    /// An exact value.
    Value(T),
}

impl<T> RangeOrValue<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    /// Returns `true` if `item` is contained within the range.
    pub fn matches<V>(&self, item: &V) -> bool
    where
        T: PartialEq<V>,
        T: PartialOrd<V>,
        V: PartialOrd<T>,
    {
        match self {
            Self::Value(value) => value == item,
            Self::RangeOp(value) => value.matches(item),
            Self::Range(value) => value.matches(item),
        }
    }

    /// Parses an exact [`RangeOrValue::Value`].
    fn parse_value(input: &mut &str) -> ModalResult<T> {
        rest.verify(|v: &&str| !v.is_empty())
            .try_map(T::from_str)
            .parse_next(input)
    }
}

impl<T> Parse for RangeOrValue<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    fn parse(input: &mut &str) -> ModalResult<Self> {
        alt((
            RangeOp::parse.map(Self::RangeOp),
            Range::parse.map(Self::Range),
            Self::parse_value.map(Self::Value),
        ))
        .context(StrContext::Expected(StrContextValue::Description(
            "range operator (e.g., <=1), or range (e.g., 1..5), or value",
        )))
        .parse_next(input)
    }
}

impl<T> FromStr for RangeOrValue<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        Self::parse_str(s)
            .map_err(|e| Error::InvalidValue(format!("invalid range or value: {s}:\n{e}")))
    }
}

impl<T: fmt::Display + Eq> fmt::Display for RangeOrValue<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Value(value) => value.fmt(f),
            Self::RangeOp(value) => value.fmt(f),
            Self::Range(value) => value.fmt(f),
        }
    }
}

impl From<i64> for RangeOrValue<i64> {
    fn from(value: i64) -> Self {
        Self::Value(value)
    }
}

impl From<u64> for RangeOrValue<u64> {
    fn from(value: u64) -> Self {
        Self::Value(value)
    }
}

impl<T: Eq> From<std::ops::Range<T>> for RangeOrValue<T> {
    fn from(value: std::ops::Range<T>) -> Self {
        Self::Range(Range::Range(value))
    }
}

impl<T: Eq> From<std::ops::RangeInclusive<T>> for RangeOrValue<T> {
    fn from(value: std::ops::RangeInclusive<T>) -> Self {
        Self::Range(Range::Inclusive(value))
    }
}

impl<T: Eq> From<std::ops::RangeTo<T>> for RangeOrValue<T> {
    fn from(value: std::ops::RangeTo<T>) -> Self {
        Self::Range(Range::To(value))
    }
}

impl<T: Eq> From<std::ops::RangeToInclusive<T>> for RangeOrValue<T> {
    fn from(value: std::ops::RangeToInclusive<T>) -> Self {
        Self::Range(Range::ToInclusive(value))
    }
}

impl<T: Eq> From<std::ops::RangeFrom<T>> for RangeOrValue<T> {
    fn from(value: std::ops::RangeFrom<T>) -> Self {
        Self::Range(Range::From(value))
    }
}

impl<T: Eq> From<std::ops::RangeFull> for RangeOrValue<T> {
    fn from(value: std::ops::RangeFull) -> Self {
        Self::Range(Range::Full(value))
    }
}

#[derive(DeserializeFromStr, SerializeDisplay, Debug, PartialEq, Eq, Clone)]
pub enum RangeOp<T: Eq> {
    /// Strictly less than (`<value`).
    Less(T),
    /// Less than or equal to (`<=value`).
    LessOrEqual(T),
    /// Equal to (`=value`).
    Equal(T),
    /// Not equal to (`!=value`).
    NotEqual(T),
    /// Greater than or equal to (`>=value`).
    GreaterOrEqual(T),
    /// Strictly greater than (`>value`).
    Greater(T),
}

impl<T: Eq> RangeOp<T> {
    /// Returns the comparison operator and inner value.
    fn as_parts(&self) -> (Op, &T) {
        match self {
            Self::Less(v) => (Op::Less, v),
            Self::LessOrEqual(v) => (Op::LessOrEqual, v),
            Self::Equal(v) => (Op::Equal, v),
            Self::NotEqual(v) => (Op::NotEqual, v),
            Self::GreaterOrEqual(v) => (Op::GreaterOrEqual, v),
            Self::Greater(v) => (Op::Greater, v),
        }
    }

    /// Returns `true` if `item` is contained within the range.
    pub fn matches<V>(&self, item: &V) -> bool
    where
        T: PartialEq<V>,
        T: PartialOrd<V>,
        V: PartialOrd<T>,
    {
        match self {
            Self::Less(value) => item < value,
            Self::LessOrEqual(value) => item <= value,
            Self::Equal(value) => item == value,
            Self::NotEqual(value) => item != value,
            Self::GreaterOrEqual(value) => item >= value,
            Self::Greater(value) => item > value,
        }
    }
}

impl<T> Parse for RangeOp<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    fn parse(input: &mut &str) -> ModalResult<Self> {
        let op = Op::parse.parse_next(input)?;
        let value = rest
            .verify(|v: &&str| !v.is_empty())
            .try_map(T::from_str)
            .parse_next(input)?;
        Ok(op.with_value(value))
    }
}

impl<T> FromStr for RangeOp<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        Self::parse_str(s).map_err(|e| Error::InvalidValue(format!("invalid range op: {s}:\n{e}")))
    }
}

impl<T: fmt::Display + Eq> fmt::Display for RangeOp<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (op, value) = self.as_parts();
        write!(f, "{op}{value}")
    }
}

/// A bounded or unbounded interval parsed from Rust range syntax
/// (e.g., `0..1`, `0..=1`, `..1`, `0..`, `..`).
#[derive(DeserializeFromStr, SerializeDisplay, Debug, PartialEq, Eq, Clone)]
pub enum Range<T: Eq> {
    /// Half-open range (`start..end`).
    Range(std::ops::Range<T>),
    /// Closed range (`start..=end`).
    Inclusive(std::ops::RangeInclusive<T>),
    /// Half-open range bounded only above (`..end`).
    To(std::ops::RangeTo<T>),
    /// Closed range bounded only above (`..=end`).
    ToInclusive(std::ops::RangeToInclusive<T>),
    /// Range bounded only below (`start..`).
    From(std::ops::RangeFrom<T>),
    /// Unbounded range (`..`).
    Full(std::ops::RangeFull),
}

impl<T> Range<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    /// Returns `true` if `item` is contained within the range.
    pub fn matches<V>(&self, item: &V) -> bool
    where
        T: PartialEq<V>,
        T: PartialOrd<V>,
        V: PartialOrd<T>,
    {
        match self {
            Self::Range(r) => r.contains(item),
            Self::Inclusive(r) => r.contains(item),
            Self::To(r) => r.contains(item),
            Self::ToInclusive(r) => r.contains(item),
            Self::From(r) => r.contains(item),
            Self::Full(r) => r.contains(item),
        }
    }

    /// Parses an optional range bound slice using `T::from_str`, preserving any underlying error cause.
    fn parse_bound(input: &mut &str, raw: &str) -> Result<Option<T>, ErrMode<ContextError>> {
        if raw.is_empty() {
            Ok(None)
        } else {
            raw.parse::<T>()
                .map(Some)
                .map_err(|e| ErrMode::from_external_error(input, e))
        }
    }
}

impl<T> Parse for Range<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    fn parse(input: &mut &str) -> ModalResult<Self> {
        let checkpoint = input.checkpoint();

        // Consume everything before `..` as the optional start bound.
        let start_str = take_until(0.., "..")
            .context(StrContext::Expected(StrContextValue::StringLiteral("..")))
            .parse_next(input)?;

        // Consume `..` and check for an optional `=` (inclusive upper bound).
        "..".parse_next(input)?;
        let inclusive = opt('=').parse_next(input)?.is_some();

        // Consume the remaining input as the optional end bound.
        let end_str = rest.parse_next(input)?;

        // Parse start and end bounds if they exist.
        let start = Self::parse_bound(input, start_str)?;
        let end = Self::parse_bound(input, end_str)?;

        match (start, inclusive, end) {
            (Some(start), false, Some(finish)) => {
                if start != finish {
                    Ok(Self::Range(start..finish))
                } else {
                    Err(ErrMode::Backtrack(ContextError::new()).add_context(
                        input,
                        &checkpoint,
                        StrContext::Expected(StrContextValue::Description("non-empty range")),
                    ))
                }
            }
            (Some(start), true, Some(finish)) => Ok(Self::Inclusive(start..=finish)),
            (None, false, Some(finish)) => Ok(Self::To(..finish)),
            (None, true, Some(finish)) => Ok(Self::ToInclusive(..=finish)),
            (Some(start), false, None) => Ok(Self::From(start..)),
            (None, false, None) => Ok(Self::Full(..)),
            // `start..=` and `..=` without an end bound are invalid range syntax.
            (_, true, None) => Err(ErrMode::Backtrack(ContextError::new())),
        }
    }
}

impl<T> FromStr for Range<T>
where
    T: FromStr + Eq,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        Self::parse_str(s).map_err(|e| Error::InvalidValue(format!("invalid range: {s}:\n{e}")))
    }
}

impl<T: fmt::Display + Eq> fmt::Display for Range<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Range(r) => write!(f, "{}..{}", r.start, r.end),
            Self::Inclusive(r) => write!(f, "{}..={}", r.start(), r.end()),
            Self::To(r) => write!(f, "..{}", r.end),
            Self::ToInclusive(r) => write!(f, "..={}", r.end),
            Self::From(r) => write!(f, "{}..", r.start),
            Self::Full(_) => write!(f, ".."),
        }
    }
}

/// Return true if a type contains a given object, otherwise false.
impl<T: PartialOrd + Eq> Contains<T> for Range<T> {
    fn contains(&self, obj: &T) -> bool {
        match self {
            Self::Range(r) => r.contains(obj),
            Self::Inclusive(r) => r.contains(obj),
            Self::To(r) => r.contains(obj),
            Self::ToInclusive(r) => r.contains(obj),
            Self::From(r) => r.contains(obj),
            Self::Full(r) => r.contains(obj),
        }
    }
}

/// Modification operation for set-based fields.
#[derive(DeserializeFromStr, SerializeDisplay, Debug, Eq, PartialEq, Clone)]
pub enum SetChange<T> {
    /// Add an item (`+value`).
    Add(T),
    /// Remove an item (`-value`).
    Remove(T),
    /// Replace the set with an item (`=value` or `value`).
    Set(T),
}

impl<T> Parse for SetChange<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    fn parse(input: &mut &str) -> ModalResult<Self> {
        let prefix = opt(alt(('+', '-', '=')))
            .context(StrContext::Expected(StrContextValue::Description(
                "optional '+', '-', or '=' prefix",
            )))
            .parse_next(input)?;

        let value = rest.try_map(T::from_str).parse_next(input)?;

        match prefix {
            Some('+') => Ok(Self::Add(value)),
            Some('-') => Ok(Self::Remove(value)),
            Some('=') | None => Ok(Self::Set(value)),
            Some(_) => unreachable!(),
        }
    }
}

impl<T> FromStr for SetChange<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        Self::parse_str(s)
            .map_err(|e| Error::InvalidValue(format!("failed parsing change: {s}:\n{e}")))
    }
}

impl<T: fmt::Display> fmt::Display for SetChange<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Add(value) => write!(f, "+{value}"),
            Self::Remove(value) => write!(f, "-{value}"),
            Self::Set(value) => value.fmt(f),
        }
    }
}

/// Accumulated additions, removals, and replacements for a set-based field.
#[skip_serializing_none]
#[derive(Serialize, Debug, Default, PartialEq, Eq, Clone)]
pub struct SetChanges<T> {
    /// Items to add to the set.
    pub add: Option<Vec<T>>,
    /// Items to remove from the set.
    pub remove: Option<Vec<T>>,
    /// Items to overwrite the entire set with.
    pub set: Option<Vec<T>>,
}

impl<'a, T: FromStr> FromIterator<&'a SetChange<T>> for SetChanges<&'a T> {
    fn from_iter<I: IntoIterator<Item = &'a SetChange<T>>>(iterable: I) -> Self {
        let (mut add, mut remove, mut set) = (vec![], vec![], vec![]);
        for change in iterable {
            match change {
                SetChange::Add(value) => add.push(value),
                SetChange::Remove(value) => remove.push(value),
                SetChange::Set(value) => set.push(value),
            }
        }

        let set = if !set.is_empty() || (add.is_empty() && remove.is_empty()) {
            Some(set)
        } else {
            None
        };

        Self {
            add: Some(add),
            remove: Some(remove),
            set,
        }
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::*;

    #[test]
    fn parse_nested_range_error_chain() {
        // 1. Range<u32> -> ParseIntError
        let err = Range::<u32>::from_str("10..not_a_number").unwrap_err();
        assert_eq!(
            err.to_string(),
            indoc! {"
                invalid range: 10..not_a_number:
                10..not_a_number
                                ^
                invalid digit found in string
            "}
            .trim()
        );

        // 2. Nested RangeOrValue -> Range<u32> -> ParseIntError
        let err = RangeOrValue::<Range<u32>>::from_str("10..not_a_number").unwrap_err();
        assert_eq!(
            err.to_string(),
            indoc! {"
                invalid range or value: 10..not_a_number:
                10..not_a_number
                ^
                expected range operator (e.g., <=1), or range (e.g., 1..5), or value
                invalid range: 10..not_a_number:
                10..not_a_number
                                ^
                invalid digit found in string
            "}
            .trim()
        );
    }
}
