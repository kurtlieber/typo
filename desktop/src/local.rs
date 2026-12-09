//! Local filesystem browser and standalone plain-text files opened outside the synced vault.
//!
//! Open local files live in memory alongside the vault (never in `vault.files`), save back to
//! their original location without triggering sync, and start fresh each session.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rune::{FileDialogOptions, Tx};

use crate::app::{App, Mode};

/// Key prefix for standalone local files in `tabs`, `active`, `edits`, `dirty` and splits.
pub const PREFIX: &str = "local:";

/// Refuse to open files larger than 10 MB as plain text.
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;

/// Whether a document key names a standalone local file (outside `vault.files`).
pub fn is_local(key: &str) -> bool {
    key.starts_with(PREFIX)
}

/// The document key for a local file path.
pub fn key(path: &Path) -> String {
    format!("{PREFIX}{}", path.to_string_lossy())
}

/// The filesystem path of a local document key.
pub fn path(key: &str) -> Option<PathBuf> {
    key.strip_prefix(PREFIX).map(PathBuf::from)
}

/// Whether a document key should be treated as Markdown (syntax highlighting, preview, outline).
/// Vault notes are always Markdown; local files are Markdown when their extension is `.md` or
/// `.markdown`.
pub fn is_markdown(key: &str) -> bool {
    let Some(raw) = key.strip_prefix(PREFIX) else {
        return true;
    };
    Path::new(raw).extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

/// Display name for a local document key (its file name, keeping its extension).
pub fn file_name(key: &str) -> String {
    let raw = key.strip_prefix(PREFIX).unwrap_or(key);
    Path::new(raw).file_name().map_or_else(|| raw.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Display parent directory for a local document key, with `~` for the home directory.
pub fn parent_display(key: &str) -> String {
    let Some(p) = path(key) else { return String::new() };
    p.parent().map_or_else(String::new, crate::store::tilde)
}

/// The user's home directory (canonicalized), or `/` as a fallback.
pub fn home_dir() -> PathBuf {
    let p = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")));
    p.canonicalize().unwrap_or(p)
}

/// Short label for the local tree's root directory (e.g. `~`, `/`, or the folder's name).
pub fn root_label(root: &Path) -> String {
    let home = home_dir();
    if root == home {
        return "~".into();
    }
    root.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| root.to_string_lossy().into_owned())
}

/// One entry in a lazily listed local directory.
#[derive(Clone, Debug)]
pub struct DirEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub hidden: bool,
}

/// An open standalone local file.
#[derive(Clone, Debug)]
pub struct LocalDoc {
    pub path: PathBuf,
    /// File text normalized to `\n`.
    pub text: String,
    /// Preserve `\r\n` when saving back to disk if the file originally used CRLF.
    pub crlf: bool,
    /// Last observed `(modified, len)` on disk, for external-edit detection.
    pub stamp: Option<(SystemTime, u64)>,
}

impl LocalDoc {
    /// Text ready to write to disk, restoring CRLF if the original file used it.
    pub fn disk_text(&self) -> String {
        if self.crlf { self.text.replace('\n', "\r\n") } else { self.text.clone() }
    }
}

/// State of the local filesystem browser and currently open local files.
#[derive(Clone, Debug)]
pub struct LocalState {
    pub root: PathBuf,
    /// Whether the local file tree pane in the sidebar is expanded.
    pub open: bool,
    /// Whether dotfiles and dotfolders are visible in the local tree.
    pub show_hidden: bool,
    pub expanded: BTreeSet<PathBuf>,
    pub entries: HashMap<PathBuf, Vec<DirEntry>>,
    pub dir_errors: HashMap<PathBuf, String>,
    pub files: BTreeMap<String, LocalDoc>,
    /// Last app-clock timestamp at which open local files were checked for outside edits.
    pub last_check: f64,
}

impl LocalState {
    pub fn new() -> Self {
        let root = home_dir();
        let mut s = LocalState {
            root: root.clone(),
            open: true,
            show_hidden: false,
            expanded: BTreeSet::new(),
            entries: HashMap::new(),
            dir_errors: HashMap::new(),
            files: BTreeMap::new(),
            last_check: 0.0,
        };
        s.read_dir(&root);
        s
    }

    /// Reads one directory's immediate children into the cache (non-recursive).
    pub fn read_dir(&mut self, dir: &Path) {
        match std::fs::read_dir(dir) {
            Ok(rd) => {
                let mut list = Vec::new();
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let p = entry.path();
                    // Follow symlinks when deciding whether an entry is a browsable directory.
                    let is_dir = match entry.file_type() {
                        Ok(ft) if ft.is_symlink() => p.is_dir(),
                        Ok(ft) => ft.is_dir(),
                        Err(_) => false,
                    };
                    let hidden = name.starts_with('.');
                    list.push(DirEntry { name, path: p, is_dir, hidden });
                }
                list.sort_by(|a, b| {
                    b.is_dir
                        .cmp(&a.is_dir)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                        .then_with(|| a.name.cmp(&b.name))
                });
                self.dir_errors.remove(dir);
                self.entries.insert(dir.to_path_buf(), list);
            }
            Err(e) => {
                self.entries.insert(dir.to_path_buf(), Vec::new());
                self.dir_errors.insert(dir.to_path_buf(), e.to_string());
            }
        }
    }

    pub fn set_root(&mut self, dir: PathBuf) {
        let dir = dir.canonicalize().unwrap_or(dir);
        if !dir.is_dir() {
            return;
        }
        self.root = dir.clone();
        self.expanded.clear();
        self.entries.clear();
        self.dir_errors.clear();
        self.open = true;
        self.read_dir(&dir);
    }

    pub fn go_up(&mut self) {
        if let Some(parent) = self.root.parent() {
            self.set_root(parent.to_path_buf());
        }
    }

    pub fn go_home(&mut self) {
        self.set_root(home_dir());
    }

    pub fn toggle_dir(&mut self, dir: &Path) {
        if !self.expanded.remove(dir) {
            self.expanded.insert(dir.to_path_buf());
            self.read_dir(dir);
        }
    }

    pub fn refresh(&mut self) {
        let root = self.root.clone();
        self.read_dir(&root);
        let dirs: Vec<PathBuf> = self.expanded.iter().cloned().collect();
        for d in dirs {
            if d.is_dir() {
                self.read_dir(&d);
            } else {
                self.expanded.remove(&d);
                self.entries.remove(&d);
                self.dir_errors.remove(&d);
            }
        }
    }
}

/// Reads a file from disk if it is plain UTF-8 text (no NUL bytes, within `MAX_BYTES`).
pub fn read_text_file(path: &Path) -> Result<(String, bool, Option<(SystemTime, u64)>), String> {
    let name = path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
    let meta = std::fs::metadata(path).map_err(|e| format!("Could not open {name}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{name} is not a regular file."));
    }
    if meta.len() > MAX_BYTES {
        return Err(format!("{name} is larger than 10 MB, so Typo did not open it."));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Could not read {name}: {e}"))?;
    if bytes.contains(&0) {
        return Err(format!("{name} looks like a binary file, not plain text."));
    }
    let raw = String::from_utf8(bytes).map_err(|_| format!("{name} is not UTF-8 plain text."))?;
    let crlf = raw.contains("\r\n");
    let text = if crlf { raw.replace("\r\n", "\n") } else { raw };
    let stamp = meta.modified().ok().map(|m| (m, meta.len()));
    Ok((text, crlf, stamp))
}

/// Returns the vault-relative path if `path` is a non-hidden `.md` file inside `vault_root`.
pub fn vault_rel(vault_root: &Path, path: &Path) -> Option<String> {
    let root = vault_root.canonicalize().ok()?;
    let canon = path.canonicalize().ok()?;
    let rel = canon.strip_prefix(&root).ok()?;
    let mut parts = Vec::new();
    for c in rel.components() {
        let s = c.as_os_str().to_string_lossy();
        if s.starts_with('.') || s == "node_modules" {
            return None;
        }
        parts.push(s.into_owned());
    }
    if parts.is_empty() {
        return None;
    }
    let joined = parts.join("/");
    if joined.to_lowercase().ends_with(".md") { Some(joined) } else { None }
}

impl App {
    /// Opens an arbitrary plain-text file from the local filesystem. If it is already a note
    /// inside the currently open vault, opens that vault note instead of creating a duplicate.
    pub fn open_local_file(&mut self, path: PathBuf, tx: &mut Tx) {
        let canon = path.canonicalize().unwrap_or(path);
        if let Some(v) = &self.vault
            && let Some(rel) = vault_rel(&v.path, &canon)
            && v.files.contains_key(&rel)
        {
            self.open_file(&rel, None, tx);
            return;
        }
        let k = key(&canon);
        if !self.local.files.contains_key(&k) {
            match read_text_file(&canon) {
                Ok((text, crlf, stamp)) => {
                    self.local.files.insert(k.clone(), LocalDoc { path: canon, text, crlf, stamp });
                }
                Err(msg) => {
                    self.notice = Some(msg);
                    return;
                }
            }
        }
        if !is_markdown(&k) && self.mode == Mode::Preview {
            self.mode = Mode::Source;
        }
        self.open_file(&k, None, tx);
    }

    /// Loads a local file during startup (without a `Tx`), activating its tab alongside the vault.
    pub fn load_local_startup(&mut self, path: PathBuf) {
        let canon = path.canonicalize().unwrap_or(path);
        if let Some(v) = &self.vault
            && let Some(rel) = vault_rel(&v.path, &canon)
            && v.files.contains_key(&rel)
        {
            if !self.tabs.contains(&rel) {
                self.tabs.push(rel.clone());
            }
            self.active = Some(rel);
            self.ensure_edit();
            return;
        }
        let k = key(&canon);
        match read_text_file(&canon) {
            Ok((text, crlf, stamp)) => {
                self.local.files.insert(k.clone(), LocalDoc { path: canon, text, crlf, stamp });
                if !self.tabs.contains(&k) {
                    self.tabs.push(k.clone());
                }
                self.active = Some(k.clone());
                if !is_markdown(&k) {
                    self.mode = Mode::Source;
                }
                self.ensure_edit();
            }
            Err(msg) => {
                self.notice = Some(msg);
            }
        }
    }

    /// Opens the OS file dialog to pick any local text file.
    pub fn open_local_file_dialog(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Open a local file".into(), directory: Some(self.local.root.clone()), ..Default::default() };
        tx.open_file(options, |s: &mut App, result, tx| match result {
            Ok(Some(path)) => s.open_local_file(path, tx),
            Ok(None) => {}
            Err(e) => s.notice = Some(format!("Could not show the file picker: {e}")),
        });
    }

    /// Opens the OS folder dialog to change the local file tree's root folder.
    pub fn pick_local_root_dialog(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Browse a local folder".into(), directory: Some(self.local.root.clone()), ..Default::default() };
        tx.open_folder(options, |s: &mut App, result, _| match result {
            Ok(Some(path)) => s.local.set_root(path),
            Ok(None) => {}
            Err(e) => s.notice = Some(format!("Could not show the folder picker: {e}")),
        });
    }

    /// Reloads open local files if another app modified them on disk while we have no unsaved edits.
    pub(crate) fn poll_local_files(&mut self, t: f64) -> bool {
        if self.local.files.is_empty() || t - self.local.last_check < 1.5 {
            return false;
        }
        self.local.last_check = t;
        let done = self.writer.completed();
        let mut updates = Vec::new();
        for (k, doc) in &self.local.files {
            if self.dirty.contains(k) || self.write_seq.get(k).is_some_and(|&w| w > done) {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&doc.path) else { continue };
            let stamp = meta.modified().ok().map(|m| (m, meta.len()));
            if stamp != doc.stamp
                && let Ok((text, crlf, new_stamp)) = read_text_file(&doc.path)
            {
                updates.push((k.clone(), text, crlf, new_stamp));
            }
        }
        let mut changed = false;
        for (k, text, crlf, stamp) in updates {
            if let Some(doc) = self.local.files.get_mut(&k) {
                doc.stamp = stamp;
                doc.crlf = crlf;
                if doc.text != text {
                    doc.text = text.clone();
                    if let Some(e) = self.edits.get_mut(&k) {
                        let (a, b) = (e.anchor.min(text.len()), e.focus.min(text.len()));
                        e.replace_text(text);
                        e.set_selection(a, b);
                    }
                    changed = true;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use rune::{Env, Runtime};

    use super::*;
    use crate::app::{App, Mode};

    fn setup(name: &str) -> (Runtime<App>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("typo-local-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: tests holding `crate::scroll_tests::ENV` own these process env vars.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("XDG_CONFIG_HOME", dir.join("cfg"));
            std::env::set_var("XDG_DATA_HOME", dir.join("data"));
            std::env::remove_var("TYPO_STATE");
        }
        let rt = Runtime::new(crate::app::init(), crate::ui::view, (1280.0, 800.0), Env { system_dark: false, scale: 1.0 });
        (rt, dir)
    }

    fn frames(rt: &mut Runtime<App>) {
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn local_tree_browses_opens_edits_and_saves_in_place() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut rt, dir) = setup("browse");
        let scratch = dir.join("scratch");
        std::fs::create_dir_all(&scratch).unwrap();
        let txt = scratch.join("notes.txt");
        let md_file = scratch.join("readme.md");
        let hidden = scratch.join(".secret.txt");
        let bin = scratch.join("data.bin");
        std::fs::write(&txt, "line one\r\nline two\r\n").unwrap();
        std::fs::write(&md_file, "# Local Heading\n\nBody text.").unwrap();
        std::fs::write(&hidden, "hidden").unwrap();
        std::fs::write(&bin, [0u8, 1, 2, 3, 255]).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&txt, std::fs::Permissions::from_mode(0o750)).unwrap();
        }

        // Refresh so the newly created scratch dir is listed under HOME.
        rt.update(|s, _| s.local.refresh());
        frames(&mut rt);

        // Both the synced vault tree and the local tree get substantial height in the sidebar.
        let vault_rect = rt.presented("side-scroll").expect("vault scroll area");
        let local_rect = rt.presented("local-scroll").expect("local scroll area");
        assert!(vault_rect.0[3] > 200.0, "vault tree has height: {:?}", vault_rect.0);
        assert!(local_rect.0[3] > 200.0, "local tree has height: {:?}", local_rect.0);
        assert!(local_rect.0[1] >= vault_rect.0[1] + vault_rect.0[3] - 2.0, "local tree sits below vault tree");

        // Expand scratch: hidden file stays out until show_hidden is enabled.
        let scratch_canon = scratch.canonicalize().unwrap();
        rt.update({
            let sc = scratch_canon.clone();
            move |s, _| s.local.toggle_dir(&sc)
        });
        frames(&mut rt);
        let hidden_key = format!("lfile:{}", hidden.canonicalize().unwrap().to_string_lossy().replace('/', "|"));
        assert!(rt.presented(&hidden_key).is_none(), "hidden file is hidden by default");
        rt.update(|s, _| s.local.show_hidden = true);
        frames(&mut rt);
        assert!(rt.presented(&hidden_key).is_some(), "hidden file shows when toggled on");

        // Binary files are refused with a notice.
        rt.update({
            let b = bin.clone();
            move |s, tx| s.open_local_file(b, tx)
        });
        rt.update(|s, _| {
            assert!(s.notice.as_deref().is_some_and(|n| n.contains("binary")));
            assert!(s.local.files.is_empty());
        });

        // Open plain text file: opens in the same tab bar, stays in Source mode, saves back in place.
        rt.update({
            let t = txt.clone();
            move |s, tx| {
                s.mode = Mode::Preview;
                s.open_local_file(t, tx);
            }
        });
        frames(&mut rt);
        let txt_key = key(&txt.canonicalize().unwrap());
        rt.update({
            let k = txt_key.clone();
            move |s, tx| {
                assert_eq!(s.active.as_deref(), Some(k.as_str()));
                assert_eq!(s.mode, Mode::Source, "plain text files force source mode");
                s.toggle_mode(tx);
                assert_eq!(s.mode, Mode::Source, "plain text files cannot switch to preview");
                assert!(!s.files().contains_key(&k), "local file is never added to vault.files");
                s.set_text(&k, "edited line one\nline two\n".into());
                s.flush_notes();
                s.writer.wait(Duration::from_secs(5));
            }
        });
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "edited line one\r\nline two\r\n", "CRLF preserved on save");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&txt).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o750, "file permissions preserved on save");
        }

        // Open local Markdown file: preview works, outline shows headings, no vault backlinks.
        rt.update({
            let m = md_file.clone();
            move |s, tx| {
                s.open_local_file(m, tx);
                s.toggle_mode(tx);
            }
        });
        frames(&mut rt);
        rt.update(|s, _| {
            assert_eq!(s.mode, Mode::Preview, "local markdown file supports preview");
        });
        assert!(rt.presented("outline").is_some(), "local markdown shows outline");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_tabs_start_fresh_each_session() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut rt, dir) = setup("session");
        let outside = dir.join("scratch.md");
        std::fs::write(&outside, "# Scratch").unwrap();

        rt.update({
            let o = outside.clone();
            move |s, tx| {
                s.open_local_file(o, tx);
                s.flush_all();
            }
        });
        // Re-initializing starts with vault tabs only, no persisted local tabs.
        let fresh = crate::app::init();
        assert!(fresh.local.files.is_empty());
        assert!(fresh.tabs.iter().all(|t| !is_local(t)), "local tabs are not restored");
        assert!(fresh.active.as_deref().is_none_or(|a| !is_local(a)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vault_note_opened_from_local_tree_uses_vault_tab() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut rt, dir) = setup("vault-dedup");
        rt.update(|s, tx| {
            let vpath = s.vault.as_ref().unwrap().path.join("Welcome.md");
            s.open_local_file(vpath, tx);
            assert_eq!(s.active.as_deref(), Some("Welcome.md"));
            assert!(s.local.files.is_empty(), "vault note did not duplicate into local.files");
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_file_reloads_outside_edits_and_flushes_on_close() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut rt, dir) = setup("watch-close");
        let f = dir.join("log.txt");
        std::fs::write(&f, "initial").unwrap();
        let fk = key(&f.canonicalize().unwrap());

        rt.update({
            let f = f.clone();
            move |s, tx| s.open_local_file(f, tx)
        });
        // Simulate an outside edit with different length.
        std::fs::write(&f, "changed outside").unwrap();
        rt.update({
            let fk = fk.clone();
            move |s, _| {
                assert!(s.poll_local_files(10.0));
                assert_eq!(s.note_text(&fk), "changed outside");
                // Edit and close immediately without waiting for debounce.
                s.set_text(&fk, "edited before close".into());
                s.close_tab(&fk);
                s.writer.wait(Duration::from_secs(5));
                assert!(!s.local.files.contains_key(&fk));
            }
        });
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "edited before close");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_root_navigates_up_and_home() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut rt, dir) = setup("nav");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let home = dir.canonicalize().unwrap();
        let sub_c = sub.canonicalize().unwrap();

        rt.update(move |s, _| {
            assert_eq!(s.local.root, home);
            s.local.set_root(sub_c.clone());
            assert_eq!(s.local.root, sub_c);
            s.local.go_up();
            assert_eq!(s.local.root, home);
            s.local.go_up();
            assert_eq!(s.local.root, home.parent().unwrap());
            s.local.go_home();
            assert_eq!(s.local.root, home);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_file_supports_split_and_startup_alongside_vault() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut rt, dir) = setup("split-startup");
        let outside = dir.join("config.toml");
        std::fs::write(&outside, "key = \"value\"\n").unwrap();
        let ok = key(&outside.canonicalize().unwrap());

        rt.update({
            let o = outside.clone();
            let ok = ok.clone();
            move |s, tx| {
                s.load_local_startup(o);
                assert_eq!(s.active.as_deref(), Some(ok.as_str()));
                assert!(s.vault.is_some(), "vault remains open alongside local startup file");
                assert!(s.tabs.iter().any(|t| !is_local(t)), "vault tabs remain open alongside local file");
                s.split_tab("Welcome.md", crate::tabs::Dir::Right, tx);
                assert!(s.split_view().is_some(), "split works between vault note and local file");
            }
        });
        frames(&mut rt);
        assert!(rt.presented("panes").is_some(), "split pane renders with local file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_file_skips_reload_while_write_in_flight() {
        let _env = crate::scroll_tests::ENV.lock().unwrap_or_else(|e| e.into_inner());
        let (mut rt, dir) = setup("in-flight");
        let f = dir.join("draft.txt");
        std::fs::write(&f, "v0").unwrap();
        let fk = key(&f.canonicalize().unwrap());

        rt.update({
            let f = f.clone();
            move |s, tx| s.open_local_file(f, tx)
        });
        // Disk holds a previous save ("hello") whose stamp differs from doc.stamp ("v0"),
        // while a newer write ("hello wor") has been enqueued and cleared from `dirty`
        // but has not yet completed on the writer thread.
        std::fs::write(&f, "hello").unwrap();
        rt.update({
            let fk = fk.clone();
            move |s, _| {
                s.set_text(&fk, "hello wor".into());
                s.dirty.remove(&fk);
                let pending = s.writer.completed() + 1;
                s.record_write(&fk, pending);
                assert!(!s.poll_local_files(10.0), "must not reload stale disk text while write is in flight");
                assert_eq!(s.note_text(&fk), "hello wor");
                // Once the write has completed, a real external change reloads normally.
                s.record_write(&fk, s.writer.completed());
                assert!(s.poll_local_files(12.0));
                assert_eq!(s.note_text(&fk), "hello");
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
