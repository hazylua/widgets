from base64 import b64encode
from collections.abc import Callable
from dataclasses import replace
from pathlib import Path
from threading import Timer
from typing import Protocol

from ..shared.messages import text
from ..shared.tool import Entry, Tool, Workbench
from . import running
from .settings import Choice, list_free_keys, read_choices, save_choices

_PASSING_SECONDS = 2
_STOP_SECONDS = 3


class Speaker(Protocol):
    def play(self, sound: bytes) -> None: ...

    def play_and_wait(self, sound: bytes) -> None: ...


class Session:
    def __init__(
        self,
        tools: tuple[Tool, ...],
        output: Path,
        send: Callable[[dict], None],
        speaker: Speaker,
        listen: running.Listen,
    ) -> None:
        self._tools = {tool.folder: tool for tool in tools}
        self._output = output
        self._send = send
        self._speaker = speaker
        self._listen = listen
        self._choices = read_choices(self._settings, tools)
        self._runs: dict[str, running.Run] = {}
        self._messages: dict[str, dict] = {}
        self._entries: dict[str, tuple[Entry, ...]] = {}

    @property
    def _settings(self) -> Path:
        return self._output / "settings.json"

    def start(self) -> None:
        self._show_tools()
        for name, tool in self._tools.items():
            self._show_entries(name, tool.read_entries(self._output / name))
            self._turn_on_or_off(name)

    def handle(self, request: dict) -> None:
        tool = self._tools[request["tool"]]
        if request["type"] == "choose":
            self._choose(tool, Choice(request["is_on"], request["key"]))
        elif request["type"] == "press":
            self._press(tool, request["button"])

    def stop(self) -> None:
        for run in self._runs.values():
            run.stopping.set()
        for run in self._runs.values():
            run.thread.join(_STOP_SECONDS)

    def _choose(self, tool: Tool, choice: Choice) -> None:
        self._choices[tool.folder] = choice
        save_choices(self._settings, self._choices)
        if tool.folder in self._runs:
            self._runs[tool.folder].stopping.set()
        self._show_tools()
        self._turn_on_or_off(tool.folder)

    def _turn_on_or_off(self, name: str) -> None:
        if self._choices[name].is_on:
            self._runs[name] = running.start(
                self._tools[name], self._workbench(name), self._listen, self._runs.get(name)
            )
        else:
            self._show_message(name, text("app.off", key=self._choices[name].key))

    def _press(self, tool: Tool, button: int) -> None:
        def finish() -> None:
            timer = Timer(_PASSING_SECONDS, lambda: self._send(self._messages[tool.folder]))
            timer.daemon = True
            timer.start()

        passing = replace(
            self._workbench(tool.folder),
            show=lambda line: self._send(_message(tool.folder, line, is_passing=True)),
        )
        running.press(tool.buttons[button], passing, finish)

    def _workbench(self, name: str) -> Workbench:
        return Workbench(
            key=self._choices[name].key,
            output=self._output / name,
            show=lambda line: self._show_message(name, line),
            show_failure=lambda line: self._show_message(name, line, is_failure=True),
            show_entries=lambda entries: self._show_entries(name, entries),
            play=self._speaker.play,
            play_and_wait=self._speaker.play_and_wait,
        )

    def _show_message(self, name: str, line: str, is_failure: bool = False) -> None:
        self._messages[name] = _message(name, line, is_failure)
        self._send(self._messages[name])

    def _show_entries(self, name: str, entries: tuple[Entry, ...]) -> None:
        if self._entries.get(name) == entries:
            return
        self._entries[name] = entries
        self._send({"type": "entries", "tool": name, "entries": [_describe_entry(entry) for entry in entries]})

    def _show_tools(self) -> None:
        self._send({"type": "tools", "tools": [self._describe_tool(tool) for tool in self._tools.values()]})

    def _describe_tool(self, tool: Tool) -> dict:
        choice = self._choices[tool.folder]
        return {
            "id": tool.folder,
            "section": tool.section,
            "name": tool.name,
            "key_label": tool.key_label,
            "when_empty": tool.when_empty,
            "is_on": choice.is_on,
            "key": choice.key,
            "free_keys": list_free_keys(self._choices, tool),
            "buttons": [{"label": button.label, "glyph": button.glyph} for button in tool.buttons],
        }


def _message(name: str, line: str, is_failure: bool = False, is_passing: bool = False) -> dict:
    return {"type": "message", "tool": name, "text": line, "is_failure": is_failure, "is_passing": is_passing}


def _describe_entry(entry: Entry) -> dict:
    picture = b64encode(entry.picture).decode() if entry.picture else None
    return {"name": entry.name, "picture": picture, "is_on": entry.is_on}
