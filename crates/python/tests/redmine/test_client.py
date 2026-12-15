"""Tests for synchronous and asynchronous Redmine client creation."""

import pytest
from bugbite import BugbiteError
from bugbite.redmine import Redmine, RedmineSync

CLIENTS = [Redmine, RedmineSync]


@pytest.mark.parametrize("cls", CLIENTS)
def test_invalid_url_raises(cls):
    with pytest.raises(BugbiteError):
        cls("not-a-valid-url")


@pytest.mark.parametrize("cls", CLIENTS, ids=lambda c: c.__name__)
def test_client_repr(cls):
    client = cls("https://foo.bar")
    assert repr(client) == f"<{cls.__name__}('https://foo.bar/')>"
    assert str(client) == "redmine -- https://foo.bar/"


async def test_async_context_manager(server, testdata_dir):
    server.respond_one(200, testdata_dir / "redmine/get/single.json")
    async with Redmine(server.url) as client:
        (bug,) = await client.get(1)
        assert bug.id == 1


def test_sync_context_manager(server, testdata_dir):
    server.respond_one(200, testdata_dir / "redmine/get/single.json")
    with RedmineSync(server.url) as client:
        (bug,) = client.get(1)
        assert bug.id == 1


async def test_conversion(server, testdata_dir):
    """Test converting between async and sync clients."""
    server.respond_every(200, testdata_dir / "redmine/get/single.json")

    async_client = Redmine(server.url)
    (issue1,) = await async_client.get(1)
    converted_sync = async_client.to_sync()
    assert not converted_sync.is_async
    (issue2,) = converted_sync.get(1)

    sync_client = RedmineSync(server.url)
    (issue3,) = sync_client.get(1)
    converted_async = sync_client.to_async()
    assert converted_async.is_async
    (issue4,) = await converted_async.get(1)

    assert issue1 == issue2 == issue3 == issue4
