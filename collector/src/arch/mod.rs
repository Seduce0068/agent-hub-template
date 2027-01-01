mod catalog;
mod d2;
mod html;
mod html_script;
#[cfg(test)]
mod snapshots;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::filter;
use crate::model::{Harness, MemoryMcp, Repo, Snapshot, Systemd};

#[allow(unused_imports)]
pub use catalog::{DOMAIN_ZONE, PC_BRIDGE_TOOLS, PUBLIC_HOSTS};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchSnapshot {
    pub generated_at: String,
    pub harnesses: Vec<Harness>,
    pub systemd: Systemd,
    pub repos: Vec<Repo>,
    #[serde(default)]
    pub memory_mcp: Option<MemoryMcp>,
}

impl From<&Snapshot> for ArchSnapshot {
    fn from(snapshot: &Snapshot) -> Self {
        Self {
            generated_at: snapshot.generated_at.clone(),
            harnesses: snapshot.harnesses.clone(),
            systemd: snapshot.systemd.clone(),
            repos: snapshot.repos.clone(),
            memory_mcp: Some(snapshot.memory_mcp.clone()),
        }
    }
}

pub fn load_state(hub_root: &Path) -> Result<ArchSnapshot, String> {
    if filter::is_sensitive_path(hub_root) {
        return Err("hub path is sensitive".to_string());
    }
    let state_path = hub_root.join("state").join("current.json");
    let raw = fs::read_to_string(&state_path)
        .map_err(|error| format!("read {}: {error}", state_path.display()))?;
    parse_state_json(&raw)
}

pub fn parse_state_json(raw: &str) -> Result<ArchSnapshot, String> {
    let snapshot: ArchSnapshot =
        serde_json::from_str(raw).map_err(|error| format!("parse state/current.json: {error}"))?;
    if snapshot.generated_at.trim().is_empty() {
        return Err("state/current.json missing non-empty generated_at".to_string());
    }
    Ok(snapshot)
}

pub fn generate_all(snapshot: &ArchSnapshot) -> Result<BTreeMap<&'static str, String>, String> {
    let json = catalog::build_tier1_json(snapshot)?;
    let d2 = d2::build_tier1_d2(snapshot);
    let html = html::build_tier1_html(&json, &d2)?;

    for (name, content) in [
        ("tier1-architecture.json", &json),
        ("tier1-hub.d2", &d2),
        ("index.html", &html),
    ] {
        if filter::contains_sensitive_text(content) {
            return Err(format!("refusing to emit sensitive text in {name}"));
        }
    }

    let mut files = BTreeMap::new();
    files.insert("tier1-architecture.json", json);
    files.insert("tier1-hub.d2", d2);
    files.insert("index.html", html);
    Ok(files)
}

pub fn write_architecture(out_dir: &Path, snapshot: &ArchSnapshot) -> Result<usize, String> {
    if filter::is_sensitive_path(out_dir) {
        return Err("output path is sensitive".to_string());
    }
    let generated = generate_all(snapshot)?;
    write_generated(out_dir, &generated)?;
    Ok(generated.len())
}

pub(crate) fn write_generated(
    out_dir: &Path,
    generated: &BTreeMap<&'static str, String>,
) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|error| format!("create {}: {error}", out_dir.display()))?;
    for (name, content) in generated {
        atomic_write(&out_dir.join(name), content)?;
    }
    Ok(())
}

pub fn check_architecture(out_dir: &Path, snapshot: &ArchSnapshot) -> Result<usize, String> {
    let generated = generate_all(snapshot)?;
    let mut drifted = Vec::new();
    for (name, expected) in &generated {
        let path = out_dir.join(name);
        match fs::read_to_string(&path) {
            Ok(actual) if actual == *expected => {}
            Ok(_) => drifted.push(format!("{name} (content drift)")),
            Err(_) => drifted.push(format!("{name} (missing)")),
        }
    }
    if !drifted.is_empty() {
        return Err(format!(
            "Tier 1 architecture drift:\n  - {}",
            drifted.join("\n  - ")
        ));
    }
    Ok(generated.len())
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("missing parent directory for {}", path.display()))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("invalid file name for {}", path.display()))?;
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(format!("refusing symlink target {}", path.display()));
        }
        Ok(meta) if !meta.is_file() => {
            return Err(format!("refusing non-regular target {}", path.display()));
        }
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("inspect {}: {error}", path.display())),
    }
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let write_res = opts.open(&tmp_path).and_then(|mut file| {
        file.write_all(content.as_bytes())?;
        file.sync_all()
    });
    if let Err(error) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("write temp {}: {error}", tmp_path.display()));
    }
    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("rename to {}: {error}", path.display()));
    }
    #[cfg(unix)]
    if let Ok(dir) = fs::File::open(parent) {
        let _ = dir.sync_all();
    }
    Ok(())
}
