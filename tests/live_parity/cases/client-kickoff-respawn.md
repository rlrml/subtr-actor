# Client kickoff respawn

Paired SAFRAME4 simulated-client match 4 (2v2 Train Station) under
`~/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/4`, live
39.0–45.0 s (replay clock 40.26–46.26 s). A client cannot read the other three
players' boost meters at any point in the capture. The game still respawns every
player at the kickoff at 42.29 s, so all pipelines must report four kickoff
respawns. The remote respawns carry no boost grant.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/live-replay-parity/pairs2/4"
(cd "$pair" && sha256sum -c - <<'SUMS'
05ff34d2abb604c20b924401a2ab55a7052a9dd907ba63edf9c66afee35fe89f  match-4.saf.xz
52cf9a6f9eb2b91b3ec00c4a804840c014b064299d80088810e1e1a0507112dd  match-4.replay
SUMS
)
xz -dc "$pair/match-4.saf.xz" > /tmp/match-4.saf
{ head -c 9 /tmp/match-4.saf; dd if=/tmp/match-4.saf bs=1 skip=2568098 count=344063 status=none; } | xz -6 > tests/live_parity/cases/client-kickoff-respawn.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-4.replay" \
  --start-time 40.2 --end-time 46.3 --lead-in 0 --tail 0 --compact -o /tmp/client-kickoff-respawn.json
xz -6c /tmp/client-kickoff-respawn.json > tests/live_parity/cases/client-kickoff-respawn.json.xz
```
