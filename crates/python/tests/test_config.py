"""Tests for service config."""

from pathlib import Path

import pytest
from bugbite import BugbiteError
from bugbite.bugzilla import Bugzilla
from bugbite.config import Config


def test_service():
    """Verify creating clients from defined service connections."""
    config = Config()

    # nonexistent
    with pytest.raises(KeyError):
        config.service("nonexistent")

    # bundled connections
    for name, cfg in config:
        client = config.service(name)
        assert client.kind == cfg.kind


def test_load(tmp_path):
    """Test loading connections into a Config instance."""
    # empty by default
    config = Config()
    assert len(config) == 0
    assert len(list(config)) == 0
    with pytest.raises(KeyError):
        config["nonexistent"]

    # no parameters
    with pytest.raises(TypeError):
        config.load()
    # multiple positional parameters
    with pytest.raises(TypeError):
        config.load("1", "2")

    # load connection from file
    file_path = tmp_path / "conn1.toml"
    file_path.write_text("""
        [file]
        type = "bugzilla"
        base = "https://url/to/bug/tracker"
    """)
    config.load(file_path)
    assert len(config) == 1
    assert len(list(config)) == 1
    assert "file" in config

    # duplicate connection
    file_path = tmp_path / "file.toml"
    file_path.write_text("""
        [file]
        type = "bugzilla"
        base = "https://url/to/bug/tracker"
        user = "user@email.com"
    """)
    config.load(file_path)
    assert len(config) == 1
    assert len(list(config)) == 1

    # invalid file target lacking *.toml extension
    file_path = tmp_path / "file"
    file_path.write_text("""
        type = "bugzilla"
        base = "https://url/to/bug/tracker"
    """)
    with pytest.raises(BugbiteError, match="invalid connection file"):
        config.load(file_path)

    # directory support also works
    base_path = tmp_path / "base"
    base_path.mkdir()
    base_conn = base_path / "base.toml"
    base_conn.write_text("""
        [base]
        type = "bugzilla"
        base = "https://url/to/bug/tracker1"
    """)

    # files in nested paths are found
    nested_path = base_path / "nested"
    nested_path.mkdir()
    nested_conn = nested_path / "nested.toml"
    nested_conn.write_text("""
        [nested]
        type = "bugzilla"
        base = "https://url/to/bug/tracker2"
    """)

    # nested files lacking *.toml extension are ignored
    non_toml = base_path / "file"
    non_toml.write_text("""
        [non-toml]
        type = "bugzilla"
        base = "https://url/to/bug/tracker"
    """)

    # load connections recursively from dir
    config.load(base_path)
    assert len(config) == 3
    assert len(list(config)) == 3
    assert "nested" in config
    assert "non-toml" not in config
    assert config["base"] == config["base"]
    assert config["base"] != config["nested"]

    # load multiple connections
    config.load([base_path, nested_path])


def test_services():
    """Test creating service instances from a config."""
    config = Config.from_env()
    gcc = config.service("gcc")
    gentoo = config.service("gentoo")
    assert gcc != gentoo
    assert gentoo in config.services().values()
    assert gentoo == config.services()["gentoo"]
    assert isinstance(gentoo, Bugzilla)

    # verify connection names are injected into services
    for name, service in config.services().items():
        assert service.name == name


def test_dir(monkeypatch, testdata):
    """Verify config directory handling."""
    config = Config()
    assert config.dir is None

    with monkeypatch.context() as mp:
        config_dir = Path(testdata / "config")
        mp.setenv("BUGBITE_CONFIG_DIR", str(config_dir))
        config = Config.from_env()
        assert config.dir == config_dir
