use crate::models::AuditEntry;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_AUDIT_ENTRIES: usize = 200;

pub struct AuditLog {
    entries: Mutex<VecDeque<AuditEntry>>,
}

impl AuditLog {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(VecDeque::with_capacity(MAX_AUDIT_ENTRIES)),
        }
    }

    pub fn record(&self, module: &str, level: &str, message: impl Into<String>) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let entry = AuditEntry {
            timestamp: ts,
            module: module.to_string(),
            level: level.to_string(),
            message: message.into(),
        };
        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= MAX_AUDIT_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(entry);
        }
    }

    pub fn snapshot(&self) -> Vec<AuditEntry> {
        self.entries
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }
}
