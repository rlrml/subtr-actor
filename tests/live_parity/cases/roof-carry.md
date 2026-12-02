# Roof carry

Paired SAFRAME4 host match 1 under
`~/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/1`, live time
31.0–37.0 s (capture bytes 1,369,443–1,632,681). Player pops the ball onto the
roof at 33.64 s and carries it into the goal at 35.94 s. The game reports no
contact after 33.70 s. A ball riding the roof does not fall, so at 30 Hz the
missing gravity drop once read as a touch every eighth sample.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/1"
(cd "$pair" && sha256sum -c - <<'SUMS'
ec000678536331740f7f998e0a5c904abae8ba21fddf748fa539dfd2c419beb2  match-1.saf.xz
c1da3d1beb276656216d2dd2419f2d75e5eadcabdbbe365d07647170572089a6  match-1.replay
SUMS
)
xz -dc "$pair/match-1.saf.xz" > /tmp/match-1.saf
{ head -c 9 /tmp/match-1.saf; dd if=/tmp/match-1.saf bs=1M iflag=skip_bytes,count_bytes skip=1369443 count=263239 status=none; } | xz -6 > tests/live_parity/cases/roof-carry.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-1.replay" \
  --start-time 31.0 --end-time 37.0 --lead-in 0 --tail 0 --compact -o /tmp/roof-carry.json
xz -6c /tmp/roof-carry.json > tests/live_parity/cases/roof-carry.json.xz
```
