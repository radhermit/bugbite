"""Tests for the Bugzilla client attachment.get() and attachment.get_item() methods."""

from pathlib import Path

import pytest
from bugbite import BugbiteError


async def test_no_ids(client):
    with pytest.raises(TypeError):
        await client.attachment.get()
    with pytest.raises(TypeError):
        await client.attachment.get_item()


async def test_multiple_id_params(client):
    with pytest.raises(TypeError):
        await client.attachment.get(1, 2, 3)
    with pytest.raises(TypeError):
        await client.attachment.get_item(1, 2, 3)


async def test_nonexistent_bug(server, client, testdata):
    server.respond_one(404, testdata / "bugzilla/errors/nonexistent-bug.json")

    with pytest.raises(BugbiteError, match="Bug #1 does not exist"):
        await client.attachment.get_item(1)


async def test_nonexistent_attachment(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/attachment/get/nonexistent.json")

    with pytest.raises(BugbiteError, match="nonexistent attachment: 1"):
        await client.attachment.get(1)


async def test_get(server, client, testdata):
    server.respond_one(200, testdata / "bugzilla/attachment/get/single-plain-text.json")

    (attachment,) = await client.attachment.get(123)
    assert str(attachment) == "123: test.txt (test.txt)"


async def test_get_item(server, client, testdata):
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/bugs-with-attachments.json"
    )

    attachments = await client.attachment.get_item(1)
    assert len(attachments) == 3


@pytest.fixture
async def attachment(server, client, testdata):
    """Fetch a sample plain-text attachment from the mock server."""
    server.respond_one(200, testdata / "bugzilla/attachment/get/single-plain-text.json")
    (attachment,) = await client.attachment.get(123)
    return attachment


async def test_save_default_filename(attachment, tmp_path, monkeypatch):
    """Verify save() defaults to writing file_name in the current working directory."""
    monkeypatch.chdir(tmp_path)

    saved = attachment.save()
    assert isinstance(saved, Path)
    assert saved == Path(attachment.file_name)
    assert saved.read_bytes() == bytes(attachment)


async def test_save_to_directory(attachment, tmp_path):
    """Verify save() appends file_name when given an existing directory path."""
    saved = attachment.save(tmp_path)
    assert saved == tmp_path / attachment.file_name
    assert saved.read_bytes() == bytes(attachment)


async def test_save_to_explicit_file(attachment, tmp_path):
    """Verify save() writes directly to an explicit target file path."""
    dest = tmp_path / "custom-name.txt"

    saved = attachment.save(dest)
    assert saved == dest
    assert saved.read_bytes() == bytes(attachment)


async def test_save_str_and_pathlike(attachment, tmp_path):
    """Verify save() accepts both str and os.PathLike destination paths."""
    str_dest = str(tmp_path / "from-str.txt")
    saved_str = attachment.save(str_dest)
    assert saved_str == Path(str_dest)
    assert saved_str.read_bytes() == bytes(attachment)

    pathlike_dest = tmp_path / "from-pathlike.txt"
    saved_pathlike = attachment.save(pathlike_dest)
    assert saved_pathlike == pathlike_dest
    assert saved_pathlike.read_bytes() == bytes(attachment)


async def test_save_missing_parent_directory(attachment, tmp_path):
    """Verify save() raises OSError when the destination parent directory does not exist."""
    dest = tmp_path / "nonexistent" / "file.txt"

    with pytest.raises(OSError):
        attachment.save(dest)


async def test_save_sanitizes_traversal_filename(
    server, client, testdata, tmp_path, monkeypatch
):
    """Verify save() strips directory traversal components from server-supplied filenames."""
    monkeypatch.chdir(tmp_path)
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-relative-path.json"
    )

    (attachment,) = await client.attachment.get(123)
    saved = attachment.save()

    assert saved == Path("escaped.txt")
    assert (tmp_path / "escaped.txt").read_bytes() == b"hello"
    assert not (tmp_path.parent / "escaped.txt").exists()
