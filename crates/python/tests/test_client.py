"""Tests for generic client creation."""

from itertools import chain

import pytest
from bugbite import BugbiteError

from .bugzilla import CLIENTS as BUGZILLA_CLIENTS
from .redmine import CLIENTS as REDMINE_CLIENTS

CLIENTS = list(chain(BUGZILLA_CLIENTS, REDMINE_CLIENTS))


@pytest.mark.parametrize("cls", CLIENTS)
def test_no_base(cls):
    with pytest.raises(TypeError):
        cls()


@pytest.mark.parametrize("cls", CLIENTS)
def test_invalid_url(cls):
    with pytest.raises(BugbiteError, match="invalid URL"):
        cls("not-a-valid-url")


@pytest.mark.parametrize("cls", CLIENTS)
def test_kwargs(cls):
    with pytest.raises(TypeError):
        cls("http://foo.bar", "name")


@pytest.mark.parametrize("cls", CLIENTS)
def test_new(cls):
    cls("http://foo.bar", name="name", key="key")

    with pytest.raises(BugbiteError, match="invalid connection name"):
        cls("http://foo.bar", name="invalid_name")


@pytest.mark.parametrize("cls", CLIENTS)
async def test_from_env(cls, server, testdata):
    # invalid
    with pytest.raises(TypeError, match="unexpected keyword argument"):
        cls.from_env("http://foo.bar", name="name", key="key")
    with pytest.raises(BugbiteError, match="invalid connection name"):
        cls.from_env("http://foo.bar", name="invalid_name")

    # no auth available
    client = cls.from_env(server.url)
    assert not client.is_authenticated

    # auth from generic connection vars for unnamed connection
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_USER", "user")
        mp.setenv("BUGBITE_CONNECTION_KEY", "key")
        client = cls.from_env(server.url)
        assert client.is_authenticated
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_USER", "user")
        mp.setenv("BUGBITE_CONNECTION_PASSWORD", "password")
        client = cls.from_env(server.url)
        assert client.is_authenticated

    # auth from connection specific vars for named connection
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_USER", "user")
        mp.setenv("BUGBITE_CONNECTION_KEY", "key")
        client = cls.from_env(server.url, name="foobar")
        assert not client.is_authenticated
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_FOOBAR_USER", "user")
        mp.setenv("BUGBITE_FOOBAR_KEY", "key")
        client = cls.from_env(server.url, name="foobar")
        assert client.is_authenticated
    with pytest.MonkeyPatch.context() as mp:
        mp.setenv("BUGBITE_FOOBAR_USER", "user")
        mp.setenv("BUGBITE_FOOBAR_PASSWORD", "password")
        client = cls.from_env(server.url, name="foobar")
        assert client.is_authenticated


@pytest.mark.parametrize("cls", CLIENTS)
def test_config(cls, server):
    """Test service config support."""
    client = cls(base=server.url)
    assert client.config.to_dict() == {"base": server.url}
    client = cls(base=server.url, name="conn")
    assert client.config.to_dict() == {"base": server.url, "name": "conn"}

    # verify shared attr access
    for k, v in client.config.to_dict().items():
        assert getattr(client.config, k) == v
