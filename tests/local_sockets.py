"""A test must never reach a real host."""

import socket
from collections.abc import Buffer
from typing import override

import pytest

LOCAL_HOSTS = {"127.0.0.1", "::1", "localhost"}


class LocalSocket(socket.socket):
    """A test must never reach a real host; local hosts and Unix sockets stay open."""

    @override
    def connect(self, address: object, /) -> None:
        if isinstance(address, tuple):
            if address[0] not in LOCAL_HOSTS:
                pytest.fail(f"a test opened a connection to {address[0]}")
            super().connect(address)
        elif isinstance(address, str | Buffer):
            super().connect(address)


def block_remote_hosts() -> None:
    socket.socket = LocalSocket
