# Dodge torque

Host recording 2 in `live-replay-parity/pairs3` contains a front flip by Boomer,
a diagonal flip by Sticks and a forward flick by Player. The fixture preserves
the game's wheel and torque inputs at native cadence. The flick's raw torque
is (0, 224, 0) and its replay torque is (0, 2.24, 0).

To regenerate the 38.0–51.5 s window from the original recordings, run from
the repository root. The capture hash is for the uncompressed file.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs3/2"
tmp=$(mktemp -d)
if test -f "$pair/match-2.saf"; then
  cp "$pair/match-2.saf" "$tmp/match-2.saf"
else
  xz -dc "$pair/match-2.saf.xz" > "$tmp/match-2.saf"
fi
(cd "$tmp" && sha256sum -c - <<'SUMS'
46f012d5448e9a310bddab8b12cd19a8d298ef4f3b8e644cbe95561efd34e3c7  match-2.saf
SUMS
)
(cd "$pair" && sha256sum -c - <<'SUMS'
d973ed1d186ffbd46f0d81ef8b81fe1350f9d097c16484dee6dad700d0113cc1  match-2.replay
SUMS
)
{ head -c 9 "$tmp/match-2.saf"; dd if="$tmp/match-2.saf" bs=1M iflag=skip_bytes,count_bytes skip=4167385 count=1522961 status=none; } | xz -6 > tests/live_parity/cases/dodge-torque.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-2.replay" \
  --start-time 38 --end-time 51.5 --lead-in 0 --tail 0 --compact -o "$tmp/dodge-torque.json"
xz -6c "$tmp/dodge-torque.json" > tests/live_parity/cases/dodge-torque.json.xz
```
