"""Tests for the Bugzilla client attachment.create() method."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.attachment.create()


async def test_no_files(client):
    with pytest.raises(TypeError):
        await client.attachment.create(1)


async def test_nonexistent_bug(server, client, testdata, tmp_path):
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")
    file = tmp_path / "file"
    file.write_text("data")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.attachment.create(1, file)


async def test_create_single_file_single_bug(server, client, testdata, tmp_path):
    server.respond_one(200, testdata / "bugzilla/attachment/create/single.json")
    file = tmp_path / "file"
    file.write_text("data")

    ids = await client.attachment.create(1, file)
    assert ids == [[123]]


async def test_create_single_file_multiple_bugs(server, client, testdata, tmp_path):
    server.respond_one(200, testdata / "bugzilla/attachment/create/multiple.json")
    file = tmp_path / "file"
    file.write_text("data")

    ids = await client.attachment.create([1, 2], file)
    assert ids == [[123, 124]]


async def test_create_multiple_files_single_bug(server, client, tmp_path):
    server.respond_one(200, '{"ids": [3]}')
    server.respond_one(200, '{"ids": [4]}')
    file1 = tmp_path / "file1"
    file1.write_text("file1")
    file2 = tmp_path / "file2"
    file2.write_text("file2")

    ids = await client.attachment.create(1, files=[file1, file2])
    assert ids == [[3], [4]]


async def test_create_multiple_files_multiple_bug(server, client, tmp_path):
    server.respond_one(200, '{"ids": [3, 4]}')
    server.respond_one(200, '{"ids": [5, 6]}')
    file1 = tmp_path / "file1"
    file1.write_text("file1")
    file2 = tmp_path / "file2"
    file2.write_text("file2")

    ids = await client.attachment.create(ids=[1, 2], files=[file1, file2])
    assert ids == [[3, 4], [5, 6]]
