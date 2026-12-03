import json
import sys

from ballchasing import Ballchasing, WORK

GROUPS = {
    "worlds-2026": "world-championship-bdh552n3l3",
    "paris-2026": "split-2-paris-major-otlj36qgqw",
    "boston-2026": "boston-major-lmcyznv2de",
    "worlds-2025": None,
    "worlds-2024": "world-championship-md058mxx2x",
    "major1-2024": "rlcs-2024-jsvrszynst",
    "worlds-2023": "rlcs-world-championship-2022-202-159swo04mo",
    "boston-2023-vit": "vitality-tetracampeao-spring-maj-mp4no09y1t",
    "london-2022": "london-major-i7k5k85qum",
}

api = Ballchasing()
for name in sys.argv[1:]:
    group = GROUPS.get(name, name)
    output = WORK / "work" / f"{name}.json"
    output.parent.mkdir(parents=True, exist_ok=True)
    if output.exists():
        continue
    result = api.replay_list(group=group)
    output.write_text(json.dumps(result))
    print(name, len(result), flush=True)
