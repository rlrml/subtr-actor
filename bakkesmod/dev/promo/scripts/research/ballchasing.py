import argparse
import datetime
import email.utils
import json
import os
from pathlib import Path
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from paths import DUMP, SRC, WORK  # noqa: E402,F401

BASE = "https://ballchasing.com"
UUID = re.compile(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")
LIMIT = 150


class Ballchasing:
    def __init__(self):
        self.token = os.environ.get("BALLCHASING_API_KEY", "").strip()
        if not self.token:
            raise SystemExit("set BALLCHASING_API_KEY (https://ballchasing.com/upload)")
        self.last_request = 0

    def get(self, path):
        url = urllib.parse.urljoin(BASE, path)
        if not url.startswith(BASE + "/"):
            raise ValueError("Unexpected API host")
        for attempt in range(4):
            time.sleep(max(0, 1.12 - (time.monotonic() - self.last_request)))
            self.last_request = time.monotonic()
            request = urllib.request.Request(url)
            request.add_unredirected_header("Authorization", self.token)
            try:
                with urllib.request.urlopen(request, timeout=40) as response:
                    return response.read()
            except urllib.error.HTTPError as error:
                if error.code == 429 and attempt < 3:
                    body = error.read().decode(errors="replace")
                    if "daily" in body.lower():
                        raise RuntimeError(f"Daily download limit: {body[:300]}") from None
                    retry = error.headers.get("Retry-After")
                    if retry and not retry.isdigit():
                        retry = (
                            email.utils.parsedate_to_datetime(retry)
                            - datetime.datetime.now(datetime.timezone.utc)
                        ).total_seconds()
                    delay = max(2 ** (attempt + 1), float(retry or 0))
                    print(f"HTTP 429 on {path}; retry after {delay:.1f}s", flush=True)
                    if delay > 60:
                        raise RuntimeError(f"Server requested a {delay:.0f}s cooldown") from None
                    time.sleep(delay)
                elif error.code in {500, 502, 503, 504} and attempt < 3:
                    time.sleep(2 ** (attempt + 1))
                else:
                    raise
            except (TimeoutError, urllib.error.URLError):
                if attempt == 3:
                    raise
                time.sleep(2 ** (attempt + 1))

    def read(self, endpoint, **filters):
        path = f"/api/{endpoint}"
        if filters:
            path += "?" + urllib.parse.urlencode(filters)
        return json.loads(self.get(path))

    def replay_list(self, **filters):
        page = self.read("replays", count=200, **filters)
        result = list(page["list"])
        while page.get("next"):
            page = json.loads(self.get(page["next"]))
            result.extend(page["list"])
        return result

    def download(self, replay_id):
        if not UUID.fullmatch(replay_id):
            raise ValueError(f"Invalid replay ID: {replay_id}")
        target = WORK / "replays" / f"{replay_id}.replay"
        if target.is_file():
            return False
        target.parent.mkdir(parents=True, exist_ok=True)
        if len(list(target.parent.glob("*.replay"))) >= LIMIT:
            raise RuntimeError(f"Local budget of {LIMIT} downloads reached")
        content = self.get(f"/api/replays/{replay_id}/file")
        temp = target.with_suffix(".part")
        temp.write_bytes(content)
        os.replace(temp, target)
        return True


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["read", "list", "download"])
    parser.add_argument("values", nargs="+")
    args = parser.parse_args()
    client = Ballchasing()
    if args.mode == "download":
        for replay_id in args.values:
            try:
                if client.download(replay_id):
                    print(replay_id, flush=True)
            except urllib.error.HTTPError as error:
                print(f"{replay_id}: HTTP {error.code}", flush=True)
                if error.code in {401, 403, 429}:
                    raise
    else:
        if args.mode == "list":
            result = client.replay_list(**dict(value.split("=", 1) for value in args.values))
        else:
            endpoint, *filters = args.values
            result = client.read(endpoint, **dict(value.split("=", 1) for value in filters))
        print(json.dumps(result))


if __name__ == "__main__":
    main()
