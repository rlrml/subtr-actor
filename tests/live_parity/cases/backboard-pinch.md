# Backboard pinch following a double tap

In the first Park 1v1 recording, Player sends the ball into the backboard at
89.50 s and hits the rebound at 89.61 s. The car holds the ball against the
board through several more reversals. The sequence credits one backboard
bounce and one double tap.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/1"
out=tests/live_parity/cases
xz -dc "$pair/match-1.saf.xz" > /tmp/backboard-match.saf
{ head -c 9 /tmp/backboard-match.saf; dd if=/tmp/backboard-match.saf bs=1M iflag=skip_bytes,count_bytes skip=4001976 count=92592 status=none; } | xz -6 > "$out/backboard-pinch.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-1.replay" \
  --start-time 88.1 --end-time 90.1 --lead-in 0 --tail 0 --compact -o /tmp/backboard-pinch.json
xz -6c /tmp/backboard-pinch.json > "$out/backboard-pinch.json.xz"
```
