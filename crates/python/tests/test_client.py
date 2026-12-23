"""Tests for generic client creation."""

import pytest
from bugbite import BugbiteError

from .bugzilla import CLIENTS as BUGZILLA_CLIENTS
from .redmine import CLIENTS as REDMINE_CLIENTS

CLIENTS = BUGZILLA_CLIENTS + REDMINE_CLIENTS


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
