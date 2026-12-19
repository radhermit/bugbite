"""Tests for the Bugzilla client update method."""

import re
from datetime import datetime
from textwrap import dedent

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


async def test_templates(server, client_with_auth, testdata, tmp_path):
    """Verify saving, loading, and overriding update parameters via TOML templates."""
    base_path = tmp_path / "base.toml"
    merged_path = tmp_path / "merged.toml"

    # Save initial template
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    await client_with_auth.update(
        123,
        status="RESOLVED",
        flags=["review+"],
        save_template=base_path,
    )
    expected = dedent("""
        status = "RESOLVED"

        [[flags]]
        name = "review"
        status = "+"
    """).strip()
    assert expected == base_path.read_text().strip()

    # Load saved template, override status, and save merged template
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    await client_with_auth.update(
        123,
        load_template=base_path,
        status="VERIFIED",
        save_template=merged_path,
    )
    expected = dedent("""
        status = "VERIFIED"

        [[flags]]
        name = "review"
        status = "+"
    """).strip()
    assert expected == merged_path.read_text().strip()
