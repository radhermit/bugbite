"""Tests for the Issue class and its methods."""

from datetime import datetime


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
        "closed": "2024-02-15T16:56:49Z",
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


async def test_comments(server, client, testdata):
    """Test comment attributes."""
    server.respond_one(200, testdata / "redmine/get/single.json")
    (issue,) = await client.get(1, comments=True)
    assert issue.description == "description"
    attrs = issue.to_dict()
    comments = attrs["comments"]
    assert comments == [
        {
            "count": 0,
            "text": "description",
            "user": "john (John Smith)",
            "created": "2024-02-15T15:56:49Z",
        },
        {
            "count": 1,
            "text": "comment",
            "user": "susan (Susan Miller)",
            "created": "2024-02-15T16:00:26Z",
        },
    ]

    # comment attr methods
    for i in range(len(comments)):
        for field, value in comments[i].items():
            attr = getattr(issue.comments[i], field)
            if isinstance(attr, datetime):
                assert attr == datetime.fromisoformat(value)
            else:
                assert attr == value
