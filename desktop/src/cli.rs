//! Command-line arguments: `typo [folder | file]`, `typo mcp --folder <path>` and `typo sync`.

use std::path::PathBuf;

/// What was named on the command line: a folder to open as a vault, or a file to open alongside
/// the vault (or inside it if the file belongs to it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartTarget {
    Vault(PathBuf),
    File(PathBuf),
}

/// A folder or file named on the command line.
pub fn start_target() -> Option<StartTarget> {
    if rune::is_headless() {
        return std::env::var_os("TYPO_FOLDER").map(|p| StartTarget::Vault(PathBuf::from(p)));
    }
    let arg = rune::extra_args().iter().map(PathBuf::from).find(|p| p.exists())?.canonicalize().ok()?;
    if arg.is_dir() {
        Some(StartTarget::Vault(arg))
    } else {
        Some(StartTarget::File(arg))
    }
}

/// Runs `typo mcp`, if that is what was asked. Returns false to start the app instead.
pub fn run_subcommand() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("mcp") => {
            let folder = args.iter().position(|a| a == "--folder").and_then(|i| args.get(i + 1)).map(PathBuf::from);
            let Some(folder) = folder else {
                eprintln!("Usage: typo mcp --folder <path>");
                std::process::exit(2);
            };
            if !folder.is_dir() {
                eprintln!("typo mcp: {} is not a folder", folder.display());
                std::process::exit(2);
            }
            if let Err(e) = crate::mcp::serve_stdio(folder) {
                eprintln!("typo mcp: {e}");
                std::process::exit(1);
            }
            true
        }
        Some("sync") => std::process::exit(crate::sync::headless::main(&args[1..])),
        Some("--version" | "-V") => {
            println!("typo {}", crate::update::CURRENT);
            true
        }
        Some("--help" | "-h") => {
            println!("Typo, a plain editor for folders of Markdown files.\n\nUsage:\n  typo [folder | file]        Open the app, optionally on a folder or local file\n  typo mcp --folder <path>    Serve a folder to AI apps over MCP (stdio)\n  typo sync [--folder <path>] Sync a folder once, with no window (default: Documents)\n  typo --version              Print the version");
            true
        }
        _ => false,
    }
}
