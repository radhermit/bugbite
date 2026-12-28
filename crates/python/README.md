[![ci](https://github.com/radhermit/bugbite/workflows/python-ci/badge.svg)](https://github.com/radhermit/bugbite/actions/workflows/python-ci.yml)
[![docs](https://github.com/radhermit/bugbite/workflows/python-docs/badge.svg)](https://radhermit.github.io/bugbite/python/)
[![coverage](https://codecov.io/gh/radhermit/bugbite/branch/main/graph/badge.svg?component=python)](https://codecov.io/gh/radhermit/bugbite?component=python)
[![pypi](https://img.shields.io/pypi/v/bugbite)](https://pypi.org/project/bugbite/)

# bugbite-python

Python bindings for [bugbite](https://github.com/radhermit/bugbite) providing synchronous and asynchronous client support.

## Installation

Into an existing project:

```bash
uv add bugbite
```

Into a standalone environment:

```bash
uv pip install bugbite
```

## Quickstart

### Using a configured connection

Load connections defined in the config:

```python
import asyncio
from bugbite.config import Config


async def main():
    config = Config()
    client = config.service("mozilla")

    (bug,) = await client.get(1)
    print(f"{bug.id}: {bug.summary}")

    bugs = await client.get([1, 2, 3])
    for bug in bugs:
        print(f"{bug.id}: {bug.summary}")


asyncio.run(main())
```

### Both async and sync client support

Async and sync clients can be directly created:

```python
import asyncio
from bugbite.bugzilla import Bugzilla, BugzillaSync


# Asynchronous client
async def main():
    client = Bugzilla("https://foo.bar")
    (bug,) = await client.get(1)
    print(bug.summary)


asyncio.run(main())

# Synchronous client
client = BugzillaSync("https://foo.bar")
(bug,) = client.get(1)
print(bug.summary)
```

## Development

### Requirements

* Python >= 3.12
* Rust toolchain
* [maturin](https://maturin.rs)
* [tox](https://tox.wiki)

### Testing

Use **`tox`** to run the test suite:

```bash
tox
```

For interactive local development in an active virtual environment:

```bash
maturin develop
```
