# Tied kickoff takers

Jester and Sultan start the same distance from the ball in paired match 3.
The replay places their inferred first contacts in the same frame. Jester wins
the game's first-touch award. His touch callback precedes Sultan's by one
physics tick. The guard checks the primary player and compares both teams'
takers and support players across the three pipelines.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/3"
out=tests/live_parity/cases
{ head -c 8 "$pair/match-3.saf"; dd if="$pair/match-3.saf" bs=1M iflag=skip_bytes,count_bytes skip=37227952 count=508634 status=none; } | xz -6 > "$out/tied-kickoff.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-3.replay" \
  --start-time 432.51 --end-time 438.21 --lead-in 0 --tail 0 --compact -o /tmp/tied-kickoff.json
xz -6c /tmp/tied-kickoff.json > "$out/tied-kickoff.json.xz"
```
