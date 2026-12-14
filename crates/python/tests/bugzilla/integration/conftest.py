"""Fixtures for Bugzilla clients targeting a docker instance."""

import pytest
from bugbite.bugzilla import Bugzilla


@pytest.fixture
def client(test_config) -> Bugzilla:
    return test_config.service("bugzilla-test")
