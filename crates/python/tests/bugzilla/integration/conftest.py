"""Fixtures for Bugzilla integration tests targeting a local container."""

import pytest
from bugbite.bugzilla import Bugzilla


@pytest.fixture
def client(test_config) -> Bugzilla:
    """Fixture for an authenticated client targeting a local container."""
    return test_config.service("bugzilla-test")
