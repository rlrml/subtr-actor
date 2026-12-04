# Stat Definitions

Generated from static Rust metadata. Do not edit by hand.

## Events

### Backboard Hit (`backboard_bounce`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `backboard` via `BackboardNode` / `BackboardCalculator`
  - `backboard_bounce_state` via `BackboardBounceStateNode` / `BackboardBounceCalculator`

**Summary**

A ball rebound off the opponent backboard attributed to the player who sent the ball there.

**Approach**

- Track the last touch during live play and attribute a later backboard rebound to that touch when it occurs within the configured attribution window.
- Require the ball to be high, near the backboard face, and moving toward the backboard before contact.
- Confirm the contact either by rebound velocity away from the backboard or by a same-player simultaneous touch at the backboard face.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Ball Carry (`ball_carry`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `air_dribble` via `AirDribbleNode` / `AirDribbleCalculator`
  - `ball_carry` via `BallCarryNode` / `BallCarryCalculator`

**Summary**

A sustained player-ball control sequence, covering grounded carries and air dribbles.

**Approach**

- Use continuous ball-control tracking to build player-owned sequences while live play is active.
- Sample grounded carries from close horizontal/vertical ball gaps over the car, excluding wall contact.
- Bridge brief runs of non-qualifying frames (up to 0.3s, with no other player touching) so the ball sliding past the car's footprint does not split one carry in two.
- Sample air dribbles with the air-dribble policy, then emit completed sequences that meet the duration and validity rules for their carry kind.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Ball Depth (`ball_depth`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `positioning` via `PositioningNode` / `PositioningCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Ball Half (`ball_half`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `ball_half` via `BallHalfNode` / `BallHalfCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Ball Proximity (`ball_proximity`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `positioning` via `PositioningNode` / `PositioningCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Ball Third (`ball_third`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `ball_third` via `BallThirdNode` / `BallThirdCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Beaten to ball (`beaten_to_ball`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `beaten_to_ball` via `BeatenToBallNode` / `BeatenToBallCalculator`

**Summary**

A player who was actively challenging for the ball when an opponent beat them to the touch.

**Approach**

- Keep a short rolling motion history for every player relative to the ball during live play.
- At each confirmed touch, evaluate every non-touching opponent's lookback window for sustained convergence toward the ball and commitment (approach speed or a dodge toward the ball).
- Emit when the loss margin at the touch is narrow: small estimated time-to-ball or close hitbox distance, hard-capped on distance.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Boost Pickup (`boost_pickups`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `boost` via `BoostNode` / `BoostCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Respawn (`boost_respawn`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `boost` via `BoostNode` / `BoostCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Bump (`bump`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `bump` via `BumpNode` / `BumpCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Ceiling Shot (`ceiling_shot`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `ceiling_shot` via `CeilingShotNode` / `CeilingShotCalculator`

**Summary**

A shot touch shortly after the player contacts the ceiling and drops back toward the ball.

**Approach**

- Record recent ceiling contacts when the car is near the ceiling and oriented roof-first against it.
- Match a later touch by the same player within the ceiling-contact window after the player has separated from the ceiling.
- Score the candidate from contact timing, height, separation, forward alignment, approach speed, ball impulse, and ceiling-contact alignment.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Center (`center`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `center` via `CenterNode` / `CenterCalculator`

**Summary**

A touch that moves the ball from a wide attacking position toward the central attacking area.

**Approach**

- Start a pending center from a live-play touch, unless that player immediately has a shot or goal event.
- Watch the ball for a short window after the touch and require meaningful travel from a wide x-position toward a more central x-position in the attacking half.
- Clear the candidate when it ages out, loses attribution, or becomes a shot/goal by the same player instead of a center.
- Hold a completed center until 3s after its touch, and drop it if the game credits that player with a shot or goal before the hold ends and before anyone on their team touches the ball again.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Controlled Play (`controlled_play`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `controlled_play` via `ControlledPlayNode` / `ControlledPlayCalculator`

**Summary**

A same-player possession episode with multiple touches and sustained close-ball time.

**Approach**

- Start a player-owned candidate from an attributed touch during live play.
- Require at least two distinct touches by the same player with at least one second between the first and last touch.
- Require sustained proximity to the ball and finish the candidate when another player touches, live play ends, or the touch chain times out.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Core Player Scoreboard (`core_player_scoreboard`)

- Category: `core`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `match_stats` via `MatchStatsNode` / `MatchStatsCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Demolition (`demolition`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `demo` via `DemoNode` / `DemoCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Depth Role (`depth_role`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `positioning` via `PositioningNode` / `PositioningCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Dodge (`dodge`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `dodge` via `FlipImpulseNode` / `FlipImpulseCalculator`

**Summary**

A dodge-start event carrying estimated dodge impulse, orientation trajectory, replicated dodge torque, and unified rigid-body cancel physics.

**Approach**

- Start on the replay's dodge-active rising edge for each player.
- Sample the player's velocity change over the early dodge window and subtract an approximate forward boost contribution when boost is active.
- Run 120 Hz dodge-torque inverse dynamics, two-sided counterfactual rigid-body twins (uncancelled vs cancelled), and model-free angular-axis convergence across the 0.62s active torque window to populate dodge_physics and mechanic_kind alongside dodge_impulse and dodge_rotation.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Dodge Reset (`dodge_reset`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `dodge_reset` via `DodgeResetNode` / `DodgeResetCalculator`

**Summary**

A frame-level dodge refresh observed from replay state, marked as occurring on the ball (a flip reset) and as used when later converted by a dodge-powered touch.

**Approach**

- Consume dodge-refreshed replay events and preserve the player, team, frame, time, and counter value.
- Classify the refresh as on-ball (a flip reset) when the player and ball are both airborne enough, close together, and the ball is positioned under the car in local space.
- Keep on-ball resets pending in an in-flight ledger; if the player dodges into the ball within the reset-to-touch window, mark the originating reset event `used` with its reset-to-use latency.
- Resolve every pending reset into an outcome: used, landed, superseded by a newer reset, expired, or cut off by a goal, live play ending, or the replay ending.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Double Tap (`double_tap`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `double_tap` via `DoubleTapNode` / `DoubleTapCalculator`

**Summary**

A same-player follow-up touch after an attributed backboard bounce that creates a shot-like trajectory.

**Approach**

- Arm a pending double tap from a backboard-bounce event attributed to the player who sent the ball to the backboard.
- Require the same player and team to touch the ball again during live play within the follow-up window.
- Accept the follow-up only when the post-touch ball trajectory (straight-line horizontally, gravity on z) reaches the opponent goal plane into or close to the goal mouth, measured where the ball surface meets the goal line so shots skimming across the goal face count.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Field Half (`field_half`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `positioning` via `PositioningNode` / `PositioningCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Field Third (`field_third`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `positioning` via `PositioningNode` / `PositioningCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### 50/50 (`fifty_fifty`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `fifty_fifty` via `FiftyFiftyNode` / `FiftyFiftyCalculator`

**Summary**

A contested ball interaction involving touches or pressure from both teams in a short window.

**Approach**

- Start an active 50/50 when a frame contains touches from both teams, including kickoff-specific tracking.
- Continue the contest for short follow-up touch windows while either involved team remains in contact.
- Resolve after a delay once ball movement, possession state, or max duration gives a winner, possession outcome, or neutral result.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### First-Man Change (`first_man_change`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `rotation` via `RotationNode` / `RotationCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Flick (`flick`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `flick` via `FlickNode` / `FlickCalculator`

**Summary**

A dodge-powered touch following a short controlled carry setup.

**Approach**

- Track controlled setup windows where the current controlling player keeps the ball close above the car with matching horizontal carry velocity, plus airborne escort setups for aerial, ceiling, and flip-reset Musty/Breezi setups.
- Record dodge starts immediately after or during a qualifying setup, capturing the car-relative dodge torque along with the car's pre-dodge orientation, travel velocity, and airborne rotation trajectory.
- Classify the flick kind from the car-relative dodge torque and pre-dodge orientation trajectory: label an inverted or nose-down-past-vertical backflip scoop as a Musty flick (or a Breezi flick when preceded by a tornado spin with large simultaneous yaw and roll), an upright turned/rolled backward dodge with non-backward launch and non-vertical elevation as a reverse flick, a sideways-dominant dodge as a side flick, and a forward dodge as a forward flick.
- Tag handedness left/right from the dodge torque's sideways component.
- Measure the peak gravity-compensated ball impulse over a short post-dodge window (anchored at the dodge when the pending touch came from an earlier jump pop) and emit when impulse, away alignment, and confidence clear thresholds.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Flip Reset (`flip_reset`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `dodge_reset` via `DodgeResetNode` / `DodgeResetCalculator`

**Summary**

An on-ball dodge refresh that is confirmed when the player uses the gained dodge and touches the ball again before landing.

**Approach**

- Consume on-ball dodge refreshes detected from replay state as pending flip-reset candidates.
- Require a later dodge start by the same player while the reset is still pending.
- Confirm only when that player touches the ball while dodge-active before landing and within the reset-to-touch window.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Goal Context (`goal_context`)

- Category: `context`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `goal_context` via `GoalContextNode` / `MatchStatsCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Half Flip (`half_flip`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `half_flip` via `HalfFlipNode` / `HalfFlipCalculator`

**Summary**

A dodge sequence that cancels a flip into an opposite facing direction.

**Approach**

- Start candidates on low grounded or low-air dodge rising edges.
- Track the car's forward vector through the evaluation window, including vertical flip evidence and final horizontal facing direction.
- Emit when the candidate has pitched through a flip, reaches and retains roughly opposite facing instead of rotating through a full end-over-end flip, and finishes with a meaningful horizontal facing direction.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Half Volley (`half_volley`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `half_volley` via `HalfVolleyNode` / `HalfVolleyCalculator`

**Summary**

A fast touch shortly after the ball bounces off the floor, paired with a recent player dodge.

**Approach**

- Detect floor bounces from ball height and vertical velocity reversal when no touch occurs on the bounce frame.
- Track each player's recent ground contact and dodge start.
- Emit on a same-player touch shortly after the floor bounce and dodge when the post-touch ball speed clears the configured threshold.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Kickoff (`kickoff`)

- Category: `core`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `kickoff` via `KickoffNode` / `KickoffCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Loose Possession (`loose_possession`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `loose_possession` via `LoosePossessionNode` / `LoosePossessionCalculator`

**Summary**

A team-possession span under the loose definition: the last team to touch owns the ball until the opponent takes it away.

**Approach**

- Track the last team to touch the ball, keeping possession through loose balls, teammate passes, and repelled 50-50 challenges.
- Transfer possession only when the opponent demonstrably wins the ball, backdating the boundary to the opponent's takeover touch so there is no neutral gap.
- Credit neutral only before the first touch of a live stretch or during a contested scramble off a neutral ball.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Movement (`movement`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `movement` via `MovementNode` / `MovementCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### One Timer (`one_timer`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `one_timer` via `OneTimerNode` / `OneTimerCalculator`

**Summary**

A fast receiver touch from a completed pass that is immediately directed toward goal.

**Approach**

- Consume newly completed pass events on the frame they are recorded.
- Read the ball sample that follows the largest velocity change within a short window from the receiver's touch frame, since the impulse can land after the frame the touch is reported on.
- Require that ball speed to exceed the one-timer speed threshold.
- Require the post-touch ball velocity to align with the opponent goal center direction.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Pass (`pass`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `pass` via `PassNode` / `PassCalculator`

**Summary**

A same-team touch sequence where one player sends the ball to a different teammate.

**Approach**

- Track the last attributed touch in live play and compare it to each new touch.
- Emit when a different teammate touches the ball within the pass window after the ball has traveled far enough.
- Require the passer's car to have moved the ball: a ball velocity change while the car was at the ball, around the passer's touch, and a car that was not parked.
- Skip a touch that was part of a 50/50: the ball popping out of it was not passed.
- Classify the pass as direct or backboard using intervening backboard-bounce state.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Pinch (`pinch`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `pinch` via `PinchNode` / `PinchCalculator`

**Summary**

A touch that squeezes the ball against the floor, a wall, the ceiling, or a teammate's car, launching it far faster than a plain hit.

**Approach**

- Arm a candidate on an attributed touch when the ball is within a few uu of the floor, a wall, or the ceiling and the contact normal from the car's hitbox drives the ball into that surface, or when a teammate touches it from the opposite side at the same moment.
- Skip touches contested by an opponent within a short window; those are 50/50s.
- Emit when the ball's peak speed shortly after the touch, before the next touch, clears the configured speed and gains enough over the incoming ball speed.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Player Activity (`player_activity`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `positioning` via `PositioningNode` / `PositioningCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Player Possession (`player_possession`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `player_possession` via `PlayerPossessionNode` / `PlayerPossessionCalculator`

**Summary**

A contiguous single-player possession span enriched with touch, ball-progress, and sustained-control activity.

**Approach**

- Follow the shared possession tracker's controlling player and open a span when a player establishes control.
- Bridge contested or pending-turnover interruptions shorter than the merge gap when the same player re-establishes control, excluding the gap from possessed duration.
- Accumulate distinct touches (with aerial/wall classification), signed ball travel toward the opponent goal, and per-frame carry/air-dribble samples while the span is active.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Possession (`possession`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `possession` via `PossessionNode` / `PossessionCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Powerslide (`powerslide`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `powerslide` via `PowerslideNode` / `PowerslideCalculator`

**Summary**

A state-change event for effective grounded powerslide use.

**Approach**

- Read each player's powerslide-active input/state on every frame.
- Treat powerslide as effective only while the player is close enough to the ground.
- Emit when a player's effective powerslide state changes between active and inactive.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Rotation Role (`rotation_role`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `rotation` via `RotationNode` / `RotationCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Rush (`rush`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `rush` via `RushNode` / `RushCalculator`

**Summary**

A quick possession transition where the attacking team has numbers moving out of its defensive half.

**Approach**

- Start from a possession change when the ball is still in the new attacking team's defensive half.
- Count non-demoed attackers near or ahead of the ball and defenders between the ball and their own goal.
- Emit once the new attacking team retains possession long enough with at least two attackers and at least one defender in the rush shape.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Shadow Defense (`shadow_defense`)

- Category: `positioning`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `positioning` via `PositioningNode` / `PositioningCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Speed Flip (`speed_flip`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `speed_flip` via `SpeedFlipNode` / `SpeedFlipCalculator`

**Summary**

A ground-initiated forward-diagonal dodge whose pitch rotation is rapidly and sustainably cancelled into a clean longitudinal roll.

**Approach**

- Consume canonical DodgeEvent records from FlipImpulseCalculator instead of re-tracking raw dodge frames.
- Require a ground-launched, low-altitude dodge that stays airborne through the active torque window (excluding aerials and wavedashes) with a forward-diagonal commanded dodge torque.
- Emit when 120 Hz inverse dynamics show a prompt, sustained pitch cancel with strong preference for the counterfactual cancelled twin over the uncancelled twin and clean longitudinal roll dominance (falling back to model-free diagonal-to-roll angular-axis convergence when dodge torque is unavailable), and attach an execution-quality assessment (cancel timing, hold discipline, normalized dodge stick angle, jump crispness, recovery, boost alignment, and primary flaw).

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Territorial Pressure (`territorial_pressure`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `territorial_pressure` via `TerritorialPressureNode` / `TerritorialPressureCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Threat Episode (`threat_episode`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `expected_goals` via `ExpectedGoalsNode` / `ExpectedGoalsCalculator`

**Summary**

A contiguous span where one team's continuous threat value exceeds the episode threshold; its threat integral summarizes pressure over the span (peak V is display intensity), credited to the attacking toucher associated with the peak.

**Approach**

- Open an episode when a team's threat value V rises above the episode threshold during live play, accumulating the time integral sum(V * dt) / tau alongside the peak V and the most recent attacking toucher when that peak was established.
- Close on V dropping back under the threshold, a goal for the team (always a goal-outcome close), or a stoppage.
- Hold stoppage-closed episodes pending until the goal that caused the stoppage is attributed (or the next kickoff/grace window passes), so goal outcomes are not lost to attribution lag.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Threat Touch Delta (`threat_touch`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `expected_goals` via `ExpectedGoalsNode` / `ExpectedGoalsCalculator`

**Summary**

Pre-contact goal probability and signed observed threat change for a touch.

**Approach**

- Evaluate the versioned compact nonlinear threat model V(state) for both teams on every live-play frame from full ball and player physics state.
- On each attributed touch, emit the toucher's team's V on the preceding live frame and on the detection frame; signed deltas contribute to threat_added; a separate pre-contact model supplies touch xG.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Replay Timeline Event (`timeline`)

- Category: `core`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `match_stats` via `MatchStatsNode` / `MatchStatsCalculator`

**Summary**

Definition pending.

**Approach**

_None documented._

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Touch (`touch`)

- Category: `basic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `touch` via `TouchNode` / `TouchCalculator`

**Summary**

A classified ball touch carrying a set of independent tags: strength, surface/height context, action, and an outcome-based possession tag.

**Approach**

- Carry classification as a set of (group, value) tags rather than rivalrous fields, so independent reads coexist: a boom that the hitter recovers is tagged both action=boom and possession=advance.
- Tag strength kind (control, medium hit, hard hit) from the ball speed change, plus surface, height band, and dodge context for the touching player at contact time.
- Resolve a single mutually-exclusive action by precedence: replay-confirmed saves and shots first, then geometric save/shot trajectory projections, then clears out of the defensive third, then passes led toward a teammate, then booms hit hard downfield into space. A touch matching none of these has no action tag at all, rather than a catch-all value.
- Retroactively raise the action to shot/save by outcome when stronger evidence arrives after the touch: a scored goal (the scorer's touch), a replay shot/save stat event that lands after the touch, or a settled post-touch trajectory that crosses the goal mouth. Upgrades only ever raise the action, never downgrade it.
- Tag a touch contested independently of its action (a contested shot stays a shot and is also flagged contested), rather than collapsing contests into the action.
- Retroactively add a possession tag by outcome on pass/clear/boom and action-less touches: control when the toucher stays close to the ball while matching its velocity for most of a short follow window or wins the follow-up touch with the ball kept near, advance when they win the follow-up touch after playing the ball clear into space.
- Tag a touch's reception as a first touch when it starts a new reception: the previous global touch was by a different player or far enough in the past.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Wall Aerial (`wall_aerial`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `wall_aerial` via `WallAerialNode` / `WallAerialCalculator`

**Summary**

An aerial launched off a side, end, or corner wall, whether or not the player is carrying the ball.

**Approach**

- Track how long each player rides the wall surface (a side or end wall), regardless of whether they have the ball.
- Arm a wall-aerial candidate when a player who rode the wall long enough leaves it while airborne.
- Classify the takeoff wall relative to the player's attack direction (left/right side, front/back end, or a corner) from the car's surface normal at the last wall contact.
- Emit on a later aerial touch by the same player while the player and ball are high enough and the takeoff-to-touch window holds.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Wall Shot (`wall_aerial_shot`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `wall_aerial_shot` via `WallAerialShotNode` / `WallAerialShotCalculator`

**Summary**

A shot whose shooting touch came in the air shortly after the shooter took off from a wall.

**Approach**

- Track recent wall contact for each player and arm a candidate when the player leaves the wall while still above the ground threshold.
- Classify the takeoff wall relative to the player's attack direction (left/right side, front/back end, or a corner) from the car's surface normal at the last wall contact.
- At each touch within the takeoff-to-touch window, require the player off the wall with sufficient player and ball height.
- Resolve a later shot stat credit to the shooter's last touch, provided no teammate touched after it, and emit at that touch when it qualified; score confidence from timing, height, goal alignment, and ball speed at the touch.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Wavedash (`wavedash`)

- Category: `mechanic`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `wavedash` via `WavedashNode` / `WavedashCalculator`

**Summary**

A low airborne dodge that lands quickly and converts the dodge into ground speed.

**Approach**

- Start candidates on dodge rising edges from a low but airborne height.
- Watch for a landing within the wavedash window while the car is sufficiently upright.
- Score confidence from dodge-to-landing timing, starting height, speed gain or landing speed, and landing uprightness.

**Limitations**

_None documented._

**Known Issues**

_None documented._

### Whiff (`whiff`)

- Category: `other`
- Confidence:
  - Approach: `unknown`
  - True positive evidence: `not_evaluated`
  - False positive evidence: `not_evaluated`
  - False negative evidence: `not_evaluated`
  - Testing: `untested`
- Producers:
  - `whiff` via `WhiffNode` / `WhiffCalculator`

**Summary**

A committed attempt at the ball that missed: a clean whiff, or a disrupted attempt when another player's touch took the ball first (separate kinds and counts).

**Approach**

- Take every local minimum of a player's ball contact gap during live play as a candidate closest approach, so renewed attempts after the player's own touch or after a miss are evaluated individually.
- After a fixed 0.6 s resolution delay, compute causal telemetry features: gap history, approach and intercept course, orientation and acceleration toward the ball, dodge/boost state, and the timing and effect of nearby touches (including whether the car was converging on the ball's pre-touch path).
- Classify with a gradient-boosted tree model trained on vision-model-reviewed replay windows; emit clean whiffs and disrupted attempts, and drop successful contacts and non-attempts.

**Limitations**

_None documented._

**Known Issues**

_None documented._

## Goal Tags

### Aerial Goal (`aerial_goal`)


**Summary**

A goal whose scorer last touched the ball while it was high in the air.

**Approach**

- Inspect each goal context and its scorer-last-touch evidence.
- Require the last-touch ball height to meet the aerial-goal threshold.
- Attach goal-context and last-touch evidence to the goal tag metadata.

### High Aerial Goal (`high_aerial_goal`)


**Summary**

A goal whose scoring possession includes a touch taken from a high ball height, even when the finishing touch itself was lower.

**Approach**

- Scan the scoring team's touches within the possession that led to the goal (back to the last turnover or neutral loose ball).
- Require at least one such touch to meet the high-aerial ball-height threshold.
- Tag the goal from the highest qualifying touch, attaching it as leadup-touch evidence.

### Long-Distance Goal (`long_distance_goal`)


**Summary**

A goal where the scorer's last touch started from deep enough in the attacking team's half-space.

**Approach**

- Use the scorer-last-touch ball position and time from goal context.
- Require that touch to be the last touch on the ball by anyone before the goal, within the touch-to-goal window.
- Normalize field direction by scoring team and compare the touch y-position to the long-distance threshold.
- Attach goal-context and last-touch evidence to the goal tag metadata.

### Own-Half Goal (`own_half_goal`)


**Summary**

A long-distance goal where the scorer's last touch came from their own half and close enough in time to the goal.

**Approach**

- Use the scorer-last-touch ball position and time from goal context.
- Require that touch to be the last touch on the ball by anyone before the goal, within the touch-to-goal window.
- Require the touch to be in the scoring team's own half.
- Allow the long-distance goal tag to also apply when both distance thresholds are met.

### Empty Net Goal (`empty_net_goal`)


**Summary**

A goal where defenders are judged too far or too poorly positioned to cover the net.

**Approach**

- Inspect defending-player positions in the goal context.
- Compare defender depth and distance against the empty-net thresholds.
- Avoid tagging very deep attacking touches as empty nets when the touch position is outside the configured range.

### Counter-Attack Goal (`counter_attack_goal`)


**Summary**

A goal whose buildup was classified as a counterattack.

**Approach**

- Use the goal-buildup classification computed in goal context.
- Tag goals whose buildup kind is counterattack.
- Attach goal-buildup evidence to the goal tag metadata.

### Sustained Pressure Goal (`sustained_pressure_goal`)


**Summary**

A goal whose buildup was classified as sustained offensive pressure.

**Approach**

- Use the goal-buildup classification computed in goal context.
- Tag goals whose buildup kind is sustained pressure.
- Attach goal-buildup evidence to the goal tag metadata.

### Flick Goal (`flick_goal`)


**Summary**

A goal linked to a recent flick event.

**Approach**

- Compare recent flick events against each goal's scorer-last-touch context.
- Require the flick to fall within the configured event-to-goal window.
- Prefer by-scorer evidence when the flick player matches the scorer's last touch.

### Ceiling-Shot Goal (`ceiling_shot_goal`)


**Summary**

A goal linked to a recent ceiling-shot event.

**Approach**

- Compare recent ceiling-shot events against each goal's scorer-last-touch context.
- Require the ceiling shot to fall within the configured event-to-goal window.
- Attach a related ceiling-shot event reference and ceiling-shot evidence to the goal tag metadata.

### Double-Tap Goal (`double_tap_goal`)


**Summary**

A goal linked to a recent double-tap event.

**Approach**

- Compare recent double-tap events against each goal's scorer-last-touch context.
- Require the double tap to fall within the configured event-to-goal window.
- Attach a related-event reference and mechanic evidence to the goal tag metadata.

### Pinch Goal (`pinch_goal`)


**Summary**

A goal linked to a recent pinch.

**Approach**

- Compare recent pinch events against each goal's scorer-last-touch context.
- Require the pinch to fall within the configured event-to-goal window with no opposing touch in between.
- Attach a related pinch event reference and pinch evidence to the goal tag metadata.

### One-Timer Goal (`one_timer_goal`)


**Summary**

A goal scored by a one-timer.

**Approach**

- Compare recent one-timer events against each goal's scorer-last-touch context.
- Require the one timer to fall within the configured event-to-goal window.
- Require the one-timer to be the scorer's final touch.

### Passing Goal (`passing_goal`)


**Summary**

A goal where a completed pass is linked to the scoring touch.

**Approach**

- Compare pass events against each goal's scorer-last-touch context.
- Require the pass receiver to match the scorer's last touch within the pass-to-goal window.
- Attach a related pass-event reference and pass evidence to the goal tag metadata.

### Air-Dribble Goal (`air_dribble_goal`)


**Summary**

A goal linked to an air-dribble ball-carry sequence that reaches the scoring touch.

**Approach**

- Inspect completed ball-carry events whose kind is air dribble.
- Match air-dribble sequences to goals by timing and scorer-last-touch context.
- Attach a related ball-carry event reference and air-dribble evidence to the goal tag metadata.

### Flip-Reset Goal (`flip_reset_goal`)


**Summary**

A goal linked to a recent on-ball dodge reset or flip-reset event.

**Approach**

- Compare reset-related mechanic events against each goal's scorer-last-touch context.
- Require the reset evidence to fall within the configured event-to-goal window.
- Prefer by-scorer evidence when the reset player matches the scorer's last touch.

### Flip-Into-Ball Goal (`flip_into_ball_goal`)


**Summary**

A goal where the scorer flipped (dodged) into the ball on the scoring touch.

**Approach**

- Match the scorer's last touch to its touch-classification event by touch id (player and frame for data predating touch ids).
- Require the scoring touch's dodge state to be active and the touch to fall within the touch-to-goal window.
- Limitation: the dodge state covers any active dodge overlapping the touch, so incidental flips that happen to contact the ball can also qualify; dodge direction toward the ball is not yet verified.

### Bump Goal (`bump_goal`)


**Summary**

A goal linked to a recent scoring-team bump on an opponent.

**Approach**

- Compare non-team bump events against each goal's timing and scoring team.
- Require the bump initiator to be on the scoring team, the victim on the defending team, and the bump within the configured event-to-goal window.
- Require the bump to come before the scorer's last touch, or after it on a defender nearer the goal than the ball (ball taken on the line from the touch to the goal).
- Attach a related bump-event reference and bump evidence, even when the initiator is not the scorer.

### Demo Goal (`demo_goal`)


**Summary**

A goal linked to a recent scoring-team demolition.

**Approach**

- Compare demolition kill events against each goal's timing and scoring team.
- Require the demo attacker to be on the scoring team and within the configured event-to-goal window.
- Attach a related demo-event reference and demo evidence, even when the attacker is not the scorer.

### Half-Volley Goal (`half_volley_goal`)


**Summary**

A goal where the scorer's last touch matches a recent half-volley candidate.

**Approach**

- Compare half-volley events against each goal's scorer-last-touch context.
- Require the half-volley touch to be close enough to the goal and sufficiently aligned toward goal.
- Attach a related half-volley event reference and half-volley evidence to the goal tag metadata.

### Kickoff Goal (`kickoff_goal`)


**Summary**

A goal flowing directly from the kickoff exchange.

**Approach**

- Use the kickoff calculator's goal attribution as the source of truth.
- Require the goal to land within the kickoff-goal timing window of the first touch.
- Reject goals where the conceding team settled possession or the play reset through the scoring team's own half.
- Attach goal-context evidence so the tag appears with the goal label.

