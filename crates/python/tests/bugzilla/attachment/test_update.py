"""Tests for the Bugzilla client attachment.update() method."""

from datetime import datetime
from textwrap import dedent

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    """Verify attachment.update() raises TypeError when called without arguments."""
    with pytest.raises(TypeError):
        await client.attachment.update()


async def test_invalid_ids(client):
    """Verify attachment.update() rejects invalid ID types and strings."""
    for value in [True, False, "", "id", object()]:
        with pytest.raises(TypeError):
            await client.attachment.update(value)


async def test_nonexistent_attachment(server, client, testdata):
    """Verify attachment.update() raises BugbiteError when the attachment does not exist."""
    server.respond_one(404, testdata / "bugzilla/attachment/update/nonexistent.json")
    with pytest.raises(BugbiteError, match="The attachment id 0 is invalid"):
        await client.attachment.update(0, description="new")


async def test_no_parameters(server, client):
    """Verify attachment.update() raises BugbiteError when no update fields are specified."""
    with pytest.raises(BugbiteError, match="no parameters specified"):
        await client.attachment.update(0)


async def test_attachment_object(server, client, testdata):
    """Verify attachment.update() accepts an Attachment instance directly."""
    server.respond_one(200, testdata / "bugzilla/attachment/get/single-plain-text.json")
    (attachment,) = await client.attachment.get(123)

    server.respond_one(
        200,
        testdata / "bugzilla/attachment/update/no-change.json",
        target="/rest/bug/attachment/123",
    )
    (update,) = await client.attachment.update(attachment, description="new")
    assert update.id == 1


async def test_no_changes(server, client, testdata):
    """Verify attachment.update() handles responses with no modified fields."""
    server.respond_one(200, testdata / "bugzilla/attachment/update/no-change.json")
    (update,) = await client.attachment.update(1, description="new")
    assert not update
    assert len(update) == 0
    assert update.id == 1
    assert update.time == datetime.fromisoformat("2026-08-30T02:19:44Z")
    assert update.changes == {}
    assert list(update) == []
    assert "summary" not in update
    with pytest.raises(KeyError):
        _ = update["summary"]


async def test_single_change(server, client, testdata):
    """Verify attachment.update() parses field changes and supports mapping operations."""
    server.respond_one(200, testdata / "bugzilla/attachment/update/single-change.json")
    (update,) = await client.attachment.update(1, description="new")
    assert update
    assert len(update) == 1
    assert update.id == 1
    assert update.time == datetime.fromisoformat("2026-08-30T02:31:30Z")
    expected = dedent("""\
        === Attachment #1 ===
        --- summary ---
        -old
        +new
    """)
    assert str(update) == expected
    assert repr(update) == "<AttachmentUpdate id=1 changes=1>"

    assert "summary" in update
    assert "name" not in update
    assert list(update) == ["summary"]

    changes = update.changes
    assert list(changes.keys()) == ["summary"]

    summary_change = update["summary"]
    assert summary_change == changes["summary"]
    assert hash(summary_change) == hash(changes["summary"])
    assert summary_change.added == "new"
    assert summary_change.removed == "old"
    assert summary_change.to_dict() == {
        "added": "new",
        "removed": "old",
    }
    assert repr(summary_change) == 'AttachmentChange(added="new", removed="old")'
