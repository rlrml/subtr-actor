# Client demo respawn

The same simulated-client match 4 as `client-kickoff-respawn`, live
376.0–382.6 s (replay clock 377.26–383.86 s). Swabbie demolishes Armstrong at
379.02 s. Armstrong's boost meter is never readable to this client, and the
respawn 3.2 s later must still be reported as a demo respawn.

```sh
{ head -c 9 /tmp/match-4.saf; dd if=/tmp/match-4.saf bs=1 skip=26227933 count=464202 status=none; } | xz -6 > tests/live_parity/cases/client-demo-respawn.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-4.replay" \
  --start-time 377.2 --end-time 383.9 --lead-in 0 --tail 0 --compact -o /tmp/client-demo-respawn.json
xz -6c /tmp/client-demo-respawn.json > tests/live_parity/cases/client-demo-respawn.json.xz
```
