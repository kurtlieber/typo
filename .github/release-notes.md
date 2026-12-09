Typo 2.7.1 fixes an auto-save race that could drop the last few characters you typed.

## Download

| Platform | File | How to start it |
| --- | --- | --- |
| Linux, x86-64 | `typo-2.7.1-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. Then open Typo from the app launcher, or run `typo`. |
| macOS, Apple silicon | `typo-2.7.1-macos-arm64.zip` | Unzip it and move `Typo.app` to Applications. The app is not notarized, so right-click it and choose **Open** the first time. |
| Windows, x86-64 | `typo-2.7.1-windows-x86_64.zip` | Unzip it and run `typo.exe`. The app is not signed, so Windows SmartScreen can warn you. Choose **More info**, then **Run anyway**. |

There is no Android APK.

In Typo 2.0.0 or later, select **Update** at the top right to install this version. Quire 1.0.0 and 1.1.0 can't install Typo themselves: see the [2.0.0 notes](https://github.com/kurtlieber/typo/releases/tag/v2.0.0) to move from Quire.

## Changed since 2.7.0

- **No more dropped keystrokes during auto-save.** The folder watcher and local-file poller now track the disk writer's sequence number and drain outside changes before flushing dirty notes, so Typo's own previous auto-save can no longer be mistaken for an external edit and overwrite the last 0.5 s of typing.
- **Standalone local files stay saved when sync flushes.** Sync's quiet flush now writes dirty standalone local files alongside vault notes instead of clearing their dirty flag without saving.
