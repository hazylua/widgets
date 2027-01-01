import argparse
import logging
import sys
from pathlib import Path

from .link import open_link
from .tools import TOOLS


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(prog="poe_tools")
    parser.add_argument("--output", type=Path, required=True)
    output = parser.parse_args(argv).output
    link = open_link()
    if sys.platform != "win32":
        sys.exit("poe-tools only runs on Windows.")

    from ..shared.hotkeys import key_and_ticks
    from ..shared.speaker import Speaker
    from .session import Session

    output.mkdir(parents=True, exist_ok=True)
    logging.basicConfig(
        filename=output / "errors.log", level=logging.ERROR, format="%(asctime)s %(message)s", encoding="utf-8"
    )
    session = Session(TOOLS, output, link.send, Speaker(), key_and_ticks)
    session.start()
    for request in link.requests():
        session.handle(request)
    session.stop()


if __name__ == "__main__":
    main()
