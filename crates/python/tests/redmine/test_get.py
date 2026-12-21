"""Tests for the Redmine client get method."""

import pytest


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.get()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.get(1, 2, 3)


async def test_invalid_id(client):
    for value in [True, False, object()]:
        with pytest.raises(TypeError):
            await client.get(value)


@pytest.mark.parametrize("id", [1, "1", [1], ["1"]], ids=repr)
async def test_get_single(server, client, testdata, id):
    server.respond_one(200, testdata / "redmine/get/single.json")
    (issue,) = await client.get(id)
    assert issue.id == 1
