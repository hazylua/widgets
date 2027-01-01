import json
import os
import sys
from collections.abc import Iterator
from threading import Lock
from typing import BinaryIO


class Link:
    """Exchanges one JSON object per line with the window that started this program."""

    def __init__(self, incoming: BinaryIO, outgoing: BinaryIO) -> None:
        self._incoming = incoming
        self._outgoing = outgoing
        self._one_at_a_time = Lock()

    def send(self, report: dict) -> None:
        line = json.dumps(report).encode() + b"\n"
        with self._one_at_a_time:
            try:
                self._outgoing.write(line)
                self._outgoing.flush()
            except OSError:
                return

    def requests(self) -> Iterator[dict]:
        for line in self._incoming:
            yield json.loads(line)


def open_link() -> Link:
    """Takes over stdout, so that nothing a library prints reaches the window."""
    outgoing = os.fdopen(os.dup(sys.stdout.fileno()), "wb")
    os.dup2(sys.stderr.fileno(), sys.stdout.fileno())
    return Link(sys.stdin.buffer, outgoing)
