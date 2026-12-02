# One-timer followed by a block

Player sends a pass to Chipper at 161.711 s on the replay clock. Chipper
redirects it at 164.938 s and Iceman blocks the shot 33 ms later. Separate
live callbacks and replay BallTouches increments corroborate the two contacts.
At 30 Hz the first deflection can already put Iceman in the ball's projected
path. The paired clip checks the pass, one-timer and ensuing 50/50.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/3"
out=tests/live_parity/cases
capture=$(mktemp)
xz -dc "$pair/match-3.saf.xz" > "$capture"
{ head -c 9 "$capture"; dd if="$capture" bs=1M iflag=skip_bytes,count_bytes skip=15193283 count=409232 status=none; } | xz -6 > "$out/contested-one-timer.saf.xz"
rm "$capture"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-3.replay" \
  --start-time 161.5 --end-time 165.83 --lead-in 0 --tail 0 --compact -o /tmp/contested-one-timer.json
xz -6c /tmp/contested-one-timer.json > "$out/contested-one-timer.json.xz"
```
