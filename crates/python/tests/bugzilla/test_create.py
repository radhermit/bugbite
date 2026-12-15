"""Tests for the Bugzilla client create method."""

import re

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


async def test_create(server, client_with_auth, testdata_dir):
    kwargs = {field: "value" for field in REQUIRED_FIELDS_WITHOUT_DEFAULTS}
    server.respond_one(200, testdata_dir / "bugzilla/create/creation.json")
    id = await client_with_auth.create(**kwargs)
    assert id == 123
