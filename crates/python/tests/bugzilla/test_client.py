"""Tests for synchronous and asynchronous Bugzilla client creation."""

import sys

import pytest
from bugbite import BugbiteError
from bugbite.bugzilla import Bugzilla, BugzillaSync, Config

from .constants import REQUIRED_FIELDS_WITHOUT_DEFAULTS

CLIENTS = [Bugzilla, BugzillaSync]


@pytest.mark.parametrize("cls", CLIENTS)
def test_no_base(cls):
    with pytest.raises(TypeError):
        cls()


@pytest.mark.parametrize("cls", CLIENTS)
def test_invalid_url_raises(cls):
    with pytest.raises(BugbiteError, match="invalid URL"):
        cls("not-a-valid-url")


@pytest.mark.parametrize("cls", CLIENTS)
def test_kwargs(cls):
    with pytest.raises(TypeError):
        cls("http://foo.bar", "name")


@pytest.mark.parametrize("cls", CLIENTS)
def test_new(cls):
    cls("http://foo.bar", name="name", key="key")


@pytest.mark.parametrize("cls", CLIENTS, ids=lambda c: c.__name__)
def test_client_repr(cls):
    client = cls("https://foo.bar")
    assert repr(client) == f"<{cls.__name__}('https://foo.bar/')>"
    assert str(client) == "bugzilla -- https://foo.bar/"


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
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    async with Bugzilla(server.url) as client:
        (bug,) = await client.get(1)
        assert bug.id == 1


def test_sync_context_manager(server, testdata):
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    with BugzillaSync(server.url) as client:
        (bug,) = client.get(1)
        assert bug.id == 1


async def test_conversion(server, testdata):
    """Test converting between async and sync clients."""
    server.respond_every(200, testdata / "bugzilla/get/single-bug.json")

    async_client = Bugzilla(server.url)
    (bug1,) = await async_client.get(1)
    converted_sync = async_client.to_sync()
    assert not converted_sync.is_async
    (bug2,) = converted_sync.get(1)

    sync_client = BugzillaSync(server.url)
    (bug3,) = sync_client.get(1)
    converted_async = sync_client.to_async()
    assert converted_async.is_async
    (bug4,) = await converted_async.get(1)

    assert bug1 == bug2 == bug3 == bug4


async def test_from_env(server, testdata):
    # invalid
    with pytest.raises(TypeError, match="unexpected keyword argument"):
        Bugzilla.from_env("http://foo.bar", name="name", key="key")

    server.respond_every(200, testdata / "bugzilla/create/creation.json")
    kwargs = {field: "value" for field in REQUIRED_FIELDS_WITHOUT_DEFAULTS}

    # no auth available
    with pytest.raises(BugbiteError, match="authentication required"):
        client = Bugzilla.from_env(server.url)
        await client.create(**kwargs)

    # auth from generic connection vars for unnamed connection
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_KEY", "key")
        client = Bugzilla.from_env(server.url)
        await client.create(**kwargs)
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_USER", "user")
        mp.setenv("BUGBITE_CONNECTION_PASSWORD", "password")
        client = Bugzilla.from_env(server.url)
        await client.create(**kwargs)

    # auth from connection specific vars for named connection
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_KEY", "key")
        client = Bugzilla.from_env(server.url, name="foobar")
        with pytest.raises(BugbiteError, match="authentication required"):
            await client.create(**kwargs)
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_FOOBAR_KEY", "key")
        client = Bugzilla.from_env(server.url, name="foobar")
        await client.create(**kwargs)
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_FOOBAR_USER", "user")
        mp.setenv("BUGBITE_FOOBAR_PASSWORD", "password")
        client = Bugzilla.from_env(server.url, name="foobar")
        await client.create(**kwargs)


@pytest.mark.skipif(sys.platform == "win32", reason="requires a POSIX shell")
@pytest.mark.parametrize("cls", CLIENTS)
async def test_auth_commands(cls, server, httpserver, testdata):
    async def get(client):
        result = client.get(1)
        return await result if client.is_async else result

    server.respond_every(200, testdata / "bugzilla/get/single-bug.json")

    client = cls(server.url, key_command="printf 'generated\\nignored\\n'")
    await get(client)
    request, _ = httpserver.log[-1]
    assert request.args["Bugzilla_api_key"] == "generated"

    client = cls(server.url, user="user", password_command="echo generated")
    await get(client)
    request, _ = httpserver.log[-1]
    assert request.args["Bugzilla_login"] == "user"
    assert request.args["Bugzilla_password"] == "generated"

    client = cls(server.url, key_command="exit 1")
    with pytest.raises(BugbiteError, match="auth command failed"):
        await get(client)
