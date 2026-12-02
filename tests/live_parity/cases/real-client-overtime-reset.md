# Overtime actor reset on a LAN client

Marley touches the ball at 135.731 s. At 137.510 s the joined client reads
the ball and five remote cars at the world origin with identity rotation and
zero velocity. The ball gets its kickoff position on the next tick, before
the cars get theirs. The host records no touch during that reset. The saved
client replay and both live sampling rates should report only Marley's touch.

The client replay clip spans source frames 3331–3566 of
`C366C91746E639B33589588EF5D34D63`. Its opening frame has 70 actors and
both time and delta equal to zero, which boxcars reads as the end of the
stream. For extraction, the first delta was temporarily set to 1 µs during
decoding, then restored to zero before clipping. The original CRC, all
4,193 frames and every keyframe timestamp were verified.

```sh
s="$HOME/.cache/subtr-actor/demo/followups/real-client-touch"
out=tests/live_parity/cases/real-client-overtime-reset
{ head -c 9 "$s/validation/client.saf"; dd if="$s/validation/client.saf" bs=1M iflag=skip_bytes,count_bytes skip=14111375 count=829723 status=none; } | xz -6 > "$out.saf.xz"
"$s/recover-clip" "$s/validation/client.replay" "$s"
xz -6c "$s/real-client-overtime-reset.json" > "$out.json.xz"
```
