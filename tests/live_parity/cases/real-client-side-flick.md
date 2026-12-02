# Remote right-side flick

Armstrong's scripted roof carry ends in a right-side flick in a 3v3 LAN match.
Merlin dodges 67 ms later. The orange player's native capture, the 30 Hz
resample and that player's saved replay distinguish both bots and agree on
the flick's direction and torque. The median live-minus-replay clock offset is
−0.41283 s.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/real-client-mechanics/final"
out=tests/live_parity/cases
{ head -c 9 "$pair/client.saf"; dd if="$pair/client.saf" bs=1M iflag=skip_bytes,count_bytes skip=3842241 count=563072 status=none; } | xz -6 > "$out/real-client-side-flick.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/client.replay" \
  --start-time 42.6 --end-time 47.65 --lead-in 0 --tail 0 --compact -o /tmp/real-client-side-flick.json
xz -6c /tmp/real-client-side-flick.json > "$out/real-client-side-flick.json.xz"
```
