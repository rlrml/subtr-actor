# Replicated big boost pickup on a LAN client

Buzz, a remote bot, collects a big pad at replay time 30.76 s in a 3v3
soccar match. The recording comes from the orange human player's game.
The host spectated. The picked-up notification reaches the client even
though the bot's boost meter is unreadable. This three-second slice starts
with the pad cooldown unknown. Without the recorded pad edges, the client
misses the pickup at both native and 30 Hz.

The full pair is the fourth match in the real-client LAN audit. The replay
was saved by the same client. The median regulation-clock offset was
−0.4166 s (live minus replay). Use the byte offsets from the full capture's
`dump-capture --times` output to retain complete frames and its nine-byte
SAFRAME5 client header.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/real-client/pickups"
out=tests/live_parity/cases
{ head -c 9 "$pair/client.saf"; dd if="$pair/client.saf" bs=1M iflag=skip_bytes,count_bytes skip=1287340 count=290778 status=none; } | xz -6 > "$out/real-client-boost-pickup.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/client.replay" \
  --start-time 28.76 --end-time 31.76 --lead-in 0 --tail 0 --compact -o /tmp/real-client-boost-pickup.json
xz -6c /tmp/real-client-boost-pickup.json > "$out/real-client-boost-pickup.json.xz"
```
