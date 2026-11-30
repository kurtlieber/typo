Typo 2.7.0 adds a local file tree in the sidebar so you can open and edit arbitrary plain-text and Markdown files on disk alongside your synced vault.

## Download

| Platform | File | How to start it |
| --- | --- | --- |
| Linux, x86-64 | `typo-2.7.0-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. Then open Typo from the app launcher, or run `typo`. |
| macOS, Apple silicon | `typo-2.7.0-macos-arm64.zip` | Unzip it and move `Typo.app` to Applications. The app is not notarized, so right-click it and choose **Open** the first time. |
| Windows, x86-64 | `typo-2.7.0-windows-x86_64.zip` | Unzip it and run `typo.exe`. The app is not signed, so Windows SmartScreen can warn you. Choose **More info**, then **Run anyway**. |

There is no Android APK.

In Typo 2.0.0 or later, select **Update** at the top right to install this version. Quire 1.0.0 and 1.1.0 can't install Typo themselves: see the [2.0.0 notes](https://github.com/kurtlieber/typo/releases/tag/v2.0.0) to move from Quire.

## Changed since 2.6.3

- **Browse and edit local files alongside your vault.** A second, lazy-loaded file tree sits below your synced folder tree in the sidebar (`local ~`). Expand directories, step up to parent folders, toggle hidden dotfiles (`.*`), or pick any root folder—or open a file directly with `Ctrl+Shift+O` (`⌘⇧O` on macOS) or the command palette.
- **Any plain-text file, saved in place without sync.** Local files open in the same tab bar (with a file icon and a `local` badge in the breadcrumb), auto-save back to their original path preserving line endings and permissions, reload external changes, and stay out of sync, search, tags, backlinks and MCP. Markdown files keep preview, syntax highlighting and outline headings; non-Markdown text files open in plain source mode. Open local tabs start fresh each session.
- **Open local files from the command line.** Passing a file path to `typo /path/to/file` opens it as a local tab alongside your last vault (or as a vault note if it belongs to that vault).
