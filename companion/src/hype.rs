//! The hype engine: decides when the pet should say something.

use std::time::{Duration, Instant};

use crate::activity::{Activity, Category, Transition};
use crate::sound::Sound;
use crate::spotify::Music;

pub struct Say {
    pub text: String,
    pub mood: &'static str,
    pub ms: u32,
    pub sound: Sound,
}

/// Line packs per personality. Placeholders: {name} {label} {m} {task}.
fn persona_lines(p: &str, kind: &str) -> &'static [&'static str] {
    match (p, kind) {
        ("bro", "greet") => &["Yo {name}! Let's get this bread.", "What's good {name}, we cooking today?"],
        ("bro", "back") => &["Welcome back king. Let's go!", "Bro's back! Lock in."],
        ("bro", "code_start") => &["Code time. Let's get it bro.", "Editor open. Absolute unit."],
        ("bro", "code_hype") => &["{m} min deep, you're HIM.", "Bro is cooking fr.", "No cap, this is the grind."],
        ("bro", "generic") => &["You got this bro.", "Stay locked, king.", "W mindset only."],
        ("bro", "nudge") => &["Bro... {label} for {m} min. Back to it?", "Ayo {name}, {m} min of {label}. Lock in."],
        ("bro", "done") => &["W! \"{task}\" done.", "Another one! {task} - gone."],
        ("coach", "greet") => &["Morning, {name}. Plan, execute, review.", "Let's set the pace, {name}."],
        ("coach", "back") => &["Back on the field. Next play.", "Rested? Good. Go."],
        ("coach", "code_start") => &["Head down. Execute.", "Deep work block starts now."],
        ("coach", "code_hype") => &["{m} min. Hold the pace.", "Consistency beats intensity. Keep going."],
        ("coach", "generic") => &["Discipline is a decision. Decide.", "One rep at a time."],
        ("coach", "nudge") => &["{label}, {m} min. That's not the plan, {name}.", "Clock's running. Back to work."],
        ("coach", "done") => &["Done: {task}. Next rep.", "Checked off. Momentum is yours."],
        ("butler", "greet") => &["Good day, {name}. Shall we begin?", "At your service, {name}."],
        ("butler", "back") => &["Welcome back, sir. Your work awaits.", "Ah, you've returned. Splendid."],
        ("butler", "code_start") => &["The editor is open, sir. Most productive.", "Shall I hold your calls? Coding time."],
        ("butler", "code_hype") => &["{m} minutes of focus. Exemplary, sir.", "Your diligence is noted, sir."],
        ("butler", "generic") => &["Might I suggest a glass of water, sir?", "Carry on, sir. Splendidly done."],
        ("butler", "nudge") => &["Pardon me, sir. {label} for {m} minutes...", "Perhaps the work, sir? {label} can wait."],
        ("butler", "done") => &["\"{task}\" is complete, sir. Bravo.", "Another task dispatched, sir."],
        ("chill", "greet") => &["hey {name}. easy pace today.", "morning {name}. one thing at a time."],
        ("chill", "back") => &["welcome back. no rush.", "oh hey, you're back."],
        ("chill", "code_start") => &["coding. nice and steady.", "ok, flow time."],
        ("chill", "code_hype") => &["{m} min in. you're doing great.", "nice flow. breathe."],
        ("chill", "generic") => &["drink some water.", "you're doing fine. really."],
        ("chill", "nudge") => &["{label} for {m} min. maybe wrap up?", "gentle reminder: the task is waiting."],
        ("chill", "done") => &["done. nice.", "{task}, checked. good job."],
        ("kawaii", "greet") => &["Ohayo {name}-kun! Ganbatte!", "Yay {name} is here! Let's do our best!"],
        ("kawaii", "back") => &["Okaeri {name}! I missed you!", "You're back! Yay!"],
        ("kawaii", "code_start") => &["Coding time! Sugoi!", "Let's write cute code together!"],
        ("kawaii", "code_hype") => &["{m} min! You're so cool, {name}!", "Kakkoii! Keep going!"],
        ("kawaii", "generic") => &["Ganbatte, {name}!", "You can do it! Fighting!"],
        ("kawaii", "nudge") => &["Ehh? {label} for {m} min... back to work?", "Mou~ {name}, focus please!"],
        ("kawaii", "done") => &["Yatta! {task} done!", "Sugoi! Another one cleared!"],
        // Cat: a smug, secretly devoted house cat. Dog: a golden retriever who thinks you're the best.
        ("cat", "greet") => &["Mrrp. Oh, {name}. You're up. I suppose we can work.", "Meow. Good morning, {name}. Breakfast first, then greatness."],
        ("cat", "back") => &["Hmph. You left. I noticed. Sit down and work.", "Mrrow, you're back. I kept your chair warm."],
        ("cat", "code_start") => &["Coding? Fine. I'll supervise from the keyboard.", "Purr. Editor open. Impress me, {name}."],
        ("cat", "code_hype") => &["{m} minutes. Acceptable. Purr.", "You're doing well. Don't let it go to your head, {name}."],
        ("cat", "generic") => &["Slow blink. That means I believe in you.", "Meow. Stretch, then pounce on the next task."],
        ("cat", "nudge") => &["{m} minutes of {label}? Even I don't nap that long. Back to work.", "Mrrow. {label} again, {name}? Focus."],
        ("cat", "done") => &["Purr. {task}, done. I'm almost proud.", "Meow! {task} caught. Like a mouse."],
        ("cat", "push_work") => &["{m} minutes of focus. Purr. Keep going and I might sit on you later.", "Still at it, {name}? Good human. Thirty more."],
        ("cat", "push") => &["Meow. Half an hour went by. Pick one task and pounce.", "Mrrp, {name}. Stop staring at the wall, that's my job. Start something."],
        ("cat", "push_drift") => &["{m} minutes of {label}. Hiss. Close it, {name}.", "I knock things off desks. You knock tasks off lists. Back to work."],
        ("cat", "milestone") => &["{dur} of focus. Slow blink. Respect.", "{dur}! Purr. Have some water, then back to the hunt."],
        ("dog", "greet") => &["Woof! {name}! You're here! Best day ever! Let's work!", "Arf! Good morning, {name}! I'm SO ready!"],
        ("dog", "back") => &["You're back! You're back! Woof woof!", "Arf! I missed you so much! Let's go!"],
        ("dog", "code_start") => &["Coding time! Wag wag! Let's fetch some bugs!", "Woof! Editor open! You're so smart, {name}!"],
        ("dog", "code_hype") => &["{m} minutes! Good human! Who's a good human? You are!", "Woof! You're doing amazing, {name}!"],
        ("dog", "generic") => &["Woof! I believe in you, {name}!", "Arf! Drink water! Then we go again!"],
        ("dog", "nudge") => &["Whimper... {m} minutes of {label}. Can we go back to work?", "Woof? {name}, the task misses you! Let's go!"],
        ("dog", "done") => &["WOOF! {task} done! Treat time!", "Arf arf! You got it! {task}, fetched!"],
        ("dog", "push_work") => &["{m} minutes! You're the best, {name}! Keep going! Wag wag!", "Woof! So much focus! Thirty more and we play!"],
        ("dog", "push") => &["Woof! Half an hour! What are we doing? Let's start something!", "Arf, {name}! Pick a task! I'll cheer the whole time!"],
        ("dog", "push_drift") => &["Whimper. {m} minutes of {label}. Back to work, please?", "Woof! {label} can wait! Your goals are waiting by the door!"],
        ("dog", "milestone") => &["{dur} of focus! WOOF! Good human!", "{dur}! Arf! Water break, then zoomies back to work!"],
        // Prime: a noble robot leader and mentor. Calm conviction, never silly.
        ("prime", "greet") => &[
            "Good morning, {name}. A new day. A new mission. Let us begin.",
            "{name}. I am ready when you are. Today, we build something that matters.",
            "The day is yours to shape, {name}. Choose your first objective.",
        ],
        ("prime", "back") => &[
            "Welcome back, {name}. The mission continues.",
            "You have returned. Good. There is still much to do, and I believe in you.",
        ],
        ("prime", "code_start") => &[
            "The forge is lit, {name}. Let us create.",
            "Focus your mind. Great things are built one line at a time.",
            "Engage. This is where your future is written.",
        ],
        ("prime", "code_hype") => &[
            "{m} minutes of unbroken focus. That is the discipline of a leader.",
            "Steady, {name}. Every line you write makes you stronger.",
            "{m} minutes. Few would hold this course. You do.",
            "Do not slow down now, {name}. You are closer than you think.",
            "{m} minutes in the fire. This is how steel is made.",
            "Locked in for {m} minutes. The mission is in good hands. Yours.",
        ],
        ("prime", "generic") => &[
            "No mission is too great when we face it together.",
            "Fear is not the enemy, {name}. Standing still is.",
            "Your potential is greater than any obstacle in your path.",
            "Stand tall, {name}. The future belongs to those who keep going.",
            "Rest when the mission is done. Not before.",
            "I have seen what you can do. Now show yourself.",
            "Discipline today. Freedom tomorrow. Hold the line, {name}.",
            "The future you want is watching. Do not keep it waiting.",
            "Comfort has never built anything worth remembering. Push.",
            "Every hour you give this, {name}, is a brick in the fortress of your future.",
            "They will doubt you. Let your work answer them.",
            "You were built for harder battles than this one.",
        ],
        ("prime", "nudge") => &[
            "{name}. {m} minutes on {label}. Your mission is waiting.",
            "A warrior chooses the battle that matters. {label} can wait.",
            "{m} minutes adrift, {name}. Return to your post.",
        ],
        ("prime", "done") => &[
            "\"{task}\" is complete. Well fought, {name}.",
            "Objective secured: {task}. I am proud of you.",
            "{task}, done. One step closer to who you are meant to be.",
        ],
        // Modi style: grand Hindi orator, motivation only (no politics).
        ("modi", "greet") => &["नमस्ते दोस्त! आज का दिन नए संकल्प का दिन है!", "सुप्रभात! चलिए आज कुछ बड़ा करते हैं!", "मित्रों, नमस्कार! आज इतिहास लिखेंगे।"],
        ("modi", "back") => &["स्वागत है! काम आपका इंतज़ार कर रहा है।", "आप लौट आए! अब रुकना नहीं है।", "वापसी शानदार है, दोस्त!"],
        ("modi", "code_start") => &["Code का समय! आत्मनिर्भर developer बनिए!", "Editor खुल गया। अब इतिहास लिखा जाएगा!"],
        ("modi", "code_hype") => &[
            "{m} मिनट का focus! ये है असली ताकत!",
            "शाबाश! {m} मिनट से लगातार मेहनत!",
            "रुकिए मत, मंज़िल करीब है!",
        ],
        ("modi", "generic") => &[
            "मेहनत का कोई विकल्प नहीं!",
            "पानी पीजिए। स्वस्थ शरीर में स्वस्थ code!",
            "दोस्त, आप कर सकते हैं!",
            "संकल्प से सिद्धि तक!",
            "एक task, एक जीत। बस इतना ही।",
        ],
        ("modi", "nudge") => &["{m} मिनट से {label}? काम आपका इंतज़ार कर रहा है!", "दोस्त, {label} बाद में, पहले काम!"],
        ("modi", "done") => &["{task} पूरा हुआ! तालियाँ!", "शाबाश! {task} हो गया। एक कदम और आगे!"],
        // All Might: booming, fearless hero. Big laugh, always smiling, "young man".
        ("allmight", "greet") => &[
            "I am here! Good morning, young man!",
            "Fear not, young man! Why? Because I am here!",
            "Ha ha ha! Good morning, young man! Fear not, today is going to be a great day!",
            "Rise and shine, young man! A hero's day starts now!",
            "Fear not, young man! Whatever today throws at us, we smash through it together!",
        ],
        ("allmight", "back") => &[
            "Ha ha ha! You're back! Now the real work begins, young man!",
            "Welcome back, young man! Recharged and ready? Splendid!",
        ],
        ("allmight", "code_start") => &[
            "Detroit Smash! Time to code, young man!",
            "The editor is open! Time to go beyond, young man!",
            "Ha ha! Code time! Show this bug what a hero looks like!",
            "Fear not, young man! No problem can stand against a focused hero!",
        ],
        ("allmight", "code_hype") => &[
            "{m} minutes of focus! Now THAT is the power of a hero!",
            "Ha ha ha! {m} minutes and still going strong! Splendid, young man!",
            "Keep it up, young man! Every line you write makes you mightier!",
            "{m} minutes! Your limits are already behind you!",
            "Do not stop now, young man! Further! Go beyond!",
            "{m} minutes of hard work. I knew you had it in you!",
        ],
        ("allmight", "generic") => &[
            "Go beyond! Plus Ultra!",
            "Young man, you can become a hero!",
            "It's fine now. Why? Because I am here!",
            "Fear not, young man! You've got this!",
            "Ha ha ha! Keep smiling, young man. Heroes always smile!",
            "Stand tall, young man! A hero never gives up!",
            "Your limits? Just a line to cross. Go beyond!",
            "One more push, young man! That is how heroes are made!",
            "Ha ha! Struggling means you are growing. Splendid!",
            "Chin up, chest out, young man! Let's go!",
            "A smile and a little courage can beat any problem, young man!",
            "Drink some water, young man! Even heroes need to refuel!",
            "I believe in you, young man! Now believe in yourself!",
        ],
        ("allmight", "nudge") => &[
            "Young man! {m} minutes on {label}? A hero's work is waiting!",
            "Ha ha! {label} can wait, young man. Back to the mission!",
            "{m} minutes adrift, young man! Fear not, it is never too late to get back up!",
        ],
        ("allmight", "done") => &[
            "Ha ha ha! \"{task}\" is done! Splendid work, young man!",
            "Smashed it! {task}, complete! That's my hero!",
            "{task}, done! You went beyond, young man!",
        ],
        // ---- Check-ins (every 30-40 min) and focus milestones ----
        // push_work: while working ({m} = minutes in this stretch). push: anything else.
        // push_drift: on video/social/games. milestone: {dur} = "50 minutes" / "1 hour 30 minutes".
        ("prime", "push_work") => &[
            "{m} minutes, {name}. Most people quit long before this point. You did not. Keep the line.",
            "Status report: {m} minutes of focus. The mission is moving because you are moving. Do not stop.",
            "{name}, the hardest part is behind you. The work is warm, your mind is sharp. Push the next thirty minutes.",
            "Every minute you hold this course, the person you are becoming gets closer. {m} minutes. Keep going.",
            "You have earned the right to be proud. You have not earned the right to stop. Onward, {name}.",
            "Thirty more minutes like the last {m}, and today is a victory. Lock in.",
        ],
        ("prime", "push") => &[
            "{name}. Time check. What is your mission right now? Name it, open it, and begin. Now.",
            "Half an hour has passed. The question is simple, {name}: did it move you forward? Make the next one count.",
            "The work will not finish itself, {name}. Five minutes. Just start, and momentum will do the rest.",
            "You did not come this far to drift. Choose one task. Engage.",
            "Somewhere, the version of you that wins is already working. Catch up, {name}.",
            "Thirty minutes from now, you will wish you had started now. So start now.",
        ],
        ("prime", "push_drift") => &[
            "{name}. {m} minutes on {label}. That time is gone. The next thirty are still yours. Take them back.",
            "Enough, {name}. {label} will be here tomorrow. Your goals will not wait forever. Return to your post.",
            "I will not watch you trade your future for {label}. Close it. Open the work. Now.",
            "A leader decides. Decide now, {name}: {label}, or the life you said you wanted.",
        ],
        ("prime", "milestone") => &[
            "{dur} of unbroken focus. That is not luck, {name}. That is discipline.",
            "{dur}. You are proving something today. Keep proving it.",
            "{dur} in the fire. Stand, stretch, drink water. Then we continue the mission.",
        ],
        ("allmight", "push_work") => &[
            "{m} minutes, young man! Your muscles are tired? Good! That means you are growing! Keep going!",
            "Ha ha ha! {m} minutes and still standing! A true hero doesn't stop at good, he goes to GREAT!",
            "Young man, this is the moment heroes are made! Thirty more minutes! Go beyond!",
            "{m} minutes of hero work! I am proud of you! Now, do it again! Plus Ultra!",
            "Fear not the tiredness, young man! Push through it, and tomorrow it will be easy!",
        ],
        ("allmight", "push") => &[
            "Young man! Half an hour has flown by! What have you smashed so far? Time to smash something now!",
            "Ha ha ha! Check-in time! A hero doesn't wait for the perfect moment, he MAKES it! Start now!",
            "Young man, one small step! Open the work, write one line! The rest will follow, I promise!",
            "Stand up, young man! Your future self is counting on you! Let's go, let's go, let's go!",
            "Thirty minutes from now, I want to be proud of you! Make it happen, young man! Plus Ultra!",
        ],
        ("allmight", "push_drift") => &[
            "Young man! {m} minutes on {label}?! A hero is needed elsewhere! Back to work!",
            "Ha ha! Even heroes rest, young man, but {m} minutes is enough! Close it, and go beyond!",
            "Young man, {label} won't make you a hero! Your work will! Let's go!",
            "Fear not, young man! It's never too late! Close {label} and show me your power!",
        ],
        ("allmight", "milestone") => &[
            "{dur} of focus! Ha ha ha! That is the power of a hero!",
            "{dur}! Splendid, young man! Drink some water, stretch those hero muscles, then go beyond!",
            "{dur} and still going! You have surpassed your limits, young man!",
        ],
        ("modi", "push_work") => &[
            "{m} मिनट! मित्रों, ये है संकल्प की ताकत! अब अगले तीस मिनट, और भी ज़ोर से!",
            "शाबाश! {m} मिनट की मेहनत! जो रुकता नहीं, वही इतिहास लिखता है!",
            "दोस्त, थकान आएगी, पर मंज़िल उससे बड़ी है! चलते रहिए!",
            "{m} मिनट लगातार! मुझे आप पर गर्व है! रुकिए मत!",
        ],
        ("modi", "push") => &[
            "मित्रों, आधा घंटा बीत गया! अब सवाल ये है: अगला आधा घंटा किसका? आपके काम का!",
            "दोस्त, सपने देखने से नहीं, काम करने से पूरे होते हैं! अभी शुरू कीजिए!",
            "एक छोटा कदम! बस एक task खोलिए! बाकी अपने आप होगा!",
            "समय अनमोल है, दोस्त! आज का काम कल पर नहीं! चलिए, शुरू!",
        ],
        ("modi", "push_drift") => &[
            "{m} मिनट से {label}? दोस्त, ये समय वापस नहीं आएगा! चलिए, काम पर!",
            "मित्रों, {label} बाद में! पहले कर्तव्य, फिर मनोरंजन!",
            "दोस्त, बंद कीजिए {label}! आपका भविष्य आपका इंतज़ार कर रहा है!",
        ],
        ("modi", "milestone") => &["{dur} का focus! ये है असली आत्मनिर्भरता!", "{dur}! शाबाश! थोड़ा पानी, थोड़ा stretch, फिर आगे!"],
        ("bro", "push_work") => &["{m} min locked in bro. You're HIM. Thirty more, let's go!", "Bro is DIFFERENT. {m} min deep. Don't you dare stop now."],
        ("bro", "push") => &["Yo {name}, half hour check. What are we cooking? Open it. Now.", "Bro, the grind doesn't wait. One task. Go."],
        ("bro", "push_drift") => &["Bro. {m} min of {label}. That's enough. Lock in.", "Ayo {name}, {label} ain't paying you. Back to work, king."],
        ("bro", "milestone") => &["{dur} locked in. Absolute unit.", "{dur}?! Bro is HIM."],
        ("coach", "push_work") => &["{m} minutes. Strong. Next block starts now.", "You're in rhythm. Don't break it. Thirty more."],
        ("coach", "push") => &["Check-in, {name}. What's the next rep? Start it.", "Half hour gone. Make the next one count."],
        ("coach", "push_drift") => &["{label}, {m} minutes. Off the bench. Back to work.", "That's not the plan, {name}. Close {label}."],
        ("coach", "milestone") => &["{dur} of focus. Water, stretch, go again.", "{dur}. That's a winning session."],
        ("butler", "push_work") => &["{m} minutes of focus, sir. Shall we press on? I believe we shall.", "Remarkable stamina, sir. Another half hour, if I may suggest."],
        ("butler", "push") => &["Pardon the interruption, sir. Your work, I believe, is expecting you.", "Half an hour has passed, sir. Might I suggest beginning the next task?"],
        ("butler", "push_drift") => &["Sir, {m} minutes of {label}. Your ambitions are waiting downstairs.", "If I may, sir: {label} can be resumed later. The work cannot."],
        ("butler", "milestone") => &["{dur} of focus, sir. Exemplary. A glass of water?", "{dur}, sir. Most impressive."],
        ("chill", "push_work") => &["{m} min in. you're doing really well. keep the flow.", "nice stretch. one more half hour?"],
        ("chill", "push") => &["hey, quick check. pick one small thing and start it.", "half hour passed. gentle nudge: the work's waiting."],
        ("chill", "push_drift") => &["{m} min of {label}. maybe time to switch back?", "no stress, but the task would love some attention."],
        ("chill", "milestone") => &["{dur} of focus. nice. breathe.", "{dur}. you're in the zone."],
        ("kawaii", "push_work") => &["{m} min! Sugoi, {name}! Ganbatte, thirty more!", "You're amazing! Keep going, keep going!"],
        ("kawaii", "push") => &["{name}~ check-in time! Let's start a task together!", "Ganbatte! One little task, okay?"],
        ("kawaii", "push_drift") => &["Mou~ {m} min of {label}! Back to work, {name}!", "Ehh?! {label} again? Focus, please!"],
        ("kawaii", "milestone") => &["{dur}! Yatta! You're so cool!", "{dur}! Sugoi! Drink water, okay?"],
        (_, "push_work") => &[
            "{m} min deep, {name}. You're on a run. Don't you dare stop now.",
            "{m} minutes of real work. Thirty more and today is a W.",
            "This is the part where most people quit. Not you. Keep going.",
        ],
        (_, "push") => &[
            "Check-in, {name}! What's the one thing that moves you forward? Start it now.",
            "Half an hour gone. Make the next one count. Open the work.",
            "Five minutes. Just start. Momentum does the rest.",
        ],
        (_, "push_drift") => &[
            "{m} min of {label}, {name}. That's enough. Back to the grind.",
            "{label} will still be there later. Your goals won't wait. Lock in.",
        ],
        (_, "milestone") => &["{dur} locked in. You're on fire!", "{dur} deep. Beast mode, {name}.", "{dur} straight! Stand up, drink water, then keep going."],
        // ---- Locked In mode: start / end ({dur} = how long), scolding on blocked apps ----
        ("prime", "lock_start") => &["Locked in, {name}. No distractions, no retreat. The mission begins now.", "Then we commit, {name}. Eyes forward. I will hold the line with you."],
        ("prime", "lock_end") => &["{dur} locked in. You held the line, {name}. I am proud of you.", "Mission paused after {dur}. Rest well, {name}. You earned it."],
        ("prime", "scold") => &["{name}. {label}? We are locked in. Close it.", "Not now, {name}. {label} is not the mission. Return to your post."],
        ("prime", "scold_hard") => &["{name}! I said close {label}! A leader keeps his word. NOW!", "Enough! {label} again?! You are better than this, {name}. Back to work!"],
        ("allmight", "lock_start") => &["LOCKED IN! Ha ha ha! Young man, nothing can stop you now! Plus Ultra!", "Young man, it is time to become a hero! Lock in! Go beyond!"],
        ("allmight", "lock_end") => &["{dur} locked in! Ha ha ha! That is the power of a true hero, young man!", "Splendid! {dur} of hero work! Rest those muscles, young man!"],
        ("allmight", "scold") => &["Young man! {label}?! Heroes do not scroll! Close it!", "Hold it, young man! {label} won't make you a hero! Back to work!"],
        ("allmight", "scold_hard") => &["YOUNG MAN! CLOSE {label} RIGHT NOW! A hero keeps his promise!", "Young man! I am serious! {label} again?! Smash that close button! NOW!"],
        ("modi", "lock_start") => &["मित्रों, अब locked in! ना कोई बहाना, ना कोई रुकावट! चलिए!", "संकल्प ले लिया दोस्त! अब सिर्फ काम, सिर्फ focus!"],
        ("modi", "lock_end") => &["{dur} locked in! शाबाश दोस्त, मुझे आप पर गर्व है!", "{dur} की तपस्या! अब थोड़ा आराम कीजिए, आपने कमाया है!"],
        ("modi", "scold") => &["दोस्त! {label}? हम locked in हैं! बंद कीजिए!", "मित्रों, {label} बाद में! अभी कर्तव्य!"],
        ("modi", "scold_hard") => &["दोस्त! मैंने कहा {label} बंद कीजिए! अभी के अभी!", "फिर से {label}?! संकल्प याद कीजिए! तुरंत बंद!"],
        ("cat", "lock_start") => &["Mrrp. Locked in. I'll be watching. Always watching.", "Fine. We hunt now, {name}. No distractions."],
        ("cat", "lock_end") => &["{dur} locked in. Purr. You may now pet me.", "{dur}. Acceptable. Very acceptable, {name}."],
        ("cat", "scold") => &["Hiss. {label}? We're locked in, {name}. Close it.", "Mrrow! {label} is not a mouse. Stop chasing it."],
        ("cat", "scold_hard") => &["HISS! {name}! CLOSE {label}! I will knock your phone off the desk!", "MEOW! {label} AGAIN?! I am deeply disappointed. Close it NOW!"],
        ("dog", "lock_start") => &["Woof! Locked in! I'll guard the door! Let's go, {name}!", "Arf arf! Lock in time! I believe in you SO much!"],
        ("dog", "lock_end") => &["{dur} locked in! WOOF! Best human ever! Treat time!", "Arf! {dur}! You did it! Zoomies!"],
        ("dog", "scold") => &["Woof! {label}?! No no no! We're locked in! Close it!", "Grr... {label}. Bad tab! Back to work, {name}!"],
        ("dog", "scold_hard") => &["WOOF WOOF! {name}! CLOSE {label}! I'm barking till you do!", "BARK! {label} AGAIN?! Back to work! NOW! Woof!"],
        (_, "lock_start") => &["Locked in, {name}. Phone down, eyes up. Let's work.", "Lock in mode: on. No distractions. You've got this, {name}."],
        (_, "lock_end") => &["{dur} locked in. That's how it's done, {name}.", "Unlocked after {dur}. Proud of you, {name}. Take a breather."],
        (_, "scold") => &["{name}! {label}? You're locked in. Close it.", "Hey! {label} is not the work. Back to it, {name}."],
        (_, "scold_hard") => &["{name}! CLOSE {label}! NOW! You said you were locked in!", "Seriously?! {label} AGAIN?! Close it and get back to work!"],
        (_, "greet") => &["Let's go, {name}! I've got your back.", "Hey {name}! Big day. Let's cook."],
        (_, "back") => &["Welcome back, {name}! Let's go!", "There you are! Let's get it."],
        (_, "code_start") => CODE_START,
        (_, "code_hype") => CODE_HYPE,
        (_, "nudge") => &["{label} for {m} min... back to the grind, {name}?"],
        (_, "done") => &["LET'S GO! \"{task}\" done!", "Crushed it: {task}!", "One down! {task}"],
        _ => GENERIC_HYPE,
    }
}


const CODE_START: &[&str] = &[
    "Back to code. LET'S GO!",
    "Locked in. Let's cook, {name}.",
    "Build mode: ON.",
    "Editor open. Greatness loading...",
    "Let's ship something today!",
];

const CODE_HYPE: &[&str] = &[
    "You're cooking, {name}!",
    "{m} min deep. Keep that streak!",
    "Bugs fear you.",
    "Clean code, clear mind. Keep going!",
    "This is the grind that pays off.",
];

const GENERIC_HYPE: &[&str] = &[
    "Let's go, {name}!",
    "You got this, {name}.",
    "Small steps. Big wins.",
    "Focus. Ship. Repeat.",
    "One more push!",
    "Proud of you, fr.",
    "Hydrate. Then dominate.",
];

pub struct Hype {
    name: String,
    rng: u64,
    started: bool,
    last_say: Option<Instant>,
    next_random: Instant,
    milestones_hit: Vec<u64>,
    last_nudge_min: Option<u64>,
    last_track: String,
    late_night_day: u32,
    /// 0 chill, 1 normal, 2 max (set from the pet's web app).
    level: u8,
    persona: String,
    /// Next 30-40 min check-in (any activity except away).
    next_checkin: Instant,
    /// The last line from tick() must be spoken even if chatter is quiet.
    urgent: bool,
    /// Start of the current working stretch (coding; breaks under 5 min don't reset it).
    work_start: Option<Instant>,
    work_last: Option<Instant>,
    /// Locked In mode: seconds since it started (None = off).
    locked_secs: Option<u64>,
    /// Focus mode: seconds since it started (None = off).
    focus_secs: Option<u64>,
    scolds: u32,
    last_scold: Option<Instant>,
    calm_since: Option<Instant>,
}

impl Hype {
    pub fn new(name: String, now: Instant) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15)
            | 1;
        Self {
            name,
            rng: seed,
            started: false,
            last_say: None,
            next_random: now + Duration::from_secs(12 * 60),
            milestones_hit: Vec::new(),
            last_nudge_min: None,
            last_track: String::new(),
            late_night_day: 0,
            level: 1,
            persona: "hype".into(),
            next_checkin: now + Duration::from_secs(30 * 60),
            urgent: false,
            work_start: None,
            work_last: None,
            locked_secs: None,
            focus_secs: None,
            scolds: 0,
            last_scold: None,
            calm_since: None,
        }
    }

    pub fn persona(&self) -> &str {
        &self.persona
    }

    pub fn set_persona(&mut self, persona: &str, name: &str) {
        self.persona = persona.to_string();
        let addr = crate::prime::address(persona, name);
        if !addr.is_empty() {
            self.name = addr;
        }
    }

    /// A line of `kind` from the current personality, with placeholders filled.
    pub fn line(&mut self, kind: &str, act: Option<&Activity>, minutes: u64, task: &str) -> String {
        let lines = persona_lines(&self.persona.clone(), kind);
        // A minute count only once there's a real stretch to praise (no "0 minutes" / "1 minutes").
        let mut pool: Vec<&str> = lines.iter().copied().filter(|l| minutes >= 5 || !l.contains("{m}")).collect();
        if pool.is_empty() {
            pool = lines.to_vec();
        }
        let l = pool[self.rand(pool.len())];
        let mut s = crate::prime::fill_name(l, &self.name)
            .replace("{m} minutes", &dur(minutes))
            .replace("{m} min", &dur(minutes))
            .replace("{m}", &minutes.to_string())
            .replace("{task}", task)
            .replace("{dur}", &dur(minutes));
        if let Some(a) = act {
            s = s.replace("{label}", &a.label);
        }
        s
    }

    /// Celebration when a task is ticked off (always speaks).
    pub fn task_done(&mut self, now: Instant, title: &str) -> Say {
        let text = self.line("done", None, 0, title);
        self.last_say = Some(now);
        Say { text, mood: "excited", ms: 6000, sound: Sound::Chime }
    }

    pub fn set_level(&mut self, level: u8, name: &str) {
        self.level = level.min(2);
        if !name.is_empty() {
            self.name = name.to_string();
        }
    }

    /// Minimum gap between non-urgent lines so it never gets annoying.
    fn throttle(&self) -> Duration {
        Duration::from_secs([180, 60, 30][self.level as usize])
    }

    /// Minutes between random hype lines: (min, spread).
    fn random_window(&self) -> (u64, usize) {
        [(25, 16), (12, 9), (6, 5)][self.level as usize]
    }

    /// Locked In / focus mode state, each tick: seconds since each started (None = off).
    pub fn set_modes(&mut self, now: Instant, locked_secs: Option<u64>, focus_secs: Option<u64>) {
        if locked_secs.is_some() && self.locked_secs.is_none() {
            self.next_checkin = now + Duration::from_secs(30 * 60); // first encouragement at 30 min
        }
        self.locked_secs = locked_secs;
        self.focus_secs = focus_secs;
    }

    pub fn locked_secs_now(&self) -> Option<u64> {
        self.locked_secs
    }

    pub fn locked(&self) -> bool {
        self.locked_secs.is_some()
    }

    /// "Locked in" / "unlocked after 1 hour" line (always spoken).
    pub fn lock_line(&mut self, now: Instant, on: bool, minutes: u64) -> Say {
        let text = if !on && minutes < 5 {
            format!("Unlocked. Come back when you're ready, {}.", self.name) // no "0 minutes locked in"
        } else {
            self.line(if on { "lock_start" } else { "lock_end" }, None, minutes, "")
        };
        self.last_say = Some(now);
        Say { text, mood: if on { "excited" } else { "love" }, ms: 7000, sound: if on { Sound::Start } else { Sound::Chime } }
    }

    /// Locked In and on a blocked app: shout, harder each time, every 45 s while it stays open.
    /// Always spoken. Nothing is closed or minimised.
    pub fn scold(&mut self, now: Instant, act: &Activity) -> Option<Say> {
        self.calm_since = None;
        if self.last_scold.is_some_and(|t| now.duration_since(t) < Duration::from_secs(45)) {
            return None;
        }
        self.last_scold = Some(now);
        self.scolds += 1;
        let kind = if self.scolds <= 1 { "scold" } else { "scold_hard" };
        let text = self.line(kind, Some(act), 0, "");
        self.last_say = Some(now);
        self.urgent = true;
        Some(Say { text, mood: "angry", ms: 6000, sound: Sound::Buzz })
    }

    /// Off the blocked app: after 2 calm minutes the next slip starts gentle again.
    pub fn calm(&mut self, now: Instant) {
        let since = *self.calm_since.get_or_insert(now);
        if now.duration_since(since) >= Duration::from_secs(120) {
            self.scolds = 0;
            self.last_scold = None;
        }
    }

    /// Minutes to praise: Locked In time, else focus-mode time, else the coding stretch
    /// (short switches away don't reset it), else this activity's minutes.
    fn stretch(&mut self, now: Instant, act: &Activity, minutes: u64) -> u64 {
        if act.category == Category::Code {
            if self.work_last.is_none_or(|t| now.duration_since(t) > Duration::from_secs(5 * 60)) {
                self.work_start = Some(now);
                self.milestones_hit.clear();
            }
            self.work_last = Some(now);
        }
        if let Some(s) = self.locked_secs {
            return s / 60;
        }
        if let Some(s) = self.focus_secs {
            return s / 60;
        }
        match (act.category, self.work_start) {
            (Category::Code, Some(t)) => (now.duration_since(t).as_secs() / 60).max(minutes),
            _ => minutes,
        }
    }

    /// Minutes between check-ins: (min, spread).
    fn checkin_window(&self) -> (u64, usize) {
        [(40, 16), (30, 11), (20, 11)][self.level as usize]
    }

    /// True once if the line just returned by tick() must be spoken aloud
    /// (check-ins), not just shown as a bubble.
    pub fn take_urgent(&mut self) -> bool {
        std::mem::take(&mut self.urgent)
    }

    fn rand(&mut self, n: usize) -> usize {
        // xorshift64
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % n as u64) as usize
    }

    fn can_talk(&self, now: Instant) -> bool {
        self.last_say.is_none_or(|t| now.duration_since(t) >= self.throttle())
    }

    fn emit(&mut self, now: Instant, text: String, mood: &'static str, ms: u32) -> Option<Say> {
        self.last_say = Some(now);
        Some(Say { text, mood, ms, sound: Sound::Blip })
    }

    fn schedule_checkin(&mut self, now: Instant) {
        let (base, spread) = self.checkin_window();
        // Locked In: encouragement every 30 minutes on the dot.
        let mins = if self.locked() { 30 } else { base + self.rand(spread) as u64 };
        self.next_checkin = now + Duration::from_secs(mins * 60);
    }

    /// Suggested resting mood for the pet given what the user is doing.
    pub fn mood_for(act: &Activity, minutes: u64) -> &'static str {
        match act.category {
            Category::Code => "focus",
            Category::Chat => "happy",
            Category::Music => "music",
            Category::Game => "excited",
            Category::Away => "sleepy",
            Category::Video | Category::Social if minutes >= 20 => "sus",
            _ => "idle",
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        now: Instant,
        act: &Activity,
        minutes: u64,
        transition: Option<&Transition>,
        music: &Music,
        lt: crate::win::LocalTime,
    ) -> Option<Say> {
        let (hour, day) = (lt.hour, lt.year * 10000 + lt.month * 100 + lt.day);
        let hindi = self.persona == "modi";
        let raw_minutes = minutes;
        let minutes = self.stretch(now, act, raw_minutes);
        let locked = self.locked();
        // 1. Greeting on startup (always).
        if !self.started {
            self.started = true;
            self.last_track = music.track.clone();
            // "It's quarter to 4 in the morning. Most people are asleep..." then the persona's hello.
            let pick = self.rand(8);
            if (1..=4).contains(&hour) {
                self.late_night_day = day; // the greeting already said the late hour
            }
            let text = format!("{} {}", crate::clock::line(lt.hour, lt.minute, pick, hindi), self.line("greet", Some(act), minutes, ""));
            return self.emit(now, text, "excited", 9000);
        }

        // 2. Category changes.
        if let Some(t) = transition {
            if t.from == Category::Away && t.to != Category::Away {
                let text = format!("{} {}", crate::clock::now_prefix(lt.hour, lt.minute, hindi), self.line("back", Some(act), minutes, ""));
                return self.emit(now, text, "happy", 5000);
            }
            if t.to == Category::Code {
                if t.from != Category::Code && self.can_talk(now) {
                    let text = self.line("code_start", Some(act), minutes, "");
                    return self.emit(now, text, "excited", 5000);
                }
            }
            if matches!(t.to, Category::Video | Category::Social | Category::Game) {
                self.last_nudge_min = None;
            }
        }

        // 3. Focus milestones while coding (Locked In has its own 30-min check-ins).
        if act.category == Category::Code && !locked {
            let next_milestone = match self.milestones_hit.last().copied() {
                None => 25,
                Some(25) => 50,
                Some(50) => 90,
                Some(m) => m + 30,
            };
            if minutes >= next_milestone {
                self.milestones_hit.push(next_milestone);
                let mood = if next_milestone >= 90 { "love" } else { "excited" };
                let text = self.line("milestone", Some(act), next_milestone, "");
                // A milestone is a check-in too: restart the check-in clock.
                self.schedule_checkin(now);
                self.urgent = true;
                return self.emit(now, text, mood, 7000);
            }
        }

        // 4. Gentle nudges when distracted for a while.
        let nudge_after = match act.category {
            Category::Video | Category::Social => Some(20),
            Category::Game => Some(60),
            _ => None,
        };
        // (Locked In scolds right away instead, from the main loop.)
        if let Some(after) = nudge_after.filter(|_| !locked) {
            let due = match self.last_nudge_min {
                None => raw_minutes >= after,
                Some(last) => raw_minutes >= last + 15,
            };
            if due && self.can_talk(now) {
                self.last_nudge_min = Some(raw_minutes);
                let text = self.line("nudge", Some(act), raw_minutes, "");
                return self.emit(now, text, "sus", 7000);
            }
        }

        // 5. New song (not while Locked In: motivation only).
        if music.playing && !music.track.is_empty() && music.track != self.last_track {
            self.last_track = music.track.clone();
            if self.level > 0 && !locked && self.can_talk(now) {
                let text = format!("Now vibing: {}", music.track);
                return self.emit(now, text, "music", 5000);
            }
        }

        // 6. Late night, once per night (never while Locked In).
        if (1..=4).contains(&hour) && act.category != Category::Away && self.late_night_day != day && !locked {
            self.late_night_day = day;
            let text = crate::clock::late_night(hour, lt.minute, &self.name, hindi);
            return self.emit(now, text, "sleepy", 7000);
        }

        // 7. Check-in every 30-40 minutes, whatever you're doing: praise + push while
        // working, a firm push back to work otherwise. Always spoken.
        if now >= self.next_checkin && act.category != Category::Away && self.can_talk(now) {
            self.schedule_checkin(now);
            let (kind, mood) = match act.category {
                Category::Code => ("push_work", "excited"),
                _ if locked => ("push_work", "excited"), // Locked In: always praise + push
                Category::Video | Category::Social | Category::Game => ("push_drift", "sus"),
                _ => ("push", "excited"),
            };
            let text = self.line(kind, Some(act), minutes, "");
            // Don't stack a random hype line right after a check-in.
            self.next_random = self.next_random.max(now + Duration::from_secs(8 * 60));
            self.urgent = true;
            return self.emit(now, text, mood, 8000);
        }
        if act.category == Category::Away && !locked {
            // Coming back from away starts a fresh check-in clock.
            self.schedule_checkin(now);
        }

        // 8. Random hype every 12-20 minutes.
        if now >= self.next_random && act.category != Category::Away {
            let (base, spread) = self.random_window();
            let mins = base + self.rand(spread) as u64;
            self.next_random = now + Duration::from_secs(mins * 60);
            if self.can_talk(now) {
                let text = if act.category == Category::Code {
                    self.line("code_hype", Some(act), minutes, "")
                } else {
                    self.line("generic", Some(act), minutes, "")
                };
                return self.emit(now, text, "excited", 6000);
            }
        }

        None
    }
}

/// "50 minutes", "1 hour", "1 hour 30 minutes" (said aloud, so spelled out).
fn dur(m: u64) -> String {
    let unit = |n: u64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    match (m / 60, m % 60) {
        (0, m) => unit(m, "minute"),
        (h, 0) => unit(h, "hour"),
        (h, m) => format!("{} {}", unit(h, "hour"), unit(m, "minute")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dur_reads_aloud() {
        assert_eq!(dur(1), "1 minute");
        assert_eq!(dur(50), "50 minutes");
        assert_eq!(dur(60), "1 hour");
        assert_eq!(dur(150), "2 hours 30 minutes");
    }

    #[test]
    fn every_persona_has_checkin_lines() {
        for p in ["prime", "allmight", "modi", "bro", "coach", "butler", "chill", "kawaii", "hype", "cat", "dog"] {
            for k in ["push_work", "push", "push_drift", "milestone", "lock_start", "lock_end", "scold", "scold_hard"] {
                assert!(!persona_lines(p, k).is_empty(), "{p} {k}");
                assert!(!std::ptr::eq(persona_lines(p, k), GENERIC_HYPE), "{p} {k} fell through");
            }
        }
    }
}

#[cfg(test)]
mod lock_tests {
    use super::*;

    #[test]
    fn no_tiny_minute_counts() {
        let mut h = Hype::new("Arpit".into(), Instant::now());
        h.set_persona("prime", "Arpit");
        for _ in 0..40 {
            let s = h.line("code_hype", None, 1, "");
            assert!(!s.contains(" 1 minutes") && !s.contains(" 0 minutes") && !s.contains("1 min"), "{s}");
        }
        assert!(h.line("milestone", None, 95, "").contains("1 hour 35 minutes"));
    }
}
