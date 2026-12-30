"""Fixtures for Redmine integration tests targeting a local container."""

import pytest
from bugbite.redmine import Redmine


@pytest.fixture
def client(test_config) -> Redmine:
    """Fixture for an authenticated client targeting a local container."""
    return test_config.service("redmine-test")
