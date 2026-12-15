use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Snapshot {
    pub generated_at: String,
    pub harnesses: Vec<Harness>,
    pub systemd: Systemd,
    pub repos: Vec<Repo>,
    pub memory_mcp: MemoryMcp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Harness {
    pub name: String,
    pub unit_active: Option<String>,
    pub version: Option<String>,
    pub data_files: u64,
    pub data_bytes: u64,
    pub latest_mtime: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Systemd {
    pub failed_units: Vec<String>,
    pub active_timers: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    pub branch: String,
    pub dirty: u64,
    pub ahead: u64,
    pub behind: u64,
    pub head: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemoryMcp {
    pub reachable: bool,
    pub entities: u64,
    pub relations: u64,
    pub last_updated: Option<String>,
    pub checked_at: String,
}

#[cfg(test)]
mod tests {
    use super::Snapshot;

    #[test]
    fn example_state_parses_as_snapshot() {
        let text = include_str!("../../state/current.example.json");
        let parsed: Snapshot =
            serde_json::from_str(text).expect("state/current.example.json must parse as Snapshot");
        assert_eq!(parsed.harnesses.len(), 1);
        assert_eq!(parsed.systemd.active_timers, 0);
    }
}
