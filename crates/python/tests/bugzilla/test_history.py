"""Tests for the Bugzilla client update method."""

from datetime import datetime

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.history()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.history(1, 2, 3)


async def test_nonexistent_bug(server, client, testdata):
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.history(1)


async def test_history(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/history/single-bug.json")

    (history,) = await client.history(1)
    assert len(history) == 3
    event = history[0]
    assert event.who == "user1@bugbite.test"
    assert event.when == datetime.fromisoformat("2024-03-13T14:22:39Z")
    assert len(event.changes) == 1
    change = event.changes[0]
    assert change.field_name == "summary"
    assert change.added == "new summary"
    assert change.removed == "old summary"
