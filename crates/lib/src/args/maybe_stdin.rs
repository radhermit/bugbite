// This is clap-stdin (https://crates.io/crates/clap-stdin) with the addition of
// MaybeStdinVec to read stdin lines into a vector and other changes.
//
// Copyright (c) Matthew Wood
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

use std::fmt;
use std::io::{self, IsTerminal, read_to_string};
use std::ops::{Deref, DerefMut};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) static STDIN_HAS_BEEN_USED: AtomicBool = AtomicBool::new(false);

#[derive(thiserror::Error, Debug)]
pub enum StdinError {
    #[error("stdin argument used more than once")]
    StdInRepeatedUse,
    #[error("stdin is a terminal")]
    StdinIsTerminal,
    #[error(transparent)]
    StdIn(#[from] io::Error),
    #[error("{0}")]
    FromStr(String),
}

/// Source of the value contents will be either from `stdin` or a CLI arg provided value
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Source {
    Stdin(String),
    Arg(String),
}

impl Source {
    fn from_reader<R: io::Read>(mut reader: R, is_tty: bool) -> Result<Self, StdinError> {
        if is_tty {
            return Err(StdinError::StdinIsTerminal);
        }
        let input = read_to_string(&mut reader)?;
        Ok(Self::Stdin(input.trim().to_string()))
    }
}

impl FromStr for Source {
    type Err = StdinError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "-" => {
                if STDIN_HAS_BEEN_USED.load(Ordering::Acquire) {
                    return Err(StdinError::StdInRepeatedUse);
                }
                let stdin = io::stdin().lock();
                let is_tty = stdin.is_terminal();
                let source = Self::from_reader(stdin, is_tty)?;
                STDIN_HAS_BEEN_USED.store(true, Ordering::SeqCst);
                Ok(source)
            }
            arg => Ok(Self::Arg(arg.to_owned())),
        }
    }
}

/// Wrapper that parses arg values from `stdin`.
#[derive(PartialEq, Eq, Clone)]
pub struct MaybeStdin<T> {
    /// Source of the contents
    pub source: Source,
    inner: T,
}

impl<T> MaybeStdin<T> {
    /// Extract the inner value from the wrapper
    pub fn into_inner(self) -> T {
        self.inner
    }
}

impl<T> MaybeStdin<T>
where
    T: FromStr,
    T::Err: fmt::Display,
{
    fn from_source(source: Source) -> Result<Self, StdinError> {
        let raw = match &source {
            Source::Stdin(value) | Source::Arg(value) => value,
        };
        let inner = T::from_str(raw).map_err(|e| StdinError::FromStr(format!("{e}")))?;
        Ok(Self { source, inner })
    }

    #[cfg(test)]
    pub(crate) fn from_reader<R: io::Read>(reader: R) -> Result<Self, StdinError> {
        Self::from_source(Source::from_reader(reader, false)?)
    }
}

impl<T> FromStr for MaybeStdin<T>
where
    T: FromStr,
    T::Err: fmt::Display,
{
    type Err = StdinError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_source(Source::from_str(s)?)
    }
}

impl<T: fmt::Display> fmt::Display for MaybeStdin<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

impl<T: fmt::Debug> fmt::Debug for MaybeStdin<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

impl<T> Deref for MaybeStdin<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for MaybeStdin<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl<T> PartialEq<T> for MaybeStdin<T>
where
    T: PartialEq,
{
    fn eq(&self, other: &T) -> bool {
        &self.inner == other
    }
}

impl PartialEq<str> for MaybeStdin<String> {
    fn eq(&self, other: &str) -> bool {
        self.inner == other
    }
}

impl PartialEq<&str> for MaybeStdin<String> {
    fn eq(&self, other: &&str) -> bool {
        self.inner == *other
    }
}

/// Wrapper that parses arg values from `stdin` using lines as separate values.
#[derive(PartialEq, Eq, Clone)]
pub struct MaybeStdinVec<T> {
    /// Source of the contents
    pub source: Source,
    inner: Vec<T>,
}

impl<T> MaybeStdinVec<T> {
    /// Extract the inner value from the wrapper
    pub fn into_inner(self) -> Vec<T> {
        self.inner
    }
}

impl<T> MaybeStdinVec<T>
where
    T: FromStr,
    T::Err: fmt::Display,
{
    fn from_source(source: Source) -> Result<Self, StdinError> {
        let inner = match &source {
            Source::Stdin(value) => {
                let mut vals = vec![];
                for line in value.lines() {
                    for arg in line.split(',').filter(|s| !s.is_empty()) {
                        let val =
                            T::from_str(arg).map_err(|e| StdinError::FromStr(format!("{e}")))?;
                        vals.push(val);
                    }
                }
                vals
            }
            Source::Arg(value) => {
                let val = T::from_str(value).map_err(|e| StdinError::FromStr(format!("{e}")))?;
                vec![val]
            }
        };
        Ok(Self { source, inner })
    }

    #[cfg(test)]
    pub(crate) fn from_reader<R: io::Read>(reader: R) -> Result<Self, StdinError> {
        Self::from_source(Source::from_reader(reader, false)?)
    }
}

impl<T> FromStr for MaybeStdinVec<T>
where
    T: FromStr,
    T::Err: fmt::Display,
{
    type Err = StdinError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_source(Source::from_str(s)?)
    }
}

impl<T: fmt::Debug> fmt::Debug for MaybeStdinVec<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

impl<T> Deref for MaybeStdinVec<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for MaybeStdinVec<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl<T> IntoIterator for MaybeStdinVec<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a MaybeStdinVec<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.iter()
    }
}

impl<T, U> PartialEq<Vec<U>> for MaybeStdinVec<T>
where
    T: PartialEq<U>,
{
    fn eq(&self, other: &Vec<U>) -> bool {
        &self.inner == other
    }
}

impl<T, U> PartialEq<MaybeStdinVec<U>> for Vec<T>
where
    T: PartialEq<U>,
{
    fn eq(&self, other: &MaybeStdinVec<U>) -> bool {
        self == &other.inner
    }
}

impl<T, U> PartialEq<[U]> for MaybeStdinVec<T>
where
    T: PartialEq<U>,
{
    fn eq(&self, other: &[U]) -> bool {
        self.inner == other
    }
}

impl<T, U> PartialEq<MaybeStdinVec<U>> for [T]
where
    T: PartialEq<U>,
{
    fn eq(&self, other: &MaybeStdinVec<U>) -> bool {
        self == other.inner.as_slice()
    }
}

impl<T, U, const N: usize> PartialEq<[U; N]> for MaybeStdinVec<T>
where
    T: PartialEq<U>,
{
    fn eq(&self, other: &[U; N]) -> bool {
        self.inner == other
    }
}

impl<T, U, const N: usize> PartialEq<MaybeStdinVec<U>> for [T; N]
where
    T: PartialEq<U>,
{
    fn eq(&self, other: &MaybeStdinVec<U>) -> bool {
        self.as_slice() == other.inner.as_slice()
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::io::Cursor;

    use crate::test::assert_ordered_eq;

    use super::*;

    #[test]
    fn repeated_use() {
        let r: Result<MaybeStdin<String>, StdinError> = "-".parse();
        assert!(r.is_ok());
        let r: Result<MaybeStdin<String>, StdinError> = "-".parse();
        assert_matches!(r, Err(StdinError::StdInRepeatedUse));
    }

    #[test]
    fn is_terminal() {
        let r = Source::from_reader(Cursor::new(""), true);
        assert_matches!(r, Err(StdinError::StdinIsTerminal));
    }

    #[test]
    fn maybe_stdin() {
        let mut value: MaybeStdin<String> = "test".parse().unwrap();
        assert_eq!(value, "test");
        assert_eq!(value.source, Source::Arg("test".to_string()));
        assert_eq!(value.to_string(), "test");
        assert!(format!("{value:?}").contains("test"));
        assert_eq!(value.len(), 4);
        value.push_str("test");
        assert_eq!(value, "testtest");
        assert_eq!(value.into_inner(), "testtest");

        // Faked stdin input and parse error
        let from_stdin = MaybeStdin::<usize>::from_reader(Cursor::new(" 42 \n")).unwrap();
        assert_eq!(from_stdin, 42);
        assert_eq!(from_stdin.source, Source::Stdin("42".to_string()));
        assert_eq!(from_stdin.into_inner(), 42);
        assert_matches!(
            MaybeStdin::<usize>::from_reader(Cursor::new("bad")),
            Err(StdinError::FromStr(_))
        );
    }

    #[test]
    fn maybe_stdin_vec() {
        let mut values: MaybeStdinVec<usize> = "12".parse().unwrap();
        assert_eq!(values, [12]);
        assert_eq!([12], values);
        assert_eq!(values.source, Source::Arg("12".to_string()));
        assert!(format!("{values:?}").contains("12"));
        assert_eq!(values.len(), 1);
        values.push(13);
        assert_eq!(values, [12, 13]);
        assert_eq!([12, 13], values);
        assert_eq!(values, vec![12, 13]);
        assert_ordered_eq!(values.clone().into_iter(), [12, 13]);
        assert_ordered_eq!((&values).into_iter(), [&12, &13]);
        assert_eq!(values.into_inner(), [12, 13]);

        // Faked stdin multi-line + CSV input and parse error
        let from_stdin = MaybeStdinVec::<usize>::from_reader(Cursor::new("1,2\n3,\n")).unwrap();
        assert_eq!(from_stdin, [1, 2, 3]);
        assert_eq!(from_stdin.source, Source::Stdin("1,2\n3,".to_string()));
        assert_eq!(from_stdin.into_inner(), [1, 2, 3]);
        assert_matches!(
            MaybeStdinVec::<usize>::from_reader(Cursor::new("1,bad\n")),
            Err(StdinError::FromStr(_))
        );
    }
}
