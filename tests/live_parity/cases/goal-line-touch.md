# Goal-line touch

In paired match 4, Imp touched the ball just before the goal at 426 s. The live
hook and the saved replay's ball-touch counter both identify Imp. The goal and
touch arrive in one sample in the replay and at stride four.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/4"
out=tests/live_parity/cases
{ head -c 8 "$pair/match-4.saf"; dd if="$pair/match-4.saf" bs=1M iflag=skip_bytes,count_bytes skip=39795383 count=111635 status=none; } | xz -6 > "$out/goal-line-touch.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-4.replay" \
  --start-time 425.25 --end-time 426.45 --lead-in 0 --tail 0 --compact -o /tmp/goal-line-touch.json
xz -6c /tmp/goal-line-touch.json > "$out/goal-line-touch.json.xz"
```
