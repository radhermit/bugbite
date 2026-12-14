import pytest
from bugbite.redmine import Redmine


@pytest.fixture
def client(test_config) -> Redmine:
    return test_config.service("redmine-test")
