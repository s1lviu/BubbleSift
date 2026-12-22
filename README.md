<img src="docs/bubblesift.png" align="right" alt="BubbleSift icon" width="82">

# BubbleSift — iMessage cleanup for Mac

Find large iMessage attachments on your Mac, see which videos you sent, and open the original conversation before you delete anything. BubbleSift is an open-source macOS app and Rust CLI. It scans the local Apple Messages index in read-only mode.

**[Download for Apple Silicon](https://github.com/s1lviu/BubbleSift/releases/tag/v0.2.1)** · [Build from source](#build-from-source) · [Command line](#command-line)

[![macOS build and tests](https://github.com/s1lviu/BubbleSift/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/s1lviu/BubbleSift/actions/workflows/ci.yml) &nbsp; [MIT license](LICENSE)

![BubbleSift on macOS showing sent and received iMessage attachments sorted by size, with a date cutoff and a 150 MB filter](docs/imessage-attachments-mac.png)

*Example with fictional chats and files. Seven messages from before 2025 contain 5.32 GB of matching attachments. Chat and file names are hidden by default.*

## Install on macOS

1. Download `BubbleSift-macOS-arm64.zip` from the [v0.2.1 preview](https://github.com/s1lviu/BubbleSift/releases/tag/v0.2.1). Unzip it and move **BubbleSift.app** to **Applications**.
2. Open BubbleSift from Finder. If you see **Connect Messages**, click **Choose Messages Folder…**. When the picker opens in `~/Library/Messages`, leave the files unselected and click **Choose Messages**.
3. When you see the list, you can start filtering. Leave **UI Assist** off for manual review.

The download is for Apple Silicon and targets macOS 14 or later. It is signed locally and has no Apple notarization. If [macOS blocks the download](https://support.apple.com/en-us/102445), review the code and [build locally](#build-from-source). The Messages database and interface vary across macOS versions. Older layouts may be unsupported.

<details>
<summary>What if macOS still blocks access to Messages?</summary>

- If the picker opens elsewhere, cancel it and click **Copy path**. Open the picker again, press ⇧⌘G, paste the path and press Return.
- Click **Open Files & Folders**. On macOS 27.3 or later, find BubbleSift or use **+** to add it. **Show in Finder** locates the copy you opened. If macOS offers **Choose Folder**, [limit access to Messages](https://support.apple.com/en-us/149699).
- Return to BubbleSift. It checks access automatically. Click **Check again** to retry or relaunch if macOS asks. Terminal and Finder launches can have different permissions. A [locally signed rebuild](https://developer.apple.com/forums/thread/678819) may trigger a new prompt.
- If the local index is missing, open Apple Messages, sign in and let your conversations load. An unsupported database layout requires a compatibility fix.

</details>

## Find large attachments and old messages

| What you want to find | Filters to use |
| --- | --- |
| The largest videos you sent | **Sent by me** → **Video** → **Largest** |
| Photos you received in 2024 | **Received** → **Photo**, **Since** 1 Jan 2024, **Before** 1 Jan 2025 |
| Attachments from before 2025, like the screenshot | **Both** → **Attachments**, **Before** 1 Jan 2025, **Min MB** 150 |
| Messages in a single conversation | Click its **Chat** label, then sort by **Oldest** or **Newest** |
| All messages, including text-only messages | **Both** → **All types**, clear **Min MB** and uncheck **Has iCloud record** |

**Since** includes the selected day. **Before** excludes it. Both use local time. Click the month or year in the calendar to jump, or choose **Clear date** to remove a boundary.

Hover over a row to inspect up to 20 files. Check rows to make a review list, then choose **Open next selected**. Changing a filter clears the checkmarks.

## Review and delete in Apple Messages

Click **Open** to jump to the conversation. Opening a chat can mark it read. The jump uses an undocumented Messages link and can land on a different bubble. Check the conversation, date, time and **entire album** before selecting the bubble and pressing Delete in Messages. Click **Refresh** when you return to BubbleSift.

> [!WARNING]
> With Messages in iCloud turned on, [deletions sync across your devices](https://support.apple.com/guide/messages/delete-messages-and-conversations-icht1035/mac). BubbleSift never empties Recently Deleted.

<details>
<summary>Optional UI Assist for one message or a nearby group (experimental)</summary>

The Swift helper reads the visible Messages interface. Enable **UI Assist** and click **Open Settings** if needed. Look for **System & App Protection Override** on macOS 27.3 or later, or **Accessibility** on earlier versions. Use **Show in Finder** and **+** if the app is missing. Where available, [choose Messages only](https://support.apple.com/en-us/149699). Return and click **Recheck**.

BubbleSift uses English throughout. UI Assist checks for the exact **Delete…** action in English or the current macOS language. If Messages uses a different label or time format, turn off **UI Assist** and review the message manually.

**One message.** Click **Open**. A green outline marks a candidate. If several bubbles match, click **Preview** beside one. The local preview may contain private text and expires after 90 seconds. Use **Try Again** to rescan the visible conversation or **Cancel** to stop. After checking the target, **Request Delete…** asks Messages to show its confirmation. BubbleSift never accepts that confirmation.

**Several messages.** Click the chat label first, sort by date and check nearby messages that fit in one view. Click **Select in Messages** and keep the window still. With **Ready**, follow the outlines. Click the first bubble, then Shift-click the last for a range or Command-click each additional bubble. With **Auto ready**, the helper can try the selection for you. It checks after each click and stops if the selection differs.

Check every selected bubble even when the outlines turn green. Click empty chat space to clear an incorrect selection. **Close guide** only hides the guide. You press Delete and confirm in Messages yourself. The helper sends no group delete action.

**Request Auto** can ask for [control of the entire Mac](https://support.apple.com/en-us/149699). Skip it to keep guided selection. The helper matches by visible minute, side and order. These cannot uniquely identify a message. Albums, links, scrolling and messages in the same minute can cause ambiguous matches. Use **Open next selected** if unsure. The final deletion flow has not been tested end to end.

</details>

## What the storage numbers mean

- **Min MB** applies to the combined size of matching files in each message. Three 20 MB photos in one album pass a 50 MB filter. Decimal MB and GB are used throughout.
- **Distinct attachments** counts each attachment row once. Identical files with separate IDs can still appear twice.
- **Has iCloud record** checks for a local `ck_record_id`. It cannot verify that a file is still in iCloud or predict how much space a deletion will free.

## Command line

The bundled CLI uses the same scanner. This command applies the filters in the screenshot and prints only the totals.

```sh
app=/Applications/BubbleSift.app/Contents/MacOS/bubblesift
"$app" --direction both --min-mb 150 --before 2025-01-01 --summary
```

List your largest sent videos, check incoming files with iCloud record IDs, or review older messages interactively.

```sh
"$app" --direction sent --kind video --sort largest --limit 10
"$app" --direction received --cloud --min-mb 50 --summary
"$app" --direction both --kind all --before 2024-01-01 --review
"$app" --help
```

The default is 25 rows of sent attachments. Use `--limit 0` for all rows, `--chat NUMBER` for one conversation or `--names` for labels. In `--review`, press `o` to open, Return to skip or recheck, and `q` to quit. The bundled app supports `--gui` and optional `--assist` with `--gui` or `--review`.

## Privacy

The [SQLite reader](src/store.rs) opens `~/Library/Messages/chat.db` read-only and sets `query_only`. The [query](src/scan.sql) reads metadata and skips recoverable entries, system messages, reactions and hidden attachments. It does not retrieve message bodies. The scanner runs locally without copying media or uploading results.

**Reveal names** and `--names` can expose phone numbers. If you [report an issue](https://github.com/s1lviu/BubbleSift/issues), include the macOS version, BubbleSift version and steps to reproduce. Keep databases, personal screenshots and raw CLI output private.

## Build from source

Use a Mac with current stable [Rust](https://www.rust-lang.org/tools/install) and the Xcode command line tools.

```sh
git clone https://github.com/s1lviu/BubbleSift.git
cd BubbleSift
./package.sh
open -R target/BubbleSift.app
```

Move the app from Finder to Applications before granting access. The script builds for the host architecture, tests the Swift helper, signs the bundle ad hoc and honors `CARGO_TARGET_DIR`. For the Rust CLI alone, run `cargo build --release --locked --no-default-features` and use `target/release/bubblesift`.

### Run the tests

```sh
cargo fmt --check
cargo test --release --locked
cargo test --release --locked --no-default-features
cargo clippy --release --locked --all-targets -- -D warnings
```

Tests use temporary databases. The [macOS workflow](.github/workflows/ci.yml) also builds the app and checks the packaged CLI without a Messages account or Accessibility access.
