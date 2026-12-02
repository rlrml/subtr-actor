# Remote receiver between replicated car updates

An orange LAN client watches two blue bots complete a pass. Buzz hits the
ball at 123.348 s and Rex receives it at 125.058 s on the client's replay
clock. With the remote car position held until its next update, both native
and 30 Hz live processing miss Rex and the completed pass. The live clock
offset from the saved replay is −0.4113 s.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/real-client-touch/two"
out=tests/live_parity/cases
{ head -c 9 "$pair/client.saf"; dd if="$pair/client.saf" bs=1M iflag=skip_bytes,count_bytes skip=10918311 count=641989 status=none; } | xz -6 > "$out/real-client-remote-touch.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/client.replay" \
  --start-time 120.59 --end-time 127.15 --lead-in 0 --tail 0 --compact -o /tmp/real-client-remote-touch.json
xz -6c /tmp/real-client-remote-touch.json > "$out/real-client-remote-touch.json.xz"
```
