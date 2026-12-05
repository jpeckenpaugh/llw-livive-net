use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(command: &str, args: &[&str], dir: &Path) -> Option<String> {
    let output = Command::new(command)
        .args(args)
        .current_dir(dir)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn sanitize(value: &str) -> String {
    value.replace(['\n', '\r'], " ").trim().to_string()
}

fn fnv1a(parts: &[&str]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for part in parts {
        for byte in part.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= b'|' as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into()));
    let repo_dir = manifest_dir.parent().unwrap_or(&manifest_dir);

    let rustc = run("rustc", &["-Vv"], &manifest_dir).unwrap_or_else(|| "rustc unknown".into());
    let mut rustc_version = "unknown".to_string();
    let mut rustc_commit = "unknown".to_string();
    let mut rustc_host = "unknown".to_string();
    for line in rustc.lines() {
        if let Some(value) = line.strip_prefix("release: ") {
            rustc_version = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("commit-hash: ") {
            rustc_commit = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("host: ") {
            rustc_host = value.trim().to_string();
        }
    }

    let cargo_version = run("cargo", &["-V"], &manifest_dir)
        .map(|value| {
            value
                .strip_prefix("cargo ")
                .unwrap_or(value.as_str())
                .to_string()
        })
        .unwrap_or_else(|| "unknown".into());
    let commit = run("git", &["rev-parse", "HEAD"], repo_dir).unwrap_or_else(|| "unknown".into());
    let tree =
        run("git", &["rev-parse", "HEAD^{tree}"], repo_dir).unwrap_or_else(|| "unknown".into());
    let status = run("git", &["status", "--porcelain"], repo_dir).unwrap_or_default();
    let dirty = if status.is_empty() { "false" } else { "true" };

    let target = env::var("TARGET").unwrap_or_else(|_| "unknown".into());
    let profile = env::var("PROFILE").unwrap_or_else(|_| "unknown".into());
    let opt_level = env::var("OPT_LEVEL").unwrap_or_else(|_| "unknown".into());

    let mut features = env::vars()
        .filter_map(|(key, _)| {
            key.strip_prefix("CARGO_FEATURE_")
                .map(|name| name.to_lowercase())
        })
        .collect::<Vec<_>>();
    features.sort();
    let features = features.join(",");

    let built_at = env::var("SOURCE_DATE_EPOCH").unwrap_or_else(|_| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs().to_string())
            .unwrap_or_else(|_| "0".into())
    });

    let build_id = fnv1a(&[
        &commit,
        &tree,
        dirty,
        &rustc_version,
        &rustc_commit,
        &target,
        &profile,
        &features,
    ]);
    let build_id = format!("{build_id:016x}");

    let crate_name = env::var("CARGO_PKG_NAME").unwrap_or_else(|_| "unknown".into());
    let crate_version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "unknown".into());
    let license = env::var("CARGO_PKG_LICENSE").unwrap_or_else(|_| "unknown".into());
    let repository = env::var("CARGO_PKG_REPOSITORY")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "unknown".into());

    let values = [
        ("LODA_PKG_NAME", crate_name),
        ("LODA_PKG_VERSION", crate_version),
        ("LODA_PKG_LICENSE", license),
        ("LODA_PKG_REPOSITORY", repository),
        ("LODA_SOURCE_COMMIT", commit),
        ("LODA_SOURCE_TREE", tree.clone()),
        ("LODA_SOURCE_DIRTY", dirty.into()),
        ("LODA_SOURCE_HASH", tree),
        ("LODA_RUSTC_VERSION", rustc_version),
        ("LODA_RUSTC_COMMIT", rustc_commit),
        ("LODA_RUSTC_HOST", rustc_host),
        ("LODA_CARGO_VERSION", cargo_version),
        ("LODA_TARGET", target),
        ("LODA_PROFILE", profile),
        ("LODA_OPT_LEVEL", opt_level),
        ("LODA_FEATURES", features),
        ("LODA_BUILT_AT_UNIX", built_at),
        ("LODA_BUILD_ID", build_id),
    ];
    for (key, value) in values {
        println!("cargo:rustc-env={key}={}", sanitize(&value));
    }

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../lodalite-web-rs/src");
    println!("cargo:rerun-if-changed=../lodalite-web-rs/Cargo.toml");
}
