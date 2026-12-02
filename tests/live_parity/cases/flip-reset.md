# Flip reset

Paired SAFRAME4 host match 1 (1v1 Park, scripted Player against bot Samara)
under `~/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/1`, live
time 60.0–70.5 s (capture bytes 2,694,147–3,182,192). Player's wheels land on
the airborne ball at 66.1 s, the capture's refresh event names a ball contact,
and Player then dodges at 66.3 s. Samara's 63.9 s dodge into the ball is not a
reset. The live slice runs at its own cadence and at `--period 1/30`; the
replay input is a clip of the same span.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/1"
(cd "$pair" && sha256sum -c - <<'SUMS'
ec000678536331740f7f998e0a5c904abae8ba21fddf748fa539dfd2c419beb2  match-1.saf.xz
c1da3d1beb276656216d2dd2419f2d75e5eadcabdbbe365d07647170572089a6  match-1.replay
SUMS
)
xz -dc "$pair/match-1.saf.xz" > /tmp/match-1.saf
{ head -c 9 /tmp/match-1.saf; dd if=/tmp/match-1.saf bs=1M iflag=skip_bytes,count_bytes skip=2694147 count=488046 status=none; } | xz -6 > tests/live_parity/cases/flip-reset.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-1.replay" \
  --start-time 60.0 --end-time 70.5 --lead-in 0 --tail 0 --compact -o /tmp/flip-reset.json
xz -6c /tmp/flip-reset.json > tests/live_parity/cases/flip-reset.json.xz
```

The capture header is nine bytes for `SAFRAME4` (magic and mode byte).
