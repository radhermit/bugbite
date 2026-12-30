"""Tests for the Bugzilla client attachment.get() and attachment.get_item() methods."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    """Verify attachment.get() and attachment.get_item() raise TypeError without arguments."""
    with pytest.raises(TypeError):
        await client.attachment.get()
    with pytest.raises(TypeError):
        await client.attachment.get_item()


async def test_multiple_id_params(client):
    """Verify attachment.get() and attachment.get_item() raise TypeError on multiple positional args."""
    with pytest.raises(TypeError):
        await client.attachment.get(1, 2, 3)
    with pytest.raises(TypeError):
        await client.attachment.get_item(1, 2, 3)


async def test_invalid_id(client):
    """Verify attachment.get() and attachment.get_item() reject invalid ID types."""
    for value in [True, False, "", "alias", object()]:
        with pytest.raises(TypeError):
            await client.attachment.get(value)

    for value in [True, False, "", object()]:
        with pytest.raises(TypeError):
            await client.attachment.get_item(value)


async def test_nonexistent_bug(server, client, testdata):
    """Verify attachment.get_item() raises BugbiteError when the target bug does not exist."""
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.attachment.get_item(1)


async def test_nonexistent_attachment(server, client, testdata):
    """Verify attachment.get() raises BugbiteError when the attachment does not exist."""
    server.respond_one(200, testdata / "bugzilla/attachment/get/nonexistent.json")

    with pytest.raises(BugbiteError, match="nonexistent attachment: 1"):
        await client.attachment.get(1)


async def test_get(server, client, testdata):
    """Verify attachment.get() retrieves attachments by ID or Attachment instance."""
    server.respond_every(
        200,
        testdata / "bugzilla/attachment/get/single-plain-text.json",
        target="/rest/bug/attachment/123",
    )

    (attachment,) = await client.attachment.get(123)
    assert str(attachment) == "123: test.txt (test.txt)"

    (refetched,) = await client.attachment.get(attachment)
    assert refetched == attachment


async def test_get_item(server, client, testdata):
    """Verify attachment.get_item() retrieves attachments by bug ID, alias, or Bug instance."""
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(1)

    server.respond_every(
        200,
        testdata / "bugzilla/attachment/get/bugs-with-attachments.json",
        target="/rest/bug/1/attachment",
    )

    for target in [1, "1", bug]:
        attachments = await client.attachment.get_item(target)
        assert len(attachments) == 3
