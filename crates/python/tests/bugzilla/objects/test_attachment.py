"""Tests for the Attachment class and its methods."""

import base64
from datetime import datetime
from pathlib import Path

import pytest
from bugbite import BugbiteError


async def test_eq_and_hash(server, client, testdata):
    server.respond_every(
        200, testdata / "bugzilla/attachment/get/single-plain-text.json"
    )
    (attachment1,) = await client.attachment.get(123)
    (attachment2,) = await client.attachment.get(123)
    assert attachment1 is not attachment2
    assert attachment1 == attachment2
    assert hash(attachment1) == hash(attachment2)
    assert len({attachment1, attachment2}) == 1


async def test_attrs(server, client, testdata):
    server.respond_every(
        200, testdata / "bugzilla/attachment/get/single-plain-text.json"
    )
    (attachment,) = await client.attachment.get(123)
    attrs = attachment.to_dict()
    assert attrs == {
        "id": 123,
        "bug_id": 321,
        "file_name": "test.txt",
        "summary": "test.txt",
        "size": 8,
        "creator": "person",
        "content_type": "text/plain",
        "is_private": False,
        "is_obsolete": False,
        "is_patch": False,
        "created": "2024-02-19T08:35:02Z",
        "updated": "2024-02-19T08:35:02Z",
        "flags": [],
        "data": "YnVnYml0ZQo=",
    }

    assert not attachment.is_empty
    assert not attachment.is_deleted
    assert bytes(attachment) == attachment.data
    assert repr(attachment) == f'<Attachment 123 "test.txt" at {id(attachment):#x}>'
    assert str(attachment) == "123: test.txt (test.txt)"
    assert len(attachment) == 8
    assert bool(attachment)

    # attr methods
    for field, value in attrs.items():
        attr = getattr(attachment, field)
        if isinstance(attr, datetime):
            assert attr == datetime.fromisoformat(value)
        elif isinstance(attr, bytes):
            assert attr == base64.b64decode(value)
        else:
            assert attr == value


async def test_is_deleted(server, client, testdata):
    server.respond_every(200, testdata / "bugzilla/attachment/get/deleted.json")

    # deleted attachment raise errors by default
    with pytest.raises(BugbiteError, match="deleted attachment: 21"):
        await client.attachment.get(21)

    # allow them to be returned
    (attachment,) = await client.attachment.get(21, deleted=True)
    assert attachment.is_deleted


async def test_is_empty(server, client, testdata):
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-without-data.json"
    )
    (attachment,) = await client.attachment.get(123, data=False)
    assert attachment.is_empty
    assert len(attachment) == 0
    assert not bool(attachment)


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


async def test_save_sanitizes_traversal(
    server, client, testdata, tmp_path, monkeypatch
):
    """Verify save() strips directory traversal components from filenames."""
    monkeypatch.chdir(tmp_path)
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-relative-path.json"
    )

    (attachment,) = await client.attachment.get(123)
    assert attachment.file_name == "../escaped.txt"

    # saving strips traversal from file name
    saved = attachment.save()
    assert saved == Path("escaped.txt")
    assert (tmp_path / "escaped.txt").read_bytes() == b"hello"
    assert not (tmp_path.parent / "escaped.txt").exists()

    # verify explicit directory target also sanitizes traversal
    subdir = tmp_path / "sub"
    subdir.mkdir()
    saved = attachment.save(subdir)
    assert saved == subdir / "escaped.txt"
    assert saved.read_bytes() == b"hello"


async def test_save_invalid_filename(server, client, testdata, tmp_path, monkeypatch):
    """Verify save() with invalid filename."""
    monkeypatch.chdir(tmp_path)
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-bad-filename.json"
    )

    (attachment,) = await client.attachment.get(123)

    with pytest.raises(ValueError, match="invalid filename: .."):
        attachment.save()
    with pytest.raises(ValueError, match="invalid filename: .."):
        attachment.save(tmp_path)

    saved = attachment.save("attachment")
    assert saved == Path("attachment")
    assert (tmp_path / "attachment").read_bytes() == b"hello"


async def test_save_overwrite(attachment, tmp_path):
    """Verify save() overwrites existing files by default and raises when overwrite=False."""
    dest = tmp_path / "nonexistent"
    attachment.save(dest, overwrite=False)
    assert dest.read_bytes() == bytes(attachment)

    dest = tmp_path / "existing.txt"
    dest.write_text("old content")

    with pytest.raises(FileExistsError):
        attachment.save(dest, overwrite=False)
    assert dest.read_text() == "old content"

    saved = attachment.save(dest)
    assert saved == dest
    assert dest.read_bytes() == bytes(attachment)


async def test_save_empty_attachment(server, client, testdata):
    """Verify save() raises ValueError when attachment has no data."""
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-without-data.json"
    )
    (attachment,) = await client.attachment.get(123, data=False)
    assert attachment.is_empty
    with pytest.raises(ValueError, match="attachment has no data"):
        attachment.save()


async def test_open(attachment, server, client, testdata):
    """Verify open() supports both binary and text modes."""
    # default binary mode ("rb")
    with attachment.open() as f:
        assert f.read() == b"bugbite\n"
        f.seek(0)
        assert f.read(3) == b"bug"

    # text mode ("r" and "rt")
    with attachment.open("r") as f:
        assert f.read() == "bugbite\n"
    with attachment.open("rt", encoding="utf-8") as f:
        assert f.readline() == "bugbite\n"

    # invalid mode or binary + encoding raises ValueError
    with pytest.raises(ValueError, match="invalid mode"):
        attachment.open("wb")
    with pytest.raises(ValueError, match="binary mode"):
        attachment.open("rb", encoding="utf-8")

    # empty attachment raises ValueError
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-without-data.json"
    )
    (attachment,) = await client.attachment.get(123, data=False)
    with pytest.raises(ValueError, match="attachment has no data"):
        attachment.open()


async def test_text(attachment, server, client, testdata):
    """Verify text() decodes attachment data via open()."""
    assert attachment.text() == "bugbite\n"

    # empty attachment raises ValueError
    server.respond_one(
        200, testdata / "bugzilla/attachment/get/single-without-data.json"
    )
    (attachment,) = await client.attachment.get(123, data=False)
    with pytest.raises(ValueError, match="attachment has no data"):
        attachment.text()
