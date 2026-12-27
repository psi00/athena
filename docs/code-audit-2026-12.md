# Code audit, December 2026

Audit of `main` at `abcb2d8`. Focus: getting 14.40 to work as well as possible. Fixes that could change
another season are marked **other seasons**.

## Fixed

### Separate pull requests

| Area | Problem | Branch |
|---|---|---|
| Game server | World building damage and harvesting were skipped by an unbraced `if` | `fix/1440-building-bosses` (PR 4) |
| Game server | Stale inventory pointers when a pickup overflows a stack | `fix/internal-pickup-crash` (PR 5) |
| Game server | Loot ammo was read after being freed; "drop all" skipped every second item; dropped item count was trusted from the client; missing null checks | `fix/loot-inventory-crashes` |
| Cobalt | Ready file was written to one developer's temp folder, so every other PC waited 45 seconds at launch | `fix/cobalt-ready-signal` |
| Friend play | Share-code guests were refused by the chat relay and stayed queued forever | `fix/share-code-join` |

### This pull request

**Game server**

- Quest progress that arrives in steps (damage, for example) could jump past the goal, and the quest then never
  completed. **Other seasons**: applies to every build that uses the native quest manager.
- Bots could be moved to a new place in Arena, which the project rules forbid. **Other seasons**: applies to
  Arena on every build.
- The heal-timing test still expected the values from before the last tuning. Only the test changed.

**Launcher and frontend**

- The default difficulty `mixed` is shown as Variety but started Medium bots. It now starts Variety.
- Zero Build started Medium bots, although the interface promises Easy. It now starts Easy (see "Open points").
- Turning V-Bucks Overload and Free Shop off while the backend was stopped never took effect.
- Deleting the last profile left the Play button enabled.

**Backend**

- Party: declining or repeating an invite or ping could remove another player's; no new captain was chosen or
  announced when the captain left a party without squad assignments; removed member fields sent as a list were ignored.
- Party chat messages were accepted but never sent to the other members.
- Login with a token of a deleted account crashed the request instead of returning an error.
- Player search treated the typed text as a pattern, so a name with `(` failed.
- Claiming a quest lost the V-Bucks from Battle Pass tiers unlocked by its XP. They are now saved and sent back in
  the same response.
- Deleting a locker preset crashed, and could have removed every preset after it.
- Daily quests could loop forever when fewer than three were left.
- Playlist links, Battle Pass free tiers, the events page and quest login used undefined names or kept running
  after an error.
- Daily quest reroll did not work on 2.5. **Other seasons**.
- 1.7.2, 1.8.2 and 1.11 were told to use WebSocket chat although they need the raw connection. This was the one
  failing backend test. **Other seasons**.
- "Port already in use" was never recognised, in the backend and in the matchmaker.
- Discord bot: `/ban` did not sign the player out, `/ban` and `/unban` reported success for unknown players,
  `/unban` stored fake tokens, `/username` left the login name unchanged and accepted taken names, `/create`
  reported success after a failure.

**Relay**

- Unexpected errors in the code and tester routes were not turned into the intended JSON error reply.

## Open points

Not changed, because they need a decision or an in-game test.

1. **Zero Build**: nothing in the game server stops bots from building. The option only sets the difficulty.
2. The Discord `/create` command posts the player's email address to the log webhook.
3. Declining a party invite does not remove it from the party.
4. XP rewards of "complete all challenges" quests are dropped in `syndicateSeasonChallenges.js`.
5. The matchmaker has no handler for unhandled promise rejections, so one stops it.
6. `watch_session` in the launcher stops all services after three failed starts.
7. `EndSkydiving` reads the skydiving flags after the native handler may have cleared them, so landing quests
   could miss progress. Needs an in-game check.

## How it was checked

- Read in full: backend routes, utilities, XMPP, matchmaker and Discord bot; launcher (`main.rs`); frontend
  (`app.js`); relay; release workflow; Cobalt; and the game server's inventory, loot, building and pawn code.
- Read in part, plus static analysis: player controller, game mode, net driver, quest manager and the bot code.
- Static analysis only: client mods, menu, studio and older launchers.
- Not reviewed: the generated SDK (about 4,800 files) and third-party code (ImGui, FreeType).
- Backend tests: 43 of 44 passed before the fixes, 44 of 44 after, plus 9 new regression
  tests in `syndicateAuditFixes.test.js` (party, search, daily quests, quest claim, `/ban`, `/unban`). Game server logic tests: 20 of the 21 test
  programs pass; `telemetry-test` only builds on Windows.
- ESLint, clang-tidy and cppcheck over the project's own code.
- No fix has been tested in a running game or against a live database.
