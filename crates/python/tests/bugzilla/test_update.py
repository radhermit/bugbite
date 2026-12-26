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


async def test_no_parameters(client):
    with pytest.raises(BugbiteError, match="no parameters specified"):
        await client.update(1)


async def test_authentication_required(client_no_auth):
    with pytest.raises(BugbiteError, match="authentication required"):
        await client_no_auth.update(1, comment="comment")


async def test_unexpected_kwargs(client):
    with pytest.raises(
        TypeError, match=re.escape("unexpected keyword argument(s): kwargs")
    ):
        await client.update(1, kwargs="")


@pytest.mark.parametrize(
    "value",
    ["", "+alias", "-alias", "=alias", "alias"],
    ids=repr,
)
async def test_kwargs_blocks_invalid(client, value):
    """Verify invalid blocks parameter parsing."""
    with pytest.raises(TypeError):
        await client.update(1, blocks=value)


@pytest.mark.parametrize(
    "value",
    [1, "1", "+1", "-1", "=1", [1], ["1"], ["+1", "-2"], [1, 2]],
    ids=repr,
)
async def test_kwargs_blocks_valid(server, client, testdata, value):
    """Verify valid blocks parameter parsing."""
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    await client.update(1, blocks=value)


async def test_no_changes(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    (change,) = await client.update(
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
    assert list(change) == []
    assert "summary" not in change
    with pytest.raises(KeyError):
        _ = change["summary"]


async def test_change(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/update/summary.json")
    (change,) = await client.update(1, summary="new summary")

    assert change
    assert len(change) == 1
    assert change.id == 123
    assert change.updated == datetime.fromisoformat("2024-08-19T10:49:01Z")
    assert change.comment is None
    expected = dedent("""
        === Bug #123 ===
        --- Updated fields ---
        summary: old summary -> new summary
    """).strip()
    assert str(change) == expected
    assert repr(change) == "<BugChange id=123 changes=1 comment=false>"

    assert "summary" in change
    assert "status" not in change
    assert list(change) == ["summary"]

    changes = change.changes
    assert list(changes.keys()) == ["summary"]

    summary_change = change["summary"]
    assert isinstance(summary_change, FieldChange)
    assert summary_change == changes["summary"]
    assert hash(summary_change) == hash(changes["summary"])
    assert summary_change.added == ["new summary"]
    assert summary_change.removed == ["old summary"]
    assert summary_change.to_dict() == {
        "added": ["new summary"],
        "removed": ["old summary"],
    }
    assert (
        repr(summary_change)
        == 'FieldChange(added=["new summary"], removed=["old summary"])'
    )


async def test_templates(server, client, testdata, tmp_path):
    """Verify saving, loading, and overriding update parameters via TOML templates."""
    base_path = tmp_path / "base.toml"
    merged_path = tmp_path / "merged.toml"

    # Save initial template
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    await client.update(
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
    await client.update(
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
