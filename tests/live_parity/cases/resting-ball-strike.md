# Resting-ball strike

Paired SAFRAME4 host match 3 (3v3 cs_p) under
`~/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/3`, live time
208.0–212.5 s (capture bytes 19,662,002–20,095,516). A scripted ball rests at
(2500, 0, 93). Tusk flips into it at 210.38 s and Jester touches it at
210.65 s. The game's hook and the replay's `BallTouches` counter both record
Tusk. The saved replay sends the resting ball as a sleeping rigid body without
velocity and, as the last hit was already Tusk's team, no hit-team marker.
Tusk's touch must be found from the ball's first motion, with no whiff.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/3"
(cd "$pair" && sha256sum -c - <<'SUMS'
97ecfc858a2f9702d507bff105d648f76d18f97afc6f2972df5c248bac9020be  match-3.saf.xz
11b63bcf9a4d133a7a4ca757c31443f5dcc434fe6eb3f17edd7e3ade2770b56e  match-3.replay
SUMS
)
xz -dc "$pair/match-3.saf.xz" > /tmp/match-3.saf
{ head -c 9 /tmp/match-3.saf; dd if=/tmp/match-3.saf bs=1M iflag=skip_bytes,count_bytes skip=19662002 count=433514 status=none; } | xz -6 > tests/live_parity/cases/resting-ball-strike.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-3.replay" \
  --start-time 208.0 --end-time 212.5 --lead-in 0 --tail 0 --compact -o /tmp/resting-ball-strike.json
xz -6c /tmp/resting-ball-strike.json > tests/live_parity/cases/resting-ball-strike.json.xz
```
