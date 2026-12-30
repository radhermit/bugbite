"""Tests for the Bugzilla client attachment.create() method."""

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    """Verify attachment.create() raises TypeError when called without arguments."""
    with pytest.raises(TypeError):
        await client.attachment.create()


async def test_no_files(client):
    """Verify attachment.create() raises TypeError when files are omitted."""
    with pytest.raises(TypeError):
        await client.attachment.create(1)


async def test_invalid_id(client, tmp_path):
    """Verify attachment.create() rejects invalid ID types and empty string aliases."""
    file = tmp_path / "file"
    file.write_text("data")

    for value in [True, False, "", object()]:
        with pytest.raises(TypeError):
            await client.attachment.create(value, file)


async def test_nonexistent_bug(server, client, testdata, tmp_path):
    """Verify attachment.create() raises BugbiteError when the target bug does not exist."""
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")
    file = tmp_path / "file"
    file.write_text("data")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.attachment.create(1, file)


async def test_create_single_file_single_bug(server, client, testdata, tmp_path):
    """Verify attachment.create() attaches a single file to a bug by ID, alias, or Bug instance."""
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = await client.get(1)

    server.respond_every(
        200,
        testdata / "bugzilla/attachment/create/single.json",
        target="/rest/bug/1/attachment",
    )
    file = tmp_path / "file"
    file.write_text("data")

    for target in [1, "1", bug]:
        ids = await client.attachment.create(target, file)
        assert ids == [[123]]


async def test_create_single_file_multiple_bugs(server, client, testdata, tmp_path):
    """Verify attachment.create() attaches a single file to multiple bugs."""
    server.respond_one(200, testdata / "bugzilla/attachment/create/multiple.json")
    file = tmp_path / "file"
    file.write_text("data")

    ids = await client.attachment.create([1, 2], file)
    assert ids == [[123, 124]]


async def test_create_multiple_files_single_bug(server, client, tmp_path):
    """Verify attachment.create() attaches multiple files to a single bug."""
    server.respond_one(200, '{"ids": [3]}')
    server.respond_one(200, '{"ids": [4]}')
    file1 = tmp_path / "file1"
    file1.write_text("file1")
    file2 = tmp_path / "file2"
    file2.write_text("file2")

    ids = await client.attachment.create(1, files=[file1, file2])
    assert ids == [[3], [4]]


async def test_create_multiple_files_multiple_bug(server, client, tmp_path):
    """Verify attachment.create() attaches multiple files to multiple bugs."""
    server.respond_one(200, '{"ids": [3, 4]}')
    server.respond_one(200, '{"ids": [5, 6]}')
    file1 = tmp_path / "file1"
    file1.write_text("file1")
    file2 = tmp_path / "file2"
    file2.write_text("file2")

    ids = await client.attachment.create(ids=[1, 2], files=[file1, file2])
    assert ids == [[3, 4], [5, 6]]
