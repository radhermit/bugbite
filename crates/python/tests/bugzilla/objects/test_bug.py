"""Tests for the Bug class and its methods."""

from datetime import datetime

from bugbite.bugzilla import Bug


async def test_eq(server, client, testdata_dir):
    server.respond_every(200, testdata_dir / "bugzilla/get/single-bug.json")
    (bug_a,) = await client.get(1)
    (bug_b,) = await client.get(1)
    assert bug_a is not bug_b
    assert bug_a == bug_b


async def test_attrs(server, client, testdata_dir):
    server.respond_one(200, testdata_dir / "bugzilla/get/all-fields.json")
    (bug,) = await client.get(1)
    attrs = bug.to_dict()
    assert attrs == {
        "id": 1,
        "alias": [
            "alias",
        ],
        "assigned_to": "assignee",
        "blocks": [1234],
        "creator": "person",
        "created": "2024-03-13T14:02:53Z",
        "depends_on": [2345],
        "duplicate_of": 3456,
        "groups": ["group1", "group2"],
        "keywords": ["kw1", "kw2"],
        "qa_contact": "qa@bugbite.bugbite",
        "updated": "2024-03-15T22:31:48Z",
        "summary": "new summary",
        "status": "CONFIRMED",
        "whiteboard": "whiteboard",
        "product": "product",
        "component": "component",
        "resolution": "FIXED",
        "target": "1.0",
        "url": "https://github.com/radhermit/bugbite",
        "version": "1.0",
        "platform": "All",
        "op_sys": "Linux",
        "priority": "High",
        "severity": "normal",
        "cc": [
            "person1",
            "person2",
        ],
        "see_also": [
            "https://github.com/radhermit/bugbite/issues/1",
            "https://github.com/radhermit/bugbite/issues/2",
        ],
    }

    # attr methods
    for field, value in attrs.items():
        attr = getattr(bug, field)
        if isinstance(attr, (set, frozenset)):
            assert sorted(attr) == sorted(value)
        elif isinstance(attr, datetime):
            assert attr == datetime.fromisoformat(value)
        else:
            assert attr == value

    # from dict
    new_bug = Bug.from_dict(attrs)
    assert new_bug == bug

    # from kwargs
    new_bug = Bug.from_dict(**attrs)
    assert new_bug == bug

    # from dict base and kwargs overrides
    assert new_bug.id == 1
    new_bug = Bug.from_dict(attrs, id=2)
    assert new_bug.id == 2
