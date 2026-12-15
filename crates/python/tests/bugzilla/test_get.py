"""Tests for the Bugzilla client get method."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.get()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.get(1, 2, 3)


async def test_nonexistent_bug(server, client, testdata_dir):
    server.respond_one(404, testdata_dir / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.get(1)


async def test_invalid_response(server, client, testdata_dir):
    server.respond_one(200, testdata_dir / "bugzilla/get/invalid.json")

    with pytest.raises(
        BugbiteError,
        match="failed to parse response: missing field `bugs` at line 3 column 1",
    ):
        await client.get(1)


@pytest.mark.parametrize("id", [1, "1", [1], ["1"]], ids=repr)
async def test_get_single(server, client, testdata_dir, id):
    server.respond_one(200, testdata_dir / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(id)
    assert bug.id == 1


async def test_get_multiple(server, client, testdata_dir):
    server.respond_one(200, testdata_dir / "bugzilla/get/multiple-bugs.json")
    ids = [12345, 23456, 34567]
    bugs = await client.get(ids)
    assert [x.id for x in bugs] == ids
