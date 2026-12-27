---
tags: [companion, ai, persona]
updated: 2026-12-27
---

# AI Brain and Persona

Back to [[Companion]] · Code: `companion/src/ai.rs`, `prime.rs`, `hype.rs`

## Brain switch (2026-12-26, `brain.rs`)

- **Local (default):** best installed of `qwen2.5:3b`, `1.5b`, `7b`, or the model picked in Personality → Brain (`prefs.brain_model`).
  Measured: 3b chose the right tool 5/5 vs 3/5 for the 1.5b, still ~0.5 s a reply.
- **Cloud (optional):** any OpenAI-compatible service (`prefs.cloud_base`, `cloud_model`). Sends the chat, current app and song, plus the tasks and facts that fit the message.
  Mic audio and the voice stay local. Key: `%APPDATA%\deskpet\cloud.key`, DPAPI, tied to that address, https only. Any failure → the local model answers. Pasted lists are always local.
- **Warm-up (`brain::warm`):** at start, and when you begin talking after 45 minutes. Must use the same `num_ctx` as a chat: without it Ollama loaded the model twice and the first reply took 9.7 s instead of 1.1 s.
- **Tools per message:** the local model is only offered tools the message talks about (`wanted`). With all of them it promised things without doing them.
- **Actions are confirmed in code**, not by the model. "I'll add that for you" with no tool call → pushed once, then Bell says it didn't manage it (`promises`).
- **No closing, power or forgetting** through the model. After a web search it gets no tools at all.
- **Context is trimmed** to the message: open tasks and remembered facts only when related. Shown always, the 3b dragged them into every reply.
- Swearing in a reply → a line from the persona's pack instead (`is_foul`; the 3b swore in the Modi persona).
- Reply length: `prefs.talk_len` normal = up to 4 sentences / 420 characters, short = 2 / 170.

## Seeing the screen (`screen.rs`)

- Smallest installed Ollama model with the `vision` capability. The picture stays in memory and is **never sent to a cloud brain**, even with cloud on.
  Bell's spoken answer about the screen or clipboard is also left out of the chat history a cloud brain gets (`assist::reads_private`).
- Only when asked; the model unloads after a minute to give the voice its GPU memory back.
- The answer is only spoken: it can't trigger actions, so text on a web page can't give Bell orders.

## Brain (older notes)

- **Commands first, no LLM:** `commands.rs` parses tasks, reminders, habits and list questions on the CPU (instant, works the same every time). See [[Talking to Bell]].
- Pasted lists (3+ lines, e.g. Gemini notes) go to `bulk_tasks` (LLM JSON extraction).
- **Ollama** at :11434, model **`qwen2.5:1.5b`** (1.1 GB VRAM), falling back to 3b, then 7b. Only for open questions now. Output capped: `num_predict` 200 (1,500 for bulk), 90 s timeout. The 1.5b looped for minutes without a cap.
- `chat(shared, tx, history)`:
  1. `prime::quick()`: instant answer for Prime commands (no model).
  2. Otherwise: system prompt (`system_prompt` = identity + `persona_style(personality)` + rules + live `context()`) + last 12 messages.
  3. Up to 3 rounds of tool calls.
- **Context fed each turn:** time, current activity, music, open tasks, plan.
- **Tools:** `add_tasks`, `complete_task`, `add_reminder`, `timer`, `stopwatch`, `pomodoro`, `music`, `robot_screen`, `gesture`, `focus_mode`.
- Replies are spoken, so the prompt asks for 1–3 sentences, no markdown.

## Prime persona

Always calls you **"friend"**, never by name (`prime::address`, chat prompt). `{name}` in Prime lines is filled with "friend", capitalised at sentence start (`prime::fill_name`).

A noble, ancient robot leader and mentor. Calm conviction, measured sentences, treats your work as a mission, lifts you up, answers doubt with a rally line. **All lines are original**, written in that style; no real movie quotes.

| Where | What |
|---|---|
| `ai.rs` `persona_style("prime")` | AI chat style |
| `hype.rs` `("prime", kind)` | Pop-up lines: greet, back, code_start, code_hype, generic, nudge, done, push_work, push, push_drift, milestone |
| `prime.rs` | Instant commands + fixed lines (pre-rendered in the voice) |

### Instant commands (`prime::quick`, ≤14 words)

| Say | Does |
|---|---|
| motivate me / give me a quote / drop a line / I'm tired | random quote (36), no immediate repeats |
| roll out / let's roll / mission start / move out | 25-min focus (blocks sites) + robot pomodoro + nod + rally line |
| speech / message to all / your message / final words | full commander's address (4) |
| mission complete / stand down / done for today | stops focus + pomodoro, praise line |

### Editing lines

- Add or change lines in `prime.rs` (`QUOTES`, `ROLL_OUT`, `STAND_DOWN`, `SPEECHES`). `{name}` = user's name.
- On the next Bell start they're pre-rendered automatically (see [[Voice/Integration with Bell|Voice Integration]]).
- New trigger words: the `has_any(&t, &[...])` lists in `quick()`.

## Modi persona

Grand Hindi orator: "मित्रों", "भाइयों और बहनों", संकल्प, आत्मनिर्भर. **Motivation and tasks only. Never politics, parties, policy or other politicians** (also in the chat prompt).
- Fixed lines are Hindi: `prime.rs` `MODI_*` pack, `hype.rs` `("modi", …)`, `commands.rs` Hindi confirmations (`is_hi`, `hi_time` → "शाम 6 बजे").
- Free chat is English ("Mitron, …"): the 1.5b can't write Hindi.
- Extra speech triggers: "bhashan", "mann ki baat", "mitron".
- Voice: [[Voice/Voices/Modi|Modi voice]] (`rvc:modi`).

## All Might persona

Booming, fearless No. 1 hero and mentor. Huge confidence, a hearty "Ha ha ha!", smiles at trouble, opens with **"Fear not!"** when you're worried, then pushes you to go beyond your limits with one concrete step.
- Always calls you **"young man"**, never by name. Arpit's request: Kokoro/RVC said "Arpit" so it sounded like "Aryan". All Might lines have no `{name}`, and the chat prompt forbids saying the name.
- Uses his **show catchphrases** (Arpit's call, fan project): "Fear not! Why? Because I am here!", "Go beyond! Plus Ultra!", "Young man, you can become a hero!", "Detroit Smash!", "United States of Smash!". Plus original lines.

| Where | What |
|---|---|
| `ai.rs` `persona_style("allmight")` | AI chat style |
| `hype.rs` `("allmight", kind)` | Pop-up lines (all 7 kinds) |
| `prime.rs` `AM_QUOTES`, `AM_ROLL_OUT`, `AM_STAND_DOWN`, `AM_SPEECHES` → `ALL_MIGHT` pack | Instant commands. Same triggers as Prime |
| Voice | [[Voice/Voices/All Might|All Might voice]] (`rvc:allmight`) |

Extra triggers (any persona): **"plus ultra"**, **"go beyond"** → roll out (focus mission).
Worry/fear ("I'm scared about my exam") deliberately goes to the **AI**, not an instant quote, so the "Fear not!" reply is about the real problem.

### Adding another persona with instant commands

1. `prime.rs`: write `XX_QUOTES/ROLL_OUT/STAND_DOWN/SPEECHES`, a `const XX: Pack`, and a match arm in `pack()`.
2. `hype.rs`: `("xx", kind)` arms for greet, back, code_start, code_hype, generic, nudge, done, push_work, push, push_drift, milestone (`{dur}` = spoken duration). The test `every_persona_has_checkin_lines` fails if a persona falls back to generic lines.
3. `ai.rs`: `persona_style` arm. `app.html`: add to `PERS`.
4. Pair with a voice: [[Voice/Adding a Voice|Adding a Voice]].

## Other personalities

hype (default lines), bro, coach, butler, chill, kawaii: each has a hype pack in `hype.rs` and a one-line chat style in `persona_style`. Pick one in the app → Personality.

Related: [[Talking to Bell]]

## Cat and Dog personas (2026-12-06)

- **Cat**: smug, secretly devoted house cat ("Mrrp", "Purr", "pounce on the next task"). **Dog**: excitable golden retriever ("Woof!", "good human", "zoomies"). Lines for every hype kind in `hype.rs`, prompt style in `ai.rs`, hello in `prime.rs`.
- **Real pet voice (2026-12-07)**: `petvoice.rs` swaps "meow", "purr", "mrrp", "hiss", "woof", "arf"... for real recordings (Wikimedia Commons, CC0 / public domain / CC BY-SA, see `companion/assets/pets/CREDITS.md`); words between are spoken a bit higher. `voice::set_persona` tells the speaker who's talking.
- **Own packs (2026-12-07)**: `prime.rs` `CAT` / `DOG` packs (quotes, roll out, stand down, speeches, 10 dialogues each). Before, they fell back to Prime's lines.
- **Claude needs you**: with voice on the pet just says its line (which opens with a real meow / woof); voice off → the real meow / bark plays as the alert.
- Faces: themed eyes with ears / nose / whiskers, see [[Overlay and App#Cat and Dog faces (2026-12-06)]]; robot too.
- Picking a plain persona while a character's trained voice is on would get flipped back (voice and persona move together), so `server.rs` switches to `prime::default_voice`: cat → `af_heart`, dog → `am_puck`, butler → `bm_george`, else `am_onyx`.

## Persona isolation + talking less (2026-12-04)

- **Leak cause:** chat history (voice in `wake.rs`, app `CHAT`) kept the old persona's replies; the 1.5b copied them (Prime saying "Mitron").
- **Fix:** history cleared on persona change (wake + app); server drops any history reply with another persona's signature (`foreign_reply`); only last 6 messages used.
- **Every AI reply goes through `tidy_reply`:** strips other personas' catchphrases, collapses repeated words/phrases, one "Mitron" max, no bracket asides, no duplicate sentences, ≤ 2 sentences / 170 chars, then `signature()` (Modi opens "Mitron,", Prime says "friend", All Might "young man").
- **Prompt echo guard** (`echoes_prompt`): if the model recites its instructions, Bell says a line from the persona's own pack instead (`prime::quote`).
- Model options: `num_predict` 90, `repeat_penalty` 1.3.
- **Check-ins:** every 30-40 min (normal level; chill 40-55, max 20-30) Bell checks in on whatever you're doing, in persona: `push_work` praises + pushes while coding, `push_drift` pulls you off video/social/games, `push` tells you to start a task. Coding milestones (25/50/90 min, then every 30) use the persona's `milestone` lines and restart the check-in clock. Being away resets it. Check-ins and milestones are always spoken (`Hype::take_urgent`).
- **Quieter:** with Settings → **Quiet pop-ups** on (`prefs.quiet_chatter`), unprompted hype pop-ups are spoken at most once per 20 min; off (default) speaks every pop-up (bubble only otherwise). Reminders, task done, replies, Claude alerts always speak (`main.rs` `pending_chatter`).

## Modi tuning (2026-12-04)

- Prompt: simple English with Indian flavour (dost, sankalp, chaliye) plus two example lines; the 1.5b writes broken Hindi.
- "Mitron" is never forced. `prime::vary_opener` drops a stock opener (मित्रों / भाइयों और बहनों / Mitron) unless 4+ lines have passed; it runs on AI replies and pop-ups.
- Packs and hype lines were rewritten so most don't open with मित्रों.
- The prompt forbids invented history ("you stopped using your phone in 2019") and off-topic screen talk.
- Tests: `modi_no_mitron_loop`, `tidy_replies`, `review_regressions`.

## Dialogues (2026-12-05)

`Pack.dialogues`: 10 per character, said on demand. See [[Talking to Bell#Dialogues (2026-12-05)]]. Parsing: `prime::dialogue_request` (runs before the speech/quote triggers in `quick`).

## Time-aware lines (2026-12-12)

`clock.rs` says the time like people do ("quarter to 4 in the morning", "10 to midnight") plus a line for the hour
("Most people are asleep. You're awake."). Hindi version for Modi.
- Startup greeting = time line + persona greet. Coming back from away = "It's ..." + back line.
- 1-4 AM late-night line uses it (skipped if the greeting already ran that night).
- "what time is it" / "what's the time" is a CPU command (`Cmd::Time`), no LLM.

