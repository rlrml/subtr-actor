#!/usr/bin/env python3
"""Send console commands to BakkesMod through its RCON websocket.

Usage: rcon.py <bakkesmod dir> <command>...
"""
import asyncio
import os
import pathlib
import re
import sys

import websockets

def password(bakkesmod: pathlib.Path) -> str:
    text = (bakkesmod / "cfg/config.cfg").read_text(errors="ignore")
    match = re.search(r'^rcon_password "([^"]*)"', text, re.MULTILINE)
    if not match:
        raise SystemExit("rcon_password not found in config.cfg")
    return match.group(1)


async def main(bakkesmod: pathlib.Path, commands: list[str]) -> int:
    port = int(os.environ.get("RL_TESTBED_RCON_PORT", "9002"))
    async with websockets.connect(f"ws://127.0.0.1:{port}", max_size=None) as ws:
        await ws.send(f"rcon_password {password(bakkesmod)}")
        reply = await asyncio.wait_for(ws.recv(), 5)
        if reply != "authyes":
            print(f"auth failed: {reply!r}", file=sys.stderr)
            return 1
        for command in commands:
            await ws.send(command)
            try:
                while True:
                    print(await asyncio.wait_for(ws.recv(), 0.4))
            except asyncio.TimeoutError:
                pass
    return 0


if __name__ == "__main__":
    try:
        sys.exit(asyncio.run(main(pathlib.Path(sys.argv[1]), sys.argv[2:])))
    except OSError as error:
        print(f"rcon unavailable: {error}", file=sys.stderr)
        sys.exit(1)
