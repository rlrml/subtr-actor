# Reported opposing contacts

In production host match 2, Wolfman and Mountain contact the ball at 4.642 s
and 4.651 s on the aligned live clock. Both PRI `BallTouches` counters advance
at 4.667 s in the replay. The replay geometry alone credits Wolfman. The fixture
requires both touches and the Mountain–Wolfman 50/50 at both live rates and in
the replay.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs3/2"
xz -dc "$pair/match-2.saf.xz" | head -c 576124 | xz -6 > tests/live_parity/cases/reported-contest.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-2.replay" \
  --start-time 0 --end-time 6.2 --lead-in 0 --tail 0 --compact -o /tmp/reported-contest.json
xz -6c /tmp/reported-contest.json > tests/live_parity/cases/reported-contest.json.xz
```
