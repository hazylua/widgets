import io
import json
import time
from base64 import b64decode

import pytest

from poe_tools.app.link import Link
from poe_tools.app.session import Session
from poe_tools.shared.tool import Button, Entry, Tool


class Window:
    def __init__(self):
        self.reports = []

    def last(self, kind):
        return [report for report in self.reports if report["type"] == kind][-1]

    def wait_for(self, is_there):
        until = time.monotonic() + 3
        while not any(map(is_there, self.reports)):
            assert time.monotonic() < until, self.reports
            time.sleep(0.01)


class Silence:
    def play(self, _sound): ...

    def play_and_wait(self, _sound): ...


def listen(_key, _tick_ms, is_stopped):
    while not is_stopped():
        time.sleep(0.01)
        yield "tick"


def run(workbench, events):
    workbench.show("Running")
    for _event in events:
        workbench.show_entries((Entry("Rage", b"png", True),))


def press(workbench):
    workbench.show("Playing")


FIRST = Tool("first", "Game", "First", "Key", "Empty", "F7", 1, run, (Button("Play", "tune", press),))
SECOND = Tool("second", "Game", "Second", "Key", "Empty", "F6", 1, run)


@pytest.fixture
def window():
    return Window()


@pytest.fixture
def session(tmp_path, window):
    session = Session((FIRST, SECOND), tmp_path, window.reports.append, Silence(), listen)
    session.start()
    window.wait_for(lambda report: report.get("text") == "Running")
    yield session
    session.stop()


def test_describes_the_tools_before_anything_else(session, window):
    first, second = window.reports[0]["tools"]
    assert (first["id"], first["key"], first["is_on"], first["buttons"]) == (
        "first",
        "F7",
        True,
        [{"label": "Play", "glyph": "tune"}],
    )
    assert "F6" not in first["free_keys"] and "F7" not in second["free_keys"]


def test_sends_the_same_entries_once(session, window):
    window.wait_for(lambda report: report.get("entries") and report["tool"] == "first")
    time.sleep(0.1)
    sent = [report for report in window.reports if report.get("entries") and report["tool"] == "first"]
    assert len(sent) == 1
    assert b64decode(sent[0]["entries"][0]["picture"]) == b"png"


def test_remembers_what_was_chosen(session, window, tmp_path):
    session.handle({"type": "choose", "tool": "first", "is_on": False, "key": "F2"})
    assert window.last("message")["text"] == "Turned off. F2 works normally in the game."
    assert "F2" not in window.last("tools")["tools"][1]["free_keys"]
    later = Window()
    Session((FIRST, SECOND), tmp_path, later.reports.append, Silence(), listen)._show_tools()
    assert later.reports[0]["tools"][0]["key"] == "F2" and not later.reports[0]["tools"][0]["is_on"]


def test_goes_back_to_the_last_message_after_a_button(session, window, monkeypatch):
    monkeypatch.setattr("poe_tools.app.session._PASSING_SECONDS", 0)
    window.reports.clear()
    session.handle({"type": "press", "tool": "first", "button": 0})
    window.wait_for(lambda report: report.get("text") == "Running")
    assert [report["text"] for report in window.reports if report["type"] == "message"] == ["Playing", "Running"]


def test_talks_in_lines():
    outgoing = io.BytesIO()
    link = Link(io.BytesIO(b'{"type": "press"}\n{"type": "choose"}\n'), outgoing)
    link.send({"text": "Tränen\nout"})
    assert outgoing.getvalue().count(b"\n") == 1
    assert json.loads(outgoing.getvalue()) == {"text": "Tränen\nout"}
    assert [request["type"] for request in link.requests()] == ["press", "choose"]
