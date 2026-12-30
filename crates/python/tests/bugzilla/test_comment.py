"""Tests for the Bugzilla client comment.get() and comment.get_item() methods."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    """Verify comment.get() and comment.get_item() raise TypeError without arguments."""
    with pytest.raises(TypeError):
        await client.comment.get()
    with pytest.raises(TypeError):
        await client.comment.get_item()


async def test_multiple_id_params(client):
    """Verify comment.get() and comment.get_item() raise TypeError on multiple positional args."""
    with pytest.raises(TypeError):
        await client.comment.get(1, 2, 3)
    with pytest.raises(TypeError):
        await client.comment.get_item(1, 2, 3)


async def test_invalid_id(client):
    """Verify comment.get() and comment.get_item() reject invalid ID types."""
    for value in [True, False, "", "alias", object()]:
        with pytest.raises(TypeError):
            await client.comment.get(value)

    for value in [True, False, "", object()]:
        with pytest.raises(TypeError):
            await client.comment.get_item(value)


async def test_nonexistent_bug(server, client, testdata):
    """Verify comment.get_item() raises BugbiteError when the target bug does not exist."""
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.comment.get_item(1)


async def test_nonexistent_comment(server, client, testdata):
    """Verify comment.get() raises BugbiteError when the comment does not exist."""
    server.respond_one(400, testdata / "bugzilla/errors/nonexistent-comment.json")

    with pytest.raises(BugbiteError, match="1 is not a valid comment id."):
        await client.comment.get(1)


async def test_get(server, client, testdata):
    """Verify comment.get() retrieves a comment by ID."""
    server.respond_one(200, testdata / "bugzilla/comment/get/single.json")

    (comment,) = await client.comment.get(123)
    assert comment.id == 123


async def test_get_item(server, client, testdata):
    """Verify comment.get_item() retrieves comments by bug ID, alias, or Bug instance."""
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(1)

    server.respond_every(
        200,
        testdata / "bugzilla/comment/get/single-bug.json",
        target="/rest/bug/1/comment",
    )

    for target in [1, "1", bug]:
        (comments,) = await client.comment.get_item(target)
        assert len(comments) == 7
