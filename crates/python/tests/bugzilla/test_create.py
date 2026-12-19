"""Tests for the Bugzilla client create method."""

import re
from textwrap import dedent

import pytest
from bugbite import BugbiteError

from .constants import *


async def test_missing_required_fields_without_defaults(client):
    fields = ", ".join(REQUIRED_FIELDS_WITHOUT_DEFAULTS)
    with pytest.raises(
        BugbiteError,
        match=f"missing required fields: {fields}",
    ):
        await client.create()


@pytest.mark.parametrize("field", REQUIRED_FIELDS)
async def test_empty_required_fields(client, field):
    kwargs = {k: "value" for k in REQUIRED_FIELDS if k != field}
    kwargs[field] = ""
    with pytest.raises(BugbiteError, match=f"missing required fields: {field}"):
        await client.create(**kwargs)


async def test_authentication_required(server, client):
    kwargs = {field: "value" for field in REQUIRED_FIELDS_WITHOUT_DEFAULTS}
    with pytest.raises(BugbiteError, match="authentication required"):
        await client.create(**kwargs)


async def test_unexpected_kwargs(server, client):
    with pytest.raises(
        TypeError, match=re.escape("unexpected keyword argument(s): kwargs")
    ):
        await client.create(kwargs="")


async def test_create(server, client_with_auth, testdata):
    kwargs = {field: "value" for field in REQUIRED_FIELDS_WITHOUT_DEFAULTS}
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    id = await client_with_auth.create(**kwargs)
    assert id == 123


async def test_templates(server, client_with_auth, testdata, tmp_path):
    """Verify saving, loading, and overriding create parameters via TOML templates."""
    base_path = tmp_path / "base.toml"
    merged_path = tmp_path / "merged.toml"

    # Save initial template
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    await client_with_auth.create(
        summary="Test bug",
        product="Product",
        description="desc",
        component="General",
        save_template=base_path,
    )
    expected = dedent("""
        component = "General"
        description = "desc"
        product = "Product"
        summary = "Test bug"
    """).strip()
    assert expected == base_path.read_text().strip()

    # Load saved template, override summary, and save merged template
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    await client_with_auth.create(
        load_template=base_path,
        summary="Overridden summary",
        save_template=merged_path,
    )
    expected = dedent("""
        component = "General"
        description = "desc"
        product = "Product"
        summary = "Overridden summary"
    """).strip()
    assert expected == merged_path.read_text().strip()
