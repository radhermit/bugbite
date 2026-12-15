"""Tests for the Redmine client get method."""

import pytest


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.get()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.get(1, 2, 3)


@pytest.mark.parametrize("id", [1, "1", [1], ["1"]], ids=repr)
async def test_get_single(server, client, testdata_dir, id):
    server.respond_one(200, testdata_dir / "redmine/get/single.json")
    (issue,) = await client.get(id)
    assert issue.id == 1
