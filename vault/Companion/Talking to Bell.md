---
tags: [companion, voice-input]
updated: 2026-12-27
---

# Talking to Bell

Back to [[Companion]] · Code: `companion/src/wake.rs`, `voice.rs`

## Ways in

| How | Behaviour |
|---|---|
| **Hold Alt+Space** (anywhere) | Push-to-talk: records while held, always a command, cuts Bell off. Falls back to **Ctrl+Alt+Space** if Alt+Space is taken (PowerToys Run). |
| **Tap Alt+Space** | Blip, then your next sentence (within 8 s) is a command |
| **"Hey Bell, <command>"** | One breath |
| **"Hey Bell"** … pause … command | Blip, then 8 s to speak |
| **Follow-up** | After Bell answers, 8 s to reply with no wake word |
| **"Let's talk"** (also the Talk page button and the notch menu) | Conversation mode: no wake word, ends with "that's all" / "goodbye" or 2 quiet minutes. Works even with "Hey Bell" switched off |
| **"Hey Bell, ..." while it's talking** | Cuts it off and does the new thing. Best with headphones; Alt+Space always works |
| Typed | App → Ask Bell (mic button too) |

Ctrl+Space is deliberately **not used** (Wispr Flow owns it).

## Commands (no LLM, `commands.rs`)

| Say | Does |
|---|---|
| remind me to X at 6 pm / in 20 minutes / tomorrow at 10 / tonight | one-off reminder ("at 6" = the next 6 o'clock ahead) |
| remind me to X every hour / every day at 10 pm | repeating reminder |
| remind me to X (no time) | in 30 minutes |
| add X to my list / add a task to X / add tasks A, B and C / new task: X | tasks ("today"/"tomorrow" at the end sets the due date) |
| what's on my list / remind me of today's tasks | reads open tasks |
| mark X as done / I finished X | completes a task |
| add a habit to X at 7 am / new habit: X / track X daily | habit (optional daily nudge time) |
| I did X / did my X / check off X | checks off a habit, or a task if no habit matches (stem match: meditation ≈ meditate) |
| what are my habits | habits left today |
| show the clock / switch to music / show your face / go to focus view / life / auto | robot screen (`/api/view`) |

- Several in one sentence: "remind me to stretch at 6 pm **and** add a task to pay the wifi bill". Splits only where the next part starts with a command word, so "buy bread and eggs" stays one task.
- If any part isn't understood, the whole message goes to the LLM.
- Replies follow the persona (All Might "young man", Modi in Hindi). Text shows within 4 s even if the voice is still rendering.
- Tests: `cargo test commands`.

## Laptop commands (no LLM, `assist.rs`, 2026-12-26)

| Say | Does |
|---|---|
| open spotify / open vs code / open youtube / open github dot com | app from the Start menu, else a known site or address |
| close chrome | same as clicking X (apps still ask to save). More than one window: asks first |
| volume 40 / turn it up / turn the volume down by 20 / mute the laptop | system volume. Plain "mute" still mutes Bell's voice |
| brightness 30 / dim the screen | screen brightness (5% floor) |
| set a timer for an hour and a half / add 5 minutes to the timer / pause / cancel the timer | timer |
| start a pomodoro / skip / stop pomodoro / start the stopwatch | runs on the laptop when the robot is offline |
| how much time is left | timer, pomodoro, stopwatch |
| pause the music / next song / previous song | media keys |
| battery / system status | spoken numbers |
| lock the laptop / show desktop | |
| shut down / restart / put the laptop to sleep | asks "yes or no" first, then 20 s to say "cancel shutdown" |

| what's the weather (in Oslo) (tomorrow) / will it rain / my city is Pune | weather |
| what's the news / any news about cricket | 3 headlines |
| look up X / search for X / who is X | web snippets, answered by the brain in 1-2 sentences |
| play X / play X on youtube | Spotify search / YouTube search |
| remember that I parked on level 3 → where did I park? | kept in `data.json`, answered without the model. Passwords, PINs and card numbers are refused |
| what do you remember / forget about X / forget everything | "forget everything" asks first |

| switch to chrome / minimize this window / maximize it / put chrome on the left / close this window | windows; "this" = the one you're in |
| type hello, how are you | types it where your cursor is; never presses Enter |
| open my downloads folder / find my resume file | opens the folder; shows the newest matching file selected in Explorer, never opens it |
| wake me at 6 am / set an alarm for 7:15 | a spoken "wake up" reminder |
| stop / never mind | Bell stops talking, no reply |
| when I say work mode, open VS Code and set the volume to 30 | teaches a routine; then just "work mode". "What are my routines", "delete the work mode routine" |
| take a note: ... / read my notes | the Notes page |
| summarize / explain / translate what I copied | local model only, even with the cloud brain on. Translates to English, Spanish, French, German, Italian, Portuguese (Hindi came out wrong, so it says no) |
| 10 miles in km / 30 celsius in fahrenheit / 100 dollars in rupees | worked out in code; daily rates from frankfurter.dev |
| what time is it in New York / flip a coin / pick a number between 1 and 10 | |
| what's on my screen / explain the error on my screen | a picture of the monitor you're using goes to a vision model on this laptop (needs `ollama pull qwen3.5:2b`) |
| take a screenshot | PNG in `Pictures\Bell` |
| what's on my clipboard | reads the copied text aloud (first 300 characters) |
| brief me / good morning | time, weather, today's tasks, next reminder, top headline |
| what's 17 times 23 / 15 percent of 240 / square root of 144 | worked out in code (the small model gets sums wrong) |

Joins work: "open spotify, volume 30 and remind me to stretch at 6 pm". If one part isn't understood, the whole message goes to the brain.

## Spoken alerts (persona lines, `commands.rs`)

| Event | Modi | All Might | Prime | Others |
|---|---|---|---|---|
| Claude Code waiting (`claude_line`) | "दोस्त, Claude को देखिए! Claude को आपकी ज़रूरत है।" | "Young man! Claude needs you!" | "Friend, Claude needs you." | "{name}, Claude needs you." |
| Reminder fires (`reminder_line`) | "दोस्त, याद दिलाना था: X। चलिए, अभी कीजिए!" | "Young man! It's time: X!" | "Friend, it is time: X." | "Reminder: X" |

## Pipeline

mic (cpal, default input) → 30 ms frames → energy VAD (adaptive floor, start at 3.2× floor, end after ~0.7 s quiet, 0.45–12.5 s segments) → `whisper-server` :8178 (`ggml-small.en`, GPU) → text → match:

1. **Stop words** (any time, even over Bell's voice): quiet, be quiet, shut up, stop talking, stop speaking, don't speak, mute, shush, zip it, go quiet → mute.
2. **Echo guard:** segment overlapped Bell speaking → ignored, except stop words and a clear "hey Bell ..." (`wake_inside`).
   Without a wake word, `is_noise` drops what whisper writes for coughs and fans ("Thank you.", "[BLANK_AUDIO]").
3. Wake word / PTT / tap / follow-up → command → `ai::chat` (history 12, cleared after 3 min idle) → `speak_with` (text appears when the voice starts).
4. Talking to Bell directly unmutes it. "Hey Bell, you can talk" also unmutes.

`after_wake` accepts: bell/belle/bel/bells/bella, after hey/hi/ok/yo/hello/a/oh/he/hay/hailey/haley/eh/ay/hei.

## Debug

```powershell
$env:BELL_WAKE_DEBUG=1; Start-Process C:\code\bell\companion\target\release\bell.exe
Get-Content "$env:TEMP\deskpet-companion.log" -Wait
```
Logs levels, segment lengths, and every transcript (`ptt=`, `overlap=`).

## History

- 2026-12-02: whisper heard "Silence." in background noise; "silence" was a stop word, so Bell muted itself and answered silently. Fixed: hallucination-prone words removed from the stop list, plus auto-unmute when addressed.

Related: [[AI Brain and Persona]] · [[Voice/Integration with Bell|Voice Integration]]

## Face commands (2026-12-04)

| Say | Does |
|---|---|
| show the original face / vanilla eyes / normal face | vanilla eyes (`face_style` classic) |
| use the themed face / mixed face | original eyes + character features (`themed`) |
| use the character face | All Might / Prime / Modi face again |
| make your eyes pink / green / blue / orange / mint / white | robot eye colour theme |
| do a rainbow / show stars / do a glitch / cry / wink / laugh / nod / yawn | robot animation |

App: Robot tab → **Face** card (Character / Original, eye colour, every animation as a button).

## Dialogues (2026-12-05)

Each character has 10 signature dialogues (`prime.rs` `PRIME_DIALOGUES` / `AM_DIALOGUES` / `MODI_DIALOGUES`, title + line, original writing). Say them whenever:

| Way | What |
|---|---|
| Voice / chat | "dialogue 3", "say dialogue number five", "dialogue bolo", "say your line" (next in turn), "first/last dialogue", "list dialogues" |
| Notch right-click | **Say a dialogue** → Next dialogue / numbered list |
| App | **Dialogues** page: a button per line + Next |
| API | `GET /api/ai/dialogues`, `POST /api/ai/dialogue {"n": 3}` (0 = next) |

All go through `ai::say_dialogue` (bubble when the voice starts, robot nods). Dialogues are pre-rendered with the other fixed lines, so they play instantly.
