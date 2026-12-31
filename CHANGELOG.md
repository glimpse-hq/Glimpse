1.5.5

### Improvements

- Searching your dictation history is faster and more forgiving. It finds words in any order, allows for small typos and missing accents, and shows the best matches first.

1.5.4

### Improvements

- The live view uses far less processor time and memory, and stays smooth in recordings that are hours long.
- Media volume now fades down when you start dictating and back up when you finish, instead of jumping. It starts sooner on macOS, too.
- Glimpse opens faster on Windows.
- Dictation with Parakeet is a little faster on macOS.
- Glimpse C1.3 gets ready faster and uses less memory on macOS.

### Fixes

- If you change the volume while dictating, Glimpse keeps your change instead of putting back the old volume.
- Glimpse C1.3 no longer stays marked as not supported after a single failed check.
- Fixed Glimpse using the processor while its window sat idle, for people with very active days on their activity grid.

1.5.3

### Improvements

- Improved onboarding with a guided first dictation and clearer speech model setup progress.
- Improved startup speed for the first dictation with Parakeet on Apple silicon.
- Glimpse pauses media or lowers the volume sooner when you start dictating.
- Improved scrolling in dictation history and made it faster to reopen and search the Library.
- Recent dictations load faster, and automatic cleanup takes less time in large histories.
- Improved the speed of the training dataset preview in About.
- Improved cleanup speed with Glimpse C1.3 2B. In our tests, the first cleanup took 26% less time on Windows and 9% less on macOS.
- Improved transcription speed on Windows when using Cohere Transcribe 2 Nano with dictionary terms.
- The full Cohere Transcribe 2 Nano download is 193 MB smaller, down from 528 MB to 335 MB.
- Glimpse C1.3, a new version of the cleanup model, follows the cleanup rules you write, follows Writing Modes more closely and removes more filler.
- On Windows, Glimpse starts transcribing sooner when you finish a dictation with cleanup on.

### Fixes

- Fixed dictation streaks being cut short by deleted transcripts or the 53-week chart limit.
- Fixed a delay before queued command-line imports appeared in the Library.
- A cleanup rule that translates your dictation into another alphabet, like Russian or Japanese, no longer leaves it uncleaned.
- On Windows, finishing a dictation in a terminal window with cleanup on no longer stops the command running in it.

1.5.2

### New Features

- Cohere Transcribe 2 Nano, a new experimental model, is more accurate than Parakeet Ultra in German, Greek, Spanish and Dutch, removes filler words as it transcribes and spells your dictionary words.

### Improvements

- Glimpse C1 cleans up your dictation 2.5 to 3.5 times faster on Intel Iris Xe graphics.
- If your computer's graphics are too slow for Glimpse C1 to run on its own, you can still choose it in Settings › Models.
- Data and Setup in About are separate cards, with each action next to its name. Opening a menu with a click no longer highlights its first item.

1.5.1

### New Features

- Turn on Force Cancel in Settings to stop a dictation with Escape without pasting it.
- Right-click a Library item and choose Copy Path to copy the path of its folder.

### Improvements

- Adding a shortcut in Settings pulls the plus button down and opens the new row in its place.

### Fixes

- Closing the Glimpse window keeps Glimpse running in the menu bar or system tray again, instead of quitting it.
- On macOS 27.3, setup shows which buttons to press in System Settings so Glimpse can type in every app, and keeps your dictation on the clipboard if it can't.
- On Windows, the Microphone row in Settings › App no longer sits alone in a tall, empty box.

1.5.0

### Actions

- Put a script in the Actions folder, in Python, JavaScript, a shell script or any other language, and Glimpse runs it when you press its shortcut or start a dictation with its phrase. The script gets what you said and can show its answer, type it for you, or ask you a question.
- An action can also run after every dictation, or when a Library recording is ready.
- Actions have their own screen in the sidebar, where you turn each one on. An action's shortcuts show in Settings under its name, where you can change them.
- The + next to Open Folder makes a new action, with a phrase to start from.
- Drop an action's script on the Glimpse window to add it.
- Scripts and AI agents can use new `glimpse` commands to show a notice (`toast`), ask you something (`ask`), use the writing model set in Settings or the one on this computer (`llm`), and clean up text (`clean`).

### New Features

- The Record screen reminds you to ask before recording others.
- AI agents can pause a recording, resume it and check on it. When an agent starts or resumes a recording, Glimpse shows which one did.
- The Library has folders, kept as real folders on disk. Pick one from the menu next to the Library title, and move items from their menu.
- Glimpse C1.2, a new version of the cleanup model, removes more filler and is less likely to change what you meant.
- Cmd+F, or Ctrl+F on Windows, opens search on Home.

### Improvements

- Notices grow out of the dictation pill, and a new notice reshapes the one on screen instead of popping in again. A notice shown again, like when you press the shortcut repeatedly, no longer jumps.
- When the pill shows your words as you speak, it grows and shrinks smoothly, and earlier words slide over as new ones arrive.
- The pill and notices use under a third of the CPU they did, and less memory, while you dictate.
- While Glimpse transcribes, the pill's dots are a little squarer.
- A notice's close and copy buttons sit together in its top corner.
- The update notice is in Glimpse's colors and says it's Glimpse that has an update, above the version you're on and the new one.
- Short dictations with Parakeet on Windows take about half the time on NVIDIA graphics and 40% less on Intel graphics.
- The Library opens faster.
- While your speech model downloads during setup, the first dictation step shows how long is left. If you finish setup first, Glimpse tells you when the model is ready.
- The Library groups items by day, shows recordings you haven't named by their time, and shows the matching words when you search. Cards show how each transcript begins.
- System Audio on the Record screen shows the apps it records as their icons, and dims one that isn't playing anything.
- Every screen now lines up on the same margins, and Start Recording sits between Pause and Bookmark.
- Models in Settings lists your speech and cleanup models. Click one to use it, Add Model to download more, and the trash to delete one, including the cleanup model.
- The sidebar opens up in Settings to show each section by name, and goes back to how you had it when you leave.
- On a Mac trackpad you feel a light tap when the player catches a bookmark as you drag it, and on each step when you drag the speed or the auto-pause setting.
- Model descriptions in the Library's import and retranscribe dialogs are translated and no longer cut off.
- Logs in About now saves one report to attach to a bug report and shows it in Finder or File Explorer. It leaves out your user name and what you dictated.

### Changes

- The 14-day trial now includes the command line, the MCP server and the API server.
- Parakeet TDT V3 and Whisper Small move to Legacy. If you use Parakeet TDT V3, Glimpse switches you to Parakeet Ultra, which is more accurate at the same size and speed.
- Library now sits with Record in the sidebar.
- An open recording has one row at the top: where it is, search, and a menu with its details, Copy, Export and Retranscribe. Speakers moved next to the player.
- Search is always shown at the top of the Library and an open recording.
- Each plan on the Account screen now has its own buy button, and prices show they're a one-time payment.
- Fireworks AI is no longer offered for speech. It shut down its transcription service.
- The cleanup model's name in Settings and setup now includes its version, Glimpse C1.2 2B.

### Fixes

- The cleanup model on this computer no longer keeps window titles or web addresses from snippets like {{window}} and {{url}} on disk, and removes the ones it kept before the next time it runs.
- Going back to an open recording no longer slides the word underline in from the corner.
- Pressing Escape in Home search no longer closes the recording you have open in the Library.
- On Windows PCs where the graphics driver made Glimpse quit, speech recognition now runs on the processor instead of quitting again.
- On Windows PCs where Glimpse C1 got stuck, your words now paste without a long wait, and loading it on Intel graphics no longer makes Glimpse quit.
- If your computer's graphics can't run Glimpse C1, Glimpse tells you once and Automatic stops choosing it.
- On a Mac, Norwegian dictation is now cleaned up by Apple Intelligence when it's on, instead of being pasted as spoken.
- Long dictations no longer repeat a phrase where Glimpse joined pieces of the recording.
- Cancelling a dictation while it's being transcribed stops the speech model right away, so the next dictation doesn't wait for it.
- Very quiet dictations with Whisper are no longer erased as silence.
- Library transcription with Apple Speech now works in languages such as Dutch, Polish, Russian and Turkish.
- The API server reads MP3, M4A, FLAC and Ogg uploads without ffmpeg, and an uploaded playlist can no longer make it read other files on your computer.
- Cancelling a dictation during cleanup now stops Glimpse C1 right away instead of leaving it running in the background.
- In the Library, Ctrl+F on Windows now opens search with keyboards such as Russian and Arabic, and on a Mac, Ctrl+Cmd+F goes full screen instead of opening search.

1.4.8

### Changes

- Glimpse's website is now sayglimpse.com.
- Cleanup with DeepSeek is faster: Glimpse now turns off the model's thinking step.
- New xAI setups for cleanup start on Grok 4.20 non-reasoning, which is faster and costs less than Grok 4.7.

### Fixes

- On Windows, recording the entire system now includes Teams meetings and other calls, on any speaker or headset, including one you switch to while recording.
- On Windows, the Record screen tells you when an app you chose is in a call that can only be recorded with Entire system.

1.4.7

### Fixes

- Without an internet connection, new recordings and imported files now show up in the Library right away instead of waiting until you're back online.

1.4.6

### Changes

- Glimpse C1.1, a new version of the cleanup model, is a little better at cleaning up what you say.
- Model downloads now start when they would leave at least 3 GB free on your disk, instead of 5 GB.

### Fixes

- On older Windows PCs whose processor can't run local speech models, Glimpse now says so when you dictate instead of quitting.

1.4.5

### Changes

- Nemotron Unified, a new experimental model, shows text as you speak in 25 languages. It replaces Parakeet Unified, and Nemotron 3.5 Streaming moves to Legacy.
- On Mac, turning on Accessibility now opens a small card beside System Settings that you drag Glimpse from into the list.
- Long dictations with Parakeet appear sooner after you let go: Glimpse transcribes them at your pauses while you talk.

### Fixes

- After you stop a recording from the live view or the Glimpse menu, Cancel in the naming dialog now closes it instead of opening it again.
- When an AI agent finishes a recording while you're naming it, the naming dialog closes.
- Quitting while a recording is saving now waits for the save to finish.
- A Library transcription that was running when Glimpse quit no longer stays stuck after your trial ends.
- Cancelling a Library transcription no longer leaves it stuck on Cancelling or starts it again the next time Glimpse opens.
- Library transcripts no longer skip a part while they come in, and progress stays current while you search.
- With a model that shows text as you speak, starting a Library transcription during a dictation no longer loses what you've said so far.
- If an edit to a Library transcript couldn't be saved, retranscribing no longer throws it away.
- Downloading a model you haven't selected no longer makes dictation wait while it gets ready.
- Pressing Delete twice on a model no longer shows an error.
- On Mac, when a model can't be optimized for the Neural Engine, Glimpse no longer retries at every launch or holds back the move to a newer model.
- On Mac, after you upgrade from macOS 14, Parakeet Ultra switches to its version that's faster on short dictations.
- Removing a model while it downloads now stops the download, so the model doesn't come back.
- Paid features unlock right away after you activate a license.
- If you bought Glimpse during the trial and were offline for over a week, you no longer get a notice that the trial is ending.
- Fixing your writing model's settings while a dictation is in progress no longer turns off cleanup for a few minutes.
- The local API no longer shows as running for a moment when it fails to start.
- Quitting Glimpse while it has lowered your volume now puts the volume back.
- Changing a shortcut while holding the dictation shortcut no longer leaves the recording running.
- Pressing the shortcut as a long dictation ends on its own, or as your microphone is unplugged, no longer starts a second recording or shows an error.
- Cancelling a dictation while it's being saved no longer leaves its audio on disk.
- On Mac, unplugging your microphone as a dictation starts no longer leaves music paused.
- The microphone test in Settings keeps running when a dictation fails to start at the same time.
- The "model ready" notice only shows for the model you were waiting on.
- Cancelling a dictation no longer skips recordings Glimpse is recovering after a crash.
- With Settings open, a change made elsewhere, like a word added to your dictionary, no longer cuts off a dictation you're holding.
- After Glimpse updates itself, it restarts as soon as you're not using it, even if you turn off automatic updates.
- Pressing Update again after reopening Settings now waits for the download already running instead of starting another.
- A failed dictation no longer stops the spinner on History items you're retrying.
- Reopening Settings during a model download now shows its progress right away.
- Dictating after a few minutes away no longer waits for the speech model to reload before your text appears.
- On Mac, an image on the clipboard no longer slows down pasting your dictation.
- Opening the Library, History or the app list no longer freezes Glimpse for a moment.
- Glimpse no longer uses a full CPU core in the background after a speech model fails to load.
- The live view no longer holds on to memory after a recording ends.

1.4.4

### Fixes

- On Mac, the recording pill and notices show up over full-screen apps again after the Glimpse window leaves full screen.

1.4.3

### Changes

- When a speech model takes a while to load, Glimpse now says it's getting it ready, both when you dictate and on the Models screen.
- Asks to star Glimpse on GitHub or rate it in the Microsoft Store now appear in a small card at the corner of Home, and Glimpse no longer asks you to take a survey.
- Setup now shows what the free trial includes after your first dictation instead of before it.

### Fixes

- When your network blocks model downloads, Glimpse now says so instead of saying the model isn't available.
- Without a license, every writing model on the Models screen now shows as locked, instead of only Glimpse C1.
- The glow around the logo on the welcome screen is no longer cut off.
- When a dictation is too short, your microphone sends no sound, or Windows blocks the microphone, Glimpse now says so, including on the practice step of setup.
- After you install an update, Glimpse restarts right away, so the microphone keeps working.

1.4.2

### New Features

- AI agents connected to Glimpse can ask you a question. It appears on screen, and your next dictation answers it instead of being pasted. History shows which dictations were answers.
- AI agents can read your recent dictations and bookmark moments in a recording. They can also start and finish recordings if you turn that on with `--allow-recording`.
- `glimpse watch` prints a line whenever a dictation is saved or a Library item changes, so your scripts can react to it.

### Improvements

- Manage account now opens your new account page, where you can remove a device, copy your license key, add Business seats and manage billing.
- Upgrading from Solo to Plus switches to your new license on its own. If a link would replace a different license, Glimpse asks first.
- The Account screen says why a license stopped working, like a device being removed or a payment being refunded.
- Glimpse C1 can now be used for work through the Glimpse app.
- You can now look through the API Server settings before buying a license.

### Fixes

- The renewal date for Glimpse Business now shows the actual date, and disappears once you cancel.
- A paid license that's been offline for over a week now asks you to reconnect, instead of saying your trial ended.
- The device label on your license card no longer shows a stray second line underneath it.

1.4.1

### New Features

- Glimpse is now available in Japanese and Brazilian Portuguese.

### Improvements

- Cleanup is now on for your shortcuts after setup, and works right after you buy a license, without restarting Glimpse.
- Settings shows when cleanup is off for all your shortcuts and links to where you turn it on.
- The last setup screen is simpler. Glimpse picks the speech model for you, and you can change it later in Settings.
- If the speech model fails to download during setup, Glimpse says so and lets you retry or skip it.
- Buying a license is simpler. Buttons show the price, and you choose between 1 computer or up to 3.
- Turning on Choose automatically for speech models switches to the recommended model right away, and keeps the models you downloaded.
- Cleanup skips languages Glimpse C1 doesn't support and inserts your words as spoken. On a Mac, Apple Intelligence cleans them up instead when it supports the language.
- Quitting Glimpse during a recording now asks first and can save the recording before it quits. Updates wait until the recording ends.

### Fixes

- Whisper Large V3 Turbo downloads work again. They had failed since mid-October, mostly on Windows, because the download source changed the files. Glimpse now downloads every model from its own source, so this can't happen again.
- Choose automatically now switches to a speech model that supports your dictation language when you change it.
- Model downloads no longer fail on some Windows computers with Glimpse from the Microsoft Store.
- Your first dictation after opening Glimpse or a break no longer times out while a large speech model finishes loading.
- Dictation recovers when the microphone fails to start, like when AirPods connect. On Windows, a microphone that keeps failing shows one message instead of an error on every press.

1.4.0

## New Models

- Glimpse has its own cleanup model that runs on your computer. It downloads during setup and works in your trial and with Glimpse Plus.

### New Features
- Edit the rules Glimpse uses to clean up your dictation in the new Global mode in Personalization, and restore the defaults at any time. App and website modes still take priority.
- Edit Mode entries in Home now show the original selected text and spoken instruction under Edit details.
- AI agents connected through `glimpse mcp` can follow a recording as it happens, getting what was said in short timestamped chunks whenever the speaker pauses, so they can take notes along with a lecture or meeting. The Record screen shows when an agent is following. They can also transcribe a file directly with word timings.
- Opening the live view during a recording now shows what was said before you opened it.
- You can dismiss the warning that a recording source has made no sound yet.
- Turn the microphone or system audio off and back on during a recording, from the Record screen or the live view. Turning the microphone off releases it.
- `glimpse transcribe --json` now includes segment and word timings, the detected language and how long the transcription took.
- Deleted something in the Library by mistake? Press Cmd+Z (Ctrl+Z on Windows) within a minute to bring it back.

### Improvements

- Improved Coding mode to keep dictated prose about code as prose.
- The sharing cards now have new designs.
- Personalization has a cleaner layout, and editing a mode gives you more room for its instructions, apps and websites.
- Setting up Glimpse is quicker. It picks the best speech model for you and starts downloading it as soon as you open the app, so it's usually ready by your first dictation. You can follow the downloads in the corner while you finish setup.
- The screen at the end of your trial is simpler: it shows what's now locked and lets you get Glimpse Plus or continue for free in one click. Continuing for free removes the speaker detection and cleanup models you no longer use.
- The API server works through several files at once up to 20% faster, especially MP3, M4A and other formats that need converting first.
- If a ANE model's cache has been deleted, on launch Glimpse will warm the model, quickly rebuilding the cache.
- Long speaker turns in the Library are split into paragraphs, and clicking a paragraph plays the audio from there. The player sits lower and blends into the transcript.

### Fixes

- Recordings with both your microphone and system audio no longer skip words when you play them back, and changing the playback speed stays smooth.
- Fixed cleanup turning off when upgrading from the old shortcut settings.
- The copy button on long Library and live transcripts responds right away.
- Cancelling a dictation just as it finishes no longer pastes the text.
- Pressing your shortcut again to cancel a dictation works sooner after you stop talking.
- Fixed the microphone failing to start every time on some Windows PCs.
- Imported files and recordings with speech in them no longer fail with "No speech detected" when you use Parakeet, Nemotron or Apple speech models.
- A dictation no longer times out while your speech model is still loading, such as right after it finishes setting up for the Neural Engine.
- A quick tap on your shortcut no longer warns that Glimpse got no sound from your microphone.
- When your selected microphone can't be opened, like AirPods that just disconnected, Glimpse records with your default microphone instead of failing.
- The Local API in the sidebar no longer cuts off once it has served over 999 requests, and it shows its name when you hover it in the collapsed sidebar, like the other items.
- The API log fills the window instead of stopping at a fixed height.
- The API request count only counts transcriptions that succeeded.
- The API server answers an unknown model name with a clear request error instead of a server error.
- Library transcripts with detected speakers always show as speaker paragraphs, instead of sometimes falling back to plain text.
- Copying or exporting a transcript with detected speakers keeps the same order as the speaker view.
- Personalization modes apply again on Mac, and Edit mode finds the text you selected. Glimpse couldn't tell which app was in front on recent macOS versions.
- Website modes work on Windows in Chrome, Edge, Brave, Opera, Vivaldi, Arc and Firefox, and app modes recognize apps like Word, Outlook, Teams and Edge.
- On Windows, Store and system apps like Terminal and Microsoft Store can be added to modes.
- The Record screen says an app isn't playing audio instead of saying it isn't running.
- With cleanup on, text pastes sooner, especially when the app you're dictating into is slow to respond.
- If saving a finished Library transcription fails, Glimpse keeps your previous transcript and shows an error instead of reporting success.
- Running setup again from Settings no longer resets your shortcuts, cleanup, Auto Dictionary and auto-update settings.
- Going back during setup while recording a shortcut no longer leaves your dictation shortcuts unresponsive.
- Using Edit mode without a writing model now says so, instead of "Transcription failed".
- Apps whose icon only lives in their asset catalog, like Shottr, now show their icon in Personalization on Mac.
- Filtering the Library by a tag no longer also matches tags that differ only by an underscore or percent sign.
- Words and replacements added with `glimpse dictionary` and `glimpse replacements` show up in open windows right away.
- You can clear the API server's port field and type a new one without it snapping back.
- File and storage sizes on Mac match Finder.
- The Microsoft Store version cleans up the working files of failed imports and finished recordings.

1.3.6

### New Features

- Export all your transcripts as text, CSV or JSON from Settings > About.

### Improvements

- Buy Glimpse Plus right from the app. Locked features now show what they do and how to get them, instead of sending you somewhere else first.
- Glimpse no longer throws away your speech. A dictation that comes back empty or gets stuck is kept in Home so you can retry it, and pressing your shortcut twice by accident no longer cancels it.
- Glimpse tells speech apart from background sound much better, so music, typing, fans and room noise no longer turn into made-up text like "Thank you." Live transcripts also cut sentences in the middle of a word less often.
- Cleanup works better with reasoning models, and the suggested writing models are up to date.
- When your trial ends, Glimpse shows once what stays free and what needs Glimpse Plus.
- Glimpse starts at login by default, and tells you when your speech model has finished downloading.
- Error messages are clearer and now appear in your language, including when Glimpse hears no sound from your microphone.
- The Glimpse window fits on smaller laptop screens.
- Cleanup removes more ums, uhs and stammers, especially with Apple Intelligence as your writing model.
- With Apple Intelligence as your writing model, Edit mode responds sooner, and a dictation too long for the on-device model is pasted as you said it, without a warning.
- Whisper Large V3 Turbo, Large V3 and Small download less and use less memory with Neural Engine acceleration on Apple Silicon. Turbo's download is about 1.36 GB instead of 2.06 GB and it uses about 700 MB less memory, with the same transcripts and speed.

### Fixes

- Glimpse launches again on macOS 14 and 15. Since 1.0.3 it crashed at startup on those versions.

1.3.5

### New Models

- **Parakeet Ultra** More accurate than Parakeet TDT V3 in all 25 of its languages at the same size and speed (on our tests, about 17% fewer errors across European languages). It is the new Automatic pick, so if you use Automatic, Glimpse downloads it once in the background and switches over. Parakeet TDT V3 stays available in Settings > Models.

### New Features

- AI agents can search and read your Library. Run `glimpse mcp` to give Claude, ChatGPT, Cursor and other MCP apps your transcripts, with speaker names and timestamps. It runs only on your computer and is read-only unless you allow imports.

### Improvements

- Parakeet picks up your dictionary words more reliably, including words it spells its own way (on our tests, Parakeet TDT V3 caught 95% of dictionary words instead of 91%).
- Parakeet splits long recordings at natural pauses, so words at the split points come out right and a 9 minute recording transcribes about 15% faster on the Neural Engine.
- On Mac, short dictations with Nemotron Streaming finish about 30% faster.
- On Mac, your shortcut starts working the moment you allow Accessibility, without restarting Glimpse. If macOS turns the permission off, for example after an update, Glimpse tells you at launch and links straight to the setting.
- When Glimpse can't paste because Accessibility is off, your text stays on the clipboard and Glimpse tells you, instead of the dictation disappearing.
- Home shows your dictation shortcut on days you haven't dictated yet.
- Setup starts you on Automatic, which picks the model for your language and moves you to newer models as they come out. You can still pick a model yourself, and Automatic can be turned off in Settings > Models.
- Setup downloads the speaker detection model for you, so Library transcripts show who said what without a trip to Settings.
- In setup, you can click anywhere on a permission row to allow it, not just the link.
- Glimpse works better with a keyboard and screen readers. Menus, dropdowns and dialogs respond to the arrow keys and Escape and keep focus where it belongs, buttons that only appeared on hover show up when focused, and recording, downloads, errors and toasts are read aloud.
- Dim text in dark mode is easier to read, and the pill and toasts follow Reduce Motion.
- The Library stays smoother while items transcribe, and reading another app's history to import no longer freezes Glimpse.
- The API server shows when it's starting, and Stop works while its model loads.
- When the API server is open to your network, it shows your computer's network address instead of 0.0.0.0, so the URL you copy works from other devices.
- Glimpse waits until you've stopped dictating for a while before restarting into a downloaded update.
- On Windows, the tray icon opens Settings on a left click, toasts no longer take focus from the app you're typing in, the pill and live view land in the right place on monitors with different display scaling, and shortcuts read Ctrl + Alt.
- License, export and copy messages are now translated.

### Fixes

- Parakeet no longer occasionally writes `<unk>` into a transcript.
- Retrying a dictation that finds no words keeps its audio, and a failed retry no longer adds a duplicate entry to History.
- Auto-delete no longer removes audio that a newer History entry still uses.
- One setting Glimpse can't read no longer resets all your settings. Glimpse keeps everything else and backs up your settings first.
- Changing your dictionary, replacements or modes while a license is inactive no longer turns AI cleanup off for good.
- Fixed deleting Library items on Windows, which failed every time. Items too large for the Recycle Bin now ask before they're deleted.
- Deleting a recording with system audio from its detail view works on Windows.
- Deleting a Library item while it transcribes waits for it to stop first.
- Quitting while a Library item transcribes again keeps its previous transcript.
- An import interrupted by a quit or crash keeps its original file.
- Library items that finished while you were on another tab no longer stay stuck transcribing, and Cancel after a job ends no longer leaves an item stuck cancelling.
- SRT and VTT exports skip empty lines, so subtitles stay in order.
- The activity grid shows the current week.
- Imported history keeps its original dates instead of all landing on today.
- Fixed a crash on Windows when Windows shut down or restarted for an update.
- On Windows, stopping with Ctrl+Shift+Space no longer sends Ctrl+Shift+C, which opened developer tools in Chrome and Edge.
- On Windows, importing files no longer flashes a black window, imports no longer leave copies of other apps' history in your temp folder, the `glimpse` command works for user names with accents, and a microphone plugged in after launch shows up in Settings.
- The FAQ no longer tells Windows users their data stays on their Mac.
- Buying a license during setup now shows it as active right away, instead of only after you skip ahead.
- A microphone or model picked from the menu bar is no longer undone by a Settings save.
- When a shortcut can't be set, the rest of your settings still apply and Glimpse says which part failed.
- A license check that was already running no longer undoes a key you just activated or removed.
- The local API server only loads Glimpse's own models, and the command line connection on Mac is private to your account.
- A failed rename keeps what you typed, the timestamps switch says when it can't save, and failed toast actions no longer cut a newer toast short.
- The toast window no longer keeps hiding itself in the background after every toast.

1.3.1

### Improvements

- Parakeet TDT V3 on the Neural Engine transcribes about twice as fast. On an M2 Pro, short dictations take less than half as long, and a 9 minute recording takes under 2 seconds instead of about 4.
- The Parakeet TDT V3 Neural Engine download is about half the size (about 550 MB instead of 1.1 GB). If it's your current model, Glimpse downloads the new version once in the background and keeps using the old one until the new one is ready.
- On Apple Silicon, Parakeet Unified takes about a third less time to transcribe recordings and files in the Library.
- On Windows graphics cards, Parakeet TDT V3 and Parakeet Unified take about 15 to 20% less time on short dictations and about a third less on long recordings.
- Nemotron Streaming and Nemotron 3.5 Streaming transcribe recordings and Library files on your graphics card on Windows. A 9 minute recording takes about 3 to 5 seconds instead of a minute and a half, with far less memory. Live dictation still runs on the processor and feels the same.
- On Mac, Nemotron Streaming transcribes recordings and Library files on the graphics chip, so a 9 minute recording takes about 6 seconds instead of 47. Nemotron 3.5 Streaming takes about half as long as before, and both use far less memory on long recordings.
- On Windows PCs without a supported graphics card, long recordings transcribe about twice as fast, and about 3 times as fast on processors with many cores, where short dictations also take about half as long.
- Deleting a Library item moves its audio to the Trash (Recycle Bin on Windows), so you can get it back.
- Deleting from the Library list now asks first, and Retranscribe from the list lets you pick the model before it replaces the transcript.
- When something fails, like a rename, a retry or a toast button, Glimpse now tells you instead of doing nothing.

### Fixes

- Fixed a crash on some Windows PCs every time Glimpse loaded a local model, caused by an older Microsoft Visual C++ runtime that another app installed.
- Transcribing a long file with Parakeet Unified on Windows or an Intel Mac, for example from Raycast or Shortcuts, no longer comes back empty.
- Pressing Esc closes only the open menu or dialog, instead of also closing Settings or the Library item behind it.
- An open Library item stays open when it no longer matches your search or filter.
- The Library's Active filter now includes queued and importing items.
- Typing capital letters no longer turns delete buttons red.
- A microphone picked during setup is now saved.
- Retrying cleanup on a dictation keeps showing progress until it finishes.
- The Settings error banner and the ask on Home no longer push the page around.
- More of Glimpse is translated, including key names, dates in What's New, and error messages.

1.3.0

### New Features

- Live transcripts for recordings. While you record, open a small window that shows what's being said as it happens, labeled by speaker. You can rename speakers, add bookmarks, pause or stop from it, and shrink it down to just the controls.
- Your dictionary now works with Parakeet and Nemotron. Names and product words you add come out right more often.

### Improvements

- Much more accurate word timings with Whisper: most words now line up within a tenth of a second of when they're spoken, instead of landing about a quarter second late.
- Whisper on Apple Silicon has a new Neural Engine version: about twice as fast, and Large V3 and Large V3 Turbo now run on the Neural Engine instead of the graphics chip. If your current Whisper model used the Neural Engine, Glimpse downloads the new version once in the background and gets it ready while you keep dictating. Other Whisper models need their Neural Engine version downloaded again.
- Glimpse opens in your theme without flashing light and dark first, and the home screen appears all at once instead of filling in piece by piece.
- Dictating while you record no longer ends up in the recording.
- The microphone meter while recording now moves with your voice at a normal speaking volume.
- Dictation finishes a little sooner, up to a quarter of a second, after you let go of the shortcut.
- Local models transcribe faster. On Windows, from about 1.5 times faster with Nemotron to 6 times with Parakeet. On Mac, Whisper is about a quarter faster and Parakeet Unified about twice as fast.
- Glimpse is smaller: the app itself went from 116 MB to 82 MB on Windows, and from 48 MB to 32 MB on Apple Silicon Macs.
- Nemotron Streaming and Nemotron 3.5 Streaming are faster and much smaller downloads (about 750 MB instead of 2.5 GB). If you use one of the older Parakeet or Nemotron models, Glimpse downloads its new version once in the background. Other older Parakeet and Nemotron downloads are removed, so download them again to use them.
- Parakeet Unified and the Nemotron models now work on Intel Macs.
- New installs on Intel Macs now start with Parakeet TDT V3, like on Apple Silicon and Windows.
- On Apple Silicon, new Neural Engine downloads of Qwen3-ASR are smaller (about 980 MB instead of 1.2 GB) and use about 220 MB less memory.
- Parakeet TDT V3 with the Neural Engine now actually runs on the Neural Engine. On an M2 Pro, transcription takes about 40% less time. If it's your current model, Glimpse fetches the new version once in the background.
- Parakeet Unified can now use the Neural Engine on Apple Silicon when transcribing recordings and files in the Library. On an M2 Pro, that takes about half the time.
- Detecting speakers again or transcribing a Library item again keeps the names and colors you gave speakers.
- Transcribing a Library item again works even when the model it was made with is no longer installed. Glimpse uses your current model instead.
- Full-size Whisper Large V3 and Distil-Whisper Large V3.5 are no longer offered for new downloads. If you already have one, it keeps working.
- On Windows, Settings now shows whether Glimpse can use your microphone. When Windows blocks it, dictating or recording says so, with a button that opens the right privacy settings page.
- When a model download fails, Glimpse says why in plain words and offers to retry.
- Glimpse won't start a model download that would leave less than 5 GB free on your disk.
- Glimpse warns you when you start a recording with less than 1 GB free on your disk.
- Warmer, brighter colors in light mode that match the Glimpse logo, and error messages in the Library are easier to read.
- The Record screen now tells you when your microphone or the app you're recording hasn't made a sound yet.

### Fixes

- On Mac, quitting Glimpse while it's transcribing no longer crashes.
- Whisper no longer crashes on very short recordings.
- If your disk fills up while you record, Glimpse stops, keeps what it recorded so far, and tells you. Before, the recording kept going without saving anything new.
- Dictation tells you when your disk is full instead of failing quietly.
- If transcribing a Library item again fails or you cancel it, the earlier transcript comes back instead of an empty item.
- If Glimpse can't keep writing a recording to disk for any reason, it now stops and tells you, like it already did for a full disk, instead of quietly saving a shorter recording.
- On the Record screen, picking an app while system audio is off records only that app, instead of turning system audio back on for everything or bringing back apps you'd unpicked.
- If you still use Distil-Whisper Large V3.5, it no longer skips a stretch of text in long recordings.
- Parakeet Unified no longer returns nothing for very short recordings, and no longer drops the last word.
- Parakeet TDT V3 no longer skips sentences after long pauses in longer recordings.
- On Intel Macs, Glimpse now skips silence the same way it does on Apple Silicon, so Whisper types phantom text like "Thank you." much less often.

1.2.7

### Speaker Detection

- Speaker detection uses NVIDIA's new Nemotron-3 model, which mixes up speakers about four times less often and makes about 40% fewer mistakes overall.
- Up to 8 speakers are told apart, up from 4.
- On Mac, detecting speakers is about three times faster, and the model is a smaller download (106 MB instead of 139 MB). If you already use speaker detection, Glimpse downloads the new model in the background and removes the old one.

### Improvements

- Renaming a speaker selects their name, so you can just type the new one.
- Right-click a speaker in the Library to rename them, change their color, merge them into another speaker, show only their lines, or remove them. Right-click the dot beside a line to move just that line to a different speaker.
- Speaker edits show up right away instead of after a short pause.
- In the Speakers menu, click the eye next to any speaker to hide their lines, and click it again to bring them back.
- If a model download is interrupted, even by quitting Glimpse, it picks up where it left off instead of starting over.

### Fixes

- Your license now checks in even if your network blocks Glimpse's license server, so it no longer disappears after updating.
- If Glimpse can't reach the license server when it opens, it keeps trying in the background instead of waiting until you restart it.
- Your license stays active if you leave Glimpse open for more than a week.
- Pasting a whole receipt from an older purchase finds the activation code in it.

1.2.6

### Improvements

- The Personalization screen is cleaner: each mode shows a line of its instructions and its apps and websites at a glance, and editing a mode has more room.
- The Dictionary screen is cleaner: words show as compact tags you can click to edit, and replacements line up in two columns.
- The Record screen is calmer before you start, and the Start Recording button shows a red dot.
- On Mac, dictation finishes about half a second sooner.
- Cleanup with Apple Intelligence is ready sooner after a break, because Glimpse loads the model while you're still speaking.
- Press Cmd+F (Ctrl+F on Windows) to search the Library, or to search the transcript of an open item.
- Library search finds items that contain all your words, in any order, so "budget meeting" also finds "meeting about the budget".
- Enter and Shift+Enter step through transcript search results one match at a time, in every view.

### Fixes

- When a model download fails, the error in Settings says why, like a network error, instead of only naming the file.
- Replacements keep the capitals you typed, so "iPhone" no longer becomes "IPhone" at the start of a sentence.
- Replacements with symbols, like "C++" or "e.g.", now work, and ones like "24/7" are no longer written in all caps.
- A replacement's result is no longer changed again by another replacement, and longer phrases win over shorter ones inside them.
- Searching a transcript no longer moves your cursor into the transcript and replaces its text as you type.
- Library search no longer autocorrects what you type.
- Search highlights in a transcript no longer push letters apart in the middle of a word.

1.2.5

### Speaker Detection

Glimpse can now tell who's speaking in your Library. Download the speaker detection model from Settings → Models, under Experimental. It runs on your computer.

- **Made for recordings.** Your microphone and your computer's audio are labeled separately, up to 4 voices each.
- **Reads like a script.** Turn timestamps off to see one paragraph per speaker.
- **Detect speakers again** from any item's menu, without transcribing again.
- **Cloud models too.** Mistral, xAI, ElevenLabs, Deepgram and OpenAI's diarize model can label speakers themselves.

### Improvements

- Grok Voice Transcribe from xAI is now available as a cloud model.
- ElevenLabs and Deepgram connect directly with just an API key.
- Cloud models default to each provider's latest: GPT Transcribe for OpenAI and OpenRouter, Scribe v2 for ElevenLabs.
- Recordings are half the size and still sound clear.
- Long recordings show their transcript as it comes in.
- Pausing a recording turns off the microphone, and the menu bar icon turns orange.
- If your microphone disconnects during a recording, Glimpse switches to another one and lets you know.
- If one side of a recording is silent, Glimpse skips it and finishes sooner.
- Recording sources show as app icons.
- The Library shows transcription progress as a percentage.
- Library search updates as you type, with an X to clear it.
- Buying Glimpse opens the website to compare plans, and Glimpse activates on its own after you pay.

### Fixes

- Fireworks AI uses its new endpoint.
- Long recordings and imports start transcribing much sooner.
- Quick shortcut taps no longer stop dictation when the microphone is slow to start.
- The Library's transcribing dots pulse again instead of sitting still.
- Imports from the command line show up in the Library while they transcribe.
- Other animations that had stopped, like the Glimpse logo, move again.

1.2.1

### Improvements

- The menu bar menu on Mac is simpler. It has Start Recording, Copy Last Transcription and your recent transcriptions. Models, microphone and Check for Updates moved to the Glimpse menu at the top left.
- Start Recording is grayed out when you don't have a license.
- On Windows, the tray menu gains Copy Last Transcription, and Check for Updates outside the Microsoft Store version.
- Onboarding flows better. Your model downloads in the background while you finish setting up, and the practice dictation waits for it instead of failing.
- Model downloads show one percentage for the whole model instead of starting over on each file.
- Onboarding now asks how you found Glimpse.

### Fixes

- Choosing a cloud model from the menu on Mac works again. Before, it switched straight back off.
- On Windows, changing the microphone from the tray after your trial ended could turn off Cleanup, and it stayed off after activating a license. It no longer does.

1.2.0

### Introducing Recording Mode

Glimpse can now record your meetings, calls, lectures and anything else playing on your computer, and turn it all into a transcript with the same models you dictate with. Start a recording from the new Record screen or the menu bar. Your microphone and your computer's audio are kept as separate tracks, so the transcript knows what you said and what everyone else said.

- **Choose what to record.** Your microphone, your whole computer, or only the apps you pick, like Zoom or your browser. Glimpse starts the next recording with the same setup.
- **Bookmarks.** Mark a moment while you record, add a note, and jump straight back to it later in the Library. Markdown and text exports list them at the top.
- **Menu bar controls.** Keep an eye on the timer, and pause, bookmark or finish without opening Glimpse.
- **No doubled words.** When your microphone hears the other side through your speakers, Glimpse recognizes it and keeps those words out of your side of the transcript.
- **Nothing lost.** If Glimpse quits in the middle of a recording, it's saved to your Library the next time you open the app.
- **Both sides in the Library.** Play the recording back with both tracks together, or mute either one.
- **Control it from anywhere.** Start, pause, bookmark and finish recordings from Raycast or the `glimpse` command line tool.

Recording your computer's audio needs macOS 14.2 or later. Picking apps on Windows needs Windows 10 version 2004 or later.

### Improvements

- Cleaner, faster onboarding.
- Parakeet now uses the faster GGUF version by default.
- Neural Engine acceleration is on by default on Apple Silicon.
- Going from onboarding to in app feels significantly more fluid.
- The Library has a fresh, simpler look, with plain rows or a grid, and a transcript that follows along as it plays.

### Raycast

The Glimpse extension for Raycast has a new version with this release.

- Start, pause, bookmark and finish recordings, with a timer in the menu bar while you record.
- Recordings stand out in Browse Library, and you can jump straight to the Record screen.
- Edit your text replacements with the new Manage Replacements command.
- Clearer messages when Glimpse isn't running, the command line tool isn't installed, or a license is needed.
- Switch Speech Model can download models again.

### Fixes

- Glimpse no longer crashes when you sign out of Windows or shut down while it's running.
- On Windows, Glimpse now lets you know when it has updated itself, as it already did on Mac.
- Long transcriptions in the Library come out noticeably cleaner. Glimpse no longer repeats words where it stitches the pieces of a long file together, which was most noticeable with Whisper.
- Websites can no longer reach the Local API while it's running. Scripts and apps on your computer still work as before, and browser access stays available when you turn on CORS.
- Transcribing from the command line now uses your selected model, including cloud models. Add `--local` to keep the audio on your computer.
- Starting the Local API from the command line now uses a model you've downloaded, and tells you when you need to download one first. The Local API only ever runs local models.

1.1.6

### Fixes

- Testing the microphone in Settings no longer lowers other apps' volume or causes crackling from the speakers.
- Long dictations are gentler on the audio system, which reduces the chance of glitches while recording.
- Shortcuts made of modifiers only, like Ctrl+Alt, no longer capture the first key for other apps, so Ctrl+C and Ctrl+V keep working everywhere while Glimpse runs.
- Personalization modes start turned off on new installs. Turn on the ones you want in Personalization.

### Improvements

- The Providers screen now shows where each provider gets turned on, with a shortcut to that screen.
- Hovering the ghost and brush icons on a shortcut explains what Temporary and Cleanup do.

1.1.5

### New Models

Glimpse now supports transcribe.cpp, a local transcription engine. This adds support for Qwen3-ASR and a new GGUF version of Parakeet, with optional Neural Engine acceleration on Apple Silicon. Over time if transcribe.cpp integrates well, we will begin moving to completely to that backend, which will unify our entire model selection.

- **Parakeet TDT 0.6B V3 (GGUF)** An alternative to the existing Parakeet model, also available on Windows and Intel Macs. In our M2 Pro benchmark, transcription was over 4× faster with Neural Engine acceleration, excluding model loading time.
- **Qwen3-ASR 0.6B** Supports 30 languages and your custom dictionary, with optional Neural Engine acceleration on Apple Silicon.

### Removed Models

The following models no longer show up for download.

- Whisper Tiny, Base and Medium
- Distil-Whisper Small and Medium
- Q5 and full-precision variants of Whisper Small and Large V3 Turbo

Small is the smallest recommended Whisper, and Large V3 Turbo replaces Medium at the same size. Q8 is near-lossless at half the size of full precision, so the quantization picker now only appears for Large V3. Intel Macs default to Whisper Small Q8.

### Fixes

- Fixed Neural Engine acceleration not taking effect after downloading it for an already-loaded model.
- Fixed shortcuts using Ctrl and Alt together on Windows.
- Fixed Windows shortcuts getting stuck after locking the screen or responding to a permission prompt.
- Hovering over the Windows system tray icon now shows Glimpse's name.


### Improvements

- Reduced the storage needed for Parakeet with Neural Engine acceleration.
- When a model errors while downloading, the error can now be expanded and copied.
- The Models screen now shows cloud and local side by side, with a switch to turn cloud on or off.
- Collapsed sidebar icons show their name on hover.
- Many UI elements have been improved and refined.

---

1.1.4

### Improvements

- After buying, the Account screen now says where your license key is, and activation is more forgiving about what you paste.
- A small celebration appears the first time your dictated words pass certain milestones.
- A few more anonymous categories are reported when analytics is on. Never audio, text or keys. The full list is on the [Analytics wiki page](https://github.com/glimpse-hq/Glimpse/wiki/Analytics).
- If your microphone disconnects while you are dictating, Glimpse stops the recording and saves what it heard to History.
- Failed recordings and transcriptions now report what kind of problem it was, so edge cases can be found and fixed. Only a category is sent, never the error text.
- Some small design refinements to the pill and toasts.

### Fixes

- The image in the news menu no longer flickers in a frame after the rest of the menu.

---

1.1.3

### Improvements

- The news bell now sits inside the account pill on the Home screen, so the top corner is a little tidier.
- Small buttons and menus across Settings, Personalization, Library and the What's New and FAQ windows now share the same corner rounding.
- A lot of code behind the scenes has been cleaned up, so Glimpse should run a little smoother.

---

1.1.2

### Improvements

- The last setup screen now has a hold-to-dictate button, so you can try Glimpse without remembering the shortcut first.
- That practice step now shows your shortcut as keys, and only continues after real words appear.
- The last setup recap uses the same keycaps for your shortcut.

### Fixes

- During setup, picking a model you already have no longer starts a download just to verify it.

---

1.1.1

### Improvements

- New users now get a guided first-dictation practice screen after setup.
- The last setup screen lets you change your model and microphone before you start.
- The Models screen makes switching cloud transcription on and off clearer.
- Starting in the background now uses less memory until you open the app window.

### Fixes

- Quitting while a dictation was still recording no longer freezes the app.
- Automatic local fallback selection now prefers a model that is already installed.
- Turning cloud transcription off now resets a language the local model cannot handle.
- The Settings navigation icon no longer shifts by a pixel after animating on Windows.
- The Account activity chart no longer stretches beyond its intended size in a fullscreen window.
- What's New, the FAQ and the auto-delete confirmation dim the whole window again instead of leaving the sidebar bright.
- Clicking the sidebar with What's New or the FAQ open now closes it, instead of leaving it open over Settings.

---

1.1.0

### Improvements

- Settings now opens inside the main window instead of a floating panel.
- The Account screen shows your dictation statistics.
- You can share those statistics as a picture.
- Right click a personalization mode to rename, duplicate, enable or delete it.
- Auto-update is now on by default. If you already turned it off, it stays off.
- Home can also ask you to rate Glimpse or star it on GitHub, in the same place it asks about the survey. Only one ask appears at a time, and answering or declining removes it for good.
- Entering a license key is clearer, on the setup screen and in Account.

### Changes

- Edit Mode is gone as a separate setting. The Cleanup button on a shortcut now does both: it tidies what you dictate, and rewrites selected text when you speak an instruction over it.
- Setting up a writing model is all it takes to use one. The provider no longer has its own on switch.
- Cloud transcription is now chosen in Models, beside the downloaded ones. Providers still holds the endpoint, key and model.

### Fixes

- Models that show their reasoning no longer paste it in with your words.
- A rate limited writing model is waited out and retried instead of quietly giving up, and one busy moment no longer switches the model off for the next few minutes.
- Glimpse now says what went wrong with the writing model, rather than calling every failure unreachable.
- Renaming or editing a personalization mode no longer reverts a moment later.
- Settings changed while another part of the app reloaded them, such as the Cleanup button on a shortcut, no longer revert.
- Editing a transcript no longer loses the words typed while it was saving.
- Clearing a transcript no longer locks the editor until the recording is transcribed again.
- The personalization list scrolls, so modes past the first few are reachable.
- Member since and Words spoken no longer slide back in each time you open the Account screen.
- Settings opens straight away instead of showing an empty panel first.
- Dialogs now dim the whole window instead of leaving the sidebar bright.
- Fixed the fade above and below the model list showing as white in light mode.
- Fixed the API Server section appearing during a trial and then showing nothing.
- Fixed dropping files to import while Settings was open appearing to do nothing.
- Escape now closes What's New, the FAQ or a confirmation without closing all of Settings.
- The Microsoft Store now lists every interface language included with Glimpse instead of only English.
- A shortcut no longer stops working until you restart Glimpse. If a key release was missed, such as while the screen was locked or another window took over, the modifier stayed stuck.
- Shortcuts on the arrow keys, the navigation keys and F1 to F20 now work on macOS. They could fail if the shortcut was typed in, imported or saved by an older version.
- Pasting no longer leaves Command held down for other apps on macOS.

---

1.0.7

### Improvements

- New Personalization setups now start with app suggestions tailored to Windows or macOS.

### Changes

- Simplified the Home header by removing the date.
- Home asks once, after you have been using Glimpse for a while, whether you will answer a few questions about how you use it. The questions open on the website, your answers are anonymous, and answering or declining removes the line for good. Anonymous analytics record only that the line appeared and which button you pressed, never anything you write on the form.


### Fixes

- Fixed deleting a model in the Microsoft Store version, where it left a red error across the row and kept the model. The same problem could stop library items from deleting.
- Fixed translated auto-delete controls overflowing their settings card on Windows in languages other than English.
- Moved the dataset export options beside the Export button so the full menu stays visible without scrolling.
- Speech and language model provider settings now stay aligned when translated descriptions wrap onto different numbers of lines.
- Personalization modes and their app and website icons now preload before opening the screen, especially on Windows.
- Windows app icons in Personalization now match the size of the fallback placeholders instead of appearing larger.

---

1.0.6

### Improvements

- Your first dictation after setup is faster. The model now loads in the background as soon as it finishes downloading, instead of on your first recording.
- Choosing a model during setup now names the actual models and shows what each one supports, instead of Accurate, Balanced, and Small.
- Glimpse now tells you when a recording was too quiet or had no speech, instead of discarding it without a word.
- The toasts Glimpse shows while you dictate now follow your app language.

### Changes

- Anonymous analytics now count dictations that get discarded before they reach you, and record which dictation shortcut you finish setup on. Both are plain counters with no text, audio, or app names attached. They exist to catch silent failures like the Windows shortcut problem below, which nobody reported because the app simply looked broken. You can turn analytics off any time under Settings, App, and the [full analytics reference](https://github.com/glimpse-hq/Glimpse/wiki/Analytics) lists everything Glimpse sends.

### Fixes

- Fixed the default dictation shortcut on Windows. Alt+Space opens the Windows window menu, so Glimpse never received it. New setups use Ctrl+Shift+Space. If you set Glimpse up before this update, pick a new shortcut under Settings, General.
- Fixed the Usage Analytics box stretching down the page on Windows.
- Fixed the Glimpse icon showing small on a blue square in the Microsoft Store version. (Again I hope)
- Fixed the Glimpse icon looking blurry on high-resolution Windows displays.
- Fixed the export options panel opening off the edge of the window, where it couldn't be clicked.
- Fixed the Dictionary warning appearing when a cloud speech model is selected. Cloud models use your dictionary, so the warning didn't apply.
- Fixed the API start and stop buttons splitting onto two lines in languages other than English.

---

1.0.5

### Features

- There is now a notification menu in the top right to show new updates surrounding Glimpse.

### Improvements

- The recording pill has reduced latency.
- Your account is back in the top right. Click it to open Account.
- Added Spanish language support.
- Improved translations across every supported language.

### Fixes

- Fixed long membership details being cut off on the account card.
- Fixed the app language sometimes switching back after changing Settings tabs.
---

1.0.4

### Features

- Glimpse is now available in Arabic, Dutch, French, German, Hindi, Italian, and Russian. It follows your system language, or pick one under Settings, App.
- Export your recordings and transcripts as audio and text pairs, ready for fine-tuning. Find it under Settings, About. Timestamps are optional.
- Delete all data from Settings, About. Hold the button to erase everything Glimpse has stored and quit the app.

### Improvements

- Video imports on Windows now work out of the box for common MP4, MOV, and WebM files. FFmpeg is only needed as a fallback for less common codecs.
- Microsoft Store installs now include a proper `glimpse` command that stays connected to the Store version.

### Fixes

- Fixed library files sometimes failing to delete on Windows.
- Fixed the Glimpse icon appearing too small with a blue background in Windows.
- Fixed sidebar icons sitting slightly off-center on Windows.

---

1.0.3

### Features

- Added Apple Speech, the transcription built into your Mac. Spoken punctuation and emoji work like system dictation ("comma", "new line", "thumbs up emoji"). Requires macOS 26 on Apple Silicon.
- Added Apple Intelligence as a writing model provider. Requires macOS 26 on Apple Silicon with Apple Intelligence turned on.
- Glimpse is now on the [Microsoft Store](https://apps.microsoft.com/detail/9PJWF4W8V4WG), and it's now the main way to install on Windows. Store installs are signed by Microsoft and update through the Store. Downloads from GitHub keep the built-in updater.

### Changes

- Personality instructions are now in charge of cleanup when a mode matches. 

### Fixes

- Fixed long error messages overflowing the Settings sidebar.

---

1.0.2

### Improvements

- History now loads much faster and stays smooth with thousands of transcripts.
- History search, sorting, and scrolling no longer need to load your entire transcript library at once.
- Reduced unnecessary background work and frontend overhead to make Glimpse feel lighter.
- Settings now save more reliably.

### Fixes

- Fixed numbered lists being cut off in formatted transcripts.

---

1.0.1

### Improvements

- Improved UI stability.
- Improved crash reporting so startup and frontend issues are easier to diagnose.

---

1.0.0

### Features
- You can now install Glimpse with Homebrew: `brew install --cask glimpse-hq/tap/glimpse`. This sets up the app and the `glimpse` command together. Updates still come through Glimpse itself.
- Added OpenRouter as a first class cloud speech provider, with its transcription models listed automatically.
- Library transcriptions can now detect speakers automatically when you use a provider that supports it (like Mistral). Turn on Detect speakers when importing or retranscribing and the transcript gets labeled by who's talking.

### Changes

- Enabled 3rd party STT models now show in the models screen. This replaces the warning.

### Improvements
- Serving models via API to other model providers is smoother.
- The API now automatically adds url prefixes if you forget.
- The CLI commands have been overhauled to be cleaner and show you all options.
- Many UI elements have been tweaked to be cleaner.
- Glimpse can now be auto refocused by searching it up in windows, instead of having to use the tray.
- (Nvidia) Long imported files now fill in their transcript and timestamps as they process, instead of only showing up once the whole file is done.

### Fixes

- Fixed the CLI not being able to use different media formats.
- The models screen now shows which cloud provider and model is active, instead of leaving the name blank.
- Fixed remote speech model lists not loading from some self-hosted servers.
- Fixed Perplexity not working as a language model provider.
- The Custom speech provider no longer defaults to an OpenAI model that may not exist on your endpoint.
- The library will now correctly react to OS level pauses.
- On Windows, license activation links now work when Glimpse is already running, instead of being ignored.
- Fixed a startup crash for some modern CPUs on Windows.

---

0.9.9

### Features

- Added Parakeet Unified (experimental): one English model that handles both fast file transcription and live streaming, so a single download covers what used to take two. It's about a quarter the size of Nemotron Streaming, faster, and adds word-level timestamps.

### Improvements

- The Glimpse command-line tool can now do much more. Beyond transcribing files, you can browse and search your history, import and export library items, manage your dictionary and replacements, switch models, and check status, so you can script Glimpse or build your own integrations (Raycast, alfred, etc.). Run `glimpse --help` to explore, and add `--json` to any command for easy scripting.
- Tidied up model names so it's clearer what each one is.
- Older models can now be marked Legacy. They no longer show up to download, but if you already have one installed you can keep using it.
- You can now open the customer portal to manage your license straight from the account view, even when you're signed out.
- The start of your recordings no longer gets clipped: the mic now warms up as the pill appears, so your first word makes it in.
- Fixed a rare hang where transcription could stall for a while if the app you were in was slow to respond.
- Fixed library items that could come unstuck from their audio after an update.
- Licensing is more reliable behind the scenes.

### Changes

- Nemotron Streaming is now Legacy, superseded by Parakeet Unified. It won't appear to download anymore, but if you already have it installed it keeps working.
- Updated onboarding for a more unified experience.
- Small UI changes.
- Small change to the UI icon for a cleaner look.

### Fixes

- When using a streaming model, it could get mixed with ongoing library transcriptions if being done simultaneously.

---

0.9.8

### Features

- Playing back transcripts in library view now show word-level timestamps. (You will need to retranscribe library items for this to take effect)

### Improvements

- Local transcription is faster: Parakeet and Nemotron now use more performance cores, making them up to 50% quicker.
- Fixed a bug where live-streamed words could be blurred and improved streaming animations.
- The about page now has a new support page, you can export logs here too.
- Glimpse now uses Silero VAD for higher quality noise cancellation.
- You can now say Thank you.

---

0.9.7

### Features

- Added support for using mouse buttons as keybinds.

### Improvements

- The library import modal is now cleaner and supports more options.

---

0.9.6

### Features

- Whisper models can now run on the Apple Neural Engine (ANE) on Apple Silicon Macs, making transcriptions faster and more power-efficient.
- Library overhaul: A new cleaner UI, support for assigning speakers, and better performance.

### Improvements

- Much of Glimpse in this update has been optimized for an even smoother experience :)
- Local Whisper transcription is up to 30% faster after decoder tuning.
- Improved performance and reduced memory use during transcription, especially for longer recordings and cloud speech providers.
- Improved recording pill responsiveness and reduced unnecessary background work while recording.
- Improved History performance when loading recordings or importing transcripts.
- Parakeet now transcribes long recordings in chunks, improving transcriptions past around 5 minutes.

### Changes

- Onboarding setup is down to one question and on Apple Silicon the Neural Engine encoder comes included automatically.
- Distil whisper models are now under experimental (They're not great at following dictionary rules).

---

0.9.5

### Improvements

- The recording pill now moves out of the way when your cursor is near it.
- Models page revision: each model shows its quantization and installed versions are highlighted.
- What's New now renders full Markdown.

### Changes

- Home greetings no longer change based on the day of the week.
- Recordings now stop on their own after 30 minutes.

### Fixes

- The Models screen now updates right away when you install or delete a model, instead of only after reopening Settings.
- Cancelling a model download partway through no longer leaves an empty model folder behind.

---

0.9.4

### Features

- Onboarding is now a quick guided setup: tell Glimpse which language you dictate in and whether to prioritize quality, balance, or size, and it picks and downloads the right local model for you.
- New model browser for choosing local models: search by name, filter by category, and see each model's size and supported languages at a glance. Quantization options (Q5, Q8, Full) are grouped under each model so switching between them is simpler.

### Improvements

- Words spoken on your account card is now a running lifetime total, it counts everything you've dictated and is no longer based on the current amount of transcripts.
- Model downloads are now verified after they finish, so an interrupted or corrupted download won't leave you with a broken model.
- The transcription language list now clearly separates the languages your current model supports from the ones that need a different model.
- Auto Dictionary now works with online transcription providers, not just local models.

### Fixes

- Fixed cancelling a dictation and immediately starting a new one occasionally pasting the cancelled text and glitching the recording pill.
- Fixed the Nemotron Streaming model downloading mismatched files, which left it broken and showing the wrong size.

---

0.9.3

### Features

- Glimpse can now recover recordings if the app closes while you're still dictating, then save them to History when you reopen it.

### Improvements

- Home now has a date header with rotating greetings and today's dictation stats.
- Setting shortcuts now works more like other apps: press the full combo, release all keys to save it, and the result no longer depends on which key you let go of first.
- Transcript history search is cleaner now, with quick sorting and time filters for finding older dictations faster.
- The license card in Settings → Account and onboarding now surfaces plan pricing more clearly, including per-seat Commercial licensing and volume discounts.
- Personalization mode handles long app and website lists better and looks a bit cleaner.

### Changes

- Updated Glimpse Personal pricing: Personal is $24.99, and Commercial licensing starts at $19.99 per seat with volume discounts as your team grows.

### Fixes

- Fixed cancelling a dictation while it's processing sometimes still pasting the text.

---

0.9.2

### Features

- During onboarding, Glimpse can detect Aqua Voice, superwhisper, Wispr Flow, or Handy and import what you want, dictionary words, text replacements, personalization modes, shortcuts, language, launch-at-login, speech models, and past transcripts.

### Changes

- Auto-pause media now works system-wide on macOS and Windows, not just with a handful of apps. In Settings → App you can pause playback completely, duck it to 10%, 25%, 50%, or 75%, or turn it off.
- Glimpse CLI can now be pointed at any whisper models, it is no longer locked to Glimpse specific ones.

### Fixes

- Fixed some modifier-only shortcuts, like Fn or Option, occasionally not responding.
- Fixed HTML-style lists in transcript history showing as plain text.
- Fixed the Transcription Language dropdown in Settings opening behind the Edit Mode section.
- Cleaned up some UI elements.

---

0.9.1

### Features

- If you use Launch at Login, you can now choose to start in the background so Glimpse opens to the menu bar instead of the main window. (#63)
- You can now use online transcription services in Settings → Providers, not just local models.
- When the API server is running, the sidebar shows you it's active along with the address and how many requests it's handled.

### Improvements

- Recording should transcribe a little more accurately.
- Shortcuts should feel easier to set and more reliable day to day.
- The model menu is cleaner now: it shows what Glimpse is using, lets you switch remote speech on or off, and only lists local models you've downloaded.
- Start in background is on by default when Launch at Login is enabled.
- More UI improvements.

### Fixes

- Fixed library error cards being hidden under other cards.
- Fixed website favicons not showing in Personalization.
- Fixed opening What's New from the menu bar before Settings was ready.

---

0.9.0

### Features

- Glimpse Personal is here. Dictation is still free, but the more advanced stuff now has a one-time license so I can keep making this without exploding.
- Local API! You can now start a local OpenAI-compatible endpoint from Settings → Developer → API Server, choose the host/port/model, add an API key, enable CORS, and optionally start it on launch.
- Added an optional `glimpse` command line install from About → Advanced, for using Glimpse from the terminal.
- Added a new Providers tab split from Models, with a fresh new design.

### Improvements

- Account has been replaced with a cleaner license view, including trial status, activation, and buying Personal / Commercial.
- Settings got reorganized into Core, Local, and Developer sections. Models is for speech models only; AI writing has its own Providers tab.
- Auto-delete in Settings → App now lets you choose **Audio** or **Transcripts**, not just local recordings. Audio-only keeps your transcript history; deleting transcripts also removes the audio they reference.
- (i) has been updated to now support email support.
- Redesigned About with Updates and FAQ up front, plus a clearer storage breakdown.
- Small redesign in personalization to look cleaner.
- Improved button rendering across the app for different view sizes.
- Models tab has been redesigned to work better at a glance. (or a Glimpse.. :) )
- Model downloads now use the shared Glimpse Speech model manager. Installs, progress, cancellation, and model metadata should feel more consistent.
- Onboarding now keeps more of your existing setup when finishing, does a better job picking the recommended local models, and has a calmer license step at the end.

### Fixes

- Fixed auto-delete forgetting whether you picked Audio or Transcripts when duration was set to Never, or after closing and reopening settings.
- Fixed the auto-delete dropdowns resizing and scrolling awkwardly when switching between Audio and Transcripts.
- Fixed the home transcription list shifting around while it loads.
- Fixed a bug where the app would resize on startup to large or small.

---

0.8.7

### Improvements

- LLM cleanup has been improved for mid-conversation corrections.
- The pill now has animations and has a different background based on the stage of processing.
- Settings errors now show in the sidebar, so they are easier to find without jumping back to General.
- Shortcut conflicts should feel less weird while editing. Bad shortcuts stay visible until you fix them instead of silently changing.
- Cleaned up a few Settings spacing and text-size issues, especially around shortcuts and permissions.
- Fixed an onboarding bug preventing completion.

---

0.8.6

### Features

- Keybinds can now have temporary mode and cleanup set individually. You can find more in the General settings tab's Shortcuts info button.
- Auto Dictionary: Corrected words are now automatically detected, with prompts to add them to your dictionary.
- Personalization entries now support snippets, allowing you to add dynamic information like {{time}} or {{site}}

### Improvements

- UI refinements
- On supported text fields, capitalization automatically matches previous text.
- Background system commands on Windows run silently now, preventing brief command prompt window flashes.

---

0.8.5

### Improvements

- Keybinds should feel much more reliable, especially with repeated presses and custom shortcuts.
- Settings and personalization should open faster and save more consistently.
- Model changes now save immediately, and recordings keep using the model they started with.
- Media pausing during recordings is more reliable.
- The pill and toast windows behave more predictably without stealing focus.
- AI cleanup has stronger prompt-injection guardrails.
- Edit mode works better in terminals and TUIs.
- Improved Windows key handling and tray behavior.

  0.8.4

### New Features

- Windows support! 🎉🎉

### Improvements

- Improved many UI elements, improving readability and sizing.
- Fixed an onboarding bug.

  0.8.3

### New Features

- Windows support! 🎉

### Improvements

- Significantly improved keybind registration, much more reliable across edge cases.
- Separated usage analytics so they can be toggled independently.
- Some animations have been micro-adjusted to be better.
- Multimonitor users should notice a more intuitive experience.

### Bug Fixes

- Fixed hover states on library and personalization buttons.
- Fixed streaming warning cleanup on Intel macOS.

---

0.8.2

### New Features

- Added a microphone test button in general settings.

### Improvements

- Major onboarding redesign.
- Cleaned up some smaller UI interactions.
- Connecting a new microphone will show up instantly.
- Update FAQ design & info.
- Update What's new design.

---

0.8.1

### New Features

- Launch at Login toggle and OS autostart support!
- Light theme option!
- Search and sorting for transcriptions.

### Improvements

- Large UI overhaul: Light mode, new styles - lots to see!
- Settings: change light / dark mode, enable auto launch.

### Bug Fixes

- Improved microphone permissions handling on newer macOS versions.

---

0.8.0

### Features

- App localization support (English for now)
- Streaming speech transcription with Nvidia Nemotron
- Enhanced keybind customization including function keys
- Input monitoring settings in App preferences

### Changes

- Dictionary & Replacements have been merged into one view.
- Library views have had a small redesign - `_` and `.` in file names are now stripped for cleaner titles.
- Models tab now has a new system models category.
- Media is now unpaused after recording rather than after recording + processing.
- Edit mode is now significantly more consistent.
- UI across the app has been optimized to feel smoother.

---

0.7.5

### Changes

- Changed Github icon to a bug in (i)
- Simplified LLM cleanup, this should make it more consistant.
- Removed pre-release from updater settings (in prep for Windows)
- Many performance optimizations, less ram usage.

---

0.7.4

### Features

- Added remove recordings to automation, you can select how long to wait to remove them.

### Changes

- Small UI tweaks.
- The retry recording button will no longer show, if the recording audio has been removed.
- Improved JSON removal from LLM cleanup (looking at you Mistral)

### Fixes

- Sometimes auto music pausing would not work.
- Text was cut off in some drop down menus.

---

0.7.3

### Features

- Added Auto-pause media in Settings > App to pause playback during transcription.
- Added auto-update in Settings > App - when idle for 10+ minutes Glimpse will auto-update.

### Changes

- Advanced tab has been renamed to App and now includes automations.
- Subtly redesigned some settings menus.
- Toasts now appear for auto-updates only, not manual updates.
- Shrunk the caret size in personalization.
- Added blank spaces in preset personalization.

---

0.7.2

### Changes

- Fully updated analytics, changed from Aptabase to PostHog.
- Advanced settings and onboarding have UI changes to explain and disable anonymous analytics.

---

0.7.1

Spring Cleaning update 🌱
This update was focused on cleaning up internal files and overhauling the organizing of the app, this is mainly in preparation for windows, which is coming soon!

### Changes

- Bumped Glimpse-Speech to 1.0.3 making Whisper even faster.

### Fixes

- A bug where the Language Model dropdown wouldn't open.
- fix `Glimpse quit unexpectedly.` by properly unloading models when force closing the app.
- Fix invisible pill blocking scrolling on other apps.

---

0.7.0

**Note:** Glimpse is moving directories from dev.glimpse.glimpse to com.glimpse.data, this will require anyone updating the app to re-enable permissions for Glimpse, an extra system permission is also prompted to request copying files from the old location to the new one.

### Features

- Apps & websites in personalization now show their icons.
- AI Cleanup and LLM model providers are now separate, allowing you to use features like personalization without using Cleanup.

### Changes

- Removed Moonshine support, as it didn't serve a purpose.
- Glimpse now requires MacOS 14+
- Parakeet V3 now only supports Auto mode.
- Glimpse now uses Glimpse-Speech as the local transcription backend. Whisper transcription is now ~25% faster.
- Turning on AI cleanup now requries a LLM configured first.
- Small UI tweaks across the app.
- Added a copy button to error toasts

### Fixes

- Text would create newlines at end of chunk.
- Capital letters from merged library recordings.
- Dictionary would not apply past 30 seconds on transcription & library.
- Fixed a bug where library item's could be stuck cancelling.

---

0.6.7

### Features

- Added the ability to try pre-release builds. (If you like to test things and sending feedback, this would be a big help!)

### Changes

- Reverted back to the previous hotkey system. This should fix using hotkeys with macros.

### Fixes

- Setting hotkeys should be much less finicky now, recording shouldn't trigger when trying to set hotkeys.
- Many other hyper-niche bug fixes

---

0.6.6

### Fixes

- Fixed Whisper hallucinations where "Thank you." would be added in silent pieces of audio.
- Fixed "An error occurred" errors from happening when spamming the transcribe button too much.

### Changes

- Added a debounce when starting and stopping recordings, this should prevent accidental double taps.

---

0.6.5

### Features

- Added the ability to change text size. (Advanced settings)

- Changed the backend hotkey manager to allow for more hotkey combinations instead of modifier key plus key; support for fn/globe key is still in the works.

### Changes

- Gently reorganized some text and sizing elements.

---

0.6.4

### Features

- Updated the Transcription Language dropdown to show available languages based on the installed model, and what models support which languages if multiple are installed.

**Personalization**

- Personalization modes now support up to 3,000 custom instruction characters with a live counter.

- You can now resize the custom instructions box.

- Holding Shift on a card now lets you quickly delete it.

### Changes

- Redesigned the model download screen and removed AI cleanup from onboarding.

- Updated design of AI Cleanup to fit the app better.

- Updated how some background tasks are run to reduce CPU usage.

### Fixes

- Cleaned up how expanding the sidebar looks in library view to feel smoother.

- Fixed custom instructions getting cut off early after closing/reopening.

- New modes now start with an empty name field when you click to rename.

- Smoothed and cleaned up the Applications/Websites list scrolling so cards keep clear space from the scrollbar.

- Improved search in AI Cleanup window

---

0.6.3

### Fixes

- Fixed "Failed to read chunk" which could happen when downloading models

---

0.6.2

### Features

- Added the ability when tagging a library item to see a list of already existing tags.

- Added the ability in the menu bar to see & copy last transcriptions.

### Changes

- Changed the ordering of the tray menu to match the Glimpse menu

### Fixes

- Fixed a visual bug where opening settings would feel laggy.

---

0.6.1

### Changes

- LLM preflight now runs in the background. If recording with LLM cleanup used to feel delayed, that lag is gone.
- Cleaned up analytics so session length is tracked more accurately. We now record which keybind was used (hold, toggle, smart) and separate active vs background time.
- New background art for the DMG install screen (temporary, still iterating).

### Fixes

- Fixed a visual bug where buttons would shift when opening the overlay.
- Library view hitboxes feel better, tag add jitter is gone, and the `+` button is a touch larger.

---

0.6.0

### Library mode

Added a new Library tab where you can drag files anywhere in the app to transcribe.

- Files can be imported into the app or transcribed from where they are.
- Tag, rename, delete, search, and filter your library items.
- Export transcripts as TXT, MD, SRT, or VTT.
- Retranscribe items with a different local model.
- Using Whisper & Parakeet models you can timestamp speech and play it back with auto highlighting.

---

0.5.5

### Changes

- Made the tray icon slightly smaller to match other apps better.
- Add slight visual fixes across the app for better uniformity.

### Fixes

- Pasting API keys & Endpoints wouldn't work.

---

0.5.4

### Changes

- Improved local transcription reliability for longer recordings by chunking and VAD gating.
- Centralized scrollbar styling for more consistent UI polish.

### Fixes

- Added the ability to cancel in-progress transcription retries.
- Updates whisper prompt, this should make the dictionary perform better
- Removed username from the personality prompt

---

0.5.3

### Features

- When the app is open, you can now use spotlight / raycast to open the main window again without having to reopen it from the tray.

- Added proper mac menu bar options (the top left) allowing you to more easily change model, and adjust other settings.

- Added proper GitHub issue templates, making it easier to report bugs or request features.

### Changes

- Several internal cleanups to keep the code cleaner & slimmer.

---

0.5.2

### Features

- Added model preloading when the hotkey is pressed.

### Changes

- Enhanced accessibility and improved UI consistency across components.

- Clarified edit mode "(i) message" in General Settings.

- Cleaned up padding around the transcription list.

### Fixes

- Added guarding for unadded Appwrite credentials. (Mainly for local dev)

---

0.5.1

### Changes

- Removed animations between pages.

- Redesigned models tab to group by model type, and other QoL changes

### Fixes

- Fixed a bug where the info button would reopen after it was clicked while already open.

---

0.5.0

## New Features & improvements

**Edit Mode:**
You can now use voice commands to edit highlighted text ("Make this more professional"). This can be enabled in settings under 'edit mode' and requires LLM cleanup if on local mode

**Auto unloading:**
Added an idle unloading feature for local models to save your system memory when not in use (5 min).

**Redesigned Toasts:**
Toasts are now fully redesigned to use space better, check for auto updates, and be overall cleaner.

### UI/UX Changes:

- Redesigned Settings and Account views for a cleaner look.
- Updated "What's New" to show history of past releases.
- Onboarding now displays model sizes and includes account confirmation steps.
- Transcription list now has MarkDown support.

### Fixes

- Fixed a bug where toast notifications could cause the app to soft-lock.
- Fixed issues causing duplicate transcriptions and weird whitespace pasting.
- Improved handling for "Smart Press" vs. "Hold" shortcuts so they don't conflict.
- Fixed the startup "blip" and made window expansion smoother.
- Removed all user content (transcripts/responses) from application logs.

### Technical changes

- Switched from MP3 encoding to WAV.
- Switched to Accessibility API for grabbing selected text (with clipboard fallback).
- Pinned `tauri-plugin-aptabase` and `tauri-nspanel` versions.
