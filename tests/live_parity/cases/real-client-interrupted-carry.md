# Teammate strike during Storm's carry

Viper redirects the ball at about 24.318 s on the replay clock. Storm recontacts
the ball and dodges at 24.551 s. The full-rate capture places the two cars'
velocity changes on separate samples. Some 30 Hz phases attributed Viper's
impulse to Storm, or joined the short later possession to Storm's initial
carry and counted the forward dodge as a flick. The paired clip checks both
dodges and the absence of a flick at each phase.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/real-client-mechanics/physics"
out=tests/live_parity/cases
{ head -c 9 "$pair/client.saf"; dd if="$pair/client.saf" bs=1M iflag=skip_bytes,count_bytes skip=1401048 count=518107 status=none; } | xz -6 > "$out/real-client-interrupted-carry.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/client.replay" \
  --start-time 20.5 --end-time 25.58 --lead-in 0 --tail 0 --compact -o /tmp/real-client-interrupted-carry.json
xz -6c /tmp/real-client-interrupted-carry.json > "$out/real-client-interrupted-carry.json.xz"
```
