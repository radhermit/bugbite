"""Tests for the Bugzilla client update method."""

import re
from datetime import datetime
from textwrap import dedent

import pytest
from bugbite import BugbiteError

from .constants import CUSTOM_FIELDS_RESPONSE


async def test_no_ids(client):
    """Verify update() raises TypeError when called without arguments."""
    with pytest.raises(TypeError):
        await client.update()


async def test_multiple_id_params(client):
    """Verify update() raises TypeError when passed multiple positional arguments."""
    with pytest.raises(TypeError):
        await client.update(1, 2, 3)


async def test_invalid_id(client):
    """Verify update() rejects invalid ID types and empty string aliases."""
    for value in [True, False, "", object()]:
        with pytest.raises(TypeError):
            await client.update(value, summary="summary")


async def test_no_parameters(client):
    """Verify update() raises BugbiteError when no update fields are specified."""
    with pytest.raises(BugbiteError, match="no parameters specified"):
        await client.update(1)


async def test_authentication_required(client_no_auth):
    """Verify update() raises BugbiteError when client has no credentials."""
    with pytest.raises(BugbiteError, match="authentication required"):
        await client_no_auth.update(1, comment="comment")


async def test_unexpected_kwargs(client):
    """Verify update() raises TypeError on unknown keyword arguments."""
    with pytest.raises(
        TypeError, match=re.escape("unexpected keyword argument(s): kwargs")
    ):
        await client.update(1, kwargs="")


@pytest.mark.parametrize(
    "value",
    ["", "+alias", "-alias", "=alias", "alias", True],
    ids=repr,
)
async def test_kwargs_blocks_invalid(client, value):
    """Verify invalid blocks parameter parsing."""
    with pytest.raises(TypeError):
        await client.update(1, blocks=value)


@pytest.mark.parametrize("value", [True, False, "", "alias", object()], ids=repr)
async def test_kwargs_duplicate_of_invalid(client, value):
    """Verify invalid duplicate_of parameter types raise TypeError."""
    with pytest.raises(TypeError):
        await client.update(1, duplicate_of=value)


@pytest.mark.parametrize(
    "value",
    [1, "1", "+1", "-1", "=1", [1], ["1"], ["+1", "-2"], [1, 2]],
    ids=repr,
)
async def test_kwargs_blocks_valid(server, client, testdata, value):
    """Verify valid blocks parameter parsing."""
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    await client.update(1, blocks=value)


async def test_bug_objects(server, client, testdata):
    """Verify update() accepts Bug instances for target ids and relation fields."""
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(1)

    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    (update,) = await client.update(
        bug,
        blocks=bug,
        depends=[bug],
        duplicate_of=bug,
    )
    assert update.id == bug.id


async def test_no_changes(server, client, testdata):
    """Verify update() handles responses with no modified fields."""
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
    assert change.time == datetime.fromisoformat("2024-08-19T10:49:01Z")
    assert change.comment is None
    assert change.changes == {}
    assert list(change) == []
    assert "summary" not in change
    with pytest.raises(KeyError):
        _ = change["summary"]


async def test_change(server, client, testdata):
    """Verify update() parses field changes and supports mapping operations."""
    server.respond_one(200, testdata / "bugzilla/update/summary.json")
    (update,) = await client.update(1, summary="new summary")

    assert update
    assert len(update) == 1
    assert update.id == 123
    assert update.time == datetime.fromisoformat("2024-08-19T10:49:01Z")
    assert update.comment is None
    expected = dedent("""
        === Bug #123 ===
        --- Updated fields ---
        summary: old summary -> new summary
    """).strip()
    assert str(update) == expected
    assert repr(update) == "<BugUpdate id=123 changes=1 comment=false>"

    assert "summary" in update
    assert "status" not in update
    assert list(update) == ["summary"]

    changes = update.changes
    assert list(changes.keys()) == ["summary"]

    summary_change = update["summary"]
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
        == 'BugChange(added=["new summary"], removed=["old summary"])'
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


async def test_update_multiple(server, client, testdata):
    """Verify update() accepts a mixed sequence of IDs, aliases, and Bug instances."""
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(1)

    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    updates = await client.update([1, "alias", bug], status="ASSIGNED")
    assert len(updates) >= 1


async def test_custom_fields(server, client, testdata):
    """Verify cf_* custom field updates accept strings, ints, lists, and None."""
    server.respond_one(200, CUSTOM_FIELDS_RESPONSE)
    server.respond_one(200, testdata / "bugzilla/update/no-changes.json")
    await client.update(
        1,
        cf_str="value",
        cf_int=42,
        cf_list=["a", "b"],
        cf_clear=None,
    )

    with pytest.raises(TypeError):
        await client.update(1, cf_invalid=object())
