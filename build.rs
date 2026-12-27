use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};

const MAX_LICENSE_FILE_BYTES: u64 = 256 * 1024;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=LICENSE");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/mist-deck.rc");
        println!("cargo:rerun-if-changed=assets/app-icon.ico");
        embed_resource::compile(
            "assets/mist-deck.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_optional()
        .unwrap();
    }

    generate_license_bundle();
}

fn is_license_filename(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with("LICENSE")
        || upper.starts_with("LICENCE")
        || upper.starts_with("COPYING")
        || upper.starts_with("UNLICENSE")
        || upper.starts_with("NOTICE")
}

fn generate_license_bundle() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let target = std::env::var("TARGET").expect("TARGET env var missing");
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR missing");
    let manifest_path = Path::new(&manifest_dir).join("Cargo.toml");
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR missing");

    let output = Command::new(&cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--offline",
            "--filter-platform",
            &target,
            "--manifest-path",
        ])
        .arg(&manifest_path)
        .output()
        .expect("failed to execute cargo metadata");

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("cargo metadata failed ({}): {stderr}", output.status);
    }

    let meta: Value =
        serde_json::from_slice(&output.stdout).expect("failed to parse cargo metadata JSON");

    let root_id = meta["resolve"]["root"].as_str().unwrap_or_default();
    let mut direct_ids: HashSet<String> = HashSet::new();
    if let Some(nodes) = meta["resolve"]["nodes"].as_array() {
        for node in nodes {
            if node["id"].as_str() == Some(root_id)
                && let Some(deps) = node["deps"].as_array()
            {
                for dep in deps {
                    if let Some(pkg_id) = dep["pkg"].as_str() {
                        direct_ids.insert(pkg_id.to_string());
                    }
                }
                break;
            }
        }
    }

    let mut texts: Vec<String> = Vec::new();
    let mut text_map: HashMap<String, usize> = HashMap::new();
    let mut packages: Vec<(bool, bool, String, String, Value)> = Vec::new();

    if let Some(raw_pkgs) = meta["packages"].as_array() {
        for pkg in raw_pkgs {
            let id = pkg["id"].as_str().unwrap_or_default();
            let is_self = id == root_id;
            let is_direct = !is_self && direct_ids.contains(id);

            let name = pkg["name"].as_str().unwrap_or_default().to_string();
            let version = pkg["version"].as_str().unwrap_or_default().to_string();
            let license = pkg["license"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Unknown")
                .to_string();
            let authors = pkg["authors"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let repository = pkg["repository"].as_str().unwrap_or_default().to_string();

            let mut file_refs: Vec<Value> = Vec::new();
            if let Some(mp) = pkg["manifest_path"].as_str()
                && let Some(dir) = Path::new(mp).parent()
            {
                let mut candidate_paths: Vec<(String, PathBuf)> = Vec::new();
                let mut seen_names: HashSet<String> = HashSet::new();

                if let Ok(entries) = fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if !path.is_file() {
                            continue;
                        }
                        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                            continue;
                        };
                        if is_license_filename(file_name) {
                            seen_names.insert(file_name.to_ascii_lowercase());
                            candidate_paths.push((file_name.to_string(), path));
                        }
                    }
                }

                if let Some(lf) = pkg["license_file"].as_str()
                    && !lf.trim().is_empty()
                {
                    let lf_path = dir.join(lf);
                    let display_name = Path::new(lf)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(lf)
                        .to_string();
                    if lf_path.is_file() && seen_names.insert(display_name.to_ascii_lowercase()) {
                        candidate_paths.push((display_name, lf_path));
                    }
                }

                candidate_paths.sort_by_key(|a| a.0.to_ascii_lowercase());

                for (file_name, path) in candidate_paths {
                    let Ok(meta) = fs::metadata(&path) else {
                        continue;
                    };
                    if meta.len() == 0 || meta.len() > MAX_LICENSE_FILE_BYTES {
                        continue;
                    }
                    let Ok(raw_bytes) = fs::read(&path) else {
                        continue;
                    };
                    let text = String::from_utf8_lossy(&raw_bytes)
                        .replace("\r\n", "\n")
                        .trim()
                        .to_string();
                    if text.is_empty() {
                        continue;
                    }
                    let idx = if let Some(&existing) = text_map.get(&text) {
                        existing
                    } else {
                        let next = texts.len();
                        text_map.insert(text.clone(), next);
                        texts.push(text);
                        next
                    };
                    file_refs.push(json!({
                        "file_name": file_name,
                        "text_index": idx,
                    }));
                }
            }

            let entry_val = json!({
                "name": name,
                "version": version,
                "license": license,
                "authors": authors,
                "repository": repository,
                "is_self": is_self,
                "is_direct": is_direct,
                "files": file_refs,
            });
            packages.push((
                !is_self,
                !is_direct,
                name.to_ascii_lowercase(),
                version,
                entry_val,
            ));
        }
    }

    packages.sort_by(|a, b| (a.0, a.1, &a.2, &a.3).cmp(&(b.0, b.1, &b.2, &b.3)));
    let sorted_pkgs: Vec<Value> = packages.into_iter().map(|p| p.4).collect();

    let bundle_bytes = serde_json::to_vec(&json!({
        "packages": sorted_pkgs,
        "texts": texts,
    }))
    .expect("failed to serialize license bundle");

    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(&bundle_bytes)
        .expect("failed to gzip-compress license bundle");
    let compressed = encoder
        .finish()
        .expect("failed to finish gzip license bundle");

    let out_path = Path::new(&out_dir).join("third_party_licenses.json.gz");
    fs::write(&out_path, compressed).expect("failed to write third_party_licenses.json.gz");
}
