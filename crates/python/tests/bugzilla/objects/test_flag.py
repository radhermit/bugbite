"""Tests for the Bug class and its methods."""

from datetime import datetime

from bugbite.bugzilla import Flag


async def test_eq(server, client, testdata):
    server.respond_every(200, testdata / "bugzilla/get/all-fields.json")
    (bug1,) = await client.get(1)
    (bug2,) = await client.get(1)
    flag1_1, _flag1_2 = bug1.flags
    flag1_2, flag2_2 = bug2.flags
    assert flag1_1 is not flag1_2
    assert flag1_1 == flag1_2
    assert flag1_1 != flag2_2


async def test_attrs(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/get/all-fields.json")
    (bug,) = await client.get(1)
    flag, _ = bug.flags
    attrs = flag.to_dict()
    assert attrs == {
        "name": "flag1",
        "status": "+",
        "setter": "person1",
        "created": "2024-03-13T14:02:53Z",
        "updated": "2024-03-13T14:02:53Z",
    }

    assert repr(flag) == f'<Flag "flag1" at {id(flag):#x}>'
    assert str(flag) == "flag1+"

    # attr methods
    for field, value in attrs.items():
        attr = getattr(flag, field)
        if isinstance(attr, datetime):
            assert attr == datetime.fromisoformat(value)
        else:
            assert attr == value

    # from dict
    new_flag = Flag.from_dict(attrs)
    assert new_flag == flag

    # from kwargs
    new_flag = Flag.from_dict(**attrs)
    assert new_flag == flag

    # from dict base and kwargs overrides
    assert new_flag.name == "flag1"
    new_flag = Flag.from_dict(attrs, name="flag2")
    assert new_flag.name == "flag2"
