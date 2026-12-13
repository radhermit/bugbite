//! Generic wrapper bridging Rust async streams to Python sync and async iterators.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use futures_util::{Stream, StreamExt};
use pyo3::exceptions::{PyStopAsyncIteration, PyStopIteration};
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;
use tokio::runtime::Handle;
use tokio::sync::Mutex;
use tokio::task::block_in_place;

type BoxedStream<T> = Pin<Box<dyn Stream<Item = PyResult<T>> + Send>>;

/// Adapter around a boxed Rust async [`Stream`] for use inside `#[pyclass]` iterators.
///
/// Supports both asynchronous (`__anext__`) and GIL-released synchronous (`__next__`)
/// polling, dropping the underlying stream immediately upon exhaustion, error, or close.
pub(crate) struct PyStream<T> {
    stream: Arc<Mutex<Option<BoxedStream<T>>>>,
}

impl<T> PyStream<T>
where
    T: for<'py> IntoPyObject<'py> + Send + 'static,
{
    /// Create a new [`PyStream`] by mapping items and errors into their Python types.
    pub(crate) fn new<S, U, E>(stream: S) -> Self
    where
        S: Stream<Item = Result<U, E>> + Send + 'static,
        U: Into<T>,
        E: Into<PyErr>,
    {
        let mapped = stream.map(|res| res.map(Into::into).map_err(Into::into));
        Self {
            stream: Arc::new(Mutex::new(Some(Box::pin(mapped)))),
        }
    }

    /// Run a future to completion on the Tokio runtime while releasing the Python GIL.
    ///
    /// Uses [`block_in_place`] if called from a thread already inside a Tokio runtime context.
    fn run_blocking<F>(py: Python<'_>, fut: F) -> F::Output
    where
        F: Future + Send,
        F::Output: Send,
    {
        py.detach(|| {
            if Handle::try_current().is_ok() {
                block_in_place(|| pyo3_async_runtimes::tokio::get_runtime().block_on(fut))
            } else {
                pyo3_async_runtimes::tokio::get_runtime().block_on(fut)
            }
        })
    }

    /// Poll the next item from the underlying stream, dropping it once exhausted or errored.
    async fn next_item(stream: &Mutex<Option<BoxedStream<T>>>) -> PyResult<Option<T>> {
        let mut guard = stream.lock().await;
        let Some(inner) = guard.as_mut() else {
            return Ok(None);
        };

        match inner.next().await {
            Some(Ok(item)) => Ok(Some(item)),
            Some(Err(err)) => {
                *guard = None;
                Err(err)
            }
            None => {
                *guard = None;
                Ok(None)
            }
        }
    }

    /// Return a Python awaitable yielding the next item or raising `StopAsyncIteration`.
    pub(crate) fn anext<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let stream = Arc::clone(&self.stream);
        future_into_py(py, async move {
            Self::next_item(&stream)
                .await?
                .ok_or_else(|| PyStopAsyncIteration::new_err(()))
        })
    }

    /// Synchronously block for the next item or raise `StopIteration`.
    pub(crate) fn next(&self, py: Python<'_>) -> PyResult<T> {
        Self::run_blocking(py, Self::next_item(&self.stream))?
            .ok_or_else(|| PyStopIteration::new_err(()))
    }

    /// Synchronously drop the underlying stream and release its resources early.
    pub(crate) fn close(&self, py: Python<'_>) {
        Self::run_blocking(py, async {
            *self.stream.lock().await = None;
        });
    }

    /// Return a Python awaitable that drops the underlying stream and releases its resources.
    pub(crate) fn aclose<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let stream = Arc::clone(&self.stream);
        future_into_py(py, async move {
            *stream.lock().await = None;
            Ok(())
        })
    }
}
