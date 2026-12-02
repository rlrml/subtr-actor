# Remote flick and flip reset on a LAN client

The orange player recorded this 3v3 match. Storm, a remote bot driven on the
host, carries the ball into a forward flick, then earns a dodge refresh on the
ball and uses it. The live input includes the replicated dodge byte, torque,
ball and car transforms, and the car's refresh notification. The fixture checks
the same player's events against the replay saved by the recording client.

The two offline humans share a display name. The game omits both from its
saved replay. The four bots have distinct names in both recordings.

The median regulation-clock offset is −0.41247 s (live minus replay). These
byte offsets from the full native capture retain complete frames spanning
replay time 47.75–58 s and the nine-byte SAFRAME6 header.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/real-client-mechanics/physics"
out=tests/live_parity/cases
{ head -c 9 "$pair/client.saf"; dd if="$pair/client.saf" bs=1M iflag=skip_bytes,count_bytes skip=4409642 count=1147686 status=none; } | xz -6 > "$out/real-client-mechanics.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/client.replay" \
  --start-time 47.75 --end-time 58 --lead-in 0 --tail 0 --compact -o /tmp/real-client-mechanics.json
xz -6c /tmp/real-client-mechanics.json > "$out/real-client-mechanics.json.xz"
```
