"""Tests for the Bugzilla client search method."""

import re
from textwrap import dedent

import pytest
from bugbite import BugbiteError


async def test_positional_args(client):
    """Verify positional arguments are rejected."""
    with pytest.raises(TypeError):
        await client.search(1)


async def test_unexpected_kwargs(client):
    """Verify unknown keyword arguments raise TypeError."""
    with pytest.raises(
        TypeError, match=re.escape("unexpected keyword argument(s): kwargs")
    ):
        await client.search(kwargs="")


async def test_empty(server, client, testdata):
    """Verify an empty search response yields an empty list."""
    server.respond_one(200, testdata / "bugzilla/search/nonexistent.json")
    bugs = [bug async for bug in client.search(id=1)]
    assert bugs == []


async def test_search(server, client, testdata):
    """Verify asynchronous search streaming yields matching Bug objects."""
    server.respond_one(200, testdata / "bugzilla/search/single.json")
    bugs = [bug async for bug in client.search(id=1, summary="summary")]
    assert len(bugs) == 1
    assert bugs[0].id == 1


@pytest.mark.parametrize(
    "value",
    ["alias", [1, "a"], "1..foo", "a..=b"],
    ids=repr,
)
async def test_kwargs_id_invalid(client, value):
    """Verify invalid id parameter parsing."""
    with pytest.raises(TypeError):
        client.search(id=value)


@pytest.mark.parametrize(
    "value",
    ["1", 1, [1, 2], ["1", 2], "1..10", "1..=10"],
    ids=repr,
)
async def test_kwargs_id_valid(client, value):
    """Verify valid id parameter parsing."""
    client.search(id=value)


async def test_custom_fields(client):
    """Verify parsing custom field search arguments."""
    client.search(cf_field1=None, cf_field2="value", cf_field3=["v1", "v2"])


@pytest.mark.parametrize("name", ["", ".", ".."])
async def test_invalid_template_name(client, name):
    """Verify invalid template names raise BugbiteError."""
    with pytest.raises(BugbiteError):
        client.search(summary="test", save_template=name)


async def test_templates(server, client, tmp_path):
    """Verify saving, loading, and overriding search parameters via TOML templates."""
    base_path = tmp_path / "base.toml"
    merged_path = tmp_path / "merged.toml"

    # Save initial template to path
    client.search(id=1, summary="crash", save_template=base_path)
    expected = dedent("""
        ids = ["1"]
        summary = ["crash"]
    """).strip()
    assert expected == base_path.read_text().strip()

    # Load saved template, extend/override parameters, and save merged template
    client.search(
        load_template=base_path,
        summary="leak",
        save_template=merged_path,
    )
    expected = dedent("""
        ids = ["1"]
        summary = ["leak"]
    """).strip()
    assert expected == merged_path.read_text().strip()
