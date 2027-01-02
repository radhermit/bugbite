use std::fmt;
use std::ops::{Deref, DerefMut};
use std::str::FromStr;

use itertools::Itertools;
use serde_with::{DeserializeFromStr, SerializeDisplay};

use crate::Error;

/// Comma-separated value support.
#[derive(DeserializeFromStr, SerializeDisplay, Debug, PartialEq, Eq, Clone)]
pub struct Csv<T: fmt::Display + FromStr>(Vec<T>);

impl<T: fmt::Display + FromStr> Csv<T> {
    /// Convert into the vector of comma-separated values.
    pub fn into_inner(self) -> Vec<T> {
        self.0
    }
}

impl<T: fmt::Display + FromStr> Default for Csv<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: fmt::Display + FromStr> From<Vec<T>> for Csv<T> {
    fn from(values: Vec<T>) -> Self {
        Self(values)
    }
}

impl<T: fmt::Display + FromStr> FromIterator<T> for Csv<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl<T> FromStr for Csv<T>
where
    T: fmt::Display + FromStr,
    T::Err: fmt::Display,
{
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        let values: Vec<_> = s
            .split(',')
            .filter(|x| !x.is_empty())
            .map(|x| {
                x.parse()
                    .map_err(|e| Error::InvalidValue(format!("{x}: {e}")))
            })
            .try_collect()?;

        Ok(Self(values))
    }
}

impl<T: fmt::Display + FromStr> fmt::Display for Csv<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0.iter().join(","))
    }
}

impl<T: fmt::Display + FromStr> IntoIterator for Csv<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a, T: fmt::Display + FromStr> IntoIterator for &'a Csv<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<T: fmt::Display + FromStr> Deref for Csv<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T: fmt::Display + FromStr> DerefMut for Csv<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}

impl<T, U> PartialEq<Vec<U>> for Csv<T>
where
    T: fmt::Display + FromStr + PartialEq<U>,
{
    fn eq(&self, other: &Vec<U>) -> bool {
        &self.0 == other
    }
}

impl<T, U> PartialEq<Csv<U>> for Vec<T>
where
    U: fmt::Display + FromStr,
    T: PartialEq<U>,
{
    fn eq(&self, other: &Csv<U>) -> bool {
        self == &other.0
    }
}

impl<T, U> PartialEq<[U]> for Csv<T>
where
    T: fmt::Display + FromStr + PartialEq<U>,
{
    fn eq(&self, other: &[U]) -> bool {
        self.0 == other
    }
}

impl<T, U> PartialEq<Csv<U>> for [T]
where
    U: fmt::Display + FromStr,
    T: PartialEq<U>,
{
    fn eq(&self, other: &Csv<U>) -> bool {
        self == other.0.as_slice()
    }
}

impl<T, U, const N: usize> PartialEq<[U; N]> for Csv<T>
where
    T: fmt::Display + FromStr + PartialEq<U>,
{
    fn eq(&self, other: &[U; N]) -> bool {
        self.0 == other
    }
}

impl<T, U, const N: usize> PartialEq<Csv<U>> for [T; N]
where
    U: fmt::Display + FromStr,
    T: PartialEq<U>,
{
    fn eq(&self, other: &Csv<U>) -> bool {
        self.as_slice() == other.0.as_slice()
    }
}

#[cfg(test)]
mod tests {
    use crate::test::assert_ordered_eq;

    use super::*;

    #[test]
    fn parse_and_display() {
        // string values
        for (value, parsed, display) in [
            ("", vec![], ""),
            (",", vec![], ""),
            (",,", vec![], ""),
            ("a", vec!["a"], "a"),
            ("a,b", vec!["a", "b"], "a,b"),
        ] {
            let csv: Csv<String> = value.parse().unwrap();
            assert_eq!(csv, parsed);
            assert_eq!(parsed, csv);
            assert_eq!(csv, *parsed.as_slice());
            assert_eq!(csv.to_string(), display);
            assert_eq!(csv.into_inner(), parsed);
        }

        // number values
        for (value, parsed, display) in [
            ("", vec![], ""),
            ("1", vec![1], "1"),
            ("1,2", vec![1, 2], "1,2"),
        ] {
            let csv: Csv<u64> = value.parse().unwrap();
            assert_eq!(csv, parsed);
            assert_eq!(parsed, csv);
            assert_eq!(csv, *parsed.as_slice());
            assert_eq!(csv.to_string(), display);
            assert_eq!(csv.into_inner(), parsed);
        }

        // invalid values
        for value in ["a", "1,a", "."] {
            assert!(value.parse::<Csv<u64>>().is_err());
        }
    }

    #[test]
    fn conversions_and_defaults() {
        let empty = Csv::<u64>::default();
        assert!(empty.is_empty());
        assert_eq!(empty, [0u64; 0]);

        let from_vec = Csv::from(vec![1u64, 2, 3]);
        let collected: Csv<u64> = [1, 2, 3].into_iter().collect();
        assert_eq!(from_vec, collected);
        assert_eq!(collected, [1, 2, 3]);
        assert_eq!([1, 2, 3], collected);
    }

    #[test]
    fn deref_and_deref_mut() {
        let mut csv: Csv<String> = "a,b".parse().unwrap();
        // immutable deref
        assert_eq!(csv, ["a", "b"]);
        assert_eq!(csv.len(), 2);
        // mutable deref
        csv[1] = "c".to_string();
        assert_eq!(csv, ["a", "c"]);
    }

    #[test]
    fn into_iter() {
        let csv: Csv<u64> = "1,2,3".parse().unwrap();
        assert_ordered_eq!((&csv).into_iter(), &[1, 2, 3]);
        assert_ordered_eq!(csv.into_iter(), [1, 2, 3]);
    }
}
