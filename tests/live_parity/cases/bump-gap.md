# Bumps at sampling gaps

A sampling gap longer than 0.18 s ends a bump's confirmation window. Pending
contacts are judged on the samples gathered before the gap, as at the end of
live play. In match 1, Sultan bumps Player at 366.03 s, and the frame after it
arrives late in all three inputs. Both cars' replicated `CarTouches` increase
within 175 ms of contact. A match 3 clip near 189.7 s is the control. It holds
several gaps after grazing Myrtle–Storm contacts of 8–26 uu with no replay
bump, and it must stay empty.

```sh
pairs="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs"
{ head -c 8 "$pairs/1/match-1.saf"; dd if="$pairs/1/match-1.saf" bs=1 skip=33174363 count=50444 status=none; } | xz -6 > tests/live_parity/cases/bump-gap.saf.xz
{ head -c 8 "$pairs/3/match-3.saf"; dd if="$pairs/3/match-3.saf" bs=1 skip=15638030 count=23805 status=none; } | xz -6 > tests/live_parity/cases/bump-gap-control.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pairs/1/match-1.replay" \
  --start-time 365.408 --end-time 366.708 --lead-in 0 --tail 0 --compact -o /tmp/bump-gap.json
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pairs/3/match-3.replay" \
  --start-time 189.2125 --end-time 190.6125 --lead-in 0 --tail 0 --compact -o /tmp/bump-gap-control.json
xz -6c /tmp/bump-gap.json > tests/live_parity/cases/bump-gap.json.xz
xz -6c /tmp/bump-gap-control.json > tests/live_parity/cases/bump-gap-control.json.xz
```
