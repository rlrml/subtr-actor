# Wheel refresh during an existing touch

In scripted host match 1, the Player's wheels refresh the dodge at 66.108 s on
the aligned live clock, 54 ms after their contact callback. The refresh on the
idle dodge component used to create a second dodge-powered touch at the native
rate. Both live rates and the replay must emit one touch and one on-ball reset.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/1"
xz -dc "$pair/match-1.saf.xz" > /tmp/wheel-refresh-recording.saf
{ head -c 9 /tmp/wheel-refresh-recording.saf; dd if=/tmp/wheel-refresh-recording.saf bs=1 skip=2939895 count=79488 status=none; } | xz -6 > tests/live_parity/cases/wheel-refresh-touch.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-1.replay" \
  --start-time 65.30 --end-time 67 --lead-in 0 --tail 0 --compact -o /tmp/wheel-refresh-touch.json
xz -6c /tmp/wheel-refresh-touch.json > tests/live_parity/cases/wheel-refresh-touch.json.xz
```
