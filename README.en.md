<p align="center">
  <img src="docs/images/logo.png" width="128" alt="RustSync logo" />
</p>

<h1 align="center">RustSync</h1>

<p align="center"><a href="README.md">Türkçe</a> · <b>English</b></p>

<p align="center">
  <b>Your own OneDrive for your team's folders.</b><br />
  Keeps the folders you choose in sync with everyone on your team, keeps every version of every file,<br />
  and brings the team together with chat, voice, camera, screen sharing and editing together.<br />
  No server, no cloud: your files travel end-to-end encrypted, straight between your computers.
</p>

<p align="center">
  <a href="https://github.com/Watercityli/rustsync/releases/latest"><img src="https://img.shields.io/badge/version-0.9.110-5b8cff" alt="Version 0.9.110" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%C2%B7%20Linux%20%C2%B7%20macOS%20%C2%B7%20Android-5b8cff" alt="Platform: Windows · Linux · macOS · Android" />
  <img src="https://img.shields.io/badge/core-Rust-dea584" alt="Core: Rust" />
  <img src="https://img.shields.io/badge/UI-Tauri%202%20%2B%20Svelte%205-24c8db" alt="UI: Tauri 2 + Svelte 5" />
  <img src="https://img.shields.io/badge/tests-200%2B%20passing-3ddc97" alt="200+ tests passing" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-usage%20license-8b8fa3" alt="License: usage license" /></a>
  <a href="https://www.patreon.com/cw/ErenGun/membership"><img src="https://img.shields.io/badge/Patreon-support-5b8cff?logo=patreon&logoColor=white" alt="Support on Patreon" /></a>
</p>

<p align="center">
  <a href="https://github.com/Watercityli/rustsync/releases/latest"><b>⬇ Download</b></a> ·
  <a href="#installation">Installation</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="#development">Development</a>
</p>

<p align="center">
  <img src="docs/images/pano.png" width="900" alt="RustSync main screen: folder, sync dial, recent changes and members" />
</p>

> The screenshots show the Turkish interface. Switch the app to English in **Settings → General → Language**.

---

## Why?

Ask OneDrive to share a single project folder and it starts backing up your Desktop, Documents and Pictures too, eats resources in the background, and produces "EREN-PC" copies whenever two people edit the same file. RustSync was written to do the opposite:

- **Only the folders you pick.** It touches nothing else on your computer.
- **No change is ever lost.** Every sync is a version; if two people touched the same line, you see both side by side and choose.
- **The team in one place.** Who's online, who's working on which file, chat and voice, all in the same window.

## Releases

<details>
<summary><b>Show release notes</b></summary>

<details open>
<summary><b>New in 0.9</b></summary>

<details open>
<summary><b>0.9.110</b></summary>

- 🔎 **I/ı in search:** In Files, Deleted and the phone's lists, typing "image" didn't find "Image.png" (by Turkish rules capital I lowercases to ı). Case and i/ı/İ differences are now ignored in search.
- 🔑 **Turkish İ in invite codes:** Typing "İ" or "ı" on a Turkish keyboard dropped that letter and left the code short. It now counts as 1, just like I.
- 📋 **Long pastes on the phone:** On the phone too, pasting text longer than 2000 characters into chat sends it as a text file instead of cutting off the end.
- 📅 **Link date:** A one-time link's expiry date is now written in the app's language, not the system's.

</details>

<details>
<summary><b>0.9.109</b></summary>

- 📁 **Nested folders can't be added:** A folder inside a synced folder (or a parent folder containing one) could be added separately. The same files went into two separate histories and were sent twice, and a file deleted in one could come back from the other. Adding one now says nested folders can't be synced (on the computer and the phone). Folders added before are left as they are.
- 📋 **Long pastes aren't lost:** Pasting text longer than 2000 characters into chat silently cut off the end. The text is now attached to the message as a text file, and you're told.

</details>

<details>
<summary><b>0.9.108</b></summary>

- 🚫 **A broken exclude rule no longer stops the folder:** One broken rule (like `**/{x`) in the "Files not to sync" list kept the folder from loading at startup. The list is shared with the team, so one person's broken rule could stop the folder for everyone. The broken line is now skipped and the rest applies; saving tells you which rule is broken (on the computer and the phone).
- 🌐 **The remaining error messages in English too:** 32 more messages, like receiving a file by link, switching teams, opening File Explorer or the browser, stayed in Turkish with English selected; they're translated now. Titles in the Errors list are translated too.
- 🔕 **No fake update error:** While a new version was being published, "Couldn't check for updates: … platforms" landed in the Errors list for a few minutes (the files upload one after another). That's not an error and is no longer logged.

</details>

<details>
<summary><b>0.9.107</b></summary>

- 🔌 **Settings survive a power cut:** If the computer shut down while a settings file was being written, the file could end up empty or half-written and the app wouldn't open again (with a broken device file it closed without showing any window). Files are now fully written to disk before they replace the old one, and the last good copy is kept as a backup. If one still breaks, the app opens from the backup; if the device file has no backup, your identity is rebuilt from your team profiles so you stay in the team. The broken file isn't deleted, it's set aside. If nothing can recover it, the app no longer closes silently; it says why and where the data folder is.
- 🌐 **Error messages in English too:** 88 error messages from the app's back end, like "locked this file", "the transfer was interrupted" or "you're not in a team", stayed in Turkish with English selected. They're now translated on the computer, in the native window and on the phone.

</details>

<details>
<summary><b>0.9.106</b></summary>

- 🖱️ **Right-click and F5 no longer reload the app:** Right-clicking an empty spot in chat or settings showed the browser's own menu (Back, Reload, Print), and Reload or F5 reloaded the window. That menu and those keys are now off; text boxes and selected text keep their copy/paste menu.
- 🎙️ **Clear message when there's no microphone:** Joining voice with no microphone plugged in said "OverconstrainedError: Invalid constraint". It now says no microphone was found and to plug one in or pick another input.
- 🔤 **Singular and plural in English:** Texts like "1 new errors", "1 members" and "1 conflict(s)" are fixed; 20 texts now read "1 new error" / "3 new errors" by count.
- ⏱️ **Wait time box:** Leaving the folder wait time empty or typing a fraction like 2.5 and pressing Save showed an error. It's now rounded into 3–600 seconds and saved.
- ✏️ **Team name:** Clearing the team name in settings and clicking away left it blank; the old name now comes back. Pressing Enter saved the name twice; that's fixed too.
- 📱 **Tab name on the phone:** The bottom tab said "Files" while its page said "Folders"; the tab now says "Folders" too.
- 🧪 **New sync tests:** Rounds where two devices add, delete and rename files at random at the same time, plus Turkish/emoji names, empty and binary files, now run on every push.

</details>

<details>
<summary><b>0.9.105</b></summary>

- 🕐 **Long chat streaks show the right time:** When the same person wrote for hours in a row, all messages sat in one block with the first message's time. A block now lasts at most 10 minutes, then a new time header starts. Tried with a 5000-message chat: it opens in a second and scrolls smoothly.
- 🧪 **Streaming is tried inside the real app on Windows for every build:** On every push the app starts on GitHub's Windows machine, opens and closes a screen stream with computer sound twice inside itself, then causes an error on purpose. If the app doesn't stay up or the error doesn't reach the Errors log, no release goes out.

</details>

<details>
<summary><b>0.9.104</b></summary>

- 🔣 **Percentages read right in English:** Volume levels and transfer progress were written "%80" in English too, the Turkish way; now "80%".
- 👤 **The English conflict text shows the member's name:** "You deleted this file; Ali changed it" used to say "the other member" in English; now it uses the name.
- 🧹 **Old harmless warnings leave the error list:** Harmless browser warnings that were wrongly saved as errors before 0.9.95 are cleared from the Errors screen by themselves.
- ✂️ **The English sidebar subtitle fits:** "No other members in the team" didn't fit; it is now "No other members yet".

</details>

<details>
<summary><b>0.9.103</b></summary>

- 🌐 **The English main window shows the right text:** Since 0.9.49 some English text in the main window had shifted: some showed the wrong sentence and some stayed in Turkish (for example "Sadece sen"). The cause was a single unquoted key in a translation file; the reader skipped it and every following pair shifted by one. The reader is fixed, and the build now stops if a shift like this happens again. 14 missing translations were added too.
- 📱 **"Geri al" no longer means two things on the phone:** The button that takes back remote control shared its English translation with the window's "Restore" button. It is now "Take back control".

</details>

<details>
<summary><b>0.9.102</b></summary>

- 📱 **The phone remote control hint is readable:** The hint under «Allow remote control» on the Voice screen was squeezed into one line and cut off. It now wraps.
- 🖤 **No black screen when first opening Chat, Activity or Settings:** Right after the computer started or the app updated, the window for these screens loaded slowly. Before, it was brought forward after 4 seconds anyway and you looked at a black window for a while. Now the main window stays until the page has loaded.
- 🧪 **Tests prove conflicts lose no data:** 5 new tests with two real engines check that nothing is lost when two devices change the same line, one deletes while the other edits, one moves a folder while the other edits inside it, and both work while one has been paused for a long time. All pass.

</details>

<details>
<summary><b>0.9.101</b></summary>

- ⏹️ **Stopping a share no longer hangs:** When sharing with computer sound, stopping or switching to another window sometimes waited about 4 seconds while Windows closed the audio connection. Now it stops right away and the audio connection closes in the background.
- 🪟 **The window no longer goes blank:** On Windows, if the browser component inside the window crashed (for example because of the graphics driver while decoding a stream), the window stayed blank until the app was restarted. Now the page reloads by itself and what happened is written to the Errors screen.
- 🕒 **Crashes show the right time:** A crash from the previous run now shows on the Errors screen with the time it happened, not the time of the next start.

</details>

<details>
<summary><b>0.9.100</b></summary>

- 📺 **The phone's stream no longer stays blank on the computer:** The computer's hardware decoder couldn't decode some phones' video; the same error repeated on every key frame and the viewer saw nothing. Now it switches to software decoding after two errors. Same for camera video. The phone's stream size is also set to a size every encoder accepts (a multiple of 16).
- 🧾 **Safer crash log:** If a native crash happens on Windows, the log is written without allocating memory at that moment, so the app closes instead of hanging.

</details>

<details>
<summary><b>0.9.99</b></summary>

- 🛟 **One error no longer closes the whole app:** Before, the smallest error in networking, audio or streaming closed the app without a trace. Now only that job stops and the app stays open. If something still crashes, what happened is written to the Errors screen (on Windows native crashes too, with the part it happened in), and it shows there on the next start even if the app closed.
- 💥 **Fixed the crash when starting a stream:** While sharing the screen with computer sound, the app accidentally asked Windows to free a small piece of data that was ours. This corrupted memory and the app closed suddenly during the stream or when stopping it. Tested on a Windows machine by opening and closing stream sound and video at the same time. Some commands could also close the app when they tried to start background work on the window thread; that is fixed too.
- 🔊 **The phone's sound goes into the stream too:** When sharing the phone's screen, what plays on the phone (video, games, music) also goes to viewers. Android 10 and later. Voice chat isn't mixed in, so there's no echo. Apps that don't allow capture aren't heard.
- 🛡️ **Play Protect should no longer block the install:** The accessibility permission needed to let someone control the phone moved out of the main app into a small add-on (RustSync Kontrol). Play Protect blocks apps installed from the internet that ask for it. To allow control, install the add-on with «Get add-on» on the Voice screen and turn it on in Accessibility.

</details>

<details>
<summary><b>0.9.98</b></summary>

- 🧠 **No memory spike with big files:** If a folder had a file of hundreds of MB, opening Activity, History or Recent changes read the whole file into memory to count lines; with a 400 MB file the app used 1 GB. Big files now only have their size checked, and memory stays at 270 MB. Files brought back by selective sync, or reverted for a viewer, are no longer read into memory just to compare them.

</details>

<details>
<summary><b>0.9.97</b></summary>

- ☑️ **Checkboxes match the dark theme:** The selection box in Deleted and the "don't ask again" box were the browser's white boxes; they now look like the main window's checkboxes. Switching between folder tabs also no longer moves the header buttons by 10 px on some screens (on Linux).

</details>

<details>
<summary><b>0.9.96</b></summary>

- 💬 **Quickly sent messages stay in order:** Messages sent within the same second could show up out of order after reopening the app (5, 7, 6). They now stay in the order they were written. Chat also stays at the bottom when the window gets smaller, so the latest messages aren't hidden.

</details>

<details>
<summary><b>0.9.95</b></summary>

- 🔴 **No more false "new error" alerts:** Since 0.9.92, a harmless browser warning from fitting the folder tabs landed in the error log and showed a red "1 new error" at the bottom right. It no longer does. Activity and History now also sort files like File Explorer (not2 before not10).

</details>

<details>
<summary><b>0.9.94</b></summary>

- 🪟 **No blank screen on the first switch:** When opening a folder's Files or History tab, chat or settings for the first time, the main window hid before the new one was drawn, leaving no window on screen for about 300 ms. It now hides once the new screen is drawn. The Linux crash fix for window switching also got a second safeguard.

</details>

<details>
<summary><b>0.9.93</b></summary>

- 🔢 **Files are sorted like in File Explorer:** The file list used plain letter order: not1, not10, not11, then not2. Numbers are now sorted as numbers (not1, not2, … not10), so "Chapter 2" comes before "Chapter 10". The same goes for the phone and for browsing team folders.

</details>

<details>
<summary><b>0.9.92</b></summary>

- 🗂️ **All folder tabs are visible:** With the member panel open, the "Deleted" tab was cut off on the right. Tabs now tighten their spacing when they don't fit. Also, going from a folder's General tab to Files moved the header buttons 10 px to the left; they now stay put. The auto sync switch also looks the same on both screens.

</details>

<details>
<summary><b>0.9.91</b></summary>

- 🪟 **The sidebar and top buttons no longer shift when opening chat:** Going from folders to chat, settings or activity made the "Share folder" button, the voice channel box and the top-right buttons and the member panel move a few pixels and change shape, which made it feel like one window closed and another opened. Both screens now match exactly.

</details>

<details>
<summary><b>0.9.90</b></summary>

- 🪟 **The window no longer disappears on Linux when going from chat back to folders:** Switching between chat and folders could sometimes leave no window on screen, as the main window never came back. The cause was the two window libraries on Linux mixing up their X error handlers; fixed. Windows wasn't affected.

</details>

<details>
<summary><b>0.9.89</b></summary>

- 🎙️ **"Stereo Mix" is no longer picked as a mic:** When a mic was chosen automatically or suggested, devices that record the computer's own sound (Stereo Mix, virtual cables) could be candidates; if picked, others would hear everything you hear. They now come last, and devices named as microphones are preferred.

</details>

<details>
<summary><b>0.9.88</b></summary>

- 🎧 **Your computer's mic is used while a Bluetooth headset is connected:** If the microphone is left on "Default" and Windows' default mic is the Bluetooth headset's (Windows often does this when the headset connects), another mic is now used when one exists, so the headset stays stereo and clear. When you join voice the app says once which mic it's using. Anyone who wants the headset mic can pick it under Input device in voice settings; a mic you pick is always used as is.

</details>

<details>
<summary><b>0.9.87</b></summary>

- 🎧 **Bluetooth headsets no longer turn muffled in voice:** When the chosen mic couldn't open, the app tried the next one, which was sometimes the Bluetooth headset's own mic. Opening that mic makes Windows switch the headset to phone mode, so games, music and voices sounded muffled and mono. The headset mic is now the last resort. If it really is the one in use, the app says so once when you join, and Voice settings checks the mic actually in use (not just the selected one) and suggests another.

</details>

<details>
<summary><b>0.9.86</b></summary>

- 🖥️ **Screen sharing no longer freezes on moving content:** Desktop screen sharing encoded every frame as a full frame while scrolling, watching video or gaming. Measured on 1080p scrolling text, the bitrate went past ten times the target (about 66 Mbit/s), and when the network couldn't keep up the stream froze. The encoder now sends only what changes on moving content: the same scene stays at the target rate (about 4 Mbit/s) and looks much sharper, and still text is sharper too. A test now guards against this.

</details>

<details>
<summary><b>0.9.85</b></summary>

- 🎙️ **The push-to-talk key no longer changes by itself:** If you pressed "assign key" in voice settings and switched tabs without pressing a key, the app kept waiting; the next letter you typed in chat became the push-to-talk key and was swallowed. Now assigning stops when the screen closes or you click elsewhere.

</details>

<details>
<summary><b>0.9.84</b></summary>

- 💾 **Faster restores and viewer reverts:** When putting a file back to the team's version (reverting a viewer's change, or bringing a file back with selective sync), the file on disk was read in full and compared even when its size already differed. Now it isn't read at all in that case.

</details>

<details>
<summary><b>0.9.83</b></summary>

- 🎬 **Selective sync no longer freezes on big files:** The "keep on this computer" screen loaded each whole file into memory just to show its size, so a folder with large videos froze the screen for seconds and used a lot of memory. Now only the size is read.

</details>

<details>
<summary><b>0.9.82</b></summary>

- 📱 **Phone streams may flow more smoothly:** On Android 11 and later the phone's encoder is now asked to hand out each frame right away; some phones held several frames and released them in bursts, so viewers saw a choppy stream.
- ⚙️ **History size in Settings no longer holds up sync:** Measuring a folder's history size in Settings no longer makes sync wait.

</details>

<details>
<summary><b>0.9.81</b></summary>

- 🕘 **Lighter sync with History open:** With the History screen open, every sync recomputed the diffs of the last 200 versions. Now only the new versions are added on top; when that can't be done safely (for example after a merge) it reloads as before.

</details>

<details>
<summary><b>0.9.80</b></summary>

- 📈 **Lighter Activity screen:** The Activity screen shows the last 7 days, but it computed the full diff with line counts for 400 versions in every folder and then threw the older ones away, again on every sync while open. Now versions older than 7 days are skipped without computing anything, and the work no longer blocks the thread that runs sync.

</details>

<details>
<summary><b>0.9.79</b></summary>

- 🍎 **The folder page on Mac no longer churns the disk either:** The 0.9.78 fix now covers the Mac folder page too; the size is measured at most every half minute instead of on every change.

</details>

<details>
<summary><b>0.9.78</b></summary>

- 💾 **No needless disk churn in big folders:** With a folder's General page open, every change (every few seconds while editing) walked the whole folder and its history to measure the size, and sync had to wait meanwhile. Now the size is measured at most every half minute and never holds up sync.

</details>

<details>
<summary><b>0.9.77</b></summary>

- 🔋 **Idle CPU while in the tray:** With the window closed to the tray, a long transfer kept refilling the invisible window on every event. Now nothing is drawn while it's hidden, and it updates once when you open it.

</details>

<details>
<summary><b>0.9.76</b></summary>

- 💬 **Opening the chat is lighter:** In a long chat every image and voice message was read from disk and sent to the window as soon as the chat opened. Now each attachment loads when it's about to come into view.

</details>

<details>
<summary><b>0.9.75</b></summary>

- 📱 **Team rules readable on small phones:** On narrow screens the "Members can invite" label could be cut off next to its switch. It now wraps to a second line.

</details>

<details>
<summary><b>0.9.74</b></summary>

- 📱 **Late messages land in the right place on the phone:** A message written while someone was offline was added at the bottom when it finally arrived, mixing up the order and the day separators. Now it goes into its place by time, as on the computer.

</details>

<details>
<summary><b>0.9.73</b></summary>

- 💬 **Chat stays where you're reading:** On the computer the list jumped to the bottom whenever someone wrote while you read older messages, and after 1000 messages it stopped scrolling down for new ones at all. On the phone, reacting to or editing an old message jumped to the bottom if the last message was yours. Now it only scrolls down if you're already at the bottom or you sent the message.

</details>

<details>
<summary><b>0.9.72</b></summary>

- 🎞️ **The picture recovers faster after a bad frame:** When the decoder failed while you watched your own stream, the whole connection was closed and reopened and the clean frame that arrived was thrown away; now only the decoder is rebuilt and that frame shows at once. When watching a screen or camera, a late error from an old decoder no longer closes the new one.
- 📱 **Calmer full screen on the phone:** Every status update sent Android a needless full-screen and orientation request; now it goes only when the orientation really changes.

</details>

<details>
<summary><b>0.9.71</b></summary>

- 📱 **A restarted stream no longer stays black on the phone:** If someone stopped sharing while you stayed on the stage for the cameras, and then started sharing again, the screen box came back but stayed black. The stream now reopens by itself.

</details>

<details>
<summary><b>0.9.70</b></summary>

- 🔋 **The main window uses less CPU during transfers:** The spinning "loading" ring was redrawn on every screen refresh (more than 60 times a second), so the window kept working for nothing during long transfers. It now turns in about 22 steps a second, with no visible difference.

</details>

<details>
<summary><b>0.9.69</b></summary>

- 📷 **Camera and watching your own stream don't get stuck:** When the picture broke, the camera asked for a full frame only once; if that request was lost, the picture stayed frozen for a few seconds. When watching your own stream, the request went to the wrong place (the person you were watching). Now both keep asking until answered, and for your own stream the request goes to your own encoder.

</details>

<details>
<summary><b>0.9.68</b></summary>

- ⚡ **Freshly saved files aren't read again on every scan:** A file sent right after being saved (say, a big video) was read and checked from scratch on every later scan. Now that check is remembered after the first time.

</details>

<details>
<summary><b>0.9.67</b></summary>

- ⚡ **Lighter scans in big folders:** A folder scan made one extra disk query for every file; now it makes one per scan. This shows in folders with hundreds of thousands of files.

</details>

<details>
<summary><b>0.9.66</b></summary>

- 🛡️ **Edits on USB drives aren't missed:** On disks that round times to 2 seconds, like FAT32, quickly changing a file twice at the same size could hide the second change. Files changed in the last few seconds are now always read again.
- 🖼️ **Fewer broken frames in streams:** When your computer or phone was busy and skipped a frame of the stream you were watching, the following frames were drawn on a missing piece, so the picture looked smeared and shifted until the next full frame. Now those in-between frames are skipped and a new full frame is requested right away: a short pause instead of a broken picture. Cameras work the same way.

</details>

<details>
<summary><b>0.9.65</b></summary>

- 🗂️ **All folder tabs are visible:** At the smallest window size the last **Deleted** tab was cut in half; the tabs are a little tighter now and all fit. If they still don't, the mouse wheel scrolls them sideways.

</details>

<details>
<summary><b>0.9.64</b></summary>

- 📱 **The Team page on phones looks right:** The version history choices (All, 3, 5, 10, 25, 50, 100) wrapped onto two lines on narrow phones, leaving "100" alone underneath; they now fit on one line.

</details>

<details>
<summary><b>0.9.63</b></summary>

- 💤 **Sync starts right after the computer wakes up:** On wake, the network is refreshed, the other members are told right away, and auto-synced folders pick up what they missed while asleep; before, this could take up to a minute.

</details>

<details>
<summary><b>0.9.62</b></summary>

- 📱 **The phone shows as online as soon as you open it:** When the app comes back from the background or the network changes, the phone tells the other members right away, and waiting changes go back and forth immediately.

</details>

<details>
<summary><b>0.9.61</b></summary>

- 🎙️ **Joining or leaving the voice channel shows up right away:** Other members are told immediately when you join or leave; before, they sometimes saw it 5 seconds late, and the voice connection was set up that much later too.

</details>

<details>
<summary><b>0.9.60</b></summary>

- 🧹 **The folder no longer flashes "connection lost":** When two devices start syncing at the same moment, one drops the other's connection and keeps its own session; the dropped side used to treat that as an error and briefly showed the folder as failed. Now it shows "syncing", then synced.

</details>

<details>
<summary><b>0.9.59</b></summary>

- ⚡ **The first connection to a new member is made right away:** Once a new member's address is learned from the other members, the connection is retried; before, they counted as "offline" until the next round. In tests, the first file after joining a shared folder now arrives in about 0.3 seconds.

</details>

<details>
<summary><b>0.9.58</b></summary>

- 🚀 **Files arrive much faster after joining a shared folder:** When the joining and sharing devices tried to connect to each other at the same moment, both connections dropped and retried with growing waits, so the first files came 10-20 seconds late. Now one side waits while the other sends, and joining is announced to the other members right away.
- 🧹 **The folder no longer flashes an error:** It no longer tries to sync with a member who isn't in that folder (which showed an "early eof" error); it first asks which folders that member is in.

</details>

<details>
<summary><b>0.9.57</b></summary>

- 🧠 **Warm-up no longer holds memory for nothing:** If the mouse just passes over the menu or the tabs, no screen gets prepared in the background; it starts once you pause there.
- ⚡ **Streams and voice are a bit lighter:** A new text decoder is no longer created for every video frame and audio packet, so there's less garbage collection, especially when watching on a phone.

</details>

<details>
<summary><b>0.9.56</b></summary>

- 📱 **Phone stream turns with the phone:** When you share your phone's screen and turn the phone sideways, the stream no longer stays upright; viewers see the landscape picture at full size, and remote-control taps land in the right place.

</details>

<details>
<summary><b>0.9.55</b></summary>

- ⚡ **More screens warm up ahead:** The **Voice channel** row in the left menu and a folder's **Files**, **History**, **Conflicts**, **Downloaded to this computer**, **Excluded** and **Deleted** tabs now also start getting ready in the background when you hover them, so they open without waiting.

</details>

<details>
<summary><b>0.9.54</b></summary>

- 💬 **Long chats open faster:** For every reply quote the replied message was searched through the whole list; in chats with hundreds of messages opening and redrawing on each new message slowed down. It's now looked up from a one-time index (on computer and phone).
- ⚡ **Smarter warm-up:** If the screen you hovered is already being built, clicking it no longer switches screens a second time; it just comes to the front.

</details>

<details>
<summary><b>0.9.53</b></summary>

- ⚡ **Chat opens fast the first time too:** Hovering **Chat**, **Activity** or **Settings** in the left menu starts building that screen's window quietly in the background, so it's usually ready by the time you click. If you don't click, it closes after 10 minutes. This warm-up is off in low-memory mode.

</details>

<details>
<summary><b>0.9.52</b></summary>

- 🪟 **Switching screens feels like one window:** Opening chat, settings or the voice screen looked like one window closing and another opening. Now neither window closes; it's hidden and waits, so coming back is instant instead of being built from scratch. Windows' open/close animation is off for these windows, and the new screen comes to the front once it's ready, so there's no white flash or desktop in between. A hidden window that isn't used for 10 minutes closes to give memory back (in low-memory mode it closes right away as before).
- 📱 **Phone screen aspect:** When sharing a phone's screen the navigation bar wasn't counted, so the picture's aspect was slightly off and remote taps could land a little off. The real screen size is used now.
- 🧹 **Main area fade removed:** The fade added in 0.9.50 so cards softly disappear at the top while scrolling could also clip dropdowns, the right-click menu and confirmation windows at the edge of the main area. It's gone.

</details>

<details>
<summary><b>0.9.51</b></summary>

- 🔊 **Screen share audio:** When you share your screen from the computer, whatever is playing (games, videos, music) now goes to the people watching too. The picker has a **Share computer audio too** box, on by default. RustSync's own sound (voice channel, notifications) isn't captured, so people in the channel don't hear themselves echoed. Only the people watching the stream hear it, played as a separate source. For now on Windows 10 (2004) and later; a phone doesn't send its own audio but hears it while watching.
- 📱 **Remote control for phones:** While a phone shares its screen, the person you allow can now tap, scroll and type on it (right click is Back). Turn on "RustSync remote control" once in Android's **Accessibility** settings and switch on **Allow remote control** on the voice screen; both are off by default. If someone asks for control while you're in another app, you get a notification; allow or decline in RustSync. "Don't ask again" and **Take back** work like on the computer.

</details>

<details>
<summary><b>0.9.50</b></summary>

- 🎞️ **Screen share no longer freezes:** Switching windows while sharing made the stream stutter. There were three causes and all three are fixed: Windows' browser engine (WebView2) slowed the RustSync window down when another window covered it, now it doesn't; the big frames that come when the whole screen changes filled the small send queue, which is now twice as long; and if the network still can't keep up, the encoder lowers the bitrate right away and slowly raises it again after 3 calm seconds. So instead of freezing it gets a bit blurry for a moment and recovers. Keyframe requests are now repeated while the picture is waiting.
- 📱 **Phone sharing:** The phone's own screen share now encodes at a constant bitrate (on phones that support it) that also adapts to the network, so it doesn't freeze on Wi-Fi. Watching a phone's portrait screen on the computer showed only the top half; now the whole screen fits with its aspect ratio kept.
- 🧩 **Picture glitches:** When watching your own share and the decoder fell behind, in-between frames were dropped and later ones decoded, which smeared the picture. It now waits for a clean keyframe.
- ⚙️ **Settings fixes:** Dropdowns like voice quality didn't open on click on some Windows PCs; all dropdowns are now the app's own (arrow keys, Enter and Escape work). The switch knob in "Control without asking" overlapped its label, fixed. Cards fade out softly at the top when scrolling instead of being cut sharply.

</details>

<details>
<summary><b>0.9.49</b></summary>

- 📲 **Chrome when the phone update won't install:** On some phones (Eren's Samsung) tapping **Install** didn't open the installer. Now Android's installer, the older install request and finally opening the APK in Chrome are tried in turn; Chrome downloads it and tapping the notification installs it. The update window always has a **Download with Chrome** button too. If installing still fails, the window shows why. The real cause was found and fixed too: the app's own file-sharing setup (FileProvider) never made it into the APK, because Tauri's template already had one and we skipped ours when we saw it. That also broke opening a phone file in another app; that works now as well. If you're on 0.9.46 or 0.9.48, install this version by hand once: download `RustSync-Android.apk` under the latest release on GitHub in Chrome and open it; no need to uninstall.
- 🎙️ **Join voice even when another app has the mic:** On the computer, joining voice while Discord or a browser call held the microphone showed "Couldn't open the microphone" and didn't join at all. Now the mic is tried with looser settings, the default device and the computer's other microphones in turn. If none opens you still join and hear everyone, your name shows **listening**, and the mic is retried every 3 seconds in the background; once it opens you're talking again on your own.

</details>

<details>
<summary><b>0.9.48</b></summary>

- 📷 **Cameras fixed:** Sometimes only the person who turned on a camera could see it; nothing was drawn on anyone else's screen (the camera tile was left unattached when it opened before the watch list). Everyone sees it now. Quality went from 640x360 to 960x540 at 30 fps. On the phone, cameras now show uncropped in big tiles; tap one to enlarge it.
- ⛶ **Full screen on the phone:** While watching a screen, controlling, or looking at cameras, the button at the top right goes full screen: bars hide and the phone turns sideways for a landscape screen. In full screen the keyboard and exit buttons sit in the corner.
- 🔓 **Control without asking:** People you pick under **Settings → Voice and microphone → Control without asking** aren't asked about when they want to control your screen; control goes to them right away. **Don't ask again for …** in the request window does the same. The banner still shows and **Ctrl+Alt+Esc** still works.
- 🎞️ **Smoother screen sharing:** The encoder no longer drops frames in busy scenes, uses more CPU cores, and the bitrate went up a bit. On the viewer side, short hiccups no longer freeze the picture while waiting for a key frame.
- 💬 **Chat:** On the computer, right-clicking a message opens the same menu as on the phone: quick reactions, **Reply**, **Copy**, **Edit**, **Delete**. The phone's long-press menu gained **Copy**. A replied-to message now shows with a stripe in the writer's color, their name and up to two lines of text; tapping it jumps to the original and flashes it.

</details>

<details>
<summary><b>0.9.47</b></summary>

- 📱 **The phone shares its screen:** While in the voice channel, **Voice → Video → Share my screen**. Android opens its own permission window; pick the whole screen or one app. Computers and other phones watch it just like a computer screen. While sharing, a notification stays in the status bar and its **Stop** works too; leaving the voice channel ends the share. The phone can't be remote-controlled, so people watching a phone's screen don't see **Request control**.
- ✍️ **Editing together on the phone:** In a folder downloaded to the phone, a text file's **⋯** menu has **Edit together**. You join the same document as the computers; even if you type at the same time no letter is lost, and the file saves itself. **Undo** and **Redo** are at the bottom, and who's in is shown at the top. With the viewer role it opens as **Watch live**.
- 🔄 If the phone has 0.9.46, this version comes from inside the app: tap the version pill at the top.

</details>

<details>
<summary><b>0.9.46</b></summary>

- ⬆️ **The phone updates itself:** When a new version is out, the version pill at the top of the phone changes to something like **v0.9.46 → v0.9.47**. Tap it: the APK downloads with its progress shown; before installing, the package name, version and signature are checked against this app, then Android's own installer opens. Your team, folders and settings stay. **Check for updates** at the bottom of the **Team** tab checks by hand. Install this version by hand once; later ones come from here.
- 🖐️ **Smoother remote control from the phone:** Instead of clicking the moment your finger lands, a tap now clicks when you lift; a long press is a right-click and touch and drag is a drag. Two-finger scrolling also works sideways now, and spreading two fingers zooms in (to hit small buttons easily); **Fit** goes back. Two quick taps count as a double-click on the computer.
- ⌨️ **Keyboard from the phone:** While in control, tap **Keyboard** and type with the phone keyboard. Letters go regardless of the other computer's keyboard layout; ç, ş, ğ and emoji come out as they are. The bar on top has Esc, Tab, Ctrl, Alt, Del and arrows; tap Ctrl then type **c** for Ctrl+C. Typed text needs 0.9.46 on the computer too.
- 🔗 **One-time links on the phone:** A downloaded file's **⋯** menu has **Send with a link**, and the links you sent are in the folder's **⋯** menu. Receive a link with **Files → Receive a file by link** (on the start screen if you're not in a team); the file is verified byte for byte, then open or share it.
- 🐞 **Fix:** The phone said "folders sync while the app is open" even with background sync on; it now matches the setting.

</details>

<details>
<summary><b>0.9.45</b></summary>

- 🏷️ **Version always on top:** The version you are running now always shows in the top bar, on the computer and on the phone. When an update comes, the same spot shows "v0.9.45 → new version ready", the percentage while downloading and the state while installing. The phone setup screen shows it at the top right too.

</details>

<details>
<summary><b>0.9.44</b></summary>

- 🪟 **Window buttons as before:** Minimize, maximize and close at the top right are small pill buttons inside a rounded capsule again; close turns red on hover.
- 😀 **New reaction picker:** The bar above a message has three quick reactions plus the full picker; reply, edit and delete are matching line icons now. The picker is grouped (faces, hands, hearts, work & symbols) with your recently used ones on top. Reactions you gave are marked, a new reaction pops in, and the small button next to reactions adds one too. On the phone, a long press shows big quick reactions and **+** opens the same picker.

</details>

<details>
<summary><b>0.9.43</b></summary>

- 📱 **Background sync on the phone:** Phone folders keep syncing while the app is closed (even after swiping it away from recents). Android shows this with a small RustSync notification. Turn it off in **Team → This phone → Sync in the background**. Android 15 and later allows at most 6 hours a day for this; after that it waits until you open the app.
- 📶 **Wi-Fi only:** On mobile data, folders wait for Wi-Fi by default (chat and voice don't). Picking **Sync over mobile data** in the folder's **⋯** menu first tells you how much will download and asks. With **Wi-Fi and mobile data**, small downloads happen by themselves and bigger ones (above 10 MB, 50 MB, 200 MB, or always) are still asked about. Opening a big file on mobile data asks the same.
- 👁️ **Viewer role:** The owner can make someone a **Viewer**: they look at and sync files but can't change them. This is enforced by the engine, not just the app: no device in the team accepts a viewer's changes, they can't upload from the phone or write while co-editing. A viewer's files are read-only; if they change one anyway, it goes back to the team's version and their edit stays next to it as a "(senin değişikliğin)" copy.
- 🎚️ **Adjustable role permissions:** In **Team → What can roles do?** the owner turns changing files, sharing folders, locking files and writing in chat on or off for viewers, members and admins. Existing teams work as before (the defaults are the same).
- 🔳 **Invite by QR:** The invite window now shows the code as a QR too. On the phone tap **Join with invite → Scan QR** and point the camera at it; no need to type the 5 boxes.

</details>

<details>
<summary><b>0.9.42</b></summary>

- 🖥️ **Watch screens on the phone:** While in the voice channel, tap **Watch** next to someone sharing their screen in the **Voice** tab to watch it on the phone.
- 📷 **Camera on the phone:** See other people's cameras; **Turn on camera** sends the phone's camera to the team (it asks for permission the first time).
- 👆 **Remote control from the phone:** If the person you're watching allows it, **Request control** lets you use their computer with your finger: a tap is a click, a drag is a drag, a two-finger swipe scrolls. Keyboard keys aren't sent from the phone.
- 🗑️ **Deleted files:** The folder's new **Deleted** tab shows every file deleted in that folder that's gone now, with who deleted it and when. **Restore** puts it back as it was before deletion; you can select several and restore them at once. On the phone it's in the folder's **⋯** menu.
- 🔎 **File search across folders:** Type part of a file name in the **Ctrl+K** box; matching files in all folders appear under **Files**, and picking one shows it in File Explorer. On the phone, the box at the top of the **Files** tab searches the folders on the phone.
- 🖼️ **Image changes:** When an image changed in history, its old and new versions show side by side; **Overlay** lets you compare with a slider. On the phone too, in the image's version history.
- 🚦 A folder's **Excluded** rules can be edited on the phone; **Team → This phone** has a speed limit for upload and download.
- 🔕 **Do not disturb:** Silence chat and sync notifications for 1 hour, 3 hours, until tomorrow morning or until you turn it off; meanwhile you only hear about @mentions. **Settings → App** or Ctrl+K; on the phone **Team → This phone**. On the phone, new messages now show a short notice when you're outside the chat tab.

</details>

<details>
<summary><b>0.9.41</b></summary>

- 📲 **Real folder sync on the phone:** The phone now joins folders like a computer. In **Files**, tap **Download** next to a folder, pick the subfolders you want, and they come to the phone; files you add, change or delete on the phone go to everyone, and other people's changes come to the phone.
- ➕ **Add, delete and rename from the phone:** In a folder on the phone, add from the gallery or files with **+**; an existing file is never overwritten, a taken name becomes "name (2)". A file's **⋯** menu opens it in another app, shares it with Android's Share menu, and shows version history, rename and delete.
- 🕘 **History and restore on the phone:** Folder history and file versions, with line-by-line changes for text files. **Restore this version** deletes nothing; a deleted file comes back as it was before deletion.
- ⚖️ **Conflicts on the phone:** If the same file changed in two places, pick **Mine / Theirs / Both** for each file.
- 📦 **On this phone:** Choose which subfolders stay on the phone; you can delete the phone copy of what you untick to free space, it isn't deleted in the team. Any unsaved edit on the phone is saved as a version before deletion.
- 📁 **Share a folder from the phone:** Create a new folder on the phone and share it with the team.
- 🔒 Files can be locked and unlocked on the phone too (the file's ⋯ menu); a locked file shows who locked it.
- ⏸️ Sync can be paused on the phone too, for an hour or until you resume.

</details>

<details>
<summary><b>0.9.40</b></summary>

- 📱 **Create a team from the phone:** The phone's start screen now has **Join with invite** and **Create team**. A team you create on the phone is owned by the phone; add computers and other phones with an invite code.
- 🔑 **Invite from the phone:** **Invite** in the **Team** tab creates the same RS code as on the computer (2 minutes, single use, time left shown in a ring). Copy it or send it with Android's **Share** menu to WhatsApp, Telegram or SMS.
- 👥 **Team management on the phone:** Members' roles and join dates are shown. Tap a member to **Make admin**, **Demote to member** or **Remove from team**, depending on your role. The team name, "Members can invite" and the number of kept versions can be changed from the phone too.
- 🔎 **Chat search on the phone:** The magnifier at the top right of chat searches the whole history; tap a result to jump to the message.

</details>

<details>
<summary><b>0.9.39</b></summary>

- ⎋ The invite, version history, send-by-link and receive-by-link windows, and the enlarged image in chat now close with Escape; before, you had to click inside them first.

</details>

<details>
<summary><b>0.9.38</b></summary>

- 🛠️ **Folder menu works:** On the light screen, the options in a sidebar folder's ⋯ menu (Sync now, Open folder, Auto sync, History, Excluded, Folder settings, Remove) did nothing when clicked; now they work.
- ⌨️ Ctrl+Shift+1–9 switches between teams on the light screen too.

</details>

<details>
<summary><b>0.9.37</b></summary>

- 🎧 **Voice buttons on the light screen:** While in the voice channel, the sidebar has buttons to mute your mic, mute sound and leave the channel, so you no longer have to switch to the voice screen. Ctrl+Shift+M toggles the mic too.
- 🧹 Leaving the channel from the light screen also closes the voice window waiting in the background, so the memory comes back.
- 🗂️ Opening "version history" from Explorer's right-click menu no longer flashes the main window first; the history screen comes straight up.
- 📍 Screens opened while the app is in the tray now open where the window last was.

</details>

<details>
<summary><b>0.9.36</b></summary>

- 🎯 **No jump when switching:** Going between the native and web screens no longer shifts the sidebar, title, tabs or buttons; both screens line up.
- 📏 **Narrow window:** When the window gets narrow the members panel closes by itself, the folder header buttons move to a second line, cards stack and tabs scroll; nothing overlaps.
- 👥 If you closed the members panel, it stays closed when the screen changes.
- ⌨️ **Shortcuts:** The light native screen now handles Ctrl+K for the command palette, Ctrl+Enter to sync, Ctrl+, for settings and Ctrl+1–4 for screens. The search box said "Ctrl K" but it did nothing before.
- 🧾 In History's file details the buttons wrap in narrow space, so "Restore this version" is no longer cut off.

</details>

<details>
<summary><b>0.9.35</b></summary>

- 📂 **Drag and drop onto the native window:** Dragging a folder onto the native window shows the "Drop to share with the team" overlay, and dropping shares the folder with the team. Earlier versions said so but it didn't work in the native window.
- 🎧 **Join the voice channel in one click:** Pressing "Join" in the native window now takes you straight into the channel; no second press needed.
- ↩️ Closing the invite, command palette, error log or version history goes back to the light native screen.
- 🟢 On web screens, folders' status dots show the right color right away instead of staying gray until the next change.

</details>

<details>
<summary><b>0.9.34</b></summary>

- 🪟 **One window:** Clicking Chat, Activity, Settings or another tab of a folder in the native window no longer opens a separate window; the screen changes in place, at the same position and size. Going back to Folders or a folder's Overview tab switches back to the light native screen.
- 🧭 The sidebar and members stay on web screens too, so the app looks the same on every screen.
- 📍 If you moved or resized the window, its position and size are kept as you go between screens, and it reopens in the same place from the tray.

</details>

<details>
<summary><b>0.9.33</b></summary>

- 🩹 **Fixed Windows not opening:** 0.9.32 closed right after launch on Windows; the native window looked at the team engine before it was ready. Now the engine starts first, then the window.
- 🧪 **Windows launch test:** CI now actually installs and launches the installer on Windows on every push; if the app doesn't stay up for 20 seconds, it fails.

</details>

<details>
<summary><b>0.9.32</b></summary>

- 🪶 **The main window is now native (Windows and Linux):** The sidebar, folder dashboard, members, notifications and status bar are drawn directly in Rust ([Slint](https://slint.dev)) instead of WebView. Measured private memory with the window open: 165 MB → 23 MB, processes 3 → 1.
- 🪟 **Live window:** Chat, voice channel, screen sharing, co-editing, settings and the folder's tabs other than Overview (Files, History, Conflicts…) open in a separate window. Closing it unloads it from memory completely; if you're in the voice channel it only hides, so voice keeps going.
- 🌐 Language changes in both windows together; error logs from both windows end up in one list.
- 🐛 On Linux, an X11 error from one of the two window libraries in the same process could crash the other; each error now goes to its owner.
- On macOS the main window is still WebView, as before.

</details>

<details>
<summary>0.9.31</summary>

- 🪶 **Low memory mode (Windows):** Turn it on in Settings > App. While the window is open, WebView runs with smaller caches; in exchange, drawing may get a bit slower at times. Takes effect after you restart the app.
- 🪶 On Windows, the interface's graphics work now runs in the main process instead of a separate one, so there's one process less and its memory with it.
- 🪶 When the app starts in the tray with the computer, the window isn't created at all; before, it was created and closed right away. Measured 163 MB → 115 MB (private memory 39 → 21 MB).

</details>

<details>
<summary>0.9.30</summary>

- 🐧 **Executable files stay executable:** On Linux and macOS, a script you `chmod +x` arrives executable on the other side too, and a permission-only change syncs as well. A script edited on Windows doesn't lose the bit.
- 🐛 Files over 4 GB were re-read and re-hashed on every scan, which slowed syncing in big video folders for nothing. Now they're left alone unless they changed.
- ⚡ **Smoother interface:** The window is drawn with the graphics card again; the new design stuttered when drawn on the CPU. Switching to another window and back no longer makes the interface warm up from scratch; memory is only trimmed when you minimize.
- 🪶 **Less memory:** After syncing a big file, more than 100 MB of bloat stayed behind on Linux (measured 136 MB → 31 MB). Screens like the co-editor, chat, settings and screen sharing now load only when opened (startup JS went from 569 KB to 352 KB), and the tray icon isn't redrawn unless the state changes.
- 🐛 A big file still being copied, or a locked file, at app start was skipped in the first scan and never tried again; now it's retried a few seconds later.

</details>

<details>
<summary>0.9.29</summary>

- 💾 **Full-disk protection:** If incoming changes don't fit on the disk, RustSync waits without touching any file. The folder says "Disk is full" and shows how much space is needed; free up some space and sync continues on its own. Before, a full disk could leave half-written temp files in the folder.
- 🐛 When a file brought back in selective sync failed to write, its temp copy could stay in the folder and even reach the team; it now uses a name sync ignores and is deleted on error. Co-editing no longer leaves a temp file behind when a write fails either.

</details>

<details>
<summary>0.9.28</summary>

- 🧹 Unsent image previews and a phone file preview left open no longer stay in memory when you switch tabs; an unfinished download stops too.

</details>

<details>
<summary>0.9.27</summary>

- 📸 The main screen and voice settings screenshots in the README now show the new look.

</details>

<details>
<summary>0.9.26</summary>

- ✨ The Files tab now only checks the status of links you sent every 3 seconds while a link is waiting or downloading; it no longer asks when there's nothing to watch.

</details>

<details>
<summary>0.9.25</summary>

- 🐞 As long as the Activity screen was open, it re-read the history of every folder every 0.8 seconds even when nothing changed (24 reads in 6.5 seconds). It now only reads when something changes (6 in the same time).
- 🐞 The History screen also re-read the history on every file save while waiting to sync (24 reads for 20 saves, now 3).

</details>

<details>
<summary>0.9.24</summary>

- 🐞 With the folder screen open, every file save during the sync wait made it rescan the whole folder (22 scans for 20 saves). It now only looks again when the state really changes (3 in the same test), so jobs that write many files (like builds) don't waste CPU and disk.
- 🐞 In folder settings, unsaved lines in the "Files not to sync" box could be wiped when settings refreshed in the background. Fixed.

</details>

<details>
<summary>0.9.23</summary>

- ✨ The team menu no longer shows a shortcut on every row (in English the date wrapped onto two lines); the shortcut is mentioned once at the bottom of the menu.

</details>

<details>
<summary>0.9.22</summary>

- ✨ Yesterday's changes now say "yesterday" on the dashboard instead of a date, matching the History screen. Dates from a previous year also show the year.

</details>

<details>
<summary>0.9.21</summary>

- ✨ Sizes read more cleanly: "512 MB" instead of "512.0 MB", "2 KB" instead of "2.0 KB". Same rule on computer and phone.

</details>

<details>
<summary>0.9.20</summary>

- 🐞 On small phones the letters didn't fit in the invite code boxes and "RS···" stuck to the edge. Fixed.
- ✨ With the phone in English, the voice tab at the bottom is called "Voice" instead of "Audio".

</details>

<details>
<summary>0.9.19</summary>

- ✨ The buttons for removing a folder now have the same names in the folder menu and in settings (one said "Remove from sync", the other "Remove from RustSync").
- ✨ The dark band behind the day heading in Activity is gone.

</details>

<details>
<summary>0.9.18</summary>

- 🐞 Under the team name at the top left it said "2 / 3 members online" while settings said 4 members. Now you're counted everywhere.
- ✨ The blue glow around switches is gone, so they look cleaner. The Ctrl+K menu no longer shows "Open" next to every folder; the selected row shows an Enter hint.
- ✨ On the phone, @names in chat are colored like on desktop.

</details>

<details>
<summary>0.9.17</summary>

- 🐞 One more speed limit test sometimes failed for no reason on a busy machine. Fixed too.
- ✨ In the English UI, the "from ...'s computer" text in Activity now reads more naturally.

</details>

<details>
<summary>0.9.16</summary>

- 🐞 In a narrow window, folder tab names could wrap onto two lines and the "Receive a file by link" button text was cut off. They now stay on one line; tabs scroll sideways if they don't fit.
- ✨ On wide screens the chat area is a bit wider, so there's no big empty gap on the right.

</details>

<details>
<summary>0.9.15</summary>

- ✨ File paths in Activity now look like the History screen (folder dimmed, file name clear). The "Members can invite" switch in team settings now says On/Off next to it, like the other switches.
- 🐞 One of the speed limit tests sometimes failed for no reason on a busy machine. Fixed.

</details>

<details>
<summary>0.9.14</summary>

- ✨ **Tidier lists on the phone:** Folders and the people in the voice channel now sit in one framed list, like the Team screen; the row of whoever is talking gets a light green tint.

</details>

<details>
<summary>0.9.13</summary>

- ✨ **File card on the phone:** File attachments in chat now show as a small card on the phone too, like on the desktop (extension, name, size).
- 🖼 The README screenshots now show the new look.

</details>

<details>
<summary>0.9.12</summary>

- 🐞 **CPU fix:** With no conflicts in a folder, leaving the Conflicts tab open made the app ask for the conflict list over and over (wasted CPU and battery). It now only checks when you switch folders or a real conflict shows up.

</details>

<details>
<summary>0.9.11</summary>

- ✨ **Calmer look (step 2):** On the Files tab, row buttons only show on hover and sizes stay aligned. The "Shared in the team" card in the sidebar is now a single row. On the phone, the Team screen is one tidy list; avatars, colours and "Today / Yesterday" headers match the desktop.
- 🐞 File sizes shifted from row to row in the file list. Fixed.
- 🐞 Activity and the folder overview showed "+0 −0" when only binary files (images, audio) changed, and a single-file change showed its total twice. Zeros are no longer shown.
- 🐞 The folder overview said "2 members" in one card and "3" in the other. Both now count you too.

</details>

<details>
<summary>0.9.10</summary>

- ✨ **Calmer look (step 1):** The big dial, wires and moving lights on a folder's Overview are gone; one summary card replaces them: a small status ring on the left (click to sync), the status in the middle and the folder's members on the right. Recent changes are now visible at first glance. Repeated text in the bottom bar (member count, "end-to-end encrypted", Ctrl K) and the version pill at the top are gone; the pill only shows when an update is available, and the version is in Settings.
- 🐞 Linux and macOS showed "Start when Windows starts", "Open in File Explorer" and Windows-only camera/microphone permission hints. Each system now gets its own wording (Finder, file manager, System Settings).

</details>

<details>
<summary>0.9.9</summary>

- 📎 **Anything goes in chat:** Dropping a folder on the chat no longer shows "you can only send files"; the folder is zipped with its subfolders and sent as a `.zip`. Any file type goes. The attachment limit is now **100 MB** instead of 25 MB (attachments go to everyone through the team's shared area and stay in history; use a shared folder for bigger files).
- 🐞 Attachments over 16 MB could fail to reach the others (the message arrived, the file didn't). Fixed.
- 📱 **Files from the phone into chat:** Use the paperclip in the phone's chat to send photos, videos or any file. Text in the box becomes the first file's caption; progress shows while sending and **×** cancels.

</details>

<details>
<summary>0.9.8</summary>

- 🐧🍎 **Linux and macOS:** RustSync is now packaged for Linux (`.AppImage` and `.deb`) and macOS (Apple Silicon, `.dmg`) in every release. Sync, version history, teams, chat, voice and the phone link work the same. All engine tests now also run on macOS for every push. Screen sharing, the push-to-talk key, the File Explorer right-click menu and encryption of the device key are Windows only for now; on Linux and macOS the device key sits in a file only you can read. **These packages haven't been tried on a real Linux or Mac computer yet**, so please report any problem.

</details>

<details>
<summary>0.9.7</summary>

- 📤 **Upload from the phone:** In the phone's **Files** tab, open a folder and tap the up-arrow icon at the top to send photos, videos or any file from your phone (you can pick several) into that folder. The file lands, verified, on a computer that holds the folder and is online, and normal sync takes it to everyone in the team. An existing file is never overwritten; if the name is taken it becomes "name (2).jpg". Up to 4 GB per file. The computer holding the folder needs RustSync 0.9.7 or newer too.

</details>

<details>
<summary>0.9.6</summary>

- 💬 **Reply, edit, delete, react:** Hover over a chat message and a small toolbar appears on the right. **↩ Reply** answers with a quote (click the quote to jump to the original), **✎ Edit** changes your own message (it gets an "edited" label; **↑** in an empty box edits your last message), **🗑 Delete** removes it after a second click, and **☺** adds an emoji reaction; click a reaction to add or remove yourself. Anyone can delete their own messages; the team owner and admins can delete others' too. On the phone, long-press a message for the same menu.
- 📱 On the phone, new chat messages and team changes now show up right away without reopening the app (events were being read wrongly).

</details>

<details>
<summary>0.9.5</summary>

- 🚦 **Speed limit:** In **Settings → General → Speed limit** you can set separate KB/s limits for upload and download, so syncing doesn't take over your connection and games or video calls on the same line stay smooth. The limit applies to all folders combined, and a transfer that's already running switches to the new speed as soon as you save. 0 means unlimited (the default). It applies to folder sync; voice, screen sharing and chat aren't affected.

</details>

<details>
<summary>0.9.4</summary>

- 🔎 **Search chat:** Use the magnifier at the top of the chat or **Ctrl+F** to search the whole chat history; attachments are found by name too. Case and Turkish letters don't matter ("subat" finds "Şubat"). Click a result to jump to that message.
- @ **Mentions:** Type `@` in a message and team members are suggested; `@herkes` or `@everyone` calls the whole team. When someone mentions you, you get a notice, the taskbar button flashes if RustSync is in the background, an `@` shows next to the chat tab's count and the message is marked with an orange line.

</details>

<details>
<summary>0.9.3</summary>

- ⏸️ **Pause sync:** From **Pause** in the status bar, the tray menu or the command palette you can stop syncing for 30 minutes, 1 hour, 3 hours, until tomorrow morning (08:00) or until you resume it. It resumes by itself when the time is up, and the pause survives closing and reopening the app. Everything you save meanwhile is still kept as versions and team chat keeps working; click **Resume** and pending changes are sent.

</details>

<details>
<summary>0.9.2</summary>

Fixes for stutters and freezes:

- ⚡ **Smoother window:** The blur behind cards and popups is gone. RustSync doesn't use the graphics card to save memory, so the blur was computed on the processor every frame and made the window stutter. Small animations that used to loop forever (the dot next to a file someone is working on, the update badge) now blink a few times and stop. If you turned animations off in Windows, they're off in RustSync too.
- 🧊 **No more freezes:** Opening and saving chat attachments, listing a folder's contents and loading chat history no longer run on the window's main thread, so a slow disk or a big file doesn't freeze the window.
- 📂 **Folders with thousands of files:** The **Files** and **Excluded** lists (and the phone's file list) show the first few hundred items first, and the rest come with **show more**; before, drawing them all at once could freeze the window.
- 📜 **Big file diffs:** Opening the diff of a very large file in History no longer freezes or fills memory; unchanged lines at the start and end are set aside first, and at most 5000 lines are shown.
- 💬 The chat list no longer grows without limit when the window stays open for a long time.

</details>

<details>
<summary>0.9.1</summary>

A fix release for the phone app:

- 📱 **Fits the screen:** The top bar no longer sits under the clock and the bottom tabs no longer sit under the navigation bar; status bar icons are readable on light-themed phones too.
- ⌨️ **Keyboard:** The message box no longer hides behind the keyboard and the chat stays on the latest message. Reading older messages, the page no longer jumps down when a new one arrives.
- 🎬 **Big videos don't crash it:** Photos, videos and audio play straight from where they were downloaded on the phone, without being copied into memory; before, a big video could close the app. Files up to 2 GB open now. Closing the preview stops the download, and opening the same file again resumes it.
- 🧹 **Cache limit:** Opened files take at most 1 GB; when it fills up, the oldest ones are removed by themselves.
- 🔄 **Back from sleep:** When the app returns from the background or switches between Wi-Fi and mobile data, connections refresh at once and the chat updates.
- ◀️ **Back button:** It first closes the open file and folder, then goes back to the Files tab; on the main page, pressing it twice closes the app.

</details>

<details>
<summary>0.9.0</summary>

- 🖱️ **Remote control:** While watching a screen share, click **Request control**. RustSync's own window opens for the sharer; not a single click goes through until they press **Allow**. Once allowed, you use the shared screen with your own mouse and keyboard. The sharer takes control back at once with **Take back control** or, at any moment, **Ctrl+Alt+Esc**; ending the stream also ends control.
- ✍️ **Edit together:** Open a text file in the folder's new **Files** tab and click **Edit together**. Everyone who opens the same file types at the same time, and each person's cursor shows with their own colour and name. Only one computer saves the file; the others get it through normal sync, so the same file is never written from two places and never conflicts. For text files up to 1 MB.
- 🔗 **One-time file links for people outside the team:** To send a file to someone who isn't on the team, pick it in **Files**, click **Send with a link** and choose how long it lasts (1 hour, 1 day or 7 days). Send the link that starts with `RSL1-`. Nothing is uploaded to a server: the file goes straight from your computer, end-to-end encrypted, and the link closes once it has been downloaded. Details below in [One-time file links](#one-time-file-links).
- 📷 **Camera in the voice channel:** Turn your camera on with the camera button in the bottom bar. A camera icon appears next to your name; others click it, or **Show cameras**, to watch. Like screen sharing, video only goes to people watching, encrypted.
- 📱 **Android app:** Join the team from your phone; browse files in shared folders through a team computer (photos, videos, audio and text open inside the app), write in chat and join the voice channel. The phone doesn't download folders and takes no space. Details in [Phone (Android)](#phone-android).
- 🔑 **Shorter, safer invite codes:** Codes now start with **RS** and are 5 boxes long (they used to be 15). They're valid for **2 minutes**, single use, and close by themselves after 5 wrong tries. Type the code into the boxes or paste it whole; the boxes fill themselves. Old `OS1-` codes still work.
- 🖥️ **A clearer viewing screen:** The top strip shows whose screen you're watching, the picture quality and who has control; switch to another stream without leaving the viewer.
- 🧪 **Tighter tests:** Every new feature has its own tests (nothing typed while editing together is lost, a 24 MB file and 40 files of different sizes arrive byte for byte over a link, an interrupted download resumes, the phone verifies every file it opens). For this release the 2- and 3-device random stress tests ran with 300 different scenarios each; a rare case where sync could get stuck while old-version cleanup was on was found and fixed.

</details>

</details>

<details>
<summary>New in 0.8</summary>

- ⚡ **The picker no longer stutters (0.8.2):** While the picker is open, the background blur and animations stop, and thumbnails refresh one at a time, only for visible cards, every three seconds. RustSync's own window is no longer previewed, because that froze the UI and forced a full redraw each time. Downscaling is faster too.
- 🖥️ **RustSync's own share picker:** The screen button now opens RustSync's own window instead of the plain Windows and browser list. Windows and screens sit on separate tabs, each with a live thumbnail and the app's icon. Minimized windows show up too. Quality and frame rate are picked in the same window; **Enter** or a double-click starts sharing.
- 🚫 **No more sharing bar at the bottom:** The "sharing" bar that opened at the bottom of the screen, and its separate window on the taskbar, are gone. Capture and encoding now happen inside RustSync.
- 🔁 **Change source:** Switch to another window or screen without ending the stream; viewers keep watching.
- 🔔 **Told when it ends:** If you close the window you're sharing, the stream ends by itself and a notification says so.
- 🪶 **No work when nobody watches:** Video is only encoded while someone watches or while you watch your own stream. Thumbnails exist only while the picker is open and leave memory when it closes.
- 🕘 **Version history:** Right-click any file in File Explorer → **RustSync: Version history**, or right-click a file in the app's **History**. Every version of the file is listed day by day with who changed it; see the diff in one click and go back in one click. Going back deletes nothing: the current state stays in the history too. A deleted file can be brought back as it was before deletion.
- ⏯️ **Transfers that resume:** If the connection drops or the computer shuts down while a large file is on its way, the transfer picks up where it left off instead of starting over. Every piece is verified; missing or damaged data is never written to the file. A progress bar in the sidebar and on the main screen shows how much is done.
- 🔔 **Sync notifications:** While your files go out it says "uploading to the other side", then "uploaded, sync complete"; files that came in are reported as "arrived on this computer".
- 🎙️ **Cleaner voice:** The keyboard filter stops keystrokes from opening your mic when you aren't talking. **Push to talk**: hold any key or a side mouse button to talk, even when the window is in the background. A small sound wave plays next to whoever is speaking.
- 📡 **Live badge:** Everyone sharing their screen gets a **LIVE** badge next to their name that the whole team can see. Click it to watch. Click your own badge for a small window: **Watch my stream** shows a small preview of what others see, **Watch large** shows it in the main area. While the preview is off it uses no extra memory or CPU.
- 🚀 **Smooth stream start:** The video encoder now runs on its own thread, so the brief stutter when starting a stream is gone.
- 🔐 **Device key protected by Windows:** Your computer's RustSync identity is now stored with Windows' own encryption (DPAPI); copying the settings file to another computer or user is useless. The switch happens on update, nothing is lost.
- 🧪 **Zero file loss tests:** New tests verify that binary, empty, large, Turkish/Japanese/emoji-named files and paths over 260 characters arrive bit for bit; that a transfer cut off midway completes intact after the app reopens; and that two people's simultaneous edits are never lost.
- ✨ **New update screen:** Updating no longer shows the classic setup window; the app shows its own screen with the logo, a progress bar and the release notes. Installation happens quietly in the background and the app reopens by itself. The first-install wizard got the new logo too. (You'll see this screen on updates after 0.8.0.)
- 🎨 **New logo:** New app icon, tray icons, installer icon and in-app logo.
- ☕ **Support:** **Settings → General** has a **Support** button that opens the Patreon page in your browser.
</details>

<details>
<summary>New in 0.7</summary>

- 🖥️ **Screen sharing:** While in the voice channel, press the screen button in the bottom bar, pick the quality (720p or 1080p) and frame rate (15, 30, 45, 60), then choose a screen or window. Several people can share at once; you choose whom to watch. Frames only go to people watching, so nothing is sent when nobody watches.
- 🔒 **File locks:** Lock a file and it becomes read-only for everyone else on the team until you unlock it. The first lock wins; only the owner and admins can force a lock open. A lock never expires on its own. Lock from the folder's **General** tab or from a file in **History**.
- 📥 **On this computer (selective sync):** A new folder tab lets you tick which subfolders and files download to this computer. The choice is yours alone; anything you untick stays here but stops updating, and nobody on the team loses it. New items download by default.
- 📈 **Activity:** Who changed what in the last 7 days, in time order with line counts. Filter by person or folder, click a file to see its diff. Shortcut: **Ctrl+3**.
- 📏 **Folder size:** The **General** tab shows how much space the files and their history take.
- 🧯 **Error log:** If something goes wrong, the **Errors** button at the bottom right turns red; click it to see what happened.
- 🗂️ The folder menu gained **Remove from RustSync** (just this computer, or stop sharing for everyone). Files dragged onto the chat are now attached under your message, so you can add text and send them together.
</details>

<details>
<summary>New in 0.6</summary>

- 🦀 **New name: RustSync.** OtonomSync is now RustSync. The update switches over by itself: your teams, folders, history and settings stay as they are, the old installation is removed, and "Start with Windows" carries over.
- 👥 **Multiple teams:** Join as many teams as you like on one computer. Click the team name at the top of the sidebar, pick a team from the list, or use **Add team** to create one or join with an invite. Shortcut: **Ctrl+Shift+1…9**. Only the selected team syncs at a time; other teams' changes arrive when you switch to them. The app always opens with the team you used last.
- 🧠 Less memory: the UI runs in low-memory mode and releases its caches while the window is in the background.

</details>

<details>
<summary>New in 0.5</summary>


- 📎 **Files, photos and voice messages in chat:** Send files or folders (as a `.zip`) up to 100 MB with the paperclip button or by dragging them onto the chat, paste photos from the clipboard, and press the microphone button to record a voice message. Photos open full size, voice messages play with a waveform, and files save in one click.
- 🛡️ **Team roles and permissions:** Whoever creates the team is the **Owner** and can make anyone an **Admin**. Removing members and changing the team name and rules belong to admins; the team decides whether members can invite. Settings → **Team** has been redesigned.
- 🗜️ **History no longer bloats:** The team chooses how many past versions of each file to keep (3, 5, 10, 25, 50, 100 or all). Old versions are cleaned up while the app is idle; the current state of every file and the last 48 hours are always kept, and sync keeps working.
- 🔑 **New invite code:** A code starting with `OS1-`, split into groups of five. Every new code is completely different, your computer's address is encrypted inside it, and a partly copied code is caught before joining.
- 🎧 **Hear yourself:** While in the voice channel, the ear button on the bottom bar lets you listen to your own voice to check how the team hears you.
- 🌐 **English interface:** Settings → General → **Language**.
- 🪟 **New title bar:** The version badge sits next to the window buttons; when an update is available it turns into "Update" and fills up while downloading. The window buttons were redesigned.
- ✨ Modern **+/−** markers in history, a redesigned **Excluded** screen, and a smaller, faster build.
</details>

</details>

## Features

### 👥 Team

| | |
|---|---|
| **Team mode** | Add as many members as you like with an invite code. Folders are listed like channels; joining each one is optional. |
| **Who's working on what** | The member list shows whether everyone is online and **which files have changes they haven't sent yet**. Give a heads-up before touching the same file and conflicts never happen. |
| **Chat** | Team messaging with an unread counter. Send files, photos and voice messages. Messages travel directly and encrypted, like everything else. |
| **Roles** | Owner, admin and member. Who can remove members, who can invite, who sets the rules: all in Settings → Team. |
| **Voice channel** | Discord-style, Opus-compressed, end-to-end encrypted voice. Noise suppression, keyboard filter and push to talk; choose microphone and speakers, sensitivity and per-member volume. The call continues even if you close the window. |
| **Camera** | Turn your camera on in the voice channel; video only goes to viewers, encrypted. |
| **Screen sharing** | 720p or 1080p, up to 60 fps. Pick a window or screen in RustSync's own picker (with thumbnails) and switch source without ending the stream. A **LIVE** badge on the sharer's name; you can watch your own stream too. Video is encoded with H.264 only while someone watches, and only goes to viewers. |
| **Remote control** | A viewer requests control; if the sharer allows it, they use the screen with mouse and keyboard. The sharer can take it back any time (**Ctrl+Alt+Esc**). |
| **Edit together** | Several people edit a text file at the same time, with everyone's cursor visible. |
| **Phone** | With the Android app, browse files, chat and join the voice channel. |

### 🛡️ Sync and safety

| | |
|---|---|
| **Automatic or manual** | Saving starts a 20-second timer; once changes stop, they're sent. Turn it off per folder if you like: then nothing moves until you press **Sync**. |
| **Version history** | Every sync is a version. Right-click in File Explorer → **RustSync: Version history** to see every version of a file and go back in one click. You can also revert the whole folder. Restoring never deletes history. If the team wants, only the last N versions of each file are kept so history doesn't bloat. |
| **Smart merging** | Changes on different lines merge automatically. If they're on the same line, both versions appear side by side: **Mine**, **Theirs**, **Both** or **Edit**. |
| **Zero data loss** | A file you're saving is never overwritten during sync. Files are transferred byte for byte. Verified with randomized stress tests on 2 and 3 devices. |
| **Full-disk protection** | If incoming changes don't fit on the disk, no file is touched and nothing is left half-written. Sync continues on its own once there's space. |
| **Low memory mode** | On Windows, runs WebView with small caches for less RAM while the window is open. Turn it on in Settings. |
| **Permissions kept** | On Linux and macOS, executable files (scripts) arrive executable on the other side too. A file edited on Windows keeps that bit. |
| **Direct and encrypted** | Computers connect to each other with [iroh](https://iroh.computer) (QUIC). No ports to open, no need to be on the same network, and traffic is end-to-end encrypted. On Windows your device key is protected by Windows' own encryption (DPAPI). |
| **One-time links** | Send a file to someone outside the team with a timed, single-use, encrypted link, straight from your own computer. Nothing is uploaded to a server. |
| **Large files** | Gigabyte files travel in pieces; if the connection drops they resume where they left off, and every piece is verified. Progress bar and "uploading / uploaded / sync complete" notifications. An unreadable file doesn't stop sync; it's skipped and retried. |
| **Stays out of your project** | No `.git` or hidden files inside your folder. History lives under `%APPDATA%\RustSync`, and your own Git repo, if you have one, is left alone. |

### 🪶 Lightweight

Rust core. **~17 MB RAM** when idle, no open network session or constantly running timer. Closing the window unloads the UI completely and the app waits in the tray. On Windows and Linux the main window has no WebView and is drawn directly in Rust; even with it open, private memory is **~23 MB** (was 165 MB). Screens like chat, voice and settings are drawn with WebView in the same window; going back to folders unloads WebView completely. While those screens are open, WebView2 runs in low-memory mode (no GPU process, a single renderer). The voice channel only runs while you're in it.

## Screenshots

| Screen share picker | While live |
|---|---|
| <img src="docs/images/ekran-paylasimi.png" alt="RustSync's own screen share picker" /> | <img src="docs/images/yayin.png" alt="LIVE badge and the watch-my-stream window" /> |
| **A file's version history** | **History: lines changed per file** |
| <img src="docs/images/surum-gecmisi.png" alt="Every version of one file and its diff" /> | <img src="docs/images/gecmis.png" alt="History screen" /> |
| **Conflict resolver** | **Team chat** |
| <img src="docs/images/cakisma.png" alt="Conflict screen" /> | <img src="docs/images/sohbet.png" alt="Chat screen" /> |
| **Voice channel** | **Voice settings** |
| <img src="docs/images/ses.png" alt="Members talking and streaming in the voice channel" /> | <img src="docs/images/ses-ayarlari.png" alt="Voice and microphone settings" /> |
| **Folder management and transfer progress** | **Folders shared in the team** |
| <img src="docs/images/klasor-yonetimi.png" alt="Folder menu, transfer progress and skipped files" /> | <img src="docs/images/klasorler.png" alt="Folders you can join, rejoin and stop sharing" /> |
| **Invite code** | **Excluded files** |
| <img src="docs/images/invite.png" alt="Invite window" /> | <img src="docs/images/haric.png" alt="Excluded: file list and rules" /> |
| **Team roles and rules** | |
| <img src="docs/images/ekip.png" alt="Team settings: members, roles and version history limit" /> | |

## Installation

1. [**Download the latest release**](https://github.com/Watercityli/rustsync/releases/latest): get `RustSync_x.y.z_x64-setup.exe` and run it. It doesn't need admin rights.
2. If a blue **"Windows protected your PC"** screen appears, click **More info** → **Run anyway**. It appears once because the installer doesn't carry a paid code-signing certificate.
3. Accept the license, leave **Create desktop shortcut** checked, and click **Finish**.

Requirements: Windows 10 or 11. WebView2 ships with Windows 11; on Windows 10 the installer downloads it if missing.

**Linux:** Download `RustSync_x.y.z_amd64.AppImage` from the same page, make it executable (`chmod +x RustSync_*.AppImage`) and open it. This is the version that can update itself. On Ubuntu/Debian you can also install the `.deb` (`sudo apt install ./RustSync_*.deb`), but the `.deb` can't update itself; you install new versions by hand. The tray icon needs AppIndicator support in your desktop (the "AppIndicator" extension on GNOME).

**macOS (Apple Silicon, M1 and later):** Open `RustSync_x.y.z_aarch64.dmg` and drag RustSync into **Applications**. The app doesn't carry Apple's paid developer signature, so the first launch says it can't be verified: **System Settings → Privacy & Security → Open Anyway**. If it says the app is "damaged", run `xattr -dr com.apple.quarantine /Applications/RustSync.app` once in Terminal. There's no package for Intel Macs.

The Linux and macOS packages are built automatically for every release but haven't been tried on real computers yet.

You only install once: the app finds later versions itself and offers **Update now**.

**Phone:** The Android app is on the same page as `RustSync-Android.apk`. See [Phone (Android)](#phone-android) for how to install it.

## Usage

### 1. Create or join a team

- **Creating the team:** Type a team name and click **Create team**.
- **Joining:** Paste the invite code you received into the **Join with invite** box and click **Join**.

### 2. Invite members

1. Click **Invite** in the top right, then **Copy code**. The code starts with **RS** and has 5 boxes.
2. Send the code through a channel you trust (WhatsApp, Discord…).
3. They type the code into the 5 boxes on the welcome screen or paste it whole. When they join, the window says "… joined the team".

A code is valid for **2 minutes** and **single use**, and closes by itself after 5 wrong tries. It holds a 115-bit random secret: guessing it is practically impossible, and even a captured code is useless after 2 minutes. The connection address and the pairing key are derived from that secret; the code itself is never sent over the network. **New code** invalidates the previous one, and every new code is completely different. By default everyone on the team can invite; the owner or admins can restrict this to admins in **Settings → Team**. Everyone recognizes the new member automatically.

### 3. Share a folder

- **Sharer:** Click **Share folder** in the bottom left and pick the folder (e.g. `robot-projesi`), or **drag and drop** the folder from File Explorer onto the window.
- **Everyone else:** The folder appears in the sidebar under **Shared with the team** (or on the main screen if you have no folders yet). Click **Join** and pick a location: an empty folder receives the contents directly; a non-empty one gets a new subfolder named after the shared folder.
- **Stop sharing:** The sharer (or an admin) can remove the folder from the team list via **⋯ → Remove from sync… → Stop sharing for everyone**, or the **×** in the list. Files and existing copies on other computers are not touched.

### Multiple teams

Click the team name at the top of the sidebar to list your teams. Click one (or press **Ctrl+Shift+1…9**) to switch: sync, chat and voice move to that team within a few seconds. **Add team** lets you create a team or join with an invite code; cancel and you're back on your previous team.

- Only the selected team runs at a time. Members of your other teams can't reach you meanwhile; changes flow both ways once you switch to that team.
- A folder can sync in only one team at a time.
- The app always starts with the team you used last.

### 4. Work

- When you save a file, a 20-second countdown starts on the dial and the change goes to the team when it ends. Keep saving and the timer restarts.
- A file with a green dot under someone's name means they have **unsent** changes in that file.
- A computer that was off sends its pending changes when it comes back. If another member is online, they relay changes too.
- Turn off **Auto sync** to switch the folder to manual mode; press **Sync** when you're ready.

Right-click a folder or press **⋯** for shortcuts: sync now, open in File Explorer, toggle auto sync, history, folder settings, stop syncing.

> **OneDrive warning:** Don't put a team folder somewhere OneDrive syncs (on most computers, Desktop and Documents). With OneDrive off, "online-only" files can't be read. RustSync skips them and warns you, but it's best to move the folder somewhere like `C:\Projects`.

Closing the window doesn't quit the app; it keeps running in the tray. To quit completely, right-click the tray icon → **Quit**.

| Tray icon | Meaning |
|---|---|
| 🟢 Green | Everything in sync |
| 🔵 Blue | Changes waiting or transferring |
| 🔴 Red | Conflict or error, open the app |
| ⚪ Gray | Nobody on the team is online |

### Chat

Type a message and press Enter. To attach, use the paperclip, drag files onto the chat, or paste an image. Press the microphone button once to start a voice message, then **Send** or **Cancel**. Dropped folders go as a `.zip`. Attachments up to 100 MB; for bigger files use a shared folder.

To reply to a message, edit it, delete it or react with an emoji, hover over it and use the toolbar on the right (long-press on the phone). A deleted message shows "This message was deleted", but since chat is also kept in RustSync's version history, the deleted text isn't wiped from the history on your team's computers, so share with that in mind. Members on an older version see replies as plain messages and don't see edits or reactions.

To find an old message, use the magnifier at the top of the chat or **Ctrl+F**. To call someone, type `@` and pick their name; `@everyone` notifies the whole team. When you're mentioned you get a notice, and the taskbar button flashes if the window is in the background.

### Voice channel

1. Bottom left: **Voice channel** → **Join**. Windows may ask for microphone permission the first time.
2. People in the channel are listed below; the speaker's avatar lights up with a green ring. Click a member's name to adjust their volume.
3. From the bottom bar: mute/unmute, deafen, 👂 hear yourself (use headphones), ⚙ voice settings, or leave.

**Push to talk:** Settings → **Voice and microphone** → turn on **Push to talk**, press the button next to **Key:** and then the key or side mouse button you want. Your voice goes out while you hold it, even with the window in the background. With **Block keyboard sounds** on (the default), keystrokes don't open your mic when you aren't talking.

**Voice settings** (Settings → **Voice and microphone**): microphone and speaker selection, input/output volume, **Test microphone** and **Hear myself**, input sensitivity (sound below the line on the meter isn't sent), noise suppression, echo cancellation, automatic gain, audio quality and per-member volume. If a member stays "connecting", **Connection diagnostics** at the bottom shows what isn't getting through.

Works comfortably for up to 5–6 people.

### Screen sharing

1. Join the voice channel and press the screen button in the bottom bar. RustSync's share picker opens.
2. Pick what to share on the **Windows** or **Screens** tab; each shows a live thumbnail and its icon. Pick **Quality** (720p / 1080p) and **Frame rate** (15 / 30 / 45 / 60), then **Start sharing** (or double-click, or press Enter).
3. A **LIVE** badge appears next to the sharer's name and **Watch screen** under it; the badge also shows in the member list. Click either to start watching. If several people share, choose whom to watch at the top of the viewer. **F** or double-click for full screen, **Esc** to stop watching.
4. **To watch your own stream**, click your name or your **LIVE** badge: in the small window **Watch my stream** opens the preview, **Watch large** shows it in the main area, **Change source** opens the picker again (the stream keeps going), **End stream** stops sharing.

If you close the window you're sharing, the stream ends by itself and you get a notification. On slower computers or weak connections, 720p at 30 fps runs smoother.

### Camera

In the voice channel, click the camera button in the bottom bar. Windows may ask for camera permission the first time. A camera icon appears next to everyone whose camera is on; click it, or **Show cameras**, to open the video in the large area. You see your own picture when your camera is on. Nothing is sent while nobody watches.

### Remote control

1. While watching someone's screen, click **Request control** in the viewer's top strip.
2. RustSync's own **Control request** window opens for the sharer: **Allow** or **Decline**. No click or key goes through before it's allowed.
3. While you have control, the top strip says so; you use the shared screen with your own mouse and keyboard. **Stop controlling** hands it back.
4. The sharer takes control back at once with **Take back control** or, any time, **Ctrl+Alt+Esc**. Control also ends when the stream ends or someone leaves the channel.
5. **Control without asking:** If you don't want to allow people you trust every time, set them to **Full access** under **Settings → Voice and microphone → Control without asking** (or tick **Don't ask again for …** in the request window). When they press **Request control**, no window opens and control goes to them right away. The list applies to that computer only; the banner still shows and **Ctrl+Alt+Esc** still works. If someone else is in control at that moment, it isn't taken from them and the request is asked as usual.

Control only works inside the shared window or screen. Clicks can't be sent to Windows prompts that ask for administrator rights (UAC).

### Edit together

1. Open the folder's **Files** tab and pick a text file (code, notes, `.md`, `.txt`…).
2. Click **Edit together**. Whatever anyone with the same file open types shows up for everyone right away, and each person's cursor sits there with their name and colour.
3. Changes save by themselves. One computer on the team writes the file to disk, and the top strip shows whose it is; the others get it through normal sync. That way the same file is never written from two places and never conflicts.

Works with text files up to 1 MB. If you change the file in another program (e.g. Notepad) during the session, that change is merged into the document too, not lost.

### One-time file links

To send a file to someone who isn't on the team:

1. In the **Files** tab, pick the file and click **Send with a link**.
2. Choose how long it lasts (**1 hour**, **1 day** or **7 days**), click **Create link**, then **Copy link**. The link starts with `RSL1-`.
3. Send the link. The links you've sent are listed under **Links you sent** in **Files**: waiting, downloaded, expired or cancelled. You can **Cancel** one any time.

**What the person receiving it needs:**

- RustSync **0.9.0 or later**. They don't need to join the team or make an account.
- They click **Receive a file by link** on the welcome screen (or, if they're on a team, in **Files**) and paste the link. They see the file's name and size and click **Download**. The file goes to their **Downloads** folder; if a file with that name exists, it isn't overwritten but saved as `name (2).ext`.

**Good to know:**

- The file comes from your computer; there's no server. Your computer must stay on with RustSync running until the download finishes.
- The link is single use: it closes once the file has fully arrived and the other side has verified it. If a download is interrupted, the same link resumes where it stopped.
- If you change the file after creating the link, the link stops working; create a new one.
- The transfer is end-to-end encrypted. Every byte that arrives is checked against what was sent; if it doesn't match, the file isn't saved. After 5 tries with a wrong key, the link locks.

### Phone (Android)

1. Download `RustSync-Android.apk` from the [latest release](https://github.com/Watercityli/rustsync/releases/latest) to your phone and install it (Android 8 or later). The phone may ask you to allow installs from this source.
2. On any device in the team click **Invite**; on the phone type your name and enter the code that starts with RS into the 5 boxes. Or create a new team on the phone under **Create team**; the phone becomes its owner.
3. Tabs at the bottom: **Files**, **Chat**, **Voice**, **Team**.

- **Download to phone (real sync):** Tap **Download** next to a folder, untick the top-level folders you don't want, then **Download to phone**. The folder syncs just like on a computer: photos and files you add with **+**, and files you delete or rename on the phone go to everyone; other people's changes come to the phone. Tap a file to open it in the app; its **⋯** menu has **Open with another app**, **Share**, **Version history**, **Rename** and **Delete**. The folder's **⋯** menu has **Sync now**, **New folder**, **Folder history**, **On this phone** (which subfolders stay on the phone; you can delete the copy of what you untick to free space, it isn't deleted in the team), auto sync and **Stop syncing on phone**. If there's a conflict, pick **Mine / Theirs / Both** for each file (line-by-line merging is on the computer). You can also share a new folder from the phone: **Share a folder from the phone**. Folders live in the app's own storage (`Android/data/dev.egun.rustsync/files/RustSync`) and also sync while the app is closed when **Team → This phone → Sync in the background** is on (a small notification stays in the status bar); when it's off, they sync while the app is open.
- **Files (browse without downloading):** Folders you haven't downloaded can still be browsed as before. Files aren't downloaded to the phone; the one you open comes, verified, from a team computer that holds that folder and is online. Photos, videos, audio and text files up to 2 MB open inside the app. Files up to 2 GB open. Opened files sit in a cache of at most 1 GB (the oldest go when it fills), and **Team → Clear the cache of opened files** removes them all. If every computer holding the folder is off, it tells you.
- **Upload:** Inside a folder, tap the up-arrow icon at the top and pick files on the phone. They go one by one: first prepared on the phone, then sent to the computer; each shows its progress in the list and ✕ cancels it. The file lands on an online computer that holds the folder (it's dropped if the checksum doesn't match), gets a new name if the name is taken, and then sync takes it to everyone. In history, that computer shows as the one that added it. Up to 4 GB.
- **Chat:** Read and write in the team chat; open photo attachments. The magnifier at the top right searches the whole chat history.
- **Voice:** Join the voice channel; it asks for microphone permission the first time. Android may cut audio when the app goes to the background.
- **Rules and speed:** A folder's **⋯** menu on the phone has **Excluded** (rules that apply to everyone in the team); **Team → This phone → Speed limit** caps upload and download speed on mobile data.
- **Deleted and search:** A folder's **⋯** menu on the phone has **Deleted**: deleted files come back with one tap. The box at the top of the **Files** tab searches file names in all folders on the phone. An image's version history shows the old and new versions side by side.
- **Video:** While in the voice channel, the **Video** part of the **Voice** tab lets you **Watch** someone sharing their screen, see cameras, or turn on the phone's camera with **Turn on camera** (it asks for camera permission the first time). If the person you watch allows it, **Request control** lets you use their computer with your finger: a tap is a click, a long press is a right-click, touch and drag is a drag, a two-finger swipe scrolls and spreading two fingers zooms. **Keyboard** lets you type with the phone keyboard; letters go regardless of the other computer's keyboard layout (ç, ş, ğ and emoji too). The key bar on top has Esc, Tab, Ctrl, Alt, Del and arrows; tap Ctrl then type **c** for Ctrl+C.
- **One-time link:** In a folder downloaded to the phone, a file's **⋯** menu has **Send with a link**; the same `RSL1-` link as on the computer, and the file goes from this phone. **Links you sent** in the folder's **⋯** menu shows their state and lets you cancel them. Receive a link with **Files → Receive a file by link** (at the bottom of the start screen if you're not in a team); open or share the file once it's down.
- **Updates:** When a new version is out, the version pill at the top changes to something like **v0.9.46 → v0.9.47**. Tap it: the APK downloads, its signature is checked against this app, then Android's own installer opens. The first time, Android asks you to let RustSync install apps. **Check for updates** at the bottom of the **Team** tab checks by hand.
- **Share your screen:** While in the voice channel, **Voice → Video → Share my screen**. Android first opens its own permission window (you can pick the whole screen or one app); while sharing, a notification stays in the status bar and its **Stop** works too. The picture is 30 fps with the long side at most 1280 pixels. Leaving the voice channel ends the share.
- **Edit together:** In a folder downloaded to the phone, a text file's **⋯** menu has **Edit together**. You join the same session as on the computer; even if you both type at once no letter is lost, and the file saves itself. **Undo** and **Redo** are at the bottom, and who's in is shown at the top. With the viewer role it opens as **Watch live** and you can't type.
- **Team:** The same as Team settings on the computer. **Invite** creates the RS code; copy it or send it with Android's **Share** menu (WhatsApp, Telegram…). Tap a member to make them an admin or remove them from the team (depending on your role). Change the team name, whether members can invite, and how many old versions are kept.

The phone can be remote-controlled since 0.9.51. Since 0.9.99 this needs a small separate add-on (RustSync Kontrol, so Play Protect doesn't block the main app): install it with **Get add-on** on the Voice screen, turn on "RustSync Kontrol" in Android's Accessibility settings and turn on **Allow remote control** on the Voice screen; otherwise people watching the phone's screen don't see **Request control**. In-app updates exist since 0.9.46; update 0.9.45 or older by hand once. APKs older than 0.9.45 were signed with a temporary key, so uninstall those first.

### File locks

To avoid clashing with someone on the same file, lock it: in the folder's **General** tab use **Locked files → Lock a file…**, or open the file in **History** and click **Lock**. It becomes read-only for everyone else until you click **Unlock**. If you hold a lock and can't be reached, the owner or an admin can **Force unlock**.

### On this computer

The folder's **On this computer** tab lists every subfolder and file on the team with a checkbox. Anything you untick doesn't download or update here; the copy already here stays, and deleting it doesn't delete it for the team. Tick it again to get the team's latest. Unlike **Excluded**, which applies to the whole team, this only applies to your computer.

### If you changed the same line

1. A red number appears on the **Conflicts** tab.
2. For each part choose **Mine**, **Theirs**, **Both** or **Edit**.
3. **Apply**. The result goes to the team.

### Going back to an old version

**Easiest for a single file:** right-click it in File Explorer → **RustSync: Version history** (on Windows 11, first **Show more options**). RustSync opens with every version of the file; click one to see its diff, then **Restore this version**. You can also open it by right-clicking a file in the app's **History**.

For the whole folder:

1. In the **History** tab, each version lists how many lines were added and removed in which file.
2. Click a file to see the diff.
3. **Restore this version** for one file, or **Revert to this version** for the whole folder. The restored state is itself a new version, so you can undo it.

**Bringing back a deleted file:** The folder's **Deleted** tab lists every file deleted in that folder that's gone now, with who deleted it and when. **Restore** puts the file back as it was before deletion; you can also tick several and click **Restore selected**.

**If an image changed:** Click an image (png, jpg, webp, gif, svg…) in History or in version history to see the old and new versions **Side by side**; pick **Overlay** and drag the slider to compare.

### Searching files

Type part of a file name in the **Ctrl+K** box: matching files in all folders appear under **Files** below the commands, and picking one shows it in File Explorer. On the phone, the search box at the top of the **Files** tab searches the folders on the phone.

### Do not disturb

**Settings → App → Do not disturb** (or Ctrl+K → "disturb") silences chat and sync notifications for 1 hour, 3 hours, until tomorrow morning or until you turn it off. Meanwhile you only hear about messages that @mention you or @everyone; the unread count still goes up and no message is lost. On the phone: **Team → This phone → Do not disturb**.

### Pausing sync

On a slow connection, or when you don't want files going out for a while, click **Pause** in the status bar (or right-click the tray icon and pick **Pause sync**). Pick how long: 30 minutes, 1 hour, 3 hours, until tomorrow morning or until you resume. While paused no folder sends or receives, but everything you save is kept as versions; team chat isn't affected. **Sync now** on a folder still syncs it once if you need to. When the time is up, or you click **Resume**, pending changes go out.

If you only want to slow it down rather than stop it, type KB/s values for upload and download in **Settings → General → Speed limit** (e.g. 512 KB/s ≈ 4 Mbit). The limit is for all folders combined, applies right away and stays after a restart; 0 removes it.

### When the disk is full

If incoming changes don't fit on the disk, RustSync doesn't touch any file in that folder; nothing is left half-written and no folder ends up half updated. The folder says **Disk is full** and shows how much space is needed and how much is free (64 MB is kept free so the system stays healthy), and the tray icon turns red. Free up some space and sync picks up again on the next try, once a minute, or right away when you click **Sync now**. Changes that only delete files still go through, since they free up space.

### Updates

The app checks for a new version at startup; you can also check from **Settings → Check for updates**. When one is available, the version badge in the title bar turns into **Update**; click it and the app's own update screen shows the download progress and release notes, installs quietly in the background and reopens by itself. Your files, history and settings stay as they are.

### Files that don't sync (Excluded)

A folder's **Excluded** tab shows it file by file, each marked as syncing or excluded by a rule. Select one or many and click **Exclude** / **Include**. Rules can be removed in bulk or added from the rules list. Rules apply to everyone on the team, and excluding never deletes a file anywhere.

`node_modules/`, `target/`, `build/`, `dist/`, `.git/`, `.vs/`, `.idea/`, database journals (`*.db-wal`, `*.db-shm`, `*.db-journal`), `__pycache__/`, `*.pyc`, `.venv/`, `venv/`, `.next/`, `.pytest_cache/`, `*.tmp`, `desktop.ini`, `Thumbs.db` and `~$*` are excluded by default (you can **Include** them). To write rules by hand, use **Settings → Folders → Files not to sync** or a `.rustsyncignore` file at the folder root, in `.gitignore` syntax.

## How it works

```mermaid
flowchart LR
    A["Save a file"] --> B["20 s timer<br/>(or Sync)"]
    B --> C["Local version<br/>(added to history)"]
    C --> D{"Anyone on the team<br/>online?"}
    D -- no --> W["Waits, sends when someone appears"]
    D -- yes --> E["Encrypted direct connection<br/>(iroh / QUIC)"]
    E --> F{"Same line?"}
    F -- no --> G["Merged automatically"]
    F -- yes --> H["Conflict screen:<br/>you choose"]
    G --> I["Everyone's folder is updated"]
    H --> I
```

Each folder's history is kept on your computer, outside the folder, as a small Git repository. During sync both sides send each other only the versions the other is missing. Before writing to disk, the app checks the file is still exactly as it was before you touched it; if not, it isn't written and your change is merged in the next round. When the team sets a version limit, file contents beyond it are removed from the history while commits stay intact, so every computer remains compatible.

## FAQ

<details>
<summary><b>I used OtonomSync. What happens with RustSync?</b></summary>

After the app updates itself it opens as RustSync. Your team, folders, history, chat and settings stay the same (data moves to `%APPDATA%\RustSync`). The old OtonomSync installation is removed automatically. Teammates who haven't updated yet still sync with you.
</details>

<details>
<summary><b>I deleted a file by accident. Can I get it back?</b></summary>

Yes. In **History**, find the version where it was deleted, click the file, and choose **Restore file**.
</details>

<details>
<summary><b>History takes a lot of space.</b></summary>

The owner or an admin picks how many old versions of each file to keep in **Settings → Team → Version history** (e.g. 10). Extra versions are cleaned up while the app is idle and you're told how much space was freed. The current state of every file and versions from the last 48 hours are always kept.
</details>

<details>
<summary><b>Does it work if we're in different cities?</b></summary>

Yes. iroh first tries to connect computers directly; if that fails, traffic goes through a free relay server. Either way it's end-to-end encrypted, and the relay can't see the content.
</details>

<details>
<summary><b>What happens when a member is removed?</b></summary>

The owner and admins can remove members (an admin can't remove the owner). A removed member can no longer connect to anyone. Their files and history stay on their computer as they were. If you choose **Settings → Leave team** yourself, your files stay put too; only syncing stops.
</details>

<details>
<summary><b>The invite code doesn't work.</b></summary>

Codes are valid for 2 minutes and single use, and close after 5 wrong tries. The boxes check the format right away and tell you about a missing or wrong letter before you join. Old `OS1-` codes and the long codes from 0.4 and earlier still work. Make sure the inviter's app is open, or ask for a **New code**.
</details>

<details>
<summary><b>No sound, or my microphone doesn't work.</b></summary>

1. Make sure both sides are on the latest version.
2. **Settings → Voice and microphone → Test microphone**: the bar should turn green when you speak. If not, choose the right microphone or lower the sensitivity.
3. In Windows **Settings → Privacy & security → Microphone**, desktop apps must be allowed to use the microphone.
4. With **Bluetooth headphones**, leave the output on "Default": the app routes sound to the headset output automatically while the microphone is open.
5. If a member stays "connecting", wait a few seconds. In **Connection diagnostics**, a growing "received" count means audio is arriving; **Copy diagnostics** lets you share the details.
</details>

## Development

Requirements: [Rust](https://rustup.rs) (stable), Node.js 20+, WebView2 on Windows. On Linux also: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`.

```bash
# sync engine tests (including stress tests)
cargo test -p rustsync-core

# screen capture and encoder tests
cargo test -p rustsync-capture

# run the app in development mode
cd apps/desktop
npm install
npx tauri dev

# a second instance on the same computer (separate data folder)
set RUSTSYNC_DATA_DIR=C:\temp\rustsync-second
npx tauri dev
```

To see just the UI with mock data, without Tauri, run `npx vite` in `apps/desktop` and open `http://localhost:5173/preview/index.html?s=pano`. `s` can be: `pano`, `syncing`, `synced`, `manual`, `gecmis`, `surum`, `cakisma`, `sohbet`, `ayarlar`, `ekip`, `welcome`, `invite`, `update`, `voice`, `paylas`, `yayin`, `sesayar`, `buyuk`, `bos`, `haric`. The screenshots in this README come from these scenes, with sample data.

Interface text is written in Turkish and translated with `t("…")`; English strings live in `apps/desktop/src/lib/i18n/*.ts`.

### Releasing

1. Bump the version in `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/package.json` (and `package-lock.json`), the three `Cargo.toml` files (`crates/core`, `crates/capture`, `apps/desktop/src-tauri`) and `Cargo.lock`, then commit and push. The phone app's version lives in `apps/mobile/package.json` and in `Cargo.toml` and `tauri.conf.json` under `apps/mobile/src-tauri`.
2. On GitHub: **Actions → Release → Run workflow** with the tag (e.g. `v0.5.0`).

The workflow runs the tests on Windows, builds the installer (then adds the Linux, macOS and Android packages), signs it for the updater and uploads it with `latest.json` to Releases. The `TAURI_SIGNING_PRIVATE_KEY` secret must be set in the repository settings.

The same workflow also builds the Android APK and adds it to the release. To sign the APK with the same key every time, add two secrets in the repository settings (**Settings → Secrets and variables → Actions**):

```bash
# once, on your own computer (needs Java's keytool)
keytool -genkeypair -v -storetype PKCS12 -keystore rustsync.p12 -alias rustsync -keyalg RSA -keysize 4096 -validity 10000
# ANDROID_KEYSTORE: the file as base64
base64 -w0 rustsync.p12
```

- `ANDROID_KEYSTORE`: the base64 output above
- `ANDROID_KEYSTORE_PASSWORD`: the keystore password

Without them, the APK is signed with a temporary key on each build, and installing a new version on a phone means uninstalling the old one first. Don't lose the keystore file or share it.

### Project layout

```
rustsync/
├── crates/core/          Sync engine: storage, merging, network, team, voice
├── crates/capture/       Screen sharing: window/screen list, thumbnails, capture and H.264 encoding
├── apps/desktop/
│   ├── src-tauri/        Tauri shell: commands, system tray, updater
│   ├── src/              Svelte 5 UI
│   ├── public/           Audio processing (AudioWorklet)
│   └── preview/          UI preview in the browser with mock data
├── apps/mobile/          Android app (Tauri 2 + Svelte 5): files, chat, voice
└── docs/                 Architecture, security, design notes and plans (Turkish)
```

## Status

Version **0.9.110**. More than 200 automated tests run on Linux, Windows and macOS for every push, and the Windows, Linux, macOS and Android apps are built on every push too. What they verify:

- **Data integrity:** Every kind of file (binary, empty, large, Unicode-named, paths over 260 characters) arrives bit for bit. A transfer cut off midway completes intact after the app reopens. Simultaneous edits are never lost; an update to a locked file on Windows is written once the lock is released.
- **Sync:** Merging, conflicts, interrupted and concurrent syncs, syncing after old versions are cleaned up, randomized stress tests on 2 and 3 devices (everyone converges, no version is lost) and end-to-end team sync between three engines over a real network. The stress tests can run with more scenarios on demand (`FUZZ_SEEDS=1000 cargo test --release -p rustsync-core --test fuzz`).
- **Team and security:** Roles and permissions, new members joining, invite attacks, unsafe file paths, lossless migration of the device key to Windows encryption, migrating to team profiles and shutting the engine down safely when switching teams.
- **New in 0.9.5–0.9.7:** The speed limit keeps upload and download under the limit, a running transfer switches to the new speed and files synced under the limit stay intact; chat edits, deletes, replies and reactions show the same on two computers, only the right people can edit or delete, and actions in the same second keep their order; a 6 MB file uploaded from the phone reaches both computers byte for byte, never overwrites an existing file, can't be written outside the folder and leaves no temp file behind.
- **New in 0.9.9:** A folder sent to chat goes into the zip byte for byte with its subfolders and empty folders, without `.git` or shortcuts; any file type goes; the 100 MB limit and an empty folder give a clear message; a 30 MB incompressible attachment of unknown type and a zipped folder reach the other computer byte for byte.
- **New in 0.9.0:** When editing together, nothing either person types is lost and the file is written from one place only; over a one-time link, a 24 MB file and 40 files from 0 bytes to 3 MB arrive byte for byte, an interrupted download resumes, a wrong key is refused and locks the link, an expired or changed file isn't sent, and an existing file is never overwritten; the phone verifies every file it opens and people outside the team can't browse files; the new invite code is single use, lasts 2 minutes and closes after wrong tries; remote control doesn't work without permission and can be taken back.
- **New in 0.9.29:** With a full disk, incoming changes touch no file and leave no temp file, and the same change applies completely once there's space; deletes alone still work on a full disk; between two computers, the receiving side waits while its disk is full and gets the file once space is freed.
- **New in 0.9.33:** The installer is silently installed and launched on Windows and must stay up for 20 seconds (every push, CI).
- **New in 0.9.32:** Opening and closing the native main window's live window 20 times in a row (no crash, memory doesn't grow) while 200 file changes sync; team creation, chat, settings and language changes carrying across both windows (Linux, Xvfb).
- **New in 0.9.31:** The low memory setting is saved when turned on and off, and turning it off twice doesn't fail.
- **New in 0.9.30:** On Linux/macOS the executable bit is recorded, a permission-only change is caught, the receiver gains and loses the bit, and a script stays runnable between two computers; files over 4 GB aren't re-read unless they changed; a file skipped at startup is retried.
- **Features:** File locks, per-computer selective sync, per-file sync notifications, screen frames reaching only viewers, and the screen encoder (no encoding while nobody watches, key frames on source change and on request, color conversion).

Known limits:
- Designed for Windows. The Linux and macOS packages build and the engine tests pass there too, but the app hasn't been tried on a real Linux or Mac computer yet. Screen sharing, push-to-talk and the right-click menu are Windows only.
- The Android app is built automatically but hasn't been widely tried on real phones yet. Please report problems.
- The installer has no code-signing certificate, so SmartScreen warns on first install. Updates are signed with a separate key and verified.
- Some messages coming from the sync engine (mostly errors) are still in Turkish.

## Support

If you like RustSync, you can support its development on Patreon, like buying a coffee. In the app, **Settings → General → Support** opens the same page.

<p align="center">
  <a href="https://www.patreon.com/cw/ErenGun/membership"><img src="https://img.shields.io/badge/%E2%98%95%20Support%20on%20Patreon-5b8cff?style=for-the-badge&logo=patreon&logoColor=white" alt="Support on Patreon" /></a>
</p>

## License

The main window is built with [Slint](https://slint.dev) (Made with Slint, under its royalty-free license).

Copyright © 2026 Eren Gün. All rights reserved.

You may install and use RustSync, and read and build the source code for your own use. **Rights to publish, distribute, share and release derived versions belong solely to the copyright holder.** See [LICENSE](LICENSE) for details.
