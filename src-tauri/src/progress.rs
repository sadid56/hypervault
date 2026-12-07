use crate::models::{CollectionProgress, ProgressEvent};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Instant;

const DOC_COLLECTION_OVERHEAD: f64 = 150.0;
const BYTE_COLLECTION_OVERHEAD: f64 = 65_536.0;
const EMA_ALPHA: f64 = 0.25;

static RE_ENQUEUED: OnceLock<Regex> = OnceLock::new();
static RE_ADDING_INTENT: OnceLock<Regex> = OnceLock::new();
static RE_COUNTED: OnceLock<Regex> = OnceLock::new();
static RE_WRITING: OnceLock<Regex> = OnceLock::new();
static RE_RESTORING: OnceLock<Regex> = OnceLock::new();
static RE_PROGRESS: OnceLock<Regex> = OnceLock::new();
static RE_NUMERIC_FRAC: OnceLock<Regex> = OnceLock::new();
static RE_BYTE_FRAC: OnceLock<Regex> = OnceLock::new();
static RE_DONE_DUMP: OnceLock<Regex> = OnceLock::new();
static RE_DONE_RESTORE: OnceLock<Regex> = OnceLock::new();

fn re_enqueued() -> &'static Regex {
    RE_ENQUEUED.get_or_init(|| {
        Regex::new(r#"enqueued collection\s+(?:'([^']+)'|"([^"]+)"|`([^`]+)`|(\S+))"#)
            .expect("valid regex")
    })
}

fn re_adding_intent() -> &'static Regex {
    RE_ADDING_INTENT.get_or_init(|| {
        Regex::new(r#"adding intent for\s+(?:'([^']+)'|"([^"]+)"|`([^`]+)`|(\S+))"#)
            .expect("valid regex")
    })
}

fn re_counted() -> &'static Regex {
    RE_COUNTED.get_or_init(|| {
        Regex::new(r#"counted\s+(\d+)\s+documents?\s+in\s+(?:'([^']+)'|"([^"]+)"|`([^`]+)`|(\S+))"#)
            .expect("valid regex")
    })
}

fn re_writing() -> &'static Regex {
    RE_WRITING.get_or_init(|| {
        Regex::new(r#"writing\s+(?:'([^']+)'|"([^"]+)"|`([^`]+)`|(\S+))\s+to\b"#)
            .expect("valid regex")
    })
}

fn re_restoring() -> &'static Regex {
    RE_RESTORING.get_or_init(|| {
        Regex::new(r#"restoring\s+(?:'([^']+)'|"([^"]+)"|`([^`]+)`|(\S+))\s+from\b"#)
            .expect("valid regex")
    })
}

fn re_progress() -> &'static Regex {
    RE_PROGRESS.get_or_init(|| {
        Regex::new(r"\[[#.\s]+\]\s+(.+?)\s+([0-9.]+[A-Za-z]*/[0-9.]+[A-Za-z]*)\s+\(([0-9.]+)%\)")
            .expect("valid regex")
    })
}

fn re_numeric_frac() -> &'static Regex {
    RE_NUMERIC_FRAC.get_or_init(|| Regex::new(r"^(\d+)/(\d+)$").expect("valid regex"))
}

fn re_byte_frac() -> &'static Regex {
    RE_BYTE_FRAC.get_or_init(|| {
        Regex::new(r"(?i)^([0-9.]+)\s*([KMGTP]?B)/([0-9.]+)\s*([KMGTP]?B)$").expect("valid regex")
    })
}

fn re_done_dump() -> &'static Regex {
    RE_DONE_DUMP.get_or_init(|| {
        Regex::new(r#"done dumping\s+(?:'([^']+)'|"([^"]+)"|`([^`]+)`|(\S+))\s+\((\d+)\s+document"#)
            .expect("valid regex")
    })
}

fn re_done_restore() -> &'static Regex {
    RE_DONE_RESTORE.get_or_init(|| {
        Regex::new(
            r#"finished restoring\s+(?:'([^']+)'|"([^"]+)"|`([^`]+)`|(\S+))\s+\((\d+)\s+document"#,
        )
        .expect("valid regex")
    })
}

fn normalize_namespace(raw: &str) -> &str {
    raw.trim()
        .trim_matches(|c| matches!(c, '\'' | '"' | '`'))
        .trim()
}

fn extract_ns<'a>(caps: &'a regex::Captures<'a>, first_group: usize) -> Option<&'a str> {
    for offset in 0..4 {
        if let Some(m) = caps.get(first_group + offset) {
            let ns = normalize_namespace(m.as_str());
            if !ns.is_empty() && ns.contains('.') {
                return Some(ns);
            }
            return None;
        }
    }
    None
}

fn parse_byte_unit(val: f64, unit: &str) -> u64 {
    let mult = match unit.to_ascii_uppercase().as_str() {
        "B" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "PB" => 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (val * mult).max(0.0) as u64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestResult {
    Ignored,
    ProgressTick,
    StateChange,
}

pub struct ProgressTracker {
    operation: String,
    started: Instant,
    collections: Vec<CollectionProgress>,
    col_bytes: Vec<(u64, u64)>,
    index_map: HashMap<String, usize>,
    active_collection: Option<String>,
    prior_docs: HashMap<String, u64>,
    started_order_docs: Vec<u64>,

    current_phase: String,
    phase_started: Instant,
    last_sample_time: Option<Instant>,
    last_sample_work: f64,
    ema_rate: Option<f64>,
    smoothed_eta_ms: Option<f64>,
    last_eta_update: Option<Instant>,
    max_phase_percent: f64,
}

impl ProgressTracker {
    pub fn new(operation: &str) -> Self {
        Self::with_prior_docs(operation, HashMap::new())
    }

    pub fn with_prior_docs(operation: &str, prior_docs: HashMap<String, u64>) -> Self {
        let now = Instant::now();
        Self {
            operation: operation.to_string(),
            started: now,
            collections: Vec::new(),
            col_bytes: Vec::new(),
            index_map: HashMap::new(),
            active_collection: None,
            prior_docs,
            started_order_docs: Vec::new(),
            current_phase: "initializing".to_string(),
            phase_started: now,
            last_sample_time: None,
            last_sample_work: 0.0,
            ema_rate: None,
            smoothed_eta_ms: None,
            last_eta_update: None,
            max_phase_percent: 0.0,
        }
    }

    fn ensure_collection(&mut self, name: &str, default_status: &str) -> (usize, bool) {
        if let Some(&idx) = self.index_map.get(name) {
            return (idx, false);
        }
        let idx = self.collections.len();
        self.collections.push(CollectionProgress {
            name: name.to_string(),
            status: default_status.to_string(),
            current_docs: 0,
            total_docs: 0,
            percent: 0.0,
        });
        self.col_bytes.push((0, 0));
        self.index_map.insert(name.to_string(), idx);
        (idx, true)
    }

    fn record_known_docs(&mut self, docs: u64) {
        self.started_order_docs.push(docs);
        if self.started_order_docs.len() > 32 {
            let drain_count = self.started_order_docs.len() - 32;
            self.started_order_docs.drain(0..drain_count);
        }
    }

    fn pick_next_active(&self) -> Option<String> {
        self.collections
            .iter()
            .find(|c| c.status == "active")
            .map(|c| c.name.clone())
    }

    /// Parses a single stdout/stderr line from `mongodump` or `mongorestore`.
    pub fn ingest_line(&mut self, line: &str) -> IngestResult {
        if let Some(caps) = re_enqueued().captures(line) {
            if let Some(ns) = extract_ns(&caps, 1) {
                let (_, inserted) = self.ensure_collection(ns, "pending");
                return if inserted {
                    IngestResult::StateChange
                } else {
                    IngestResult::Ignored
                };
            }
            return IngestResult::Ignored;
        }

        if let Some(caps) = re_adding_intent().captures(line) {
            if let Some(ns) = extract_ns(&caps, 1) {
                let (_, inserted) = self.ensure_collection(ns, "pending");
                return if inserted {
                    IngestResult::StateChange
                } else {
                    IngestResult::Ignored
                };
            }
            return IngestResult::Ignored;
        }

        if let Some(caps) = re_counted().captures(line) {
            let docs = caps[1].parse::<u64>().unwrap_or(0);
            if let Some(ns) = extract_ns(&caps, 2) {
                let (idx, _) = self.ensure_collection(ns, "pending");
                let prev_total = self.collections[idx].total_docs;
                if self.collections[idx].status != "done" {
                    self.collections[idx].total_docs = docs.max(prev_total);
                }
                if prev_total == 0 {
                    self.record_known_docs(docs);
                }
                return IngestResult::StateChange;
            }
            return IngestResult::Ignored;
        }

        if let Some(caps) = re_writing().captures(line) {
            if let Some(ns) = extract_ns(&caps, 1) {
                let (idx, _) = self.ensure_collection(ns, "active");
                if self.collections[idx].status != "done" {
                    self.collections[idx].status = "active".to_string();
                    self.active_collection = Some(ns.to_string());
                }
                return IngestResult::StateChange;
            }
            return IngestResult::Ignored;
        }

        if let Some(caps) = re_restoring().captures(line) {
            if let Some(ns) = extract_ns(&caps, 1) {
                let (idx, _) = self.ensure_collection(ns, "active");
                if self.collections[idx].status != "done" {
                    self.collections[idx].status = "active".to_string();
                    self.active_collection = Some(ns.to_string());
                }
                return IngestResult::StateChange;
            }
            return IngestResult::Ignored;
        }

        if let Some(caps) = re_done_dump().captures(line) {
            if let Some(ns) = extract_ns(&caps, 1) {
                let docs = caps[5].parse::<u64>().unwrap_or(0);
                let (idx, _) = self.ensure_collection(ns, "done");
                let prev_total = self.collections[idx].total_docs;
                self.collections[idx].status = "done".to_string();
                self.collections[idx].current_docs = docs;
                self.collections[idx].total_docs = docs;
                self.collections[idx].percent = 100.0;
                self.col_bytes[idx].0 = self.col_bytes[idx].1;
                if prev_total == 0 {
                    self.record_known_docs(docs);
                }
                if self.active_collection.as_deref() == Some(ns) {
                    self.active_collection = self.pick_next_active();
                }
                return IngestResult::StateChange;
            }
            return IngestResult::Ignored;
        }

        if let Some(caps) = re_done_restore().captures(line) {
            if let Some(ns) = extract_ns(&caps, 1) {
                let docs = caps[5].parse::<u64>().unwrap_or(0);
                let (idx, _) = self.ensure_collection(ns, "done");
                let prev_total = self.collections[idx].total_docs;
                self.collections[idx].status = "done".to_string();
                self.collections[idx].current_docs = docs;
                self.collections[idx].total_docs = docs;
                self.collections[idx].percent = 100.0;
                self.col_bytes[idx].0 = self.col_bytes[idx].1;
                if prev_total == 0 {
                    self.record_known_docs(docs);
                }
                if self.active_collection.as_deref() == Some(ns) {
                    self.active_collection = self.pick_next_active();
                }
                return IngestResult::StateChange;
            }
            return IngestResult::Ignored;
        }

        if let Some(caps) = re_progress().captures(line) {
            let ns = normalize_namespace(&caps[1]).to_string();
            if ns.is_empty() || !ns.contains('.') {
                return IngestResult::Ignored;
            }
            let frac_str = &caps[2];
            let pct = caps[3].parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0);
            let (idx, _) = self.ensure_collection(&ns, "active");
            if self.collections[idx].status != "done" {
                self.collections[idx].status = "active".to_string();
                self.collections[idx].percent = pct;
                if let Some(num_caps) = re_numeric_frac().captures(frac_str) {
                    let prev_total = self.collections[idx].total_docs;
                    let curr = num_caps[1].parse::<u64>().unwrap_or(0);
                    let tot = num_caps[2].parse::<u64>().unwrap_or(0);
                    self.collections[idx].current_docs = curr;
                    self.collections[idx].total_docs = tot.max(curr);
                    if prev_total == 0 && tot > 0 {
                        self.record_known_docs(tot);
                    }
                } else if let Some(byte_caps) = re_byte_frac().captures(frac_str) {
                    let curr_val = byte_caps[1].parse::<f64>().unwrap_or(0.0);
                    let tot_val = byte_caps[3].parse::<f64>().unwrap_or(0.0);
                    let curr_b = parse_byte_unit(curr_val, &byte_caps[2]);
                    let tot_b = parse_byte_unit(tot_val, &byte_caps[4]);
                    self.col_bytes[idx] = (curr_b, tot_b.max(curr_b));
                }
                self.active_collection = Some(ns);
            }
            return IngestResult::ProgressTick;
        }

        IngestResult::Ignored
    }

    pub fn finalize_done(&mut self) {
        for (idx, col) in self.collections.iter_mut().enumerate() {
            col.status = "done".to_string();
            col.percent = 100.0;
            col.total_docs = col.total_docs.max(col.current_docs);
            col.current_docs = col.total_docs;
            if let Some(bytes) = self.col_bytes.get_mut(idx) {
                bytes.0 = bytes.1;
            }
        }
        self.active_collection = None;
    }

    pub fn clear_active(&mut self) {
        self.active_collection = None;
    }

    pub fn collection_doc_counts(&self) -> HashMap<String, u64> {
        self.collections
            .iter()
            .filter(|c| c.total_docs > 0 || c.current_docs > 0)
            .map(|c| (c.name.clone(), c.current_docs.max(c.total_docs)))
            .collect()
    }

    pub fn completed_collections(&self) -> usize {
        self.collections.iter().filter(|c| c.status == "done").count()
    }

    pub fn total_collections(&self) -> usize {
        self.collections.len()
    }

    pub fn total_documents(&self) -> u64 {
        self.collections.iter().map(|c| c.current_docs).sum()
    }

    fn tail_doc_estimate(&self) -> f64 {
        let recent_len = self.started_order_docs.len();
        if recent_len == 0 {
            return 100.0;
        }
        let slice = &self.started_order_docs[recent_len.saturating_sub(4)..];
        let min_recent = slice.iter().copied().min().unwrap_or(100);
        (min_recent as f64 * 0.4).max(25.0)
    }

    fn compute_collection_work(&self, phase: &str) -> (f64, f64) {
        if self.collections.is_empty() {
            return (0.0, 0.0);
        }

        // In restore mode, use byte-weighted totals when byte bars are available.
        let has_byte_bars =
            phase == "restoring" && self.col_bytes.iter().any(|(_, tot)| *tot > 0);
        if has_byte_bars {
            let known_totals: Vec<u64> = self
                .col_bytes
                .iter()
                .filter_map(|(_, t)| if *t > 0 { Some(*t) } else { None })
                .collect();
            let avg_bytes = if known_totals.is_empty() {
                BYTE_COLLECTION_OVERHEAD
            } else {
                let sum: u64 = known_totals.iter().sum();
                ((sum as f64 / known_totals.len() as f64) * 0.5).max(BYTE_COLLECTION_OVERHEAD)
            };

            let mut work_done = 0.0;
            let mut work_total = 0.0;
            for (idx, col) in self.collections.iter().enumerate() {
                let (cb, tb) = self.col_bytes.get(idx).copied().unwrap_or((0, 0));
                if col.status == "done" {
                    let w = (tb.max(cb) as f64).max(1.0) + BYTE_COLLECTION_OVERHEAD;
                    work_done += w;
                    work_total += w;
                } else if col.status == "active" {
                    let base = if tb > 0 { tb as f64 } else { avg_bytes };
                    let w = base + BYTE_COLLECTION_OVERHEAD;
                    let pct = (col.percent.clamp(0.0, 99.5)) / 100.0;
                    let done = if tb > 0 {
                        cb as f64 + BYTE_COLLECTION_OVERHEAD * pct
                    } else {
                        w * pct
                    };
                    work_done += done.min(w);
                    work_total += w;
                } else {
                    work_total += avg_bytes + BYTE_COLLECTION_OVERHEAD;
                }
            }
            return (work_done, work_total);
        }

        let tail_est = self.tail_doc_estimate();
        let mut work_done = 0.0;
        let mut work_total = 0.0;

        for col in &self.collections {
            let prior = self.prior_docs.get(&col.name).copied().map(|v| v as f64);
            match col.status.as_str() {
                "done" => {
                    let docs = col.total_docs.max(col.current_docs) as f64;
                    let w = docs + DOC_COLLECTION_OVERHEAD;
                    work_done += w;
                    work_total += w;
                }
                "active" => {
                    let pct = col.percent.clamp(0.0, 99.5) / 100.0;
                    if col.total_docs > 0 {
                        let docs_tot = col.total_docs.max(col.current_docs) as f64;
                        let w = docs_tot + DOC_COLLECTION_OVERHEAD;
                        let done = (col.current_docs as f64) + DOC_COLLECTION_OVERHEAD * pct;
                        work_done += done.min(w);
                        work_total += w;
                    } else {
                        let est = prior.unwrap_or(tail_est);
                        let w = est + DOC_COLLECTION_OVERHEAD;
                        work_done += w * pct;
                        work_total += w;
                    }
                }
                _ => {
                    let est = prior.unwrap_or(tail_est);
                    work_total += est + DOC_COLLECTION_OVERHEAD;
                }
            }
        }

        (work_done, work_total)
    }

    fn reset_phase(&mut self, phase: &str) {
        self.current_phase = phase.to_string();
        self.phase_started = Instant::now();
        self.last_sample_time = None;
        self.last_sample_work = 0.0;
        self.ema_rate = None;
        self.smoothed_eta_ms = None;
        self.last_eta_update = None;
        self.max_phase_percent = 0.0;
    }

    fn compute_phase_eta(
        &mut self,
        work_done: f64,
        work_total: f64,
        min_elapsed_secs: f64,
        overall_percent: f64,
        min_percent: f64,
    ) -> Option<u128> {
        let now = Instant::now();
        let phase_elapsed = now.duration_since(self.phase_started).as_secs_f64();

        if let Some(prev_time) = self.last_sample_time {
            let dt = now.duration_since(prev_time).as_secs_f64();
            let dw = work_done - self.last_sample_work;
            if dt >= 0.4 && dw > 0.0 {
                let inst_rate = dw / dt;
                self.ema_rate = Some(match self.ema_rate {
                    Some(prev) => EMA_ALPHA * inst_rate + (1.0 - EMA_ALPHA) * prev,
                    None => inst_rate,
                });
                self.last_sample_time = Some(now);
                self.last_sample_work = work_done;
            }
        } else if work_done > 0.0 {
            self.last_sample_time = Some(now);
            self.last_sample_work = work_done;
        }

        if phase_elapsed < min_elapsed_secs
            || overall_percent < min_percent
            || work_done <= 0.0
            || work_total <= work_done
        {
            return self.smoothed_eta_ms.map(|v| v.max(0.0) as u128);
        }

        let cum_rate = work_done / phase_elapsed;
        let effective_rate = match self.ema_rate {
            Some(ema) if ema > 0.0 => 0.6 * ema + 0.4 * cum_rate,
            _ => cum_rate,
        };

        if effective_rate <= 0.0 {
            return None;
        }

        let raw_eta_ms = ((work_total - work_done) / effective_rate) * 1000.0;
        let damped = match (self.smoothed_eta_ms, self.last_eta_update) {
            (Some(prev), Some(prev_at)) => {
                let dt_ms = now.duration_since(prev_at).as_secs_f64() * 1000.0;
                let projected = (prev - dt_ms).max(0.0);
                0.35 * raw_eta_ms + 0.65 * projected
            }
            _ => raw_eta_ms,
        };

        let clamped = damped.max(0.0);
        self.smoothed_eta_ms = Some(clamped);
        self.last_eta_update = Some(now);
        Some(clamped as u128)
    }

    pub fn snapshot(
        &mut self,
        phase: &str,
        bytes_done: Option<u64>,
        bytes_total: Option<u64>,
        detail: Option<String>,
    ) -> ProgressEvent {
        if self.current_phase != phase {
            self.reset_phase(phase);
        }

        let elapsed_ms = self.started.elapsed().as_millis();
        let total_collections = self.collections.len();
        let completed_collections = self.completed_collections();
        let docs_processed: u64 = self.collections.iter().map(|c| c.current_docs).sum();
        let docs_total: u64 = self.collections.iter().map(|c| c.total_docs).sum();

        let (overall_percent, eta_ms) = match phase {
            "done" => (100.0, Some(0)),
            "encrypting" | "uploading" | "decrypting" => match (bytes_done, bytes_total) {
                (Some(done), Some(total)) if total > 0 => {
                    let pct = ((done as f64 / total as f64) * 100.0).clamp(0.0, 99.0);
                    self.max_phase_percent = self.max_phase_percent.max(pct);
                    let eta = self.compute_phase_eta(
                        done as f64,
                        total as f64,
                        0.4,
                        self.max_phase_percent,
                        0.5,
                    );
                    (self.max_phase_percent, eta)
                }
                _ => (50.0, None),
            },
            "dumping" | "restoring" => {
                let (work_done, work_total) = self.compute_collection_work(phase);
                let raw_pct = if work_total > 0.0 {
                    (work_done / work_total * 100.0).clamp(0.0, 99.0)
                } else {
                    0.0
                };
                self.max_phase_percent = self.max_phase_percent.max(raw_pct);
                let eta = self.compute_phase_eta(
                    work_done,
                    work_total,
                    0.8,
                    self.max_phase_percent,
                    1.0,
                );
                (self.max_phase_percent, eta)
            }
            _ => (self.max_phase_percent, None),
        };

        let active_collection = if matches!(phase, "dumping" | "restoring") {
            self.active_collection.clone()
        } else {
            None
        };

        ProgressEvent {
            operation: self.operation.clone(),
            phase: phase.to_string(),
            active_collection,
            collections: self.collections.clone(),
            completed_collections,
            total_collections,
            docs_processed,
            docs_total,
            overall_percent,
            elapsed_ms,
            eta_ms,
            bytes_done,
            bytes_total,
            detail,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_quoted_and_unquoted_namespaces_merge_without_duplicates() {
        let mut tracker = ProgressTracker::new("backup");

        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.000+0600\tenqueued collection 'willro.countries'"),
            IngestResult::StateChange
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.001+0600\tenqueued collection 'willro.blogs'"),
            IngestResult::StateChange
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.050+0600\tcounted 250 documents in 'willro.countries'"),
            IngestResult::StateChange
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.100+0600\twriting 'willro.countries' to archive '/tmp/a.gz'"),
            IngestResult::StateChange
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.500+0600\t[############............]  willro.countries  125/250  (50.0%)"),
            IngestResult::ProgressTick
        );

        let snap = tracker.snapshot("dumping", None, None, None);
        assert_eq!(snap.total_collections, 2);
        assert_eq!(snap.collections[0].name, "willro.countries");
        assert_eq!(snap.collections[0].status, "active");
        assert_eq!(snap.collections[0].current_docs, 125);
        assert_eq!(snap.collections[1].status, "pending");

        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:01.000+0600\t[########################]  willro.countries  250/250  (100.0%)"),
            IngestResult::ProgressTick
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:01.010+0600\tdone dumping 'willro.countries' (250 documents)"),
            IngestResult::StateChange
        );

        let snap2 = tracker.snapshot("dumping", None, None, None);
        assert_eq!(snap2.total_collections, 2);
        assert_eq!(snap2.completed_collections, 1);
        assert_eq!(snap2.active_collection, None);
    }

    #[test]
    fn test_finalize_done_clears_all_spinners_and_active() {
        let mut tracker = ProgressTracker::new("backup");
        tracker.ingest_line("2026-12-07T10:00:00.000+0600\twriting 'willro.blogs' to archive '/tmp/a.gz'");
        tracker.ingest_line("2026-12-07T10:00:00.500+0600\t[########################]  willro.blogs  203/203  (100.0%)");
        tracker.finalize_done();

        let done = tracker.snapshot("done", Some(1024), Some(1024), None);
        assert_eq!(done.active_collection, None);
        assert_eq!(done.overall_percent, 100.0);
        assert_eq!(done.eta_ms, Some(0));
        assert_eq!(done.completed_collections, 1);
        assert_eq!(done.collections[0].status, "done");
        assert_eq!(done.collections[0].percent, 100.0);
    }

    #[test]
    fn test_prior_stats_give_accurate_weighted_progress() {
        let mut prior = HashMap::new();
        prior.insert("db.huge".to_string(), 90_000);
        prior.insert("db.tiny".to_string(), 10_000);

        let mut tracker = ProgressTracker::with_prior_docs("backup", prior);
        tracker.ingest_line("2026-12-07T10:00:00.000+0600\tenqueued collection 'db.huge'");
        tracker.ingest_line("2026-12-07T10:00:00.001+0600\tenqueued collection 'db.tiny'");
        // Small collection finishes first (~10% of total work, NOT 50%)
        tracker.ingest_line("2026-12-07T10:00:01.000+0600\tdone dumping 'db.tiny' (10000 documents)");

        let snap = tracker.snapshot("dumping", None, None, None);
        assert!(
            snap.overall_percent > 8.0 && snap.overall_percent < 13.0,
            "expected ~10%, got {}",
            snap.overall_percent
        );
    }

    #[test]
    fn test_non_collection_lines_ignored() {
        let mut tracker = ProgressTracker::new("backup");
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.000+0600\twriting metadata for collection 'db.users' to archive"),
            IngestResult::Ignored
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.000+0600\twriting oplog to archive"),
            IngestResult::Ignored
        );
        assert_eq!(tracker.total_collections(), 0);
    }

    #[test]
    fn test_phase_transition_resets_eta_timer() {
        let mut tracker = ProgressTracker::new("backup");
        tracker.ingest_line("2026-12-07T10:00:00.000+0600\tdone dumping 'db.a' (100 documents)");
        thread::sleep(Duration::from_millis(900));
        let _ = tracker.snapshot("dumping", None, None, None);

        // Switching to encrypting resets phase timer; immediate 1% progress should wait for 0.4s before ETA
        let enc_start = tracker.snapshot("encrypting", Some(1_000), Some(100_000), None);
        assert_eq!(enc_start.eta_ms, None);

        thread::sleep(Duration::from_millis(450));
        let enc_mid = tracker.snapshot("encrypting", Some(50_000), Some(100_000), None);
        assert!(enc_mid.eta_ms.is_some());
        assert!(enc_mid.eta_ms.unwrap() < 2000);
    }

    #[test]
    fn test_mongorestore_byte_progress_and_eta() {
        let mut tracker = ProgressTracker::new("restore");
        let _ = tracker.snapshot("restoring", None, None, None);
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.000+0600\tadding intent for 'prod.logs'"),
            IngestResult::StateChange
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:00.100+0600\trestoring 'prod.logs' from archive '/tmp/a.gz'"),
            IngestResult::StateChange
        );
        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:01.000+0600\t[############............]  'prod.logs'  12.5MB/25.0MB  (50.0%)"),
            IngestResult::ProgressTick
        );
        thread::sleep(Duration::from_millis(850));

        let snap = tracker.snapshot("restoring", None, None, None);
        assert_eq!(snap.total_collections, 1);
        assert!((snap.overall_percent - 50.0).abs() < 1.0);
        assert!(snap.eta_ms.is_some());

        assert_eq!(
            tracker.ingest_line("2026-12-07T10:00:02.000+0600\tfinished restoring 'prod.logs' (4200 documents, 0 failures)"),
            IngestResult::StateChange
        );
        tracker.finalize_done();
        let done = tracker.snapshot("done", None, None, None);
        assert_eq!(done.completed_collections, 1);
        assert_eq!(done.docs_processed, 4200);
        assert_eq!(done.active_collection, None);
    }
}
