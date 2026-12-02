# Opposing strike during Armstrong's carry

Squall redirects the ball at 57.440 s on the replay clock. The replay's hit-team
record credits Squall's team on that sample, and only Squall's BallTouches
counter advances before the reset. Armstrong's right-diagonal dodge appears
at 57.473 s. The native capture resolves the velocity change and dodge about
54 ms apart. The saved replay and some 30 Hz phases previously used Squall's
impulse to credit Armstrong with a flick. The paired clip checks both dodges
and the absence of a flick at each phase.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/real-client-mechanics/final"
out=tests/live_parity/cases
{ head -c 9 "$pair/client.saf"; dd if="$pair/client.saf" bs=1M iflag=skip_bytes,count_bytes skip=5053374 count=538066 status=none; } | xz -6 > "$out/real-client-contested-flick.saf.xz"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/client.replay" \
  --start-time 53.0 --end-time 58.65 --lead-in 0 --tail 0 --compact -o /tmp/real-client-contested-flick.json
xz -6c /tmp/real-client-contested-flick.json > "$out/real-client-contested-flick.json.xz"
```
