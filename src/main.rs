use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use blake3::Hasher;
use epub::doc::EpubDoc;
use mobi::Mobi;
use clap::{Parser, ValueEnum};

#[derive(Parser)]
#[command(name = "dupfinder", about = "Ultimate duplicate finder — content + ebook metadata")]
struct Cli {
    path: Option<PathBuf>,
    #[arg(short, long, value_enum, default_value_t = Mode::Both)]
    mode: Mode,
    #[arg(long)]
    books_only: bool,
}

#[derive(ValueEnum, Clone, Debug, PartialEq)]
enum Mode {
    Content,
    Books,
    Both,
}

fn normalize(s: &str) -> String {
    s.trim().to_lowercase().replace(|c: char| c.is_whitespace(), " ")
}

fn compute_hash(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Hasher::new();
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

// Fixed EPUB metadata extraction (using mdata and .value)
fn extract_epub_metadata(p: &Path) -> Option<(String, String)> {
    let doc = EpubDoc::new(p).ok()?;
    let title_item = doc.mdata("title")?;
    let title = title_item.value.clone();
    if title.is_empty() { return None; }
    let creator_item = doc.mdata("creator").map(|item| item.value.clone()).unwrap_or_else(String::new);
    Some((normalize(&title), normalize(&creator_item)))
}

// Fixed MOBI metadata extraction (title() returns String, not Option)
fn extract_mobi_metadata(p: &Path) -> Option<(String, String)> {
    let m = Mobi::from_path(p).ok()?;
    let title = m.title();
    if title.is_empty() { return None; }
    let author = m.author().unwrap_or_else(String::new);
    Some((normalize(&title), normalize(&author)))
}

fn main() {
    let cli = Cli::parse();
    let root = cli.path.unwrap_or_else(|| std::env::current_dir().unwrap());

    if !root.is_dir() {
        eprintln!("Error: '{}' is not a directory", root.display());
        std::process::exit(1);
    }

    println!("Scanning: {}\nMode: {:?}\n", root.display(), cli.mode);

    match cli.mode {
        Mode::Content => find_content_duplicates(&root, cli.books_only),
        Mode::Books => find_book_duplicates(&root),
        Mode::Both => {
            println!("=== CONTENT DUPLICATES ===\n");
            find_content_duplicates(&root, cli.books_only);
            println!("\n=== BOOK METADATA DUPLICATES (same title+author) ===\n");
            find_book_duplicates(&root);
        }
    }
}

fn find_content_duplicates(root: &Path, books_only: bool) {
    let mut size_map: HashMap<u64, Vec<PathBuf>> = HashMap::new();

    for entry in WalkDir::new(root).follow_links(false).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() { continue; }
        if books_only {
            let ext = path.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase());
            if !matches!(ext.as_deref(), Some("epub" | "mobi" | "azw3")) { continue; }
        }
        if let Ok(meta) = path.metadata() {
            if meta.len() > 0 {
                size_map.entry(meta.len()).or_default().push(path.to_owned());
            }
        }
    }

    let mut dup_groups: HashMap<String, Vec<PathBuf>> = HashMap::new();

    for paths in size_map.values().filter(|v| v.len() > 1) {
        for path in paths {
            if let Ok(hash) = compute_hash(path) {
                dup_groups.entry(hash).or_default().push(path.to_owned());
            }
        }
    }

    let duplicates: Vec<_> = dup_groups.into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(h, mut p)| { p.sort(); (h, p) })
        .collect();

    if duplicates.is_empty() {
        println!("No content-based duplicates found.\n");
    } else {
        println!("Found {} content-duplicate group(s):\n", duplicates.len());
        for (hash, paths) in duplicates {
            println!("Hash: {}...", &hash[..16]);
            for p in paths {
                if let Ok(m) = p.metadata() {
                    println!("  {:>10} bytes → {}", m.len(), p.display());
                }
            }
            println!();
        }
    }
}

fn find_book_duplicates(root: &Path) {
    let mut book_map: HashMap<(String, String), Vec<PathBuf>> = HashMap::new();

    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() { continue; }

        let key = if let Some(ext) = path.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()) {
            match ext.as_str() {
                "epub" => extract_epub_metadata(path),
                "mobi" | "azw3" => extract_mobi_metadata(path),
                _ => None,
            }
        } else { None };

        if let Some((title, author)) = key {
            book_map.entry((title, author)).or_default().push(path.to_owned());
        }
    }

    let duplicates: Vec<_> = book_map.into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(k, mut p)| { p.sort(); (k, p) })
        .collect();

    if duplicates.is_empty() {
        println!("No book metadata duplicates found.\n");
    } else {
        println!("Found {} book(s) with duplicates:\n", duplicates.len());
        for ((title, author), paths) in duplicates {
            println!("\"{}\" by \"{}\"", title, author);
            for p in paths {
                if let Ok(m) = p.metadata() {
                    println!("  {:>10} bytes → {}", m.len(), p.display());
                }
            }
            println!();
        }
    }
}
