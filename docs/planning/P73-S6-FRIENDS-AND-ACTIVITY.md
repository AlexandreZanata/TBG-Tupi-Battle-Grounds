# P73 S6 — Player activity, friends and Global/Friends panels

**Status:** planning only, owner extension 2026-11-01.
**Parent:** [P73](../phases/P73-active-players-and-direct-challenges.md).
**Order:** execute S6 **after all existing S0–S5 and history H0–H6 work**,
before the final implementation PR handoff. This is P73's additional final
stage, not a new phase or a replacement for prior requirements.

Read [the full manifest](P73-PLAN-MANIFEST.json) and the
[conceptual friendship schema](P73-S6-FRIENDS-SCHEMA.sql). Normal publication
of the completed P73 branch and a PR targeting main remains authorized;
force-push, main push, merge and deployment remain outside that permission.

## 1. Player experience

The online-player row tells the viewer what the account is doing:
**In lobby, Playing against a bot, Training laboratory, Playing Casual,
Playing Ranked, In a private match, Queued, Watching a match, Busy** or
a conservative Online/Offline state when activity is unknown.

Provide **Global** and **Friends** tabs/filters in the online-player and
live-battle panels. Global keeps the complete public service directory.
Friends shows the viewer's accepted friends, with online friends first,
an optional offline view and the same activity labels. A row may carry a
viewer-specific Friend badge. Pending requests never count as friendship.

Add account-bound friend requests: Send, Accept, Decline, Cancel and
Remove friend. Requests can be received while offline and answered after
sign-in. Do not auto-add prior opponents or infer friendship from games.
Guests can keep using Global; persistent Friends requires an account.

Friendship never accepts a challenge automatically, bypasses an invitation
opt-out, changes rating, admits a spectator to a private match or grants
access to a private history. Keep history Public/Only me, invite preferences
and the social graph as independent concerns.

## 2. Audited implementation facts

- Server `PresenceStatus` currently covers Idle/Queued/Playing/Watching.
  Its session state does not represent local Practice or Training.
- Practice runs local `tbg-core`. `start_practice` replaces MatchLink with
  Local, while the current NetLink owns the probe/control connection.
  Merely adding a label does not keep local players visibly connected.
- Training has an actual runtime session and GameState::Training. Opening
  the Troops/setup panel or the lobby demo is not an active training game.
- Server SessionState::InMatch does not itself retain Casual/Ranked/private
  origin. Keep coarse presentation context at the existing validated pair/
  lifecycle boundary; do not trust a client's PvP label.
- P47's live registry contains public matches only, and the response is
  capped. Filtering an already-capped list of 50 can hide a friend's game.
- No friendship store/protocol was found in the inspected baseline.
  P60's competitive relationship signals are not a friends list and must
  not be exposed or repurposed as one.

Additional read-first files: client `main.rs`, `link.rs`, `local.rs`,
`net/mod.rs`, `sync/messages.rs`, `ui/actions.rs`, `training/{mod,runtime}.rs`;
server `lobby/{presence,live}.rs`, existing auth/store/limits and P73's
implemented directory/invitation/history modules. Preserve P72's shared UI.

## 3. Activity contract and authority

Add a bounded semantic activity field to public presence DTOs. Use enum
IDs/localized labels, never client-supplied free text, URLs or timestamps.
Keep the existing status field compatible where practical. Freeze the
actual protocol/schema additions against the integrated version; never
reuse a version already shipped by another front.

Source precedence:

1. Server-owned online match context: Casual, Ranked or Private. Private
   rooms, directed/link challenges and rematches stay Private; never show
   the private opponent, room code, invite token or match identifier.
2. Server queue/room/challenge/spectator state. A spectator's activity may
   say Watching, but must not identify which match they are watching or
   create a watcher-name list.
3. While the server controller is genuinely Idle, a fresh **local activity
   hint** may indicate PracticeBot, TrainingLab or Lobby. It is advisory
   presentation data, not proof of local simulation or competitive work.
4. No fresh usable hint means generic Online, not invented training/play.
   A disconnected controller is Offline and cannot be kept online by a
   cached activity value.

Suggested append-only message:

```rust
// Names are Proposed, to freeze against the actual integrated protocol.
SetLocalActivity { activity: LocalActivity },
// LocalActivity: Lobby, PracticeBot, TrainingLab.
```

Only the attached authorized controller may update its own hint; no target
account, seat or owner field is accepted. Ignore/refuse hints that conflict
with server-controlled state. Never let a hint pause/resume a game, grant
Idle, hide an ongoing PvP match, refresh an auth lease, generate history,
change counts of online match seats or authorize pairing.

Proposed refresh bounds: send transitions with a 1 s minimum interval,
refresh the current local hint every 20 s and expire it after 60 s using
server receipt time. Coalesce rapid UI transitions. Clear hints on final
disconnect, logout, takeover or generation change; recompute after resume.
Browser suspension/network loss must not leave Bot/Lab displayed forever.

Fresh Bot/Lab presentation makes directed invites unavailable until an
explicit return to the lobby. Expired/unknown local readiness cannot
silently grant availability; require a fresh lobby-ready declaration plus
all existing server eligibility checks. This restriction is conservative,
not new client authority. Revalidate on accept and do not auto-switch a
player out of a local exercise because an old invite arrived.

Counts remain precise: attached sessions/accounts are presence; in_battle
counts authoritative online match seats, not every reported local bot or
laboratory session. No persistent activity timeline or last-seen tracking
is introduced.

## 4. Keep presence during local play

Refactor the current MatchLink/probe lifetime minimally. Retain/reuse the
existing authenticated NetLink as a lobby/social control transport while
the local simulator runs, and poll it exactly once. One possible cohesive
resource owns that retained link while MatchLink is Local and hands it
back when online play is explicitly selected. Choose the smallest change
that fits the actual integrated code; no new transport framework or trait.

Do not open a second active account controller, duplicate a login, reset
the account family, call automatic takeover or count the same player twice.
Separate local simulation messages/views from presence/friendship messages;
local Practice/Training must continue to work if the social link goes down.
An offline player is shown offline rather than fabricating presence.

Map actual execution: PracticeBot only while a local bot match runs;
TrainingLab only while the laboratory runtime runs; menus/setup/result
return to the appropriate lobby/menu readiness. The animated lobby demo,
gallery, capture fixtures and bot setup are not the user's active bot game.

## 5. Persistent mutual friendship

Store one canonical account pair with a Pending or Accepted state; never
two independent A->B/B->A friend rows. Random request IDs are private
notification locators, not bearer credentials. Resolve target PlayerName
to its account on the server; derive the actor from current authentication.

Lifecycle:

- Send creates one pending request if both accounts exist, differ, permit
  requests and fit the bounds. Sending to an offline account is allowed.
- Same-direction retries return the pending relationship; crossed sends
  reveal the incoming request to its recipient, not implicit acceptance.
- Only the actual recipient may accept/decline; only the requester may
  cancel a pending request. Acceptance is an atomic transition, valid only
  before expiry and under both accounts' friend-count limits.
- Cancel/Decline on a stale pending view must not remove an Accepted friend.
  Remove is a separate explicit action by either accepted participant.
- Expired/declined/cancelled/removed request IDs never revive or authorize
  a newer request. Repeated accepts cannot create duplicate friendships.
- Friendship survives offline status, logout, restart and controller/slot
  changes. Presence does not. Do not erase friendship on disconnect.

Proposed initial bounds: 200 accepted friends/account, 20 pending incoming,
10 pending outgoing, 7 days per pending request, 60 s sender/recipient-pair
cooldown and 5 sends/min per authenticated account, plus existing IP/API/WS
limits. Bound auxiliary rate keys. Expiry cleanup affects pending social
requests only; it does not purge history or accepted friendships.

Use the existing SQLite/store worker and an additive S6 migration, with
transactional checks for canonical ordering, actor role, expiry, current
state/revision, limits and idempotence. Do not amend a history migration
already applied by S0–S5/H0–H6. Preserve history visibility/data. The
conceptual SQL covers structural shape, not all application transitions.

Persist an account-level Receive friend requests preference and a friend
revision for refresh/invalidation. Proposed default is enabled; disabling
it closes pending incoming requests but does not remove accepted friends
or change history visibility/direct-invite preferences. Keep the graph,
inbox/outbox and preferences private; no public friends-of-player API.

## 6. API, refresh and public-live filtering

Reuse P73's authenticated `/api/me/*` routing, current Access lookup and
Origin policy. Proposed routes/actions:

```text
GET    /api/me/friends?online=1&limit=20&cursor=...
GET    /api/me/friend-requests?direction=incoming
POST   /api/me/friend-requests                 {"target_name":"Player"}
POST   /api/me/friend-requests/{id}/accept
POST   /api/me/friend-requests/{id}/decline
DELETE /api/me/friend-requests/{id}
DELETE /api/me/friends/{name}
GET    /api/me/preferences/friends
PATCH  /api/me/preferences/friends             {"enabled":false}
GET    /api/me/friends/live?limit=20&cursor=...
```

Freeze exact DTOs and conditional-update behavior at S6 start. Preserve the
normal 20/default, 50/max history paging convention where appropriate;
list friend requests within their bounded inbox/outbox. SQL identity comes
from the binding, not a supplied actor ID. Third parties and guessed IDs
cannot read or mutate relationships. Use 401/404/409/429/503 consistently;
store failure is unavailable, not an empty friends list.

For badges, provide the complete bounded accepted-name set (maximum 200)
privately once per friend revision, even when the detailed Friends list is
paged. Do not identify friends by only the first page. Bind paging/cache
state to the account, relationship revision and presence revision/filter
when online-first ordering changes; reset/deduplicate safely on churn.
Reuse bounded authenticated-read admission and hold permits until store
work actually finishes; do not let social reads starve auth/ranked writes.

Authenticated social responses are private/no-store. Public Global JSON
must not contain is_friend or another viewer's relationship state. Merge
the current account's private accepted set with verified public rows for
badges, or use an authorized projection. Clear caches/pending replies on
account switch and revision change. Never fetch presence once per friend.

Reuse the visible-panel 5 s refresh and refresh after a successful mutation;
optional same-lobby revision notices may invalidate sooner. Cross-slot
read/write consistency uses the shared account store; no social broker or
new service. No overlapping polling or extra polling for every panel/tab.

For Live battles, Friends means **a playing seat belongs to an accepted
friend**, not a spectator. Filter the complete currently public match
index before response cap/paging. Do not filter just the first 50 Global
rows or auto-include private rooms/invites/rematches because friends play.
Count a game containing two friends once, marking only the actual friend
names. Global/Friends totals and empty-state labels describe their filter.

Where fixed-slot presence aggregation is enabled, reuse its bounded
background mechanism for the public live index needed by Friends. Extend
internal local snapshots with public match rows only, preserving generation,
coverage, limits and no-recursion rules. Avoid hidden pre-filter caps; page
the public index when needed or mark incomplete coverage honestly.
Watch uses the existing validated first-party slot/compatibility routing;
unsupported/draining targets have an unavailable Watch action, not arbitrary
URLs, private IDs or live-match migration. Friendship does not bypass the
spectator eligibility checks, caps or the private/public Listing boundary.

## 7. Shared UI and execution order

Execute these S6 substeps only after the original phase work:

1. Freeze semantic activity/source precedence, link lifetime, friendship
   schema/DTOs and actual next available wire/schema identities.
2. Implement actual mode/origin context plus temporary local-activity hints
   and one retained authenticated control link during local play.
3. Implement persistent mutual-request lifecycle, bounds, private API and
   request preference using cohesive server/store modules.
4. Add Global/Friends tabs to online players and live battles; accepted
   badges, activity labels, offline-friend option and request management.
   Reuse existing profile, Challenge, Watch and history views.
5. Run focused S6 validation and update the full P73 report, then open or
   update the same implementation PR targeting main. Do not finish the
   prior handoff and omit this final stage.

Use P72's common Bevy frontend on web/Linux/Windows. Localize all new
activity, relationship, offline, pending, disabled and request-preference
states in pt-BR/en and other supported catalogs. Notifications during a
match are non-blocking; do not steal combat focus or pause a simulation.

Proposed module responsibilities: client social/activity link and DTO state,
shared UI social panel; server presence activity resolver; authenticated
friends API; store/friends relationship transitions. Reuse existing hooks
instead of combining presence, graph, invitations and history into a god
file. No chat, follow system, public graph, gift system or mobile UI scope.

## 8. Validation and report

F01–F16 in the parent manifest are additional pending acceptance cases.
Cover local link continuity, true activity mapping, source priority, expiry,
mutual consent/authorization, canonical pairs, crossed/race/expired requests,
caps/opt-out, restart/slot persistence, private graph and history isolation,
uncapped public friend-match filtering, UI parity and account cache cleanup.

Write targeted regressions in Proposed `tests/friends.rs`,
`tests/player_activity.rs` and the corresponding client mapping/link tests.
Use disposable SQLite for the conceptual schema and transition queries.
Capture real native/web Global/Friends lists, bot/lab/Casual/Ranked/private
activity, friend-request states and public friend-battle filtering.

Reuse S5/H6 evidence valid for unchanged code; run the new S6 targets and
only existing tests whose relevant code changed. Presence/invite readiness,
history privacy/migration and auth/reconnect need focused regressions if
their shared paths changed. Do not automatically repeat all earlier suites
or run a full suite/release/benchmark/VPS campaign. Follow the common
nonblocking lock and two-job cap for every compiling validation; defer
busy/cold checks honestly without polling or bypass.

Extend `P73-EXECUTION-REPORT.md` with S6 schema/wire versions, actual counts,
activity provenance/expiry and link ownership, friendship privacy/limits,
public-match filtering/routing, evidence and exact deferred checks. The
full phase now includes S6; missing S6 acceptance is not complete P73.
Applicable deferred acceptance belongs in a Draft PR, with no automatic
merge or production deployment.

## Planning validation record

The conceptual S6 schema passed disposable in-memory SQLite checks after
applying the conceptual history schema: existing history visibility/revision
preserved, default receive-request preference, canonical/self/actor/expiry
constraints, role-guarded accept/cancel queries, symmetric accepted lookup,
expired acceptance refusal and intended directional/pending-expiry indexes.
Foreign-key and integrity checks passed. This does not prove application
consent, transactional count caps, auth, activity, link lifetime or UI.

Static validation checked 77 baseline source revisions/hashes, 14 relative
links, 24 Proposed BR-AP rules and S6 ordering before the authorized final
PR. All 50 D/H/F runtime acceptance scenarios remain not run. No Rust/Trunk
build, real database migration, network deployment or production access
was performed by this planning update.
