---
tags: [companion, ai, persona]
updated: 2026-12-05
---

# AI Brain and Persona

Back to [[Companion]] · Code: `companion/src/ai.rs`, `prime.rs`, `hype.rs`

## Brain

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
| `hype.rs` `("prime", kind)` | Pop-up lines: greet, back, code_start, code_hype, generic, nudge, done |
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
2. `hype.rs`: `("xx", kind)` arms for greet, back, code_start, code_hype, generic, nudge, done.
3. `ai.rs`: `persona_style` arm. `app.html`: add to `PERS`.
4. Pair with a voice: [[Voice/Adding a Voice|Adding a Voice]].

## Other personalities

hype (default lines), bro, coach, butler, chill, kawaii: each has a hype pack in `hype.rs` and a one-line chat style in `persona_style`. Pick one in the app → Personality.

Related: [[Talking to Bell]]

## Persona isolation + talking less (2026-12-04)

- **Leak cause:** chat history (voice in `wake.rs`, app `CHAT`) kept the old persona's replies; the 1.5b copied them (Prime saying "Mitron").
- **Fix:** history cleared on persona change (wake + app); server drops any history reply with another persona's signature (`foreign_reply`); only last 6 messages used.
- **Every AI reply goes through `tidy_reply`:** strips other personas' catchphrases, collapses repeated words/phrases, one "Mitron" max, no bracket asides, no duplicate sentences, ≤ 2 sentences / 170 chars, then `signature()` (Modi opens "Mitron,", Prime says "friend", All Might "young man").
- **Prompt echo guard** (`echoes_prompt`): if the model recites its instructions, Bell says a line from the persona's own pack instead (`prime::quote`).
- Model options: `num_predict` 90, `repeat_penalty` 1.3.
- **Quieter:** unprompted hype pop-ups are spoken at most once per 20 min (bubble only otherwise). Reminders, task done, replies, Claude alerts always speak (`main.rs` `pending_chatter`).

## Modi tuning (2026-12-04)

- Prompt: simple English with Indian flavour (dost, sankalp, chaliye) plus two example lines; the 1.5b writes broken Hindi.
- "Mitron" is never forced. `prime::vary_opener` drops a stock opener (मित्रों / भाइयों और बहनों / Mitron) unless 4+ lines have passed; it runs on AI replies and pop-ups.
- Packs and hype lines were rewritten so most don't open with मित्रों.
- The prompt forbids invented history ("you stopped using your phone in 2019") and off-topic screen talk.
- Tests: `modi_no_mitron_loop`, `tidy_replies`, `review_regressions`.

## Dialogues (2026-12-05)

`Pack.dialogues`: 10 per character, said on demand. See [[Talking to Bell#Dialogues (2026-12-05)]]. Parsing: `prime::dialogue_request` (runs before the speech/quote triggers in `quick`).
