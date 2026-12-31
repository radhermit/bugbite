"""Fixtures for generic clients and mock servers."""

import json
import os
import random
import re
import string
from pathlib import Path

import pytest
from bugbite.config import Config
from pytest_httpserver import HTTPServer
from pytest_httpserver.hooks import Delay

# TODO: dynamically create this list by exposing ServiceKind in bindings
INTEGRATION_MARKERS = {
    "bugzilla": "integration tests requiring a running Bugzilla container",
    "redmine": "integration tests requiring a running Redmine container",
}


def pytest_configure(config):
    for name, description in INTEGRATION_MARKERS.items():
        config.addinivalue_line("markers", f"{name}: {description}")


def pytest_collection_modifyitems(config, items):
    markexpr = config.getoption("-m", default="")

    for item in items:
        # Auto-apply integration markers based on path segments (e.g. tests/integration/bugzilla/)
        parts = set(Path(item.fspath).parts)
        if "integration" in parts:
            for name in INTEGRATION_MARKERS:
                if name in parts:
                    item.add_marker(getattr(pytest.mark, name))

        # Skip any integration-marked test unless its marker was explicitly passed via -m
        for name in INTEGRATION_MARKERS:
            if item.get_closest_marker(name) is not None and name not in markexpr:
                item.add_marker(
                    pytest.mark.skip(reason=f"need -m {name} option to run")
                )
                break


@pytest.fixture
def random_string():
    """Return a factory function ``random_string(length=...)`` for generating unique test strings."""

    def _generate(length=10, chars=string.ascii_letters + string.digits):
        return "".join(random.choices(chars, k=length))

    return _generate


@pytest.fixture(scope="session")
def repo_root() -> Path:
    """Fixture for the repository root path."""
    return Path(__file__).resolve().parent.parent


@pytest.fixture(scope="session")
def testdata(repo_root: Path) -> Path:
    """Fixture for the testdata directory path."""
    return repo_root / "testdata"


@pytest.fixture
def test_config(testdata: Path) -> Config:
    """Fixture for the bundled test config instance."""
    return Config(testdata / "config")


class MockServer:
    """Wrapper around :class:`pytest_httpserver.HTTPServer` for mocking API responses."""

    def __init__(self, httpserver: HTTPServer) -> None:
        """Initialize the mock server wrapper.

        Args:
            httpserver: Underlying ``pytest_httpserver`` instance.
        """
        self._httpserver = httpserver

    @property
    def url(self) -> str:
        """Base URL of the running mock server."""
        return self._httpserver.url_for("/")

    def reset(self) -> None:
        """Clear all registered request handlers and request logs."""
        self._httpserver.clear()

    def respond_every(
        self,
        status: int,
        path_or_data: Path | str | dict | list,
        target: str = ".*",
        *,
        method: str | None = None,
        delay: float = 0,
    ) -> None:
        """Respond to every matching request for a given target.

        Args:
            status: HTTP status code to return.
            path_or_data: Path to a fixture file, raw JSON string, or JSON-serializable
                ``dict``/``list`` payload.
            target: Regular expression pattern matched against the request path.
            method: Optional HTTP method filter (e.g., ``"GET"``, ``"POST"``).
            delay: Optional response delay in seconds.
        """
        self._respond(
            status, path_or_data, target, method=method, oneshot=False, delay=delay
        )

    def respond_one(
        self,
        status: int,
        path_or_data: Path | str | dict | list,
        target: str = ".*",
        *,
        method: str | None = None,
        delay: float = 0,
    ) -> None:
        """Respond to a single matching request for a given target.

        Args:
            status: HTTP status code to return.
            path_or_data: Path to a fixture file, raw JSON string, or JSON-serializable
                ``dict``/``list`` payload.
            target: Regular expression pattern matched against the request path.
            method: Optional HTTP method filter (e.g., ``"GET"``, ``"POST"``).
            delay: Optional response delay in seconds.
        """
        self._respond(
            status, path_or_data, target, method=method, oneshot=True, delay=delay
        )

    def _respond(
        self,
        status: int,
        path_or_data: Path | str | dict | list,
        target: str = ".*",
        *,
        method: str | None = None,
        oneshot: bool = True,
        delay: float = 0,
    ) -> None:
        """Register a permanent or oneshot response handler for a given target.

        Args:
            status: HTTP status code to return.
            path_or_data: Path to a fixture file, raw JSON string, or JSON-serializable
                ``dict``/``list`` payload.
            target: Regular expression pattern matched against the request path.
            method: Optional HTTP method filter (e.g., ``"GET"``, ``"POST"``).
            oneshot: If ``True``, handle only a single request; otherwise match repeatedly.
            delay: Optional response delay in seconds.
        """
        if isinstance(path_or_data, Path):
            payload = path_or_data.read_text()
        elif isinstance(path_or_data, (dict, list)):
            payload = json.dumps(path_or_data)
        else:
            payload = path_or_data

        expect = (
            self._httpserver.expect_oneshot_request
            if oneshot
            else self._httpserver.expect_request
        )
        pattern = re.compile(rf"^(?:{target})$")
        handler = expect(pattern, method=method) if method else expect(pattern)
        handler.respond_with_data(
            payload,
            status=status,
            content_type="application/json",
        )
        if delay:
            handler.with_post_hook(Delay(delay))


@pytest.fixture
def make_client():
    def _make_client(base, cls=None, **kwargs):
        return cls(base, **kwargs)

    return _make_client


@pytest.fixture
def server(httpserver: HTTPServer) -> MockServer:
    return MockServer(httpserver)


@pytest.fixture(autouse=True)
def clean_env(monkeypatch):
    """Unset external bugbite environment variables for test isolation."""
    for key in list(os.environ):
        if key.startswith("BUGBITE_"):
            monkeypatch.delenv(key, raising=False)

    # don't load user configs for tests
    monkeypatch.setenv("BUGBITE_CONFIG_DIR", "")
    # disable persistent service cache
    monkeypatch.setenv("BUGBITE_CACHE_DIR", "")
