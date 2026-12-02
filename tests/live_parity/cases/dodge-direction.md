# Dodge direction

Host recording 2 in `live-replay-parity/pairs3` contains a forward-right
diagonal flip by Player, a right side flip by Sticks and a front flip by
Sticks. The game applies a dodge's impulse over its first physics ticks. In
the replay, the first frame with the dodge flag already carries the whole
impulse. At native cadence it carries only part of it. The impulse is
measured from the sample before the dodge, so all three pipelines
report the same `dodge_impulse.direction_label`. Measured from the first
dodge sample, the replay saw only the decay after the impulse and reported
`neutral_down`, `backward_down` and `neutral_down`.

To regenerate the 253.5–266.5 s window from the original recordings, run from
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
{ head -c 9 "$tmp/match-2.saf"; dd if="$tmp/match-2.saf" bs=1M iflag=skip_bytes,count_bytes skip=28191726 count=1474606 status=none; } | xz -6 > tests/live_parity/cases/dodge-direction.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-2.replay" \
  --start-time 253.5 --end-time 266.5 --lead-in 0 --tail 0 --compact -o "$tmp/dodge-direction.json"
xz -6c "$tmp/dodge-direction.json" > tests/live_parity/cases/dodge-direction.json.xz
```
