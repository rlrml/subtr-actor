# Paired live and replay regression

Run `python3 tests/live_parity/check.py` on Linux with Cargo and a C++20 compiler.
The Rust tests job runs this check on every pull request. It takes the opening
90 seconds of one offline Stadium 3v3 match, including two goals, kickoffs,
touches, bumps and pad pickups. The live input is a prefix of the recorded ABI
frames. Replay processing reads the original replay header and network data,
then stops at the equivalent game time. Keeping the original replay preserves
its parser metadata and checksum.

The check uses the native BakkesMod ABI at the original cadence and again at
stride four. The stride runner preserves explicit events on skipped samples.
The replay uses the regular replay processor. Each pipeline finishes at the
window boundary before the check reads its event stream. Replay times are
aligned using the full match's measured live-minus-replay offset of −0.0125 s.

The columns in `tolerances.tsv` cover three comparisons, in order:

1. Original capture versus the same capture at stride four.
2. Stride-four capture versus saved replay.
3. Original capture versus saved replay.

Each comparison requires a minimum number of matches and permits a maximum
number of unmatched events, counting both sides. An event can match only once.
Moment times must agree within 0.5 s. Both endpoints of a span must agree
within 0.5 s. The check compares player names, teams, state labels and the
listed participant roles. Each goal tag is also compared as a separate
observation. Each kickoff is also compared as a `kickoff/participants`
moment at its start: both teams' takers and sorted remaining players.
Streams absent from the fixture have no positive coverage.
Previously unseen streams must agree across all three pipelines.

## Reproduce the fixture

Use match 2 under
`~/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/`.
From the repository root:

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/2"
(cd "$pair" && sha256sum -c - <<'SUMS'
06fa308ccb4df23effb26308217b90280ebaca40e746a1fac14d41403efe84ea  match-2.saf
6f9eec99aca84197a5268f5d1d378aa68b486efcba7ba67dfb998ffe110ea5b8  match-2.replay
SUMS
)
head -c 7115196 "$pair/match-2.saf" | xz -6 > tests/live_parity/match-start.saf.xz
xz -6c "$pair/match-2.replay" > tests/live_parity/match.replay.xz
```

Byte 7,115,196 (zero based) begins the first SAF frame later than 90 s
(90.0034 s). The prefix ends immediately before that frame. These are
SAFRAME2 host inputs. They include verified wheel-on-ball refresh events and
use the older replicated boost amount. The fixture does not exercise the
current sampler's boost readings or online client sampling.

The geometric-contest clip from the same match covers live frames 25384–25479
(275.959–276.83 s). Cougar hits the ball and Junker reaches it 59 ms later.
Both sample rates must credit both players in that order.

```sh
{ head -c 8 "$pair/match-2.saf"; dd if="$pair/match-2.saf" bs=1 skip=21678729 count=82013 status=none; } | xz -6 > tests/live_parity/geometric-contest.saf.xz
```

In match 1 at 43.59 s, Storm and Samara's callbacks share a timestamp. Storm's
callback arrives first, and only Storm's replicated `MatchFirstTouches` total
increases. A five-second clip checks that both capture rates and the saved
replay credit Storm. The replay clip starts with an actor-state keyframe and
runs through the regular processor.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/1"
{ head -c 8 "$pair/match-1.saf"; dd if="$pair/match-1.saf" bs=1 skip=3901773 count=499189 status=none; } | xz -6 > tests/live_parity/contested-kickoff.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-1.replay" \
  --start-time 41.016 --end-time 46.033 --lead-in 0 --tail 0 --compact -o /tmp/contested-kickoff.json
xz -6c /tmp/contested-kickoff.json > tests/live_parity/contested-kickoff.json.xz
```

The whiff classifier was fit on 30 Hz replays, so the whiff detector samples a
denser feed at that rate. Two three-second clips check it at both capture rates
and in the saved replay. In match 1, the ball rebounds 0.09 s before Storm's
closest approach at 179.64 s. The classifier reads ball impulses from three
samples before that approach: 0.1 s at 30 Hz, but only 25 ms at 120 Hz, which
missed the rebound and credited Storm with a whiff that neither 30 Hz input
reports. In match 4, Dude's clean whiff at 420.10 s is the control and must
remain at every rate.

```sh
pairs="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs"
{ head -c 8 "$pairs/1/match-1.saf"; dd if="$pairs/1/match-1.saf" bs=1 skip=16897635 count=270782 status=none; } | xz -6 > tests/live_parity/whiff-rate.saf.xz
{ head -c 8 "$pairs/4/match-4.saf"; dd if="$pairs/4/match-4.saf" bs=1 skip=39058904 count=296781 status=none; } | xz -6 > tests/live_parity/whiff-control.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pairs/1/match-1.replay" \
  --start-time 177.308 --end-time 180.308 --lead-in 0 --tail 0 --compact -o /tmp/whiff-rate.json
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pairs/4/match-4.replay" \
  --start-time 417.8125 --end-time 420.8125 --lead-in 0 --tail 0 --compact -o /tmp/whiff-control.json
xz -6c /tmp/whiff-rate.json > tests/live_parity/whiff-rate.json.xz
xz -6c /tmp/whiff-control.json > tests/live_parity/whiff-control.json.xz
```
