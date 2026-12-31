"""Tests for the Redmine client get method."""

import pytest


async def test_no_ids(client):
    """Verify get() raises TypeError when called without arguments."""
    with pytest.raises(TypeError):
        await client.get()


async def test_multiple_id_params(client):
    """Verify get() raises TypeError when passed multiple positional arguments."""
    with pytest.raises(TypeError):
        await client.get(1, 2, 3)


async def test_invalid_id(client):
    """Verify get() rejects invalid ID types and strings."""
    for value in [True, False, "", "1", object()]:
        with pytest.raises(TypeError):
            await client.get(value)


@pytest.mark.parametrize("id", [1, [1]], ids=repr)
async def test_get_single(server, client, testdata, id):
    """Verify get() retrieves a single issue by ID or Issue instance."""
    server.respond_every(200, testdata / "redmine/get/single.json")
    (issue,) = await client.get(id)
    assert issue.id == 1

    # re-fetch using Issue object directly
    (refetched,) = await client.get(issue)
    assert refetched == issue
