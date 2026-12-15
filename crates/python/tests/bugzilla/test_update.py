"""Tests for the Bugzilla client update method."""

import re
from datetime import datetime

import pytest
from bugbite import BugbiteError
from bugbite.bugzilla import FieldChange


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.update()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.update(1, 2, 3)


async def test_no_parameters(server, client):
    with pytest.raises(BugbiteError, match="no parameters specified"):
        await client.update(1)


async def test_authentication_required(server, client):
    with pytest.raises(BugbiteError, match="authentication required"):
        await client.update(1, comment="comment")


async def test_unexpected_kwargs(server, client):
    with pytest.raises(
        TypeError, match=re.escape("unexpected keyword argument(s): kwargs")
    ):
        await client.update(1, kwargs="")


async def test_no_changes(server, client_with_auth, testdata):
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    (change,) = await client_with_auth.update(
        1,
        os="os",
        alias="+alias",
        blocks="-23",
        cc="=user1@email.com",
        depends=34,
        groups=["group1", "group2"],
        keywords=["-kw1", "+kw2"],
    )

    assert not change
    assert len(change) == 0
    assert change.id == 1
    assert change.updated == datetime.fromisoformat("2024-08-19T10:49:01Z")
    assert change.comment is None
    assert change.changes == {}


async def test_change(server, client_with_auth, testdata):
    server.respond_one(200, testdata / "bugzilla/update/summary.json")
    (change,) = await client_with_auth.update(1, summary="new summary")

    assert change
    assert len(change) == 1
    assert change.id == 123
    assert change.updated == datetime.fromisoformat("2024-08-19T10:49:01Z")
    assert change.comment is None

    changes = change.changes
    assert changes == {
        "summary": FieldChange(added=["new summary"], removed=["old summary"]),
    }
    assert changes["summary"].added == ["new summary"]
    assert changes["summary"].removed == ["old summary"]
    assert (
        repr(changes["summary"])
        == 'FieldChange(added=["new summary"], removed=["old summary"])'
    )
