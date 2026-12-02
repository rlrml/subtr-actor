# Possession window on a late touch

Original pair 4 under
`~/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/4`, live time
268.41–274.90 s (capture bytes 24,662,819–25,283,298). Sundown touches the ball
at 270.08 s and Imp at 270.14 s. Imp's next touch comes 3.02 s later, after the
3.0 s possession window. Imp's team must not be credited. At native cadence a
sample without a touch falls past the window's end. At stride four and in the
replay, the late touch arrived on the first sample past it and used to confirm
possession.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/4"
(cd "$pair" && sha256sum -c - <<'SUMS'
6aef851f67f93b3af3d726da2d46ce8797c4913ff98ff56214b0e7aca031bcc8  match-4.saf
ec0832306d822e09dc44bf0e5fed5ef3be250f6d71a201722212874374e28894  match-4.replay
SUMS
)
{ head -c 8 "$pair/match-4.saf"; dd if="$pair/match-4.saf" bs=1M iflag=skip_bytes,count_bytes skip=24662819 count=620480 status=none; } | xz -6 > tests/live_parity/cases/possession-window.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-4.replay" \
  --start-time 268.4 --end-time 274.9 --lead-in 0 --tail 0 --compact -o /tmp/possession-window.json
xz -6c /tmp/possession-window.json > tests/live_parity/cases/possession-window.json.xz
```
