"""Tests for the Bugzilla client update method."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.comment.get()
    with pytest.raises(TypeError):
        await client.comment.get_item()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.comment.get(1, 2, 3)
    with pytest.raises(TypeError):
        await client.comment.get_item(1, 2, 3)


async def test_nonexistent_bug(server, client, testdata_dir):
    server.respond_one(404, testdata_dir / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.comment.get(1)


async def test_nonexistent_comment(server, client, testdata_dir):
    server.respond_one(400, testdata_dir / "bugzilla/errors/nonexistent-comment.json")

    with pytest.raises(BugbiteError, match="1 is not a valid comment id."):
        await client.comment.get_item(1)


async def test_get(server, client, testdata_dir):
    server.respond_one(200, testdata_dir / "bugzilla/comment/get/single.json")

    (comment,) = await client.comment.get(123)
    assert comment.id == 123


async def test_get_item(server, client, testdata_dir):
    server.respond_one(200, testdata_dir / "bugzilla/comment/get/single-bug.json")

    (comments,) = await client.comment.get_item(1)
    assert len(comments) == 7
