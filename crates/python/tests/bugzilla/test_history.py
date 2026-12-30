"""Tests for the Bugzilla client history method."""

from datetime import datetime

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    """Verify history() raises TypeError when called without arguments."""
    with pytest.raises(TypeError):
        await client.history()


async def test_multiple_id_params(client):
    """Verify history() raises TypeError when passed multiple positional arguments."""
    with pytest.raises(TypeError):
        await client.history(1, 2, 3)


async def test_invalid_id(client):
    """Verify history() rejects invalid ID types and empty string aliases."""
    for value in [True, False, "", object()]:
        with pytest.raises(TypeError):
            await client.history(value)


async def test_nonexistent_bug(server, client, testdata):
    """Verify history() raises BugbiteError when the target bug does not exist."""
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.history(1)


async def test_history(server, client, testdata):
    """Verify history() retrieves and parses bug change events."""
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(1)

    server.respond_every(
        200,
        testdata / "bugzilla/history/single-bug.json",
        target="/rest/bug/1/history",
    )

    for target in [1, "1", bug]:
        (history,) = await client.history(target)
        assert len(history) == 3
        event = history[0]
        assert event.who == "user1@bugbite.test"
        assert event.when == datetime.fromisoformat("2024-03-13T14:22:39Z")
        assert len(event.changes) == 1
        change = event.changes[0]
        assert change.field_name == "summary"
        assert change.added == "new summary"
        assert change.removed == "old summary"
