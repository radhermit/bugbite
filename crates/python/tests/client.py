import asyncio


class Client:
    """Adapter that exposes both sync and async clients through an async interface."""

    def __init__(self, client, is_async=None):
        self._client = client
        self._is_async = client.is_async if is_async is None else is_async

    def __getattr__(self, name):
        """Delegate attribute access, running sync callables off the event loop."""
        attr = getattr(self._client, name)
        if self._is_async:
            return attr

        if not callable(attr):
            # Wrap subclient objects (e.g. client.comment) so their methods are also async
            if type(attr).__module__.startswith("bugbite."):
                return Client(attr, is_async=False)
            return attr

        async def _sync_call(*args, **kwargs):
            return await asyncio.to_thread(attr, *args, **kwargs)

        return _sync_call
