# Contested opposing kickoff takers

At 137.6 s in match 4, Imp wins the first touch. The replay's geometry places
both orange diagonal players at the ball in the same frame. Only Sundown's
touch counter increments, matching the live callback. The three pipelines must
agree on both takers and both sets of support players. The full-rate kickoff
ends at 138.86 s and the replay kickoff ends at 139.64 s. This case checks
participant attribution at the start of the kickoff.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/4"
out=tests/live_parity/cases
{ head -c 8 "$pair/match-4.saf"; dd if="$pair/match-4.saf" bs=1M iflag=skip_bytes,count_bytes skip=11948146 count=500458 status=none; } | xz -6 > "$out/opposing-takers.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-4.replay" \
  --start-time 134.8 --end-time 140.3 --lead-in 0 --tail 0 --compact -o /tmp/opposing-takers.json
xz -6c /tmp/opposing-takers.json > "$out/opposing-takers.json.xz"
```
