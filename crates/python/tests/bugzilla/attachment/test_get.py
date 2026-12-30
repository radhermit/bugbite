"""Tests for the Bugzilla client attachment.get() and attachment.get_item() methods."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.attachment.get()
    with pytest.raises(TypeError):
        await client.attachment.get_item()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.attachment.get(1, 2, 3)
    with pytest.raises(TypeError):
        await client.attachment.get_item(1, 2, 3)


async def test_nonexistent_bug(server, client, testdata):
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.attachment.get_item(1)


async def test_nonexistent_attachment(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/attachment/get/nonexistent.json")

    with pytest.raises(BugbiteError, match="nonexistent attachment: 1"):
        await client.attachment.get(1)


async def test_get(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/attachment/get/single-plain-text.json")

    (attachment,) = await client.attachment.get(123)
    assert str(attachment) == "123: test.txt (test.txt)"


async def test_get_item(server, client, testdata):
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/bugs-with-attachments.json"
    )

    attachments = await client.attachment.get_item(1)
    assert len(attachments) == 3
