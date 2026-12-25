"""Tests for generic stream methods."""

import asyncio
from contextlib import aclosing, closing

import pytest
from bugbite import BugbiteError


@pytest.fixture
def stream(server, client_async, testdata):
    """Return an unconsumed multi-item stream backed by the mock server."""
    server.respond_one(200, testdata / "bugzilla/search/ids.json")
    return client_async.search(summary="summary")


def test_stream_close(stream):
    """Verify close() halts synchronous iteration early and is idempotent."""
    assert next(stream) is not None
    stream.close()
    stream.close()

    with pytest.raises(StopIteration):
        next(stream)


def test_stream_closing(stream):
    """Verify contextlib.closing() automatically closes the stream on exit."""
    with closing(stream) as s:
        assert next(s) is not None

    with pytest.raises(StopIteration):
        next(stream)


async def test_stream_aclose(stream):
    """Verify aclose() halts asynchronous iteration early and is idempotent."""
    assert await anext(stream) is not None
    await stream.aclose()
    await stream.aclose()

    with pytest.raises(StopAsyncIteration):
        await anext(stream)


async def test_stream_aclosing(stream):
    """Verify contextlib.aclosing() automatically closes the stream on exit."""
    async with aclosing(stream) as s:
        assert await anext(s) is not None

    with pytest.raises(StopAsyncIteration):
        await anext(stream)


def test_stream_exhaustion(stream):
    """Verify consuming all items exhausts and drops the underlying stream."""
    items = list(stream)
    assert len(items) >= 2

    # Stream is now dropped; subsequent reads raise StopIteration
    with pytest.raises(StopIteration):
        next(stream)


def test_stream_error_drops_stream(server, client_async):
    """Verify a stream error propagates and drops the stream for subsequent reads."""
    # Configure mock_server to return an HTTP 500 or invalid payload on request
    server.respond_one(500, {"error": True, "message": "server failure"})
    stream = client_async.search(summary="summary")

    with pytest.raises(BugbiteError):
        next(stream)

    # Error should have set *guard = None, so subsequent reads immediately stop
    with pytest.raises(StopIteration):
        next(stream)


async def test_stream_close_while_in_flight(server, client_async):
    """Verify close() waits on the contended mutex when anext() is in flight."""
    # Configure server with a slight delay (250ms) so anext() holds the stream lock
    server.respond_one(200, {"bugs": []}, delay=0.25)
    stream = client_async.search(summary="summary")

    # Start anext() in the background so it acquires self.stream.lock().await
    future = anext(stream)
    await asyncio.sleep(0.1)

    # try_lock() fails while future holds the mutex, hitting the run_blocking fallback
    stream.close()

    with pytest.raises(StopAsyncIteration):
        await future

    with pytest.raises(StopAsyncIteration):
        await anext(stream)
