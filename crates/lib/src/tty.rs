//! Terminal detection traits and test utilities.

use std::fs::File;
use std::io::{self, IsTerminal, Stderr, StderrLock, Stdout, StdoutLock, Write};

/// Combined [`Write`] and [`IsTty`] output stream trait.
pub trait TerminalWrite: Write + IsTty {}

impl<T: Write + IsTty + ?Sized> TerminalWrite for T {}

/// Trait for output streams that can report whether they are connected to a terminal.
///
/// Replaces direct [`std::io::IsTerminal`] bounds on generic writers so in-memory buffers
/// and [`FakeTty`] wrappers can be used in tests without process-wide environment variables.
pub trait IsTty {
    /// Return `true` if this stream is connected to an interactive terminal/TTY.
    fn is_tty(&self) -> bool;
}

impl<T: IsTty + ?Sized> IsTty for &T {
    fn is_tty(&self) -> bool {
        (**self).is_tty()
    }
}

impl<T: IsTty + ?Sized> IsTty for &mut T {
    fn is_tty(&self) -> bool {
        (**self).is_tty()
    }
}

impl<T: IsTty + ?Sized> IsTty for Box<T> {
    fn is_tty(&self) -> bool {
        (**self).is_tty()
    }
}

impl IsTty for Stdout {
    fn is_tty(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl IsTty for StdoutLock<'_> {
    fn is_tty(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl IsTty for Stderr {
    fn is_tty(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl IsTty for StderrLock<'_> {
    fn is_tty(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl IsTty for File {
    fn is_tty(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl IsTty for Vec<u8> {
    fn is_tty(&self) -> bool {
        false
    }
}

impl<T: AsRef<[u8]>> IsTty for io::Cursor<T> {
    fn is_tty(&self) -> bool {
        false
    }
}

impl IsTty for io::Sink {
    fn is_tty(&self) -> bool {
        false
    }
}

/// Wrapper around a [`Write`] stream that simulates an interactive terminal in tests.
#[cfg(any(test, feature = "test"))]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FakeTty<W>(pub W);

#[cfg(any(test, feature = "test"))]
impl<W> FakeTty<W> {
    /// Consume the wrapper and return the underlying writer.
    pub fn into_inner(self) -> W {
        self.0
    }
}

#[cfg(any(test, feature = "test"))]
impl<W> std::ops::Deref for FakeTty<W> {
    type Target = W;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(any(test, feature = "test"))]
impl<W> std::ops::DerefMut for FakeTty<W> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[cfg(any(test, feature = "test"))]
impl<W: Write> Write for FakeTty<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(any(test, feature = "test"))]
impl<W> IsTty for FakeTty<W> {
    fn is_tty(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_tty_by_val<T: IsTty>(stream: T) -> bool {
        stream.is_tty()
    }

    #[test]
    fn non_tty_writers() {
        let vec = Vec::<u8>::new();
        assert!(!vec.is_tty());
        assert!(!is_tty_by_val(&vec));

        let cursor = io::Cursor::new(Vec::<u8>::new());
        assert!(!cursor.is_tty());

        let sink = io::sink();
        assert!(!sink.is_tty());
    }

    #[test]
    fn fake_tty_wrapper() {
        let mut tty = FakeTty(Vec::new());
        assert!(tty.is_tty());
        assert!(is_tty_by_val(&tty));
        assert!(is_tty_by_val(&mut tty));

        writeln!(tty, "hello").unwrap();
        tty.flush().unwrap();
        assert_eq!(tty.as_slice(), b"hello\n");
        assert_eq!(tty.into_inner(), b"hello\n");

        // DerefMut
        let mut tty = FakeTty(vec![1, 2, 3]);
        tty.clear();
        assert!(tty.is_empty());
    }

    #[test]
    fn std_and_boxed_writers() {
        let boxed: Box<dyn TerminalWrite> = Box::new(FakeTty(Vec::new()));
        assert!(boxed.is_tty());
        assert!(is_tty_by_val(boxed));

        let file = tempfile::tempfile().unwrap();
        assert!(!file.is_tty());

        // std IO handles
        let _ = io::stdout().is_tty();
        let _ = io::stdout().lock().is_tty();
        let _ = io::stderr().is_tty();
        let _ = io::stderr().lock().is_tty();
    }
}
