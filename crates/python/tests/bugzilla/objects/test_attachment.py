"""Tests for the Attachment class and its methods."""

import base64
from datetime import datetime

import pytest
from bugbite import BugbiteError


async def test_eq_and_hash(server, client, testdata):
    server.respond_every(
        200, testdata / "bugzilla/attachment/get/single-plain-text.json"
    )
    (attachment1,) = await client.attachment.get(123)
    (attachment2,) = await client.attachment.get(123)
    assert attachment1 is not attachment2
    assert attachment1 == attachment2
    assert hash(attachment1) == hash(attachment2)
    assert len({attachment1, attachment2}) == 1


async def test_attrs(server, client, testdata):
    server.respond_every(
        200, testdata / "bugzilla/attachment/get/single-plain-text.json"
    )
    (attachment,) = await client.attachment.get(123)
    attrs = attachment.to_dict()
    assert attrs == {
        "id": 123,
        "bug_id": 321,
        "file_name": "test.txt",
        "summary": "test.txt",
        "size": 8,
        "creator": "person",
        "content_type": "text/plain",
        "is_private": False,
        "is_obsolete": False,
        "is_patch": False,
        "created": "2024-02-19T08:35:02Z",
        "updated": "2024-02-19T08:35:02Z",
        "flags": [],
        "data": "YnVnYml0ZQo=",
    }

    assert not attachment.is_empty
    assert not attachment.is_deleted
    assert bytes(attachment) == attachment.data
    assert repr(attachment) == f'<Attachment 123 "test.txt" at {id(attachment):#x}>'
    assert str(attachment) == "123: test.txt (test.txt)"

    # attr methods
    for field, value in attrs.items():
        attr = getattr(attachment, field)
        if isinstance(attr, datetime):
            assert attr == datetime.fromisoformat(value)
        elif isinstance(attr, bytes):
            assert attr == base64.b64decode(value)
        else:
            assert attr == value

    # from dict
    new_attachment = attachment.from_dict(attrs)
    assert new_attachment == attachment

    # from kwargs
    new_attachment = attachment.from_dict(**attrs)
    assert new_attachment == attachment

    # from dict base and kwargs overrides
    assert new_attachment.id == 123
    new_attachment = attachment.from_dict(attrs, id=2)
    assert new_attachment.id == 2


async def test_is_deleted(server, client, testdata):
    server.respond_every(200, testdata / "bugzilla/attachment/get/deleted.json")

    # deleted attachment raise errors by default
    with pytest.raises(BugbiteError, match="deleted attachment: 21"):
        await client.attachment.get(21)

    # allow them to be returned
    (attachment,) = await client.attachment.get(21, deleted=True)
    assert attachment.is_deleted


async def test_is_empty(server, client, testdata):
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-without-data.json"
    )
    (attachment,) = await client.attachment.get(123, data=False)
    assert attachment.is_empty
