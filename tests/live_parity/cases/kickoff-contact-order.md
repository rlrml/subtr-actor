# Contested kickoff contact order

These two kickoffs are from the 25.0–53.5 s window of the Utopia 3v3 host
recording. In the first, Outlaw and Beast touch together. Scout touches 8 ms
later and has further contacts on the next replay frames. The game awards
Outlaw first touch. In the second, Gerwin and Scout touch together and Scout
has no later contact in the kickoff exchange. The replay infers Outlaw's touch
before that pair, although his counter and live callback both arrive later.

Regenerate from the repository root.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/6"
tmp=$(mktemp -d)
xz -dc "$pair/match-6.saf.xz" > "$tmp/match-6.saf"
(cd "$tmp" && sha256sum -c - <<'SUMS'
aa8bdc84e508e15c1d8c8f0ee91bd33bda3c28191e0b4350a1626d70ebbd7ee0  match-6.saf
SUMS
)
(cd "$pair" && sha256sum -c - <<'SUMS'
0ac79900a9f90dd66884fbbdefeb5ce9e678dbd59b6ff114020940716df91b55  match-6.replay
SUMS
)
{ head -c 9 "$tmp/match-6.saf"; dd if="$tmp/match-6.saf" bs=1M iflag=skip_bytes,count_bytes skip=1787022 count=2691894 status=none; } | xz -6 > tests/live_parity/cases/kickoff-contact-order.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-6.replay" \
  --start-time 25 --end-time 53.5 --lead-in 0 --tail 0 --compact -o "$tmp/kickoff-contact-order.json"
xz -6c "$tmp/kickoff-contact-order.json" > tests/live_parity/cases/kickoff-contact-order.json.xz
```
