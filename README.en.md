<p align="center">
  <img src="docs/images/logo.png" width="128" alt="RustSync logo" />
</p>

<h1 align="center">RustSync</h1>

<p align="center"><a href="README.md">Türkçe</a> · <b>English</b></p>

<p align="center">
  <b>Your own OneDrive for your team's folders.</b><br />
  Keeps the folders you choose in sync with everyone on your team, keeps every version of every file,<br />
  and brings the team together with chat, a voice channel and screen sharing.<br />
  No server, no cloud: your files travel end-to-end encrypted, straight between your computers.
</p>

<p align="center">
  <a href="https://github.com/Watercityli/rustsync/releases/latest"><img src="https://img.shields.io/badge/version-0.8.2-5b8cff" alt="Version 0.8.2" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-5b8cff" alt="Platform: Windows 10 / 11" />
  <img src="https://img.shields.io/badge/core-Rust-dea584" alt="Core: Rust" />
  <img src="https://img.shields.io/badge/UI-Tauri%202%20%2B%20Svelte%205-24c8db" alt="UI: Tauri 2 + Svelte 5" />
  <img src="https://img.shields.io/badge/tests-166%20passing-3ddc97" alt="166 tests passing" />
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

## What's new (0.8.2)

- ⚡ **The picker no longer stutters (0.8.2):** While the picker is open, the background blur and animations stop, and thumbnails refresh one at a time, only for visible cards, every three seconds. RustSync's own window is no longer previewed, because that froze the UI and forced a full redraw each time. Downscaling is faster too.
- 🖥️ **RustSync's own share picker:** The screen button now opens RustSync's own window instead of the plain Windows and browser list. Windows and screens sit on separate tabs, each with a live thumbnail and the app's icon. Minimized windows show up too. Quality and frame rate are picked in the same window; **Enter** or a double-click starts sharing.
- 🚫 **No more sharing bar at the bottom:** The "sharing" bar that opened at the bottom of the screen, and its separate window on the taskbar, are gone. Capture and encoding now happen inside RustSync.
- 🔁 **Change source:** Switch to another window or screen without ending the stream; viewers keep watching.
- 🔔 **Told when it ends:** If you close the window you're sharing, the stream ends by itself and a notification says so.
- 🪶 **No work when nobody watches:** Video is only encoded while someone watches or while you watch your own stream. Thumbnails exist only while the picker is open and leave memory when it closes.

<p align="center">
  <img src="docs/images/ekran-paylasimi.png" width="820" alt="RustSync's own screen share picker: windows, thumbnails, quality and frame rate" />
</p>

<details>
<summary>New in 0.8</summary>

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


- 📎 **Files, photos and voice messages in chat:** Send files up to 25 MB with the paperclip button or by dragging them onto the chat, paste photos from the clipboard, and press the microphone button to record a voice message. Photos open full size, voice messages play with a waveform, and files save in one click.
- 🛡️ **Team roles and permissions:** Whoever creates the team is the **Owner** and can make anyone an **Admin**. Removing members and changing the team name and rules belong to admins; the team decides whether members can invite. Settings → **Team** has been redesigned.
- 🗜️ **History no longer bloats:** The team chooses how many past versions of each file to keep (3, 5, 10, 25, 50, 100 or all). Old versions are cleaned up while the app is idle; the current state of every file and the last 48 hours are always kept, and sync keeps working.
- 🔑 **New invite code:** A code starting with `OS1-`, split into groups of five. Every new code is completely different, your computer's address is encrypted inside it, and a partly copied code is caught before joining.
- 🎧 **Hear yourself:** While in the voice channel, the ear button on the bottom bar lets you listen to your own voice to check how the team hears you.
- 🌐 **English interface:** Settings → General → **Language**.
- 🪟 **New title bar:** The version badge sits next to the window buttons; when an update is available it turns into "Update" and fills up while downloading. The window buttons were redesigned.
- ✨ Modern **+/−** markers in history, a redesigned **Excluded** screen, and a smaller, faster build.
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
| **Screen sharing** | 720p or 1080p, up to 60 fps. Pick a window or screen in RustSync's own picker (with thumbnails) and switch source without ending the stream. A **LIVE** badge on the sharer's name; you can watch your own stream too. Video is encoded with H.264 only while someone watches, and only goes to viewers. |

### 🛡️ Sync and safety

| | |
|---|---|
| **Automatic or manual** | Saving starts a 20-second timer; once changes stop, they're sent. Turn it off per folder if you like: then nothing moves until you press **Sync**. |
| **Version history** | Every sync is a version. Right-click in File Explorer → **RustSync: Version history** to see every version of a file and go back in one click. You can also revert the whole folder. Restoring never deletes history. If the team wants, only the last N versions of each file are kept so history doesn't bloat. |
| **Smart merging** | Changes on different lines merge automatically. If they're on the same line, both versions appear side by side: **Mine**, **Theirs**, **Both** or **Edit**. |
| **Zero data loss** | A file you're saving is never overwritten during sync. Files are transferred byte for byte. Verified with randomized stress tests on 2 and 3 devices. |
| **Direct and encrypted** | Computers connect to each other with [iroh](https://iroh.computer) (QUIC). No ports to open, no need to be on the same network, and traffic is end-to-end encrypted. Your device key is protected by Windows' own encryption (DPAPI). |
| **Large files** | Gigabyte files travel in pieces; if the connection drops they resume where they left off, and every piece is verified. Progress bar and "uploading / uploaded / sync complete" notifications. An unreadable file doesn't stop sync; it's skipped and retried. |
| **Stays out of your project** | No `.git` or hidden files inside your folder. History lives under `%APPDATA%\RustSync`, and your own Git repo, if you have one, is left alone. |

### 🪶 Lightweight

Rust core. **~17 MB RAM** when idle, no open network session or constantly running timer. Closing the window unloads the UI completely and the app waits in the tray. While the window is open, the WebView2 that draws the UI runs in low-memory mode (no GPU process, a single renderer) and releases its caches when the window is in the background. The voice channel only runs while you're in it.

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

You only install once: the app finds later versions itself and offers **Update now**.

## Usage

### 1. Create or join a team

- **Creating the team:** Type a team name and click **Create team**.
- **Joining:** Paste the invite code you received into the **Join with invite** box and click **Join**.

### 2. Invite members

1. Click **Invite** in the top right, then **Copy code**.
2. Send the code through a channel you trust (WhatsApp, Discord…).
3. When they join, the window says "… joined the team".

A code is valid for **10 minutes** and **single use**. **New code** invalidates the previous one, and every new code is completely different. By default everyone on the team can invite; the owner or admins can restrict this to admins in **Settings → Team**. Everyone recognizes the new member automatically.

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

Type a message and press Enter. To attach, use the paperclip, drag files onto the chat, or paste an image. Press the microphone button once to start a voice message, then **Send** or **Cancel**. Attachments up to 25 MB; for bigger files use a shared folder.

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

Codes are valid for 10 minutes and single use. The code box checks the format right away; if it says the text doesn't look like an invite code, it was copied partially. Long codes from 0.4 and earlier still work. Make sure the inviter's app is open, or ask for a **New code**.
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

Requirements: [Rust](https://rustup.rs) (stable), Node.js 20+, WebView2 on Windows.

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

1. Bump the version in `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/package.json` (and `package-lock.json`), the three `Cargo.toml` files (`crates/core`, `crates/capture`, `apps/desktop/src-tauri`) and `Cargo.lock`, then commit and push.
2. On GitHub: **Actions → Release → Run workflow** with the tag (e.g. `v0.5.0`).

The workflow runs the tests on Windows, builds the installer, signs it for the updater and uploads it with `latest.json` to Releases. The `TAURI_SIGNING_PRIVATE_KEY` secret must be set in the repository settings.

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
└── docs/                 Architecture, security, design notes and plans (Turkish)
```

## Status

Version **0.8.2**. 168 automated tests run on Linux and Windows for every push. What they verify:

- **Data integrity:** Every kind of file (binary, empty, large, Unicode-named, paths over 260 characters) arrives bit for bit. A transfer cut off midway completes intact after the app reopens. Simultaneous edits are never lost; an update to a locked file on Windows is written once the lock is released.
- **Sync:** Merging, conflicts, interrupted and concurrent syncs, syncing after old versions are cleaned up, randomized stress tests on 2 and 3 devices (everyone converges, no version is lost) and end-to-end team sync between three engines over a real network.
- **Team and security:** Roles and permissions, new members joining, invite attacks, unsafe file paths, lossless migration of the device key to Windows encryption, migrating to team profiles and shutting the engine down safely when switching teams.
- **Features:** File locks, per-computer selective sync, per-file sync notifications, screen frames reaching only viewers, and the screen encoder (no encoding while nobody watches, key frames on source change and on request, color conversion).

Known limits:
- Designed for Windows; macOS and Linux compile but are untested.
- The installer has no code-signing certificate, so SmartScreen warns on first install. Updates are signed with a separate key and verified.
- Some messages coming from the sync engine (mostly errors) are still in Turkish.

## Support

If you like RustSync, you can support its development on Patreon, like buying a coffee. In the app, **Settings → General → Support** opens the same page.

<p align="center">
  <a href="https://www.patreon.com/cw/ErenGun/membership"><img src="https://img.shields.io/badge/%E2%98%95%20Support%20on%20Patreon-5b8cff?style=for-the-badge&logo=patreon&logoColor=white" alt="Support on Patreon" /></a>
</p>

## License

Copyright © 2026 Eren Gün. All rights reserved.

You may install and use RustSync, and read and build the source code for your own use. **Rights to publish, distribute, share and release derived versions belong solely to the copyright holder.** See [LICENSE](LICENSE) for details.
