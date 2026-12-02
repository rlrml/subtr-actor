# A parked car teleported after kickoff

In the Euro 2v2 recording, Player waits at (256, −3840) while Buzz hits the
kickoff at 64.90 s. The replay awards Buzz the first touch at 64.93 s. Its
next position update for Player is a scripted teleport. Interpolating between
Player's two positions would send the car through the ball at 64.23 s at over
3,000 uu/s. The case checks the kickoff winner and the end of the kickoff span.

Regenerate the case from the second SAFRAME4 pair.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/2"
out=tests/live_parity/cases
xz -dc "$pair/match-2.saf.xz" > /tmp/parked-match-2.saf
{ head -c 9 /tmp/parked-match-2.saf; dd if=/tmp/parked-match-2.saf bs=1M iflag=skip_bytes,count_bytes skip=4329666 count=385453 status=none; } | xz -6 > "$out/parked-car-teleport.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-2.replay" \
  --start-time 62.25 --end-time 67.90 --lead-in 0 --tail 0 --compact -o /tmp/parked-car-teleport.json
xz -6c /tmp/parked-car-teleport.json > "$out/parked-car-teleport.json.xz"
```
