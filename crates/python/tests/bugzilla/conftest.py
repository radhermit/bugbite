"""Fixtures for Bugzilla clients."""

import pytest
from bugbite.bugzilla import Bugzilla, BugzillaSync

from ..client import Client


@pytest.fixture
def client_async_no_auth(make_client, server) -> Bugzilla:
    return make_client(server.url, cls=Bugzilla)


@pytest.fixture
def client_async(make_client, server) -> Bugzilla:
    return make_client(server.url, cls=Bugzilla, user="user", password="password")


@pytest.fixture
def client_sync_no_auth(make_client, server) -> BugzillaSync:
    return make_client(server.url, cls=BugzillaSync)


@pytest.fixture
def client_sync(make_client, server) -> BugzillaSync:
    return make_client(server.url, cls=BugzillaSync, user="user", password="password")


@pytest.fixture(
    params=["client_async_no_auth", "client_sync_no_auth"],
    ids=["async", "sync"],
)
def client_no_auth(request):
    return Client(request.getfixturevalue(request.param))


@pytest.fixture(
    params=["client_async", "client_sync"],
    ids=["async", "sync"],
)
def client(request):
    return Client(request.getfixturevalue(request.param))
