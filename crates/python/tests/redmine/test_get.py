"""Tests for the Redmine client get method."""

import pytest


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.get()


@pytest.mark.parametrize("id", [1, "1", [1], ["1"]], ids=repr)
async def test_get_single(server, client, id):
    server.respond_one(200, "redmine/get/single.json")
    (issue,) = await client.get(id)
    assert issue.id == 1
