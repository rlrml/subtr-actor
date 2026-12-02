# Off-ball reset

Paired SAFRAME4 host match 3 (3v3 Champions Field) under
`~/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/3`, the opening
9 s (capture bytes 0–691,728). In the opening kickoff Chipper's wheels land on
another car at 5.25 s, and the capture's refresh event reports a car contact.
Every pipeline must report one dodge reset with `on_ball` false and no flip
reset.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/3"
(cd "$pair" && sha256sum -c - <<'SUMS'
97ecfc858a2f9702d507bff105d648f76d18f97afc6f2972df5c248bac9020be  match-3.saf.xz
11b63bcf9a4d133a7a4ca757c31443f5dcc434fe6eb3f17edd7e3ade2770b56e  match-3.replay
SUMS
)
xz -dc "$pair/match-3.saf.xz" | head -c 691729 | xz -6 > tests/live_parity/cases/off-ball-reset.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-3.replay" \
  --start-time 0 --end-time 9.0 --lead-in 0 --tail 0 --compact -o /tmp/off-ball-reset.json
xz -6c /tmp/off-ball-reset.json > tests/live_parity/cases/off-ball-reset.json.xz
```
