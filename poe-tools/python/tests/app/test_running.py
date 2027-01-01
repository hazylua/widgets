import time
from threading import Lock

import pytest

from poe_tools.app import running
from poe_tools.shared.hotkeys import KeyTaken
from poe_tools.shared.tool import Button, Tool, Workbench


@pytest.fixture
def shown():
    return []


@pytest.fixture
def workbench(tmp_path, shown):
    return Workbench("F7", tmp_path / "tool", shown.append, shown.append, lambda _entries: None, lambda _sound: None, lambda _sound: None)


def tool(run):
    return Tool("tool", "Game", "Tool", "Key", "Empty", "F7", 1, run)


def drain(_workbench, events):
    for _event in events:
        pass


def test_frees_the_key_before_the_tool_starts_again(workbench, shown):
    key = Lock()

    def listen(name, _tick_ms, is_stopped):
        if not key.acquire(blocking=False):
            raise KeyTaken(name)
        try:
            while not is_stopped():
                time.sleep(0.01)
                yield "tick"
        finally:
            key.release()

    first = running.start(tool(drain), workbench, listen, None)
    while not key.locked():
        time.sleep(0.01)
    first.stopping.set()
    second = running.start(tool(drain), workbench, listen, first)
    first.thread.join(2)
    time.sleep(0.05)
    second.stopping.set()
    second.thread.join(2)
    assert shown == ["Starting", "Starting"]


def test_says_when_the_key_is_taken(workbench, shown):
    def listen(name, _tick_ms, _is_stopped):
        raise KeyTaken(name)
        yield

    running.start(tool(drain), workbench, listen, None).thread.join(2)
    assert shown[-1] == "Not running: F7 is already used by something else."


def test_says_where_the_error_is_when_a_tool_crashes(workbench, shown):
    def crash(_workbench, _events):
        raise ValueError

    running.start(tool(crash), workbench, lambda *_: iter(()), None).thread.join(2)
    assert shown[-1] == r"Stopped by an error. Details are in %APPDATA%\poe-tools\errors.log"


def test_says_when_a_button_fails(workbench, shown):
    def fail(_workbench):
        raise ValueError

    running.press(Button("Play tunes", "tune", fail), workbench, lambda: None).join(2)
    assert shown[-1].startswith("Play tunes failed.")
