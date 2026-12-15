"""Fixtures for generic clients and mock servers."""

import os
import random
import re
import string
from pathlib import Path

import pytest
from bugbite.config import Config
from pytest_httpserver import HTTPServer

# TODO: dynamically create this list by exposing ServiceKind in bindings
INTEGRATION_MARKERS = {
    "bugzilla": "integration tests requiring a running Bugzilla container",
    "redmine": "integration tests requiring a running Redmine container",
}


def pytest_configure(config):
    # don't load user configs for tests
    os.environ["BUGBITE_CONFIG_DIR"] = ""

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
def testdata_dir(repo_root: Path) -> Path:
    """Fixture for the testdata directory path."""
    return repo_root / "testdata"


@pytest.fixture
def test_config(testdata_dir: Path) -> Config:
    """Fixture for the bundled test config instance."""
    return Config(testdata_dir / "config")


class MockServer:
    def __init__(self, httpserver: HTTPServer, testdata_dir: Path) -> None:
        self._httpserver = httpserver
        self._testdata_dir = testdata_dir

    @property
    def url(self) -> str:
        return self._httpserver.url_for("/")

    def respond_every(self, status: int, path_or_data: str, target: str = ".*") -> None:
        """Respond to every request for a given target."""
        self._respond(status, path_or_data, target, oneshot=False)

    def respond_one(self, status: int, path_or_data: str, target: str = ".*") -> None:
        """Respond to one request for a given target."""
        self._respond(status, path_or_data, target, oneshot=True)

    def _respond(
        self,
        status: int,
        path_or_data: str,
        target: str = ".*",
        *,
        oneshot: bool = True,
    ) -> None:
        """Register a permanent or oneshot response handler for a given target."""
        path = self._testdata_dir / path_or_data
        payload = path.read_text() if os.path.sep in path_or_data else path_or_data

        expect = (
            self._httpserver.expect_oneshot_request
            if oneshot
            else self._httpserver.expect_request
        )
        expect(re.compile(target)).respond_with_data(
            payload,
            status=status,
            content_type="application/json",
        )


@pytest.fixture
def make_client():
    def _make_client(base, cls=None, **kwargs):
        return cls(base, **kwargs)

    return _make_client


@pytest.fixture
def server(httpserver: HTTPServer, testdata_dir: Path) -> MockServer:
    return MockServer(httpserver, testdata_dir)


@pytest.fixture(autouse=True)
def clean_env(monkeypatch):
    """Unset external bugbite environment variables for test isolation."""
    for key in list(os.environ):
        if key.startswith("BUGBITE_"):
            monkeypatch.delenv(key, raising=False)

    # don't load user configs for tests
    monkeypatch.setenv("BUGBITE_CONFIG_DIR", "")
