"""Tests for the Bugzilla client attachment.update() method."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.attachment.update()


async def test_invalid_ids(client):
    with pytest.raises(TypeError):
        await client.attachment.update("id")


async def test_nonexistent_attachment(server, client, testdata):
    server.respond_one(404, testdata / "bugzilla/attachment/update/nonexistent.json")
    with pytest.raises(BugbiteError, match="The attachment id 0 is invalid"):
        await client.attachment.update(0, description="new")


async def test_no_parameters(server, client):
    with pytest.raises(BugbiteError, match="no parameters specified"):
        await client.attachment.update(0)


async def test_no_changes(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/attachment/update/no-change.json")
    ids = await client.attachment.update(1, description="new")
    assert ids == [1]


async def test_single_change(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/attachment/update/single-change.json")
    ids = await client.attachment.update(1, description="new")
    assert ids == [1]
