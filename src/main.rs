// Playing with paths.

#![warn(bare_trait_objects)]

use chrono::Local;
use clap::{Parser, Subcommand};
use std::{collections::BTreeMap, path::Path};

use rsure::{Store, StoreTags, StoreVersion, Version, log_init, parse_store, show_tree};

// For now, just use the crate's error type.
pub use rsure::Result;

#[derive(Parser)]
#[command(name = "rsure", about = "File integrity")]
struct Opt {
    #[arg(short = 'f', long = "file", default_value = "2sure.dat.gz")]
    /// Base of file name, default 2sure, will get .dat.gz appended
    file: String,
    #[arg(short = 'd', long = "dir", default_value = ".")]
    /// Directory to scan, defaults to "."
    dir: String,
    #[arg(long = "tag")]
    /// key=value to associate with scan
    tag: Vec<String>,
    #[arg(short = 'v', long = "version")]
    version: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(name = "scan")]
    /// Scan a directory for the first time
    Scan,
    #[command(name = "update")]
    /// Update the scan using the dat/weave file
    Update,
    #[command(name = "check")]
    /// Compare the directory with the dat/weave file
    Check {
        #[arg(short = 'i', long = "ignore")]
        /// Tag to ignore when comparing.
        ignore: Vec<String>,
    },
    #[command(name = "signoff")]
    /// Compare dat with bak file, or last two versions in weave file
    Signoff {
        #[arg(short = 'i', long = "ignore")]
        /// Tag to ignore when comparing.
        ignore: Vec<String>,
    },
    #[command(name = "show")]
    /// Pretty print the dat file
    Show,
    #[command(name = "list")]
    /// List revisions in a given sure store
    List,
}

#[allow(dead_code)]
fn main() -> Result<()> {
    log_init();

    let opt = Opt::parse();

    let store = parse_store(&opt.file)?;

    let mut tags = decode_tags(Some(opt.tag.iter().map(|x| x.as_str())));

    add_name_tag(&mut tags, &opt.dir);

    // Note that only the "check" command uses the version tag.
    let latest = match opt.version {
        None => Version::Latest,
        Some(ref x) => Version::Tagged(x.to_string()),
    };

    match &opt.command {
        Command::Scan => {
            rsure::update(&opt.dir, &*store, false, &tags)?;
        }
        Command::Update => {
            rsure::update(&opt.dir, &*store, true, &tags)?;
        }
        Command::Check { ignore } => {
            let ignore: Vec<_> = ignore.iter().map(|x| x.as_str()).collect();
            run_check(&*store, &opt, latest, &ignore)?;
        }
        Command::Signoff { ignore } => {
            let ignore: Vec<_> = ignore.iter().map(|x| x.as_str()).collect();
            let old_tree = store.load_iter(Version::Prior)?;
            let new_tree = store.load_iter(Version::Latest)?;
            println!("signoff {}", opt.file);
            rsure::compare_trees(old_tree, new_tree, Path::new(&opt.dir), &ignore)?;
        }
        Command::Show => {
            println!("show {}", opt.file);
            show_tree(&*store)?;
        }
        Command::List => {
            let version = store.get_versions()?;
            dump_versions(&version);
        }
    }

    Ok(())
}

fn run_check(store: &dyn Store, opt: &Opt, latest: Version, ignore: &[&str]) -> Result<()> {
    // Perform a full scan to a temp store.
    let tdir = tempfile::Builder::new().prefix("rsure").tempdir()?;
    let tpath = tdir.path().join("check.dat.gz");
    let tstore = parse_store(tpath.to_str().unwrap())?;
    let mut tags = BTreeMap::new();
    add_name_tag(&mut tags, &opt.dir);
    println!("Scanning");
    rsure::update(&opt.dir, &*tstore, false, &tags)?;

    let old_tree = store.load_iter(latest)?;
    let new_tree = tstore.load_iter(Version::Latest)?;
    println!("Check {}", opt.file);
    rsure::compare_trees(old_tree, new_tree, Path::new(&opt.dir), ignore)?;
    Ok(())
}

/// Decode the command-line tags.  Tags should be of the form key=value, and multiple can be
/// specified, terminated by the command.  It is also possible to specify --tag multiple times.
fn decode_tags<'a, I>(tags: Option<I>) -> StoreTags
where
    I: Iterator<Item = &'a str>,
{
    match tags {
        None => BTreeMap::new(),
        Some(tags) => tags.map(decode_tag).collect(),
    }
}

fn decode_tag(tag: &str) -> (String, String) {
    let fields: Vec<_> = tag.splitn(2, '=').collect();
    if fields.len() != 2 {
        panic!("Tag must be key=value");
    }
    (fields[0].to_string(), fields[1].to_string())
}

/// If the caller doesn't specify a 'name=' tag, generate one based on the current timestamp.
/// Also will add a 'dir' attribute for where the tree was captured.
fn add_name_tag<P: AsRef<Path>>(tags: &mut StoreTags, dir: P) {
    if !tags.contains_key("name") {
        tags.insert("name".to_string(), Local::now().to_rfc3339());
    }

    if !tags.contains_key("dir") {
        tags.insert(
            "dir".to_string(),
            dir.as_ref()
                .canonicalize()
                .unwrap_or_else(|_| Path::new("invalid").to_owned())
                .to_string_lossy()
                .into_owned(),
        );
    }
}

fn dump_versions(versions: &[StoreVersion]) {
    println!("vers | Time captured       | name");
    println!("-----+---------------------+------------------");
    for v in versions {
        let vers = match v.version {
            Version::Latest => "tip",
            Version::Prior => "prev",
            Version::Tagged(ref v) => v,
        };
        println!(
            "{:>4} | {} | {}",
            vers,
            v.time.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S"),
            v.name
        );
    }
}
