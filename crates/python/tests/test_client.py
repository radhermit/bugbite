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
def test_kwargs_invalid(cls):
    with pytest.raises(TypeError, match="takes 1 positional arguments"):
        cls("https://foo.bar", "name")
    with pytest.raises(TypeError, match="unexpected keyword argument"):
        cls("https://foo.bar", unknown="value")
    with pytest.raises(TypeError, match="must be real number, not str"):
        cls("https://foo.bar", timeout="invalid")
    with pytest.raises(OverflowError, match="can't convert negative int to unsigned"):
        cls("https://foo.bar", concurrent=-1)


@pytest.mark.parametrize("cls", CLIENTS)
def test_new(cls):
    # invalid
    with pytest.raises(BugbiteError, match="invalid connection name"):
        cls("https://foo.bar", name="invalid_name")

    # valid client and auth parameters
    client = cls(
        "https://foo.bar",
        name="name",
        user="user",
        key="key",
        timeout=10.0,
        concurrent=2,
        proxy="none",
    )
    assert client.name == "name"
    assert client.is_authenticated

    # explicit None values are ignored
    client = cls("https://foo.bar", name=None, timeout=None, key=None, proxy=None)
    assert client.name is None


@pytest.mark.parametrize("cls", CLIENTS)
def test_client_certificate(cls, testdata, monkeypatch):
    """Verify TLS certificate handling."""
    with pytest.raises(TypeError):
        cls("http://foo.bar", certificate=123)

    # unset config dir for relative paths
    for cert in ["nonexistent.pem", "cert.pem"]:
        with pytest.raises(BugbiteError, match="cannot find relative certificate"):
            cls("http://foo.bar", certificate=cert)

    # nonexistent absolute file path
    with pytest.raises(BugbiteError, match="No such file or directory"):
        cls("http://foo.bar", certificate="/abs/path/to/cert.pem")

    # with config dir set
    with monkeypatch.context() as mp:
        mp.setenv("BUGBITE_CONFIG_DIR", str(testdata / "config"))
        with pytest.raises(BugbiteError, match="No such file or directory"):
            cls("http://foo.bar", certificate="nonexistent.pem")

        # valid
        abspath = str(testdata / "config" / "certificates" / "cert.pem")
        for cert in ["cert.pem", abspath]:
            cls("http://foo.bar", certificate=cert)


@pytest.mark.parametrize("cls", CLIENTS)
async def test_from_env(cls, server, testdata, monkeypatch):
    # invalid
    with pytest.raises(TypeError, match="unexpected keyword argument"):
        cls.from_env("https://foo.bar", name="name", key="key")
    with pytest.raises(BugbiteError, match="invalid connection name"):
        cls.from_env("https://foo.bar", name="invalid_name")

    # no auth available
    client = cls.from_env(server.url)
    assert not client.is_authenticated

    # auth from generic connection vars for unnamed connection
    with monkeypatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_USER", "user")
        mp.setenv("BUGBITE_CONNECTION_KEY", "key")
        client = cls.from_env(server.url)
        assert client.is_authenticated
    with monkeypatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_USER", "user")
        mp.setenv("BUGBITE_CONNECTION_PASSWORD", "password")
        client = cls.from_env(server.url)
        assert client.is_authenticated

    # auth from connection specific vars for named connection
    with monkeypatch.context() as mp:
        mp.setenv("BUGBITE_CONNECTION_USER", "user")
        mp.setenv("BUGBITE_CONNECTION_KEY", "key")
        client = cls.from_env(server.url, name="foobar")
        assert not client.is_authenticated
    with monkeypatch.context() as mp:
        mp.setenv("BUGBITE_FOOBAR_USER", "user")
        mp.setenv("BUGBITE_FOOBAR_KEY", "key")
        client = cls.from_env(server.url, name="foobar")
        assert client.is_authenticated
    with monkeypatch.context() as mp:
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
