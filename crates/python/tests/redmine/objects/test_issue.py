"""Tests for the Issue class and its methods."""

from datetime import datetime

from bugbite.redmine import Issue


async def test_eq(server, client, testdata):
    server.respond_every(200, testdata / "redmine/get/single.json")
    (issue1,) = await client.get(1)
    (issue2,) = await client.get(1)
    assert issue1 is not issue2
    assert issue1 == issue2


async def test_attrs(server, client, testdata):
    """Test issue attributes."""
    server.respond_one(200, testdata / "redmine/get/single.json")
    (issue,) = await client.get(1)
    attrs = issue.to_dict()
    assert attrs == {
        "id": 1,
        "author": "john (John Smith)",
        "comments": [],
        "created": "2024-02-15T15:56:49Z",
        "updated": "2024-02-15T16:00:26Z",
        "subject": "subject",
        "status": "Open",
        "tracker": "Bug",
        "priority": "Normal",
        "custom_fields": {
            "Custom field 4": "value",
            "Custom field 5": "value",
        },
    }

    # attr methods
    for field, value in attrs.items():
        attr = getattr(issue, field)
        if isinstance(attr, (set, frozenset)):
            assert sorted(attr) == sorted(value)
        elif isinstance(attr, datetime):
            assert attr == datetime.fromisoformat(value)
        else:
            assert attr == value

    # from dict
    new_issue = Issue.from_dict(attrs)
    assert new_issue == issue

    # from kwargs
    new_issue = Issue.from_dict(**attrs)
    assert new_issue == issue

    # from dict base and kwargs overrides
    assert new_issue.id == 1
    new_issue = Issue.from_dict(attrs, id=2)
    assert new_issue.id == 2


async def test_comments(server, client, testdata):
    """Test comment attributes."""
    server.respond_one(200, testdata / "redmine/get/single.json")
    (issue,) = await client.get(1, comments=True)
    comments = issue.comments
    assert len(comments) == 2
    assert comments[0].count == 0
    assert comments[0].text == "description"
    assert comments[0].user == "john (John Smith)"
    assert comments[0].created == datetime.fromisoformat("2024-02-15T15:56:49Z")
    assert comments[1].count == 1
    assert comments[1].text == "comment"
    assert comments[1].user == "susan (Susan Miller)"
    assert comments[1].created == datetime.fromisoformat("2024-02-15T16:00:26Z")
