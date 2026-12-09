Typo 2.7.2 hardens multi-device sync against concurrent manifest races, case-sensitivity collisions, and transient errors.

## Download

| Platform | File | How to start it |
| --- | --- | --- |
| Linux, x86-64 | `typo-2.7.2-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. Then open Typo from the app launcher, or run `typo`. |
| macOS, Apple silicon | `typo-2.7.2-macos-arm64.zip` | Unzip it and move `Typo.app` to Applications. The app is not notarized, so right-click it and choose **Open** the first time. |
| Windows, x86-64 | `typo-2.7.2-windows-x86_64.zip` | Unzip it and run `typo.exe`. The app is not signed, so Windows SmartScreen can warn you. Choose **More info**, then **Run anyway**. |

There is no Android APK.

In Typo 2.0.0 or later, select **Update** at the top right to install this version. Quire 1.0.0 and 1.1.0 can't install Typo themselves: see the [2.0.0 notes](https://github.com/kurtlieber/typo/releases/tag/v2.0.0) to move from Quire.

## Changed since 2.7.1

- **Atomic manifest updates (`If-Match` / `If-None-Match`).** Sync now commits the remote manifest with ETag / generation compare-and-swap (retrying on 412/409) and deletes removed objects only after the manifest commit succeeds, preventing concurrent uploads from clobbering each other's entries and preventing a delete from erasing a newer edit made on another device.
- **Case-sensitivity protection across macOS/Windows and Linux.** When a case-insensitive device pulls a note whose path differs only in letter case from an existing note, Typo keeps both versions by saving the colliding file as a conflict copy instead of overwriting on disk.
- **Safer sync base and headless locking.** Unrelated local-file or settings write errors no longer wipe the vault's sync base record; already-missing files no longer count as delete failures; temp files use PID-unique names; and headless `typo sync` takes a file lock so manual runs serialize cleanly with scheduled timers.
- **Smoother "On save" syncing.** Saves now debounce 1.5 s after typing pauses instead of firing mid-sentence, external/MCP edits trigger a sync, failed automatic syncs retry with exponential backoff, and "On save" also checks for remote changes every 5 minutes when idle.
- **Edge-case fixes.** A 404 during download no longer resurrects a deleted note; switching remotes mid-sync drops the stale outcome; manual **Sync now** reports the post-pull note count; conflict copies normalize CRLF; headless sync skips a redundant second round on already-uploaded conflicts; and folder removal checks for images as well as notes.
