use std::fmt;
use std::ops::{Deref, DerefMut};
use std::str::FromStr;

use crate::Error;

mod exists;
pub use exists::ExistsOrValues;
mod csv;
pub use csv::Csv;
pub(crate) mod maybe_stdin;
pub use maybe_stdin::{MaybeStdin, MaybeStdinVec};

/// Argument that pulls from standard input when "-" or uses comma-separated values.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum CsvOrStdin<T: fmt::Display + FromStr> {
    Csv(Csv<T>),
    Stdin(MaybeStdinVec<T>),
}

impl<T: fmt::Display + FromStr> CsvOrStdin<T> {
    /// Convert into the vector of values.
    pub fn into_inner(self) -> Vec<T> {
        match self {
            Self::Csv(x) => x.into_inner(),
            Self::Stdin(x) => x.into_inner(),
        }
    }
}

impl<T: fmt::Display + FromStr> Deref for CsvOrStdin<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        match self {
            Self::Csv(x) => x,
            Self::Stdin(x) => x,
        }
    }
}

impl<T: fmt::Display + FromStr> DerefMut for CsvOrStdin<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        match self {
            Self::Csv(x) => x,
            Self::Stdin(x) => x,
        }
    }
}

impl<T> FromStr for CsvOrStdin<T>
where
    T: fmt::Display + FromStr,
    T::Err: fmt::Display,
{
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        if s == "-" {
            Ok(Self::Stdin(
                s.parse().map_err(|e| Error::InvalidValue(format!("{e}")))?,
            ))
        } else {
            Ok(Self::Csv(s.parse()?))
        }
    }
}

impl<T: fmt::Display + FromStr> IntoIterator for CsvOrStdin<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        match self {
            Self::Csv(x) => x.into_iter(),
            Self::Stdin(x) => x.into_iter(),
        }
    }
}

impl<'a, T: fmt::Display + FromStr> IntoIterator for &'a CsvOrStdin<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T, U> PartialEq<Vec<U>> for CsvOrStdin<T>
where
    T: fmt::Display + FromStr + PartialEq<U>,
{
    fn eq(&self, other: &Vec<U>) -> bool {
        self.deref() == other.as_slice()
    }
}

impl<T, U> PartialEq<CsvOrStdin<U>> for Vec<T>
where
    U: fmt::Display + FromStr,
    T: PartialEq<U>,
{
    fn eq(&self, other: &CsvOrStdin<U>) -> bool {
        self.as_slice() == other.deref()
    }
}

impl<T, U> PartialEq<[U]> for CsvOrStdin<T>
where
    T: fmt::Display + FromStr + PartialEq<U>,
{
    fn eq(&self, other: &[U]) -> bool {
        self.deref() == other
    }
}

impl<T, U> PartialEq<CsvOrStdin<U>> for [T]
where
    U: fmt::Display + FromStr,
    T: PartialEq<U>,
{
    fn eq(&self, other: &CsvOrStdin<U>) -> bool {
        self == other.deref()
    }
}

impl<T, U, const N: usize> PartialEq<[U; N]> for CsvOrStdin<T>
where
    T: fmt::Display + FromStr + PartialEq<U>,
{
    fn eq(&self, other: &[U; N]) -> bool {
        self.deref() == other.as_slice()
    }
}

impl<T, U, const N: usize> PartialEq<CsvOrStdin<U>> for [T; N]
where
    U: fmt::Display + FromStr,
    T: PartialEq<U>,
{
    fn eq(&self, other: &CsvOrStdin<U>) -> bool {
        self.as_slice() == other.deref()
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::test::assert_ordered_eq;

    use super::*;

    #[test]
    fn csv_variant() {
        let mut val: CsvOrStdin<u64> = "1,2,3".parse().unwrap();
        assert_eq!(val, [1, 2, 3]);
        assert_eq!([1, 2, 3], val);
        assert_eq!(val, vec![1, 2, 3]);
        assert_eq!(vec![1, 2, 3], val);
        assert_eq!(&val[..], &[1, 2, 3]);
        assert_eq!(val.len(), 3);

        // DerefMut
        val[1] = 20;
        assert_eq!(val, [1, 20, 3]);

        // IntoIterator (by ref and by value)
        assert_ordered_eq!((&val).into_iter(), &[1, 20, 3]);
        assert_ordered_eq!(val.clone().into_iter(), [1, 20, 3]);
        assert_eq!(val.into_inner(), [1, 20, 3]);

        // Invalid CSV item propagates Error::InvalidValue
        assert!("1,bad".parse::<CsvOrStdin<u64>>().is_err());
    }

    #[test]
    fn stdin_variant() {
        // Multi-line + comma-separated reader input
        let stdin_vec = MaybeStdinVec::<u64>::from_reader(Cursor::new("1,2\n3\n")).unwrap();
        let mut val = CsvOrStdin::Stdin(stdin_vec);
        assert_eq!(val, [1, 2, 3]);
        assert_eq!([1, 2, 3], val);
        assert_eq!(val, vec![1, 2, 3]);

        // DerefMut
        val[0] = 10;
        assert_eq!(val, [10, 2, 3]);

        // IntoIterator (by ref and by value)
        assert_ordered_eq!((&val).into_iter(), &[10, 2, 3]);
        assert_ordered_eq!(val.clone().into_iter(), [10, 2, 3]);
        assert_eq!(val.into_inner(), [10, 2, 3]);

        // Parse error from stdin reader
        assert!(MaybeStdinVec::<u64>::from_reader(Cursor::new("1,bad\n")).is_err());
    }
}
