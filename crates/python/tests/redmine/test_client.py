"""Tests for synchronous and asynchronous Redmine client creation."""

import sys

import pytest
from bugbite import BugbiteError
from bugbite.redmine import Config, Redmine, RedmineSync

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


def test_config(server):
    """Test service config support."""
    with pytest.raises(ValueError, match="missing field `base`"):
        Config.from_dict({})

    # verify conversion to and from dict using default values
    data = {"base": server.url}
    config = Config.from_dict(data)
    assert data == config.to_dict()


@pytest.mark.parametrize("cls", CLIENTS)
def test_config_attrs(cls, server):
    """Test service config attribute support."""
    data = {"base": server.url, "name": "service", "max_search_results": 10}
    config = Config.from_dict(data)

    # verify service creation
    service = cls.from_config(config)
    assert service.config == config

    # verify shared attr access
    for k, v in config.to_dict().items():
        assert getattr(service.config, k) == v


async def test_async_context_manager(server, testdata):
    server.respond_one(200, testdata / "redmine/get/single.json")
    async with Redmine(server.url) as client:
        (bug,) = await client.get(1)
        assert bug.id == 1


def test_sync_context_manager(server, testdata):
    server.respond_one(200, testdata / "redmine/get/single.json")
    with RedmineSync(server.url) as client:
        (bug,) = client.get(1)
        assert bug.id == 1


async def test_conversion(server, testdata):
    """Test converting between async and sync clients."""
    server.respond_every(200, testdata / "redmine/get/single.json")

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


@pytest.mark.skipif(sys.platform == "win32", reason="requires a POSIX shell")
@pytest.mark.parametrize("cls", CLIENTS)
async def test_auth_commands(cls, server, httpserver, testdata):
    async def get(client):
        result = client.get(1)
        return await result if client.is_async else result

    server.respond_every(200, testdata / "redmine/get/single.json")

    client = cls(server.url, key_command="printf 'generated\\nignored\\n'")
    await get(client)
    request, _ = httpserver.log[-1]
    assert request.headers["X-Redmine-API-Key"] == "generated"

    client = cls(server.url, user="user", password_command="echo generated")
    await get(client)
    request, _ = httpserver.log[-1]
    assert request.authorization.username == "user"
    assert request.authorization.password == "generated"

    client = cls(server.url, key_command="exit 1")
    with pytest.raises(BugbiteError, match="auth command failed"):
        await get(client)
