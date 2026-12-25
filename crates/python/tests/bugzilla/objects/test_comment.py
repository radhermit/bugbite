"""Tests for the Comment class and its methods."""

from datetime import datetime
from textwrap import dedent

from bugbite.bugzilla import Comment


async def test_eq(server, client, testdata):
    server.respond_every(200, testdata / "bugzilla/comment/get/single.json")
    (comment1,) = await client.comment.get(1)
    (comment2,) = await client.comment.get(1)
    assert comment1 is not comment2
    assert comment1 == comment2


async def test_attrs(server, client, testdata, monkeypatch):
    server.respond_one(200, testdata / "bugzilla/comment/get/single.json")
    (comment,) = await client.comment.get(1)
    attrs = comment.to_dict()
    assert attrs == {
        "id": 123,
        "bug_id": 1,
        "attachment_id": None,
        "count": 3,
        "text": "test",
        "creator": "user1@bugbite.test",
        "created": "2010-04-21T21:28:20Z",
        "is_private": False,
        "tags": [],
    }

    with monkeypatch.context() as m:
        m.setenv("COLUMNS", "50")
        assert repr(comment) == f"<Comment 123 #3 at {id(comment):#x}>"
        assert str(comment) == dedent("""\
            Comment #3 by user1@bugbite.test, 2010-04-21T21:28:20Z
            --------------------------------------------------
            test
        """)

    # attr methods
    for field, value in attrs.items():
        attr = getattr(comment, field)
        if isinstance(attr, (set, frozenset)):
            assert sorted(attr) == sorted(value)
        elif isinstance(attr, datetime):
            assert attr == datetime.fromisoformat(value)
        else:
            assert attr == value

    # from dict
    new_comment = Comment.from_dict(attrs)
    assert new_comment == comment

    # from kwargs
    new_comment = Comment.from_dict(**attrs)
    assert new_comment == comment

    # from dict base and kwargs overrides
    assert new_comment.id == 123
    new_comment = Comment.from_dict(attrs, id=2)
    assert new_comment.id == 2
