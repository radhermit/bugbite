"""Tests for synchronous client behavior outside an async event loop.

Operational parity is covered by the unified async/sync client fixtures; these tests
verify direct main-thread execution of the generated synchronous wrappers.
"""


def test_get(server, client_sync, testdata):
    server.respond_one(200, testdata / "bugzilla/get/single-bug.json")
    (bug,) = client_sync.get(1)
    assert bug.id == 1
