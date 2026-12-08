use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use arbol_core::{format_size, Metric, Node, ScanMethod, ScanOptions, Scanner};
use clap::Parser;

/// Scan a drive or folder and rank its folders from largest to smallest.
#[derive(Parser, Debug)]
#[command(name = "arbol", version)]
struct Args {
    /// Drive or folder to scan, e.g. C:\ or /home (or an NTFS disk image file)
    #[arg(default_value = ".")]
    path: PathBuf,

    /// How many folder levels to show
    #[arg(short, long, default_value_t = 1)]
    depth: usize,

    /// How many folders to show per level (or in total with --flat)
    #[arg(short = 'n', long, default_value_t = 20)]
    top: usize,

    /// List the largest folders anywhere in the tree instead of a tree view
    #[arg(short, long)]
    flat: bool,

    /// Rank by size on disk instead of file size (same on Windows for now)
    #[arg(long)]
    on_disk: bool,

    /// Stay on the filesystem of PATH (Unix only)
    #[arg(short = 'x', long)]
    one_file_system: bool,

    /// Always list folders one by one, never use the fast NTFS scan
    #[arg(long, conflicts_with = "mft")]
    walk: bool,

    /// Only use the fast NTFS scan (Windows: needs an administrator terminal)
    #[arg(long)]
    mft: bool,

    /// Worker threads (0 = one per CPU core)
    #[arg(short = 'j', long, default_value_t = 0)]
    threads: usize,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let metric = if args.on_disk {
        Metric::Allocated
    } else {
        Metric::Size
    };

    let scanner = Scanner::new(ScanOptions {
        one_file_system: args.one_file_system,
        threads: args.threads,
        method: if args.walk {
            ScanMethod::Walk
        } else if args.mft {
            ScanMethod::Mft
        } else {
            ScanMethod::Auto
        },
        ..ScanOptions::default()
    });

    let started = Instant::now();
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let reporter = io::stderr().is_terminal().then(|| {
        let progress = scanner.progress();
        thread::spawn(move || {
            // Stops when the sender is dropped (Disconnected) after the scan.
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                done_rx.recv_timeout(Duration::from_millis(150))
            {
                let p = progress.snapshot();
                eprint!(
                    "\rScanning… {} files, {} folders, {}   ",
                    p.files,
                    p.dirs,
                    format_size(p.bytes)
                );
            }
            eprint!("\r\x1b[2K");
        })
    });

    let result = scanner.scan(&args.path);
    drop(done_tx);
    if let Some(handle) = reporter {
        let _ = handle.join();
    }

    let mut tree = match result {
        Ok(tree) => tree,
        Err(err) => {
            eprintln!("arbol: cannot scan {}: {err}", args.path.display());
            return ExitCode::FAILURE;
        }
    };
    if metric != Metric::Size {
        tree.sort_by(metric);
    }

    let elapsed = started.elapsed();
    let stats = scanner.progress().snapshot();
    let mut out = io::stdout().lock();
    let printed = if args.flat {
        print_flat(&mut out, &tree, &args, metric)
    } else {
        print_tree(&mut out, &tree, &args, metric)
    };
    if let Err(err) = printed {
        if err.kind() != io::ErrorKind::BrokenPipe {
            eprintln!("arbol: {err}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    eprintln!(
        "\n{} in {} files and {} folders, scanned in {:.2}s{}{}",
        format_size(tree.metric(metric)),
        tree.files,
        tree.dirs,
        elapsed.as_secs_f64(),
        if stats.fast { " (fast NTFS scan)" } else { "" },
        if stats.errors > 0 {
            format!(" ({} folders or files could not be read)", stats.errors)
        } else {
            String::new()
        }
    );
    ExitCode::SUCCESS
}

const HEADER: &str = "      SIZE      %     FILES  FOLDER";

fn row(
    out: &mut impl Write,
    node: &Node,
    total: u64,
    metric: Metric,
    label: &str,
) -> io::Result<()> {
    let value = node.metric(metric);
    let pct = if total == 0 {
        0.0
    } else {
        value as f64 * 100.0 / total as f64
    };
    writeln!(
        out,
        "{:>10} {:>6.1}% {:>9}  {}{}",
        format_size(value),
        pct,
        node.files,
        label,
        if node.error { "  [access denied]" } else { "" }
    )
}

fn print_tree(out: &mut impl Write, tree: &Node, args: &Args, metric: Metric) -> io::Result<()> {
    writeln!(out, "{HEADER}")?;
    let total = tree.metric(metric);
    row(out, tree, total, metric, &tree.name)?;
    print_children(out, tree, total, metric, args, 1, "")
}

fn print_children(
    out: &mut impl Write,
    node: &Node,
    total: u64,
    metric: Metric,
    args: &Args,
    level: usize,
    prefix: &str,
) -> io::Result<()> {
    if level > args.depth {
        return Ok(());
    }
    let shown = node.children.len().min(args.top);
    let hidden = &node.children[shown..];
    for (i, child) in node.children[..shown].iter().enumerate() {
        let last = i + 1 == shown && hidden.is_empty();
        let branch = if last { "└─ " } else { "├─ " };
        row(
            out,
            child,
            total,
            metric,
            &format!("{prefix}{branch}{}", child.name),
        )?;
        let next = format!("{prefix}{}", if last { "   " } else { "│  " });
        print_children(out, child, total, metric, args, level + 1, &next)?;
    }
    if !hidden.is_empty() {
        let rest = Node {
            size: hidden.iter().map(|n| n.size).sum(),
            allocated: hidden.iter().map(|n| n.allocated).sum(),
            files: hidden.iter().map(|n| n.files).sum(),
            ..Node::default()
        };
        let label = format!("{prefix}└─ ({} more folders)", hidden.len());
        row(out, &rest, total, metric, &label)?;
    }
    Ok(())
}

fn print_flat(out: &mut impl Write, tree: &Node, args: &Args, metric: Metric) -> io::Result<()> {
    writeln!(out, "{HEADER}")?;
    let total = tree.metric(metric);
    for (path, node) in tree.largest(&args.path, args.top, metric) {
        row(out, node, total, metric, &path.display().to_string())?;
    }
    Ok(())
}
