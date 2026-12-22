#[cfg(feature = "desktop")]
mod calendar;
#[cfg(feature = "desktop")]
mod desktop;
mod filter;
mod review;
mod store;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use filter::{Filter, size};
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use store::{Message, Store};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Options {
    #[command(flatten)]
    filter: Filter,
    /// Show file and chat labels. These may include phone numbers.
    #[arg(long)]
    names: bool,
    /// Open the desktop interface. Also the default when launched with no arguments.
    #[arg(long,conflicts_with_all=["review","summary","limit"])]
    gui: bool,
    /// Report totals only.
    #[arg(long,conflicts_with_all=["review","limit"])]
    summary: bool,
    /// Walk through a list interactively in the terminal.
    #[arg(long)]
    review: bool,
    /// Automatically preview one matching bubble in Messages. Requires Accessibility.
    #[arg(long)]
    assist: bool,
    /// Maximum CLI rows (default 25). Zero lists everything.
    #[arg(long)]
    limit: Option<usize>,
}

struct Library {
    db: Store,
    messages: Vec<Message>,
}

fn messages_folder() -> Result<PathBuf> {
    Ok(PathBuf::from(std::env::var_os("HOME").context("Missing HOME")?).join("Library/Messages"))
}

impl Library {
    fn load(names: bool) -> Result<Self> {
        let path = messages_folder()?.join("chat.db");
        let db = Store::open(&path, names)?;
        let messages = db.read(None)?;
        Ok(Self { db, messages })
    }
}

fn main() -> Result<()> {
    let opts = Options::parse();
    opts.filter.validate()?;
    #[cfg(feature = "desktop")]
    if opts.gui || std::env::args_os().len() == 1 {
        return desktop::run(opts);
    }
    if opts.gui {
        bail!("Rebuild with the desktop feature")
    }
    ensure!(
        !opts.assist || opts.review,
        "Use --assist with --review or --gui"
    );
    ensure!(
        !opts.review || io::stdin().is_terminal(),
        "Review needs an interactive terminal"
    );
    let lib = Library::load(opts.names)?;
    let found = opts.filter.apply(&lib.messages)?;
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{} messages · {} distinct attachments · {} indexed",
        found.hits.len(),
        found.count,
        size(found.bytes),
    )?;
    if opts.summary {
        return Ok(());
    }
    let mut helper = review::Helper::default();
    if opts.review {
        writeln!(
            out,
            "Open a bubble, check it in Messages and confirm deletion there. Changes sync via iCloud."
        )?;
        if opts.assist {
            writeln!(
                out,
                "If several bubbles match, click Preview beside one. Check the highlight before requesting Delete."
            )?
        }
    }
    let limit = opts.limit.unwrap_or(25);
    for (pos, hit) in found
        .hits
        .iter()
        .take(if limit == 0 { usize::MAX } else { limit })
        .enumerate()
    {
        let m = &lib.messages[hit.index];
        writeln!(
            out,
            "{:>4}   {}   {:>10}  {:<8}  #{:<5}  {}    {}",
            pos + 1,
            m.when.format("%Y-%m-%d %H:%M"),
            size(hit.bytes),
            m.direction(),
            m.chat,
            m.label,
            m.details_for(&opts.filter)
        )?;
        if !opts.review {
            continue;
        }
        write!(out, "     [o] Open   [Enter] Skip   [q] Quit  ")?;
        out.flush()?;
        match input()?.as_str() {
            "o" => {
                helper.open(&lib, m, opts.assist)?;
                write!(
                    out,
                    "     Return here after reviewing. [Enter] Check and move on   [q] Quit  "
                )?;
                out.flush()?;
                if input()? == "q" {
                    break;
                }
                helper.stop();
                {
                    writeln!(
                        out,
                        "     {}",
                        if lib.db.current(m)? {
                            "Still listed"
                        } else {
                            "No longer listed or changed"
                        }
                    )?;
                }
            }
            "" => continue,
            "q" => break,
            _ => bail!("Unknown command. Stopped without opening anything else."),
        }
    }
    Ok(())
}

fn input() -> Result<String> {
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Ok("q".into());
    }
    Ok(line.trim().to_ascii_lowercase())
}
