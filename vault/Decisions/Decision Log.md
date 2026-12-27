---
tags: [decisions]
updated: 2026-12-27
---

# Decision Log

Back to [[00 Home]] · Newest first. Add a line for every choice someone might later question.

| Date | Decision | Why |
|---|---|---|
| 2026-12-27 | Release build uses `opt-level = 3`, not `"z"` | Idle CPU with the pet showing: 62% -> 12% of a core. The exe grows from 4.5 to 6 MB and a clean build takes ~3.5 min |
| 2026-12-27 | No Hindi translation from the local models | Both turned "Monday to Thursday" into other days; a wrong exam date is worse than no answer |
| 2026-12-27 | Routines only accept steps Bell can do without the model | They run the same way every time |
| 2026-12-27 | Spoken commands keep whisper's punctuation (`wake::as_said`) | Stripping it turned "6:30 pm" into "6 30 p m" and "15%" into "15" |
| 2026-12-27 | Speech is checked with generated wavs through the real whisper (`live_speech` test) | Typing tests never showed how whisper writes times, quotes and "Hey Bill" |
| 2026-12-26 | Screen pictures only go to a local vision model | Screens hold passwords and chats; no cloud, no file |
| 2026-12-26 | No "Pilot" (AI clicking and typing) | A model small enough for this GPU isn't reliable enough to be trusted with the mouse |
| 2026-12-26 | Local brain by default, cloud as a switch with the user's own key | Arpit: fully local for now, keep the option |
| 2026-12-26 | Default model back to qwen2.5:3b (was 1.5b) | Longer chat now matters; 5/5 vs 3/5 tool picks. Pick the 1.5b in Settings if the GPU gets tight |
| 2026-12-26 | Local model only sees tools that fit the message; confirmations written in code | It made empty promises and got times wrong |
| 2026-12-26 | "Where did I park?" is answered from memory in code; unknown = "you haven't told me" | The 1.5b invented an answer ("in the garage") |
| 2026-12-26 | Web text is summarised in a call with no tools | A web page must not be able to make Bell open or close things |
| 2026-12-26 | Laptop control ported in idea from Ultron / OpenUltron, written fresh in Rust; parsed on the CPU | Arpit wants to talk to Bell without the robot; the small local model is unreliable for actions |
| 2026-12-26 | App server refuses requests from other websites (Origin + Host check) | Bell can now open apps and shut down; any open web page could have called localhost |
| 2026-12-26 | Close = WM_CLOSE, never kill; power commands need "yes" | No lost work from a misheard sentence |
| 2026-12-12 | Time said in words + hour-aware line in greeting / back / late night; "what time is it" is a CPU command | Arpit: "it's quarter to 4, most are asleep, you're awake" |
| 2026-12-12 | Single writers `Live::set_focus` / `set_locked`; held reminders during Locked In; removed robot `/api/art` + `/api/config` | Sync-bug pass + code reduction |
| 2026-12-12 | Robot portraits default to "big" (fit canvas height); Mute all + volume in the sidebar; exe icon via build.rs; adaptive notch frame rate | Arpit: faces too small, couldn't find mute, default exe icon, optimise |
| 2026-12-12 | Offline robot probing on a background thread; robot clears companion-only state after 20 s silence; WiFi no-sleep + rejoin when Bell silent 2 min | Robot stuck on "LOCKED" and Bell lagged 44 s per loop while robot was offline |
| 2026-12-11 | Locked In = motivation only: Claude alerts silent (badge stays), reminders + habit nudges held until unlock | Arpit wanted one mode where only motivation gets through |
| 2026-12-11 | Claude alerts mutable per terminal (project folder) | One terminal's alerts were annoying |
| 2026-12-11 | Bell puts the robot on its face at every launch | Pinned screens survive reboots; robot looked blank |
| 2026-12-11 | Prime redrawn from Arpit's helmet sheet, with angry / sus / pumped / hearing looks | Arpit's new design |
| 2026-12-07 | Cat/Dog use real recorded meows/barks (Wikimedia, free licenses) instead of synthesized ones | Arpit wanted actual cat and dog voices; synth sounded fake |
| 2026-12-07 | App cut from 11 pages to 8 (Dialogues → Talk, Reminders + Habits → Routine, Stats → Focus, Settings → Personality) | Arpit: simplify the app |
| 2026-12-07 | Robot screens picked by hand stay until changed (and across reboots); timers show a chip instead of taking over | Arpit: picked screens kept switching back to the face |
| 2026-12-07 | Locked In mode shouts but never blocks | Arpit wanted motivation only, without his apps getting minimised |
| 2026-12-07 | Focus log recorded from `live.focus_until` in one place | Catches every way focus starts (app, voice, AI, pomodoro) without touching each |
| 2026-12-06 | Vanilla eyes get pet touches (cat pupils + whiskers, dog tongue) instead of staying plain | Arpit wanted the pet to show in vanilla mode too |
| 2026-12-06 | Notch docks to any edge or floats; bottom/right are mirrors of the top/side layouts | One drawing path per layout, face and text stay upright |
| 2026-12-06 | Quit uses TerminateProcess (`win::hard_exit`) | `process::exit` hung in DLL teardown and left a frozen notch |
| 2026-12-06 | Cat and Dog are themed eyes only, no portrait | Arpit: "just face is fine"; keeps the eyes' animations |
| 2026-12-06 | Meow / bark are synthesized, not sound files | No licensing, no assets, same as the other chimes |
| 2026-12-06 | Robot colour animations (rainbow, starry, glitch) every 8-15 min, not in the 9-22 s idle pool | Eye colour seemed to change constantly |
| 2026-12-06 | Uninstalled Nahimic and blocked its device IDs | Its APO crashed audiodg (Spotify static); Arpit asked to delete it |
| 2026-12-05 | All Bell sound through one cpal output stream (`audio_out.rs`), not PlaySoundW | audiodg crashes in NahimicAPO4.dll left Spotify on static; fewer stream set-ups, own resampling, auto-reopen |
| 2026-12-05 | Persona check-in every 30-40 min, always spoken | Arpit wanted Bell to push him to work in every state, not only greet |
| 2026-12-04 | Voice helpers BELOW_NORMAL priority, 4 threads | They starved the Windows audio engine (static over Spotify) |
| 2026-12-04 | Modi: no forced "Mitron"; opener kept at most every 4th line (`prime::vary_opener`) | Forced prefix + history copying = "mitron mitron" loop |
| 2026-12-05 | Robot big payloads (media frames, album art) over raw TCP port 81, not HTTP; JPEG pushed as full-width strips | WebServer crashed on big bodies (boot loop); clone panel garbles small windows |
| 2026-12-05 | Robot themed faces drawn after the eyes into black-only pixels; character faces follow the eyes' animations | Laugh / love cut black holes in Prime's helmet; character faces ignored anims |
| 2026-12-05 | Dialogues: 10 signature lines per character, on demand (voice "dialogue 3", notch menu, app page) | Arpit wants Bell to speak its lines whenever he likes |
| 2026-12-05 | Modi glasses orange; themed Modi redesign ported to the robot | Arpit's choice; notch and robot stay in step |
| 2026-12-05 | Themed Modi redrawn with smooth spline shapes, parallax head, moving chin (notch only) | Arpit: face felt stiff (hard polygons moving rigidly with the eyes) |
| 2026-12-04 | One robot POST path `device::post_async` (never under the shared lock) | Offline robot froze the app for 3 s per command |
| 2026-12-04 | Robot media: one 11 KB buffer, 6 s frame timeout | Leak on bad first frame; frozen screen if Bell died |
| 2026-12-02 | Obsidian vault in `vault/`, `Voice/` usable as its own vault | Fast orientation for future dev sessions and new voices |
| 2026-12-04 | Character faces as vector art (notch + robot), not bitmaps | Animatable (blink, talk), tiny, same design on both; ESP32 has no RAM for sprites sheets |
| 2026-12-04 | Robot media = ffmpeg JPEG frames streamed, TJpg_Decoder direct to panel | No PSRAM / frame buffer; any format via ffmpeg; ~8 fps target |
| 2026-12-03 | Notch draws Hindi with rustybuzz + Nirmala UI; robot gets transliterated text | Hindi showed as squares |
| 2026-12-03 | Prime calls the user "friend" | Arpit |
| 2026-12-03 | Claude-waiting + reminder lines per persona, spoken in the RVC voice | Modi: "दोस्त, Claude को देखिए!" |
| 2026-12-03 | Robot screen commands without LLM ("show the clock") | Daily use |
| 2026-12-03 | Pasted lists: due dates from text (heading, weekday), never invented "today" | 3b/1.5b put everything on today |
| 2026-12-03 | Modi: Madhur kept, slowed −12%, index 0.85 / rms 0.4; Hindi Kokoro fallback | A/B "all same"; grid: smoother |
| 2026-12-03 | Autostart at login installed | Bell (and its voice server) was off → bad fallback voice |
| 2026-12-02 | LLM → qwen2.5:1.5b, output capped (num_predict 200) | Scope is tasks/reminders/habits; VRAM peak now 4.0 GB. Uncapped 1.5b looped > 2 min |
| 2026-12-02 | Habits via voice (add / I did X / list) in `commands.rs` | Arpit's core use case |
| 2026-12-02 | Modi voice: edge hi-IN-Madhur → RVC +1, clean FX. Persona Hindi fixed lines, English free chat, no politics | Only Devanagari-capable base; 1.5b can't write Hindi |
| 2026-12-02 | Speech filter keeps Devanagari, splits on । | Virama/nukta were stripped, garbling Hindi |
| 2026-12-02 | Reply text shows ≤ 4 s even if voice is slower | Replies took 12–24 s waiting on voice |
| 2026-12-02 | Tasks/reminders/list/done parsed on CPU (`commands.rs`), pasted lists → bulk organizer; LLM 3b first; fp32 off; prerender yields to live use + low VRAM | Laptop froze: 7b+whisper+RVC overflowed 6 GB GPU; 7b fumbled add_reminder |
| 2026-12-02 | All Might calls user "young man", never the name | Name came out as "Aryan" |
| 2026-12-02 | All Might uses show catchphrases | Arpit: personal fan project |
| 2026-12-02 | RVC fp32 global + `f0_clean` + index 0.5 for All Might | Crack grid: less buzz/flicker. Leftover cracks = small model → retrain |
| 2026-12-02 | All Might voice: Kokoro am_fenrir → RVC +2 → body −1 → new `hero` FX (no metal) | Audition: fenrir widest range + fewest flips. Online tip (edge Guy, pitch 0/−2) measured worst |
| 2026-12-02 | All Might persona = separate instant-command `Pack` in `prime.rs` + hype pack + chat style | Same commands, character lines; pre-render follows persona |
| 2026-12-02 | All Might model is a third-party character voice Arpit supplied; local and personal only, never committed | Exception to the "own voice" rule, chosen by Arpit |
| 2026-12-02 | Worry/fear goes to the AI, not an instant quote | Context matters ("scared about my exam") |
| 2026-12-02 | Pre-render fixed Prime lines + disk cache in voice server | Uncached render ~5 s with GPU nearly full; cached 0.24 s |
| 2026-12-02 | Text appears when the voice starts (`speak_with` callback) | Text used to arrive 2–5 s before the audio |
| 2026-12-02 | Instant Prime commands bypass the LLM | Reliable, zero-latency motivation / roll out / speech |
| 2026-12-02 | Prime lines are original writing, not movie quotes | Copyright; same feel, own words |
| 2026-12-02 | Push-to-talk on Alt+Space (fallback Ctrl+Alt+Space); removed Ctrl+Space | Wispr Flow owns Ctrl+Space; Win+Space = language switch |
| 2026-12-02 | Removed "silence"/"enough" from stop words; auto-unmute when addressed | Whisper hallucinated "Silence." → Bell muted itself |
| 2026-12-02 | Follow-up replies without wake word (8 s) + echo guard | Real conversation |
| 2026-12-02 | Voice = Kokoro am_onyx → RVC +4 → body −4 → prime FX | Measured: fewest artifacts; depth from formants, not forcing RVC low |
| 2026-12-02 | RVC server only runs when an `rvc:` voice is selected | Saves ~0.7 GB of GPU memory |
| 2026-12-02 | Voice profiles (`voices/<name>/voice.json`) + `tune.py` | Arpit will train more voices |
| 2026-12-02 | Use Arpit's own trained model, not a cloned actor voice | Consent; the voice is his |
| 2026-12-01 | qwen2.5:7b preferred over 3b | Better tool use / bulk import |
| 2026-11-28 | Native WebView2 app window (wry/tao), no Electron | Light, Rust-only |
| 2026-11-27 | Monochrome Taby-style notch + robot face | Unified look |
| 2026-11-26 | Robot on laptop hotspot, OTA flashing | Hostel WiFi isolates clients; USB flashing flaky |


