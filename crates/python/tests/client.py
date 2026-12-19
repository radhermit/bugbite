"""Async test adapter for running identical test cases against sync and async clients."""

import asyncio
from collections.abc import AsyncIterator


class Client:
    """Adapter that exposes both sync and async clients through an async interface."""

    def __init__(self, client, is_async=None):
        """Initialize the adapter wrapping a sync or async client instance."""
        self._client = client
        self._is_async = client.is_async if is_async is None else is_async

    def __getattr__(self, name):
        """Delegate attribute access, bridging sync callables and streams to async."""
        attr = getattr(self._client, name)
        if self._is_async:
            return attr

        if not callable(attr):
            # Wrap subclient objects (e.g. client.comment) so their methods are also async
            if type(attr).__module__.startswith("bugbite."):
                return Client(attr, is_async=False)
            return attr

        def _sync_call(*args, **kwargs):
            res = attr(*args, **kwargs)
            if isinstance(res, AsyncIterator):

                async def _aiter():
                    def _next():
                        try:
                            return next(res), False
                        except StopIteration:
                            return None, True

                    while True:
                        item, done = await asyncio.to_thread(_next)
                        if done:
                            return
                        yield item

                return _aiter()

            async def _wrap():
                return res

            return _wrap()

        return _sync_call
