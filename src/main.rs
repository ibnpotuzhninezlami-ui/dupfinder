use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use blake3::Hasher; // Fast and secure hash

// Use BLAKE3 for fast cryptographic hashing
fn compute_hash(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Hasher::new();
    let mut buffer = Vec::with_capacity(1024 * 64); // 64KB buffer

    loop {
        let bytes_read = file.read_to_end(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
        buffer.clear();
    }

    Ok(hasher.finalize().to_hex().to_string())
}

fn find_duplicates(root: &Path) -> io::Result<HashMap<String, Vec<PathBuf>>> {
    let mut hash_to_paths: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut size_to_paths: HashMap<u64, Vec<PathBuf>> = HashMap::new();

    // First pass: group files by size (fast pre-filter)
    for entry in walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.is_file() {
            if let Ok(metadata) = path.metadata() {
                let size = metadata.len();
                if size > 0 { // skip empty files if you want, or remove this line
                    size_to_paths
                        .entry(size)
                        .or_insert_with(Vec::new)
                        .push(path.to_owned());
                }
            }
        }
    }

    // Second pass: only hash files that share the same size
    for (_size, paths) in size_to_paths {
        if paths.len() <= 1 {
            continue; // no duplicates possible
        }

        let mut local_hashes: HashMap<String, Vec<PathBuf>> = HashMap::new();

        for path in paths {
            match compute_hash(&path) {
                Ok(hash) => {
                    local_hashes.entry(hash).or_insert_with(Vec::new).push(path);
                }
                Err(e) => {
                    eprintln!("Error reading file {:?}: {}", path, e);
                }
            }
        }

        // Move duplicates (groups with more than 1 file) to final result
        for (hash, mut dup_paths) in local_hashes {
            if dup_paths.len() > 1 {
                dup_paths.sort(); // optional: sort for consistent output
                hash_to_paths.insert(hash, dup_paths);
            }
        }
    }

    Ok(hash_to_paths)
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root_path = if args.len() >= 2 {
        PathBuf::from(&args[1])
    } else {
        std::env::current_dir()?
    };

    if !root_path.is_dir() {
        eprintln!("Error: '{}' is not a directory", root_path.display());
        std::process::exit(1);
    }

    println!("Scanning for duplicate files in: {}\n", root_path.display());

    match find_duplicates(&root_path) {
        Ok(duplicates) => {
            if duplicates.is_empty() {
                println!("No duplicate files found!");
            } else {
                println!("Found {} group(s) of duplicate files:\n", duplicates.len());

                for (hash, paths) in duplicates {
                    println!("Duplicate group (hash: {}):", &hash[..16]);
                    for path in paths {
                        if let Ok(metadata) = path.metadata() {
                            println!("  {} bytes  ->  {}", metadata.len(), path.display());
                        } else {
                            println!("  ->  {}", path.display());
                        }
                    }
                    println!();
                }
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }

    Ok(())
}
