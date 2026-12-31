"""Tests for synchronous and asynchronous Bugzilla client creation."""

import sys

import pytest
from bugbite import BugbiteError
from bugbite.bugzilla import Bugzilla, BugzillaSync

from . import CLIENTS


@pytest.mark.parametrize("cls", CLIENTS)
def test_client_repr(cls):
    client = cls("https://foo.bar")
    assert repr(client) == f"<{cls.__name__}('https://foo.bar/')>"
    assert str(client) == "bugzilla -- https://foo.bar/"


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


@pytest.mark.skipif(sys.platform == "win32", reason="requires a POSIX shell")
@pytest.mark.parametrize("cls", CLIENTS)
async def test_auth_commands(cls, server, httpserver, testdata):
    async def get(client):
        result = client.get(1)
        return await result if client.is_async else result

    def last_bug_request():
        for request, _ in reversed(httpserver.log):
            if request.path.endswith("/rest/bug/1"):
                return request
        raise AssertionError("no /rest/bug/1 request logged")

    server.respond_every(200, testdata / "bugzilla/get/single-bug.json")

    client = cls(server.url, key_command="printf 'generated\\nignored\\n'")
    await get(client)
    assert last_bug_request().args["Bugzilla_api_key"] == "generated"

    client = cls(server.url, user="user", password_command="echo generated")
    await get(client)
    request = last_bug_request()
    assert request.args["Bugzilla_login"] == "user"
    assert request.args["Bugzilla_password"] == "generated"

    client = cls(server.url, key_command="exit 1")
    with pytest.raises(BugbiteError, match="auth command failed"):
        await get(client)
