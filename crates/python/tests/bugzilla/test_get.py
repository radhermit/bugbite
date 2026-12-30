"""Tests for the Bugzilla client get method."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    """Verify get() raises TypeError when called without arguments."""
    with pytest.raises(TypeError):
        await client.get()


async def test_multiple_id_params(client):
    """Verify get() raises TypeError when passed multiple positional arguments."""
    with pytest.raises(TypeError):
        await client.get(1, 2, 3)


async def test_invalid_id(client):
    """Verify get() rejects invalid ID types and empty string aliases."""
    for value in [True, False, "", object()]:
        with pytest.raises(TypeError):
            await client.get(value)


async def test_nonexistent_bug(server, client, testdata):
    """Verify get() raises BugbiteError when the target bug does not exist."""
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.get(1)


async def test_invalid_response(server, client, testdata):
    """Verify get() raises BugbiteError when the server returns malformed JSON."""
    server.respond_one(200, testdata / "bugzilla/get/invalid.json")

    with pytest.raises(
        BugbiteError,
        match="failed to parse response: missing field `bugs` at line 3 column 1",
    ):
        await client.get(1)


@pytest.mark.parametrize("id", [1, "1", [1], ["1"]], ids=repr)
async def test_get_single(server, client, testdata, id):
    """Verify get() retrieves a single bug by ID, alias, or Bug instance with optional sub-resources."""
    server.respond_every(
        200, testdata / "bugzilla/get/single-bug.json", target="/rest/bug/1"
    )
    server.respond_every(
        200,
        testdata / "bugzilla/attachment/get/bug-with-attachments.json",
        target="/rest/bug/1/attachment",
    )
    server.respond_every(
        200,
        testdata / "bugzilla/comment/get/single-bug.json",
        target="/rest/bug/1/comment",
    )
    server.respond_every(
        200, testdata / "bugzilla/history/single-bug.json", target="/rest/bug/1/history"
    )

    # bug fields only, no extra data
    (bug,) = await client.get(id)
    assert bug.id == 1
    assert not bug.attachments
    assert not bug.comments
    assert not bug.history

    # re-fetch using Bug object directly
    (refetched,) = await client.get(bug)
    assert refetched == bug

    # bug with all extra data
    (bug,) = await client.get(id, attachments=True, comments=True, history=True)
    assert bug.id == 1
    assert len(bug.attachments) == 2
    assert len(bug.comments) == 7
    assert len(bug.history) == 3


async def test_get_multiple(server, client, testdata):
    """Verify get() retrieves multiple bugs in a single request."""
    server.respond_one(200, testdata / "bugzilla/get/multiple-bugs.json")
    ids = [12345, 23456, 34567]
    bugs = await client.get(ids)
    assert [x.id for x in bugs] == ids
