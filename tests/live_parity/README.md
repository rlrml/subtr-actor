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

At 137.62 s in match 4, two orange cars approach Imp's 50/50. The live
contact callbacks and the replay's per-player `BallTouches` increments identify
Sundown. The three-second clip requires Imp and Sundown at both sample rates and
in the replay. At stride four the geometric tie previously credited Dude.

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/4"
{ head -c 8 "$pair/match-4.saf"; dd if="$pair/match-4.saf" bs=1 skip=12052241 count=272148 status=none; } | xz -6 > tests/live_parity/contested-players.saf.xz
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-4.replay" \
  --start-time 136 --end-time 139 --lead-in 0 --tail 0 --compact -o /tmp/contested-players.json
xz -6c /tmp/contested-players.json > tests/live_parity/contested-players.json.xz
```

In match 1 the replay counters identify Iceman and Samara in a second contest
at 105.39 s. Removing the counter from the input leaves only the earlier Storm
and Samara contest. Regenerate the replay window with:

```sh
pair="$HOME/.cache/subtr-actor/demo/followups/flip-false-positives/pairs/1"
cargo run --release -p subtr-actor-tools --bin extract_clip -- "$pair/match-1.replay" \
  --start-time 104.6 --end-time 106.9 --lead-in 0 --tail 0 --compact -o /tmp/contested-counter.json
xz -6c /tmp/contested-counter.json > tests/live_parity/contested-counter.json.xz
```

## Cases

Each `cases/*.json` file is a paired window checked without editing
`check.py`. It names its capture slice and replay clip (`.xz` files beside
it), the 30 Hz resampling (`stride4`, or `period` for the first frame of each
1/30 s of capture time), the live-minus-replay clock `offset`, and an optional
`window` on the replay clock. `expect` lists each compared stream's events in
onset order, each with an optional `player`, `participants` (the stream's
named participant roles), `labels` and `onset`. By default, labels use the
stream's fields in `LABELS`. A case can set `label_fields` to a mapping from
stream names to payload field paths, such as `dodge_physics.mechanic_kind`.
The `labels` array follows that order. All three pipelines must report exactly
the expected events and agree pairwise. An adjacent `.md` file explains the window
and how to regenerate its fixtures. `dump-capture --times` prints each frame's
byte offset for choosing a slice.
