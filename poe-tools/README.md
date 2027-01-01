# poe-tools

Tools for Path of Exile in one small window, with an icon next to the clock. Windows only.

| Tool | Game | Key | What it does |
| --- | --- | --- | --- |
| [Item grabber](#item-grabber) | Path of Exile 2 | F7 | Collects the items you copy into one list you can paste to Claude. |
| [Buff manager](#buff-manager) | Path of Exile 2 | F6 | Plays a tune when a buff starts or runs out. |

Pick a tool in the sidebar to see what it has collected. The dot beside its name shows that it's on, or turns red when something went wrong.

The power button turns a tool on or off, and the list beside it picks another key. While a tool is on, the game doesn't get its key.

Drag the window from any empty part of it. The X hides it, and the tools keep running. Click the icon next to the clock to open it again, or right-click that icon and pick Quit to stop everything.

The tools look at the screen and the clipboard. They never send keys to the game or read its memory.

## Setup

It has no download yet. Install [Rust](https://rustup.rs) and [uv](https://docs.astral.sh/uv/), then run this in the repository:

```
cargo build --release -p poe-tools
cd poe-tools/python
uv sync --no-dev
```

Then start `target/release/poe-tools.exe` from the top folder of the repository. To keep it somewhere else, copy that file and the `poe-tools/python` folder side by side, and run `uv sync --no-dev` in the copied `python` folder.

Your lists, buffs and settings are in `%APPDATA%\poe-tools`, with one folder per tool.

## Item grabber

1. Press F7 in the game. You hear three rising notes, and it's collecting.
2. Point at each item you want and press Ctrl+C. You hear a short tick for each one, and it shows up in the window.
3. Press F7 again. You hear three falling notes, and the list is on your clipboard, ready to paste.

Each list is also saved as a file, updated with every item, so you don't lose your items if the program stops halfway. Turning the grabber off or quitting finishes the list too.

Items are grouped by class and numbered in the order you copied them, so you can tell Claude "the first one is what I'm wearing". Each item keeps every line the game copied:

```markdown
# Path of Exile 2: 2 items

Items are numbered in the order I copied them.

## Sceptres

### 1. Kraken Blow, Shrine Sceptre (Rare)

- Spirit: 100

- Requires: Level 66, 46 Str, 117 Int
```

An item copied twice is listed once. Anything you copy that isn't an item is left out.

## Buff manager

1. Hover over a buff's icon in the game until its name shows, and press F6.
2. You hear a tick, then the buff's tune twice: first the way it sounds when the buff starts, then the way it sounds when it runs out.
3. From then on, you hear the tune about half a second after the icon appears or disappears.

If you hear two low knocks instead, there was no buff icon under the cursor.

The window shows the icons of your buffs, and they light up while the buff is on.

You only add a buff once. It's remembered the next time you start the program. The note button, "Play tunes", plays the tunes of all your buffs, showing each name.

The folder button, "Open buffs", opens a folder with a picture of each buff, named after it. You can change them while the program runs:

- If it read the name wrong, rename the file. The tune stays the same.
- To stop hearing about a buff, delete its file.

If it can't read a name at all, it calls the buff "Buff 1" until you rename it. `%APPDATA%\poe-tools\buff-manager\last-capture.png` shows the part of the screen it tried to read.

Add your buffs again if you change the game's resolution, because the icons change size with it. A buff you add again keeps its tune, unless you renamed its file.

There are 24 tunes, and the first ones are the easiest to tell apart. If you add more than 24 buffs, some share a tune.

It looks for the icon in the top left of the game, so if something covers it there, you'll hear that the buff ran out while it's still on. It stays quiet on loading screens and while another window is active.

## Adding a tool

The window is written in Rust and the tools in Python. The window starts Python and they exchange lines of JSON, so a new tool needs no Rust, unless one of its buttons needs a new icon (`Glyph` in `src/wire.rs`).

1. Make a folder next to `python/src/poe_tools/poe2/grabber/` and define a `Tool` in it. `python/src/poe_tools/shared/tool.py` lists what it needs, such as its name, key, buttons and a `run` function. Tools for another game go in a folder of their own beside `poe2`.
2. `run` gets a `Workbench`, for showing messages and playing sounds, and a stream of events: `"key"` when its key is pressed, and `"tick"` every `tick_ms`. It returns when the stream ends, which is when the tool is turned off. `workbench.show_entries` fills the window: entries with a picture become tiles, and the others a numbered list.
3. Add the `Tool` to `python/src/poe_tools/app/tools.py`, and its text to `python/src/poe_tools/locales/en.json`.

Each tool runs on its own thread, so if one fails, the others keep going. The error goes to `errors.log` in `%APPDATA%\poe-tools`, and what Python itself prints goes to `python.log` beside it.

## Check a change

```
cargo test -p poe-tools
cd poe-tools/python
uv run pytest
uv run lint-imports
```
