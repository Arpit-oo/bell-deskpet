---
tags: [companion, ai, persona]
updated: 2026-12-02
---

# AI Brain and Persona

Back to [[Companion]] · Code: `companion/src/ai.rs`, `prime.rs`, `hype.rs`

## Brain

- **Ollama** at :11434, model `qwen2.5:7b` (falls back to `qwen2.5:3b`). Warmed up at startup.
- `chat(shared, tx, history)`:
  1. `prime::quick()`: instant answer for Prime commands (no model).
  2. Otherwise: system prompt (`system_prompt` = identity + `persona_style(personality)` + rules + live `context()`) + last 12 messages.
  3. Up to 3 rounds of tool calls.
- **Context fed each turn:** time, current activity, music, open tasks, plan.
- **Tools:** `add_tasks`, `complete_task`, `add_reminder`, `timer`, `stopwatch`, `pomodoro`, `music`, `robot_screen`, `gesture`, `focus_mode`.
- Replies are spoken, so the prompt asks for 1–3 sentences, no markdown.

## Prime persona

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

## Other personalities

hype (default lines), bro, coach, butler, chill, kawaii: each has a hype pack in `hype.rs` and a one-line chat style in `persona_style`. Pick one in the app → Personality.

Related: [[Talking to Bell]]
