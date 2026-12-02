# Flick window

Paired match 1 under
`~/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/1`, live time
322.0–342.5 s (capture bytes 30,505,721–31,915,641). Iceman's flick begins at
334.4 s and scores at 340.5 s. Samara's dodge into the ball at 327.2 s is not
a flick. The live slice runs at its own cadence and at `--period 1/30`; the
replay input is a clip of the same span.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/1"
(cd "$pair" && sha256sum -c - <<'SUMS'
961a08890d191fa1a45635571bed92c02e00e53f4fb4a351a5b6915040f3e0c8  match-1.saf
def3a33e839fe71a0620e8a052a805a961d9fce546283d33a8d92ec89e046e93  match-1.replay
SUMS
)
{ head -c 8 "$pair/match-1.saf"; dd if="$pair/match-1.saf" bs=1M iflag=skip_bytes,count_bytes skip=30505721 count=1409921 status=none; } | xz -6 > tests/live_parity/cases/flick-window.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-1.replay" \
  --start-time 322.0 --end-time 342.5 --lead-in 0 --tail 0 --compact -o /tmp/flick-window.json
xz -6c /tmp/flick-window.json > tests/live_parity/cases/flick-window.json.xz
```
