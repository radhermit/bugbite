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


async def test_authentication_required(server, client_no_auth):
    kwargs = {field: "value" for field in REQUIRED_FIELDS_WITHOUT_DEFAULTS}
    with pytest.raises(BugbiteError, match="authentication required"):
        await client_no_auth.create(**kwargs)


async def test_unexpected_kwargs(server, client):
    with pytest.raises(
        TypeError, match=re.escape("unexpected keyword argument(s): kwargs")
    ):
        await client.create(kwargs="")


async def test_create_required_fields(server, client, testdata):
    """Verify creating a bug specifying only the required fields."""
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    kwargs = {field: "value" for field in REQUIRED_FIELDS_WITHOUT_DEFAULTS}
    id = await client.create(**kwargs)
    assert id == 123


async def test_create_all_fields_many(server, client, testdata):
    """Verify creating a bug specifying all fields using multiple values where optional."""
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    kwargs = {
        "alias": ["alias1", "alias2"],
        "assignee": "assignee",
        "blocks": ["1", 2],
        "cc": ["person1", "person2"],
        "component": "TestComponent",
        "depends": ["3", 4],
        "description": "description",
        "flags": ["flag1+", "flag2-"],
        "groups": ["group1", "group2"],
        "keywords": ["kw1", "kw2"],
        "os": "os",
        "platform": "platform",
        "priority": "high",
        "product": "TestProduct",
        "qa": "qa",
        "resolution": "CONFIRMED",
        "see_also": ["https://url1.com", "https://url2.com"],
        "severity": "severe",
        "status": "OPEN",
        "summary": "summary",
        "target": "1.0",
        "url": "https://foo.bar",
        "version": "0.9",
        "whiteboard": "whiteboard",
        "cf_field1": "value1",
        "cf_field2": "value2",
    }
    id = await client.create(**kwargs)
    assert id == 123


async def test_create_all_fields_one(server, client, testdata):
    """Verify creating a bug specifying all fields using single values where optional."""
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    kwargs = {
        "alias": "alias1",
        "assignee": "assignee",
        "blocks": "1",
        "cc": "person1",
        "component": "TestComponent",
        "depends": "3",
        "description": "description",
        "flags": "flag1+",
        "groups": "group1",
        "keywords": "kw1",
        "os": "os",
        "platform": "platform",
        "priority": "high",
        "product": "TestProduct",
        "qa": "qa",
        "resolution": "CONFIRMED",
        "see_also": "https://url1.com",
        "severity": "severe",
        "status": "OPEN",
        "summary": "summary",
        "target": "1.0",
        "url": "https://foo.bar",
        "version": "0.9",
        "whiteboard": "whiteboard",
        "cf_field1": "value1",
        "cf_field2": "value2",
    }
    id = await client.create(**kwargs)
    assert id == 123


async def test_bug_objects(server, client, testdata):
    """Verify create() accepts Bug instances for blocks and depends."""
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(1)

    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    kwargs = {field: "value" for field in REQUIRED_FIELDS_WITHOUT_DEFAULTS}
    id = await client.create(**kwargs, blocks=bug, depends=[bug])
    assert id == 123


async def test_templates(server, client, testdata, tmp_path):
    """Verify saving, loading, and overriding create parameters via TOML templates."""
    base_path = tmp_path / "base.toml"
    merged_path = tmp_path / "merged.toml"

    # Save initial template
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    await client.create(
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
    await client.create(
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


async def test_custom_fields(server, httpserver, client, testdata):
    """Verify custom_fields mapping and cf_* kwargs on create."""
    server.respond_one(200, testdata / "bugzilla/create/creation.json")
    bug_id = await client.create(
        product="TestProduct",
        component="TestComponent",
        summary="summary",
        description="description",
        custom_fields={"cf_str": "from_dict", "cf_dict_only": 10},
        cf_str="from_kwarg",
        cf_int=42,
        cf_list=["a", "b"],
        cf_clear=None,
    )
    assert bug_id == 123

    # Verify explicit cf_* kwargs override custom_fields entries
    request, _ = httpserver.log[-1]
    payload = request.get_json()
    assert payload["cf_str"] == "from_kwarg"
    assert payload["cf_dict_only"] == 10
    assert payload["cf_int"] == 42
    assert payload["cf_list"] == ["a", "b"]
    assert payload["cf_clear"] == ""

    with pytest.raises(TypeError):
        await client.create(
            product="TestProduct",
            component="TestComponent",
            summary="summary",
            description="description",
            cf_invalid=object(),
        )

    with pytest.raises(TypeError):
        await client.create(
            product="TestProduct",
            component="TestComponent",
            summary="summary",
            description="description",
            custom_fields={"cf_invalid": object()},
        )


async def test_humanized_custom_fields(server, httpserver, client, testdata):
    """Verify custom_fields resolves display names case-insensitively to cf_* keys."""
    server.respond_one(200, CUSTOM_FIELDS_RESPONSE)
    server.respond_one(200, testdata / "bugzilla/create/creation.json")

    bug_id = await client.create(
        product="TestProduct",
        component="TestComponent",
        summary="summary",
        description="description",
        custom_fields={"field 1": "value1"},
    )
    assert bug_id == 123

    request, _ = httpserver.log[-1]
    assert request.get_json()["cf_field1"] == "value1"

    # Subsequent call uses cached fields without another /rest/field/bug request
    with pytest.raises(BugbiteError, match="unknown custom field: Unknown Field"):
        await client.create(
            product="TestProduct",
            component="TestComponent",
            summary="summary",
            description="description",
            custom_fields={"Unknown Field": "value"},
        )
