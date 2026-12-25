"""Tests for the Bug class and its methods."""

from datetime import datetime
from textwrap import dedent

from bugbite.bugzilla import Bug, Flag


async def test_eq(server, client, testdata):
    server.respond_every(200, testdata / "bugzilla/get/single-bug.json")
    (bug_a,) = await client.get(1)
    (bug_b,) = await client.get(1)
    assert bug_a is not bug_b
    assert bug_a == bug_b


async def test_attrs(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/get/all-fields.json")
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
        'flags': [
            {
                'name': 'flag1',
                'status': '+',
                'setter': 'person1',
                'created': '2024-03-13T14:02:53Z',
                'updated': '2024-03-13T14:02:53Z',
            },
            {
                'name': 'flag2',
                'status': '-',
                'setter': 'person2',
                'created': '2024-03-14T14:02:53Z',
                'updated': '2024-03-15T14:02:53Z',
            },
        ],
        "see_also": [
            "https://github.com/radhermit/bugbite/issues/1",
            "https://github.com/radhermit/bugbite/issues/2",
        ],
    }

    assert repr(bug) == f"<Bug 1 at {id(bug):#x}>"
    assert str(bug) == dedent("""\
        Summary      : new summary
        Assignee     : assignee
        QA           : qa@bugbite.bugbite
        Creator      : person
        Created      : 2024-03-13T14:02:53Z
        Updated      : 2024-03-15T22:31:48Z
        Status       : CONFIRMED
        Resolution   : FIXED
        Duplicate of : 3456
        Whiteboard   : whiteboard
        Component    : component
        Version      : 1.0
        Target       : 1.0
        Product      : product
        Platform     : All
        OS           : Linux
        Priority     : High
        Severity     : normal
        ID           : 1
        Alias        : alias
        Groups       : group1, group2
        Keywords     : kw1, kw2
        CC           : person1, person2
        Flags        : flag1+, flag2-
        Blocks       : 1234
        Depends on   : 2345
        URL          : https://github.com/radhermit/bugbite
        See also     :
          https://github.com/radhermit/bugbite/issues/1
          https://github.com/radhermit/bugbite/issues/2
    """)

    # attr methods
    for field, value in attrs.items():
        attr = getattr(bug, field)
        if isinstance(attr, (set, frozenset)):
            assert sorted(attr) == sorted(value)
        elif isinstance(attr, datetime):
            assert attr == datetime.fromisoformat(value)
        elif field == "flags":
            assert attr == [Flag.from_dict(x) for x in value]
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
