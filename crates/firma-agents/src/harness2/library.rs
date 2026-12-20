//! Per-domain experience library `R` for harnessing-level recursion.
//!
//! Pure-Rust port of `google-research/harness2` `harness2/core/library.py`:
//! ```text
//! <root>/<domain>/INDEX.md
//! <root>/<domain>/harnesses/<task>/harness/<rel>
//! <root>/<domain>/harnesses/<task>/EXPERIENCE.md
//! ```

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::harness2::recursion::assert_tree_has_no_grader_verdicts;
use crate::harness2::tree::{self, HarnessTree, SurfaceSpec};

/// Structured lesson extracted by the experience reflector after a task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceRecord {
    pub cue: String,
    pub lesson: String,
    pub evidence: String,
    #[serde(default)]
    pub confidence: String,
    #[serde(default)]
    pub edits: String,
}

impl ExperienceRecord {
    /// Whether the record carries all three required fields (`cue`, `lesson`, `evidence`).
    pub fn is_complete(&self) -> bool {
        !self.cue.trim().is_empty()
            && !self.lesson.trim().is_empty()
            && !self.evidence.trim().is_empty()
    }
}

/// Convert a task ID to a single safe directory name.
pub fn slug(task_id: &str) -> String {
    task_id.replace('/', "__").replace('\\', "__")
}

/// Convert a domain label into a single directory name (never a nested path).
pub fn domain_dir(domain: &str) -> String {
    let mut out = String::with_capacity(domain.len());
    let chars: Vec<char> = domain.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '/' || chars[i] == '\\' {
            while out.ends_with(' ') || out.ends_with('\t') {
                out.pop();
            }
            out.push_str("__");
            i += 1;
            while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
                i += 1;
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    let trimmed = out.trim().to_string();
    if trimmed.is_empty() {
        "unknown".to_string()
    } else {
        trimmed
    }
}

/// One `(run, domain)` experience library: read before each task, appended after.
#[derive(Debug, Clone)]
pub struct Library {
    pub root: PathBuf,
    pub domain: String,
    pub surface: SurfaceSpec,
}

impl Library {
    pub fn new(root: impl Into<PathBuf>, domain: impl Into<String>, surface: SurfaceSpec) -> Self {
        Self {
            root: root.into(),
            domain: domain.into(),
            surface,
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join(domain_dir(&self.domain))
    }

    pub fn index(&self) -> PathBuf {
        self.dir().join("INDEX.md")
    }

    pub fn entry_dir(&self, task_id: &str) -> PathBuf {
        self.dir().join("harnesses").join(slug(task_id))
    }

    pub fn exists(&self) -> bool {
        self.index().is_file()
    }

    pub fn entries(&self) -> Vec<String> {
        let d = self.dir().join("harnesses");
        let Ok(rd) = fs::read_dir(d) else {
            return Vec::new();
        };
        let mut names: Vec<String> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    pub fn tree_of(&self, task_id: &str) -> HarnessTree {
        tree::read_tree(&self.surface, &self.entry_dir(task_id).join("harness"), None)
    }

    /// Return the library directory if indexed and containing at least one `EXPERIENCE.md`.
    pub fn context_dir(&self) -> Option<PathBuf> {
        if !self.exists() {
            return None;
        }
        let has_any = self
            .entries()
            .iter()
            .any(|name| self.dir().join("harnesses").join(name).join("EXPERIENCE.md").is_file());
        if has_any {
            Some(self.dir())
        } else {
            None
        }
    }

    pub fn forget(&self, task_ids: &[String]) {
        let mut removed = false;
        for tid in task_ids {
            let d = self.entry_dir(tid);
            if d.is_dir() {
                let _ = fs::remove_dir_all(&d);
                removed = true;
            }
        }
        if removed {
            let _ = self.rebuild_index();
        }
    }

    pub fn retain(&self, task_ids: &[String]) {
        let keep: std::collections::BTreeSet<String> = task_ids.iter().map(|t| slug(t)).collect();
        let drop_list: Vec<String> = self
            .entries()
            .into_iter()
            .filter(|entry| !keep.contains(entry))
            .collect();
        self.forget(&drop_list);
    }

    /// Persist one adopted harness + experience record and rebuild `INDEX.md`.
    /// Returns `Ok(None)` if the experience record is incomplete.
    pub fn add(
        &self,
        task_id: &str,
        harness: &HarnessTree,
        why: &str,
        label: &str,
        run_id: &str,
        experience: &ExperienceRecord,
    ) -> Result<Option<PathBuf>, String> {
        if !experience.is_complete() {
            return Ok(None);
        }
        assert_tree_has_no_grader_verdicts(harness)?;
        let mut check = HarnessTree::new();
        check.insert(
            "EXPERIENCE.md".to_string(),
            format!(
                "{}\n{}\n{}\n{}\n{}",
                experience.cue, experience.lesson, experience.evidence, experience.edits, why
            ),
        );
        assert_tree_has_no_grader_verdicts(&check)?;

        let d = self.entry_dir(task_id);
        let h_dir = d.join("harness");
        if h_dir.is_dir() {
            let _ = fs::remove_dir_all(&h_dir);
        }
        fs::create_dir_all(&h_dir).map_err(|e| e.to_string())?;
        tree::write_tree(&self.surface, harness, &h_dir, false).map_err(|e| e.to_string())?;

        let mut lines = vec![
            format!("# {task_id}"),
            String::new(),
            if run_id.is_empty() {
                format!("- adopted: `{label}`")
            } else {
                format!("- adopted: `{label}`  (run `{run_id}`)")
            },
            format!("- components: {}", inventory(&self.surface, harness)),
            String::new(),
        ];
        if !why.trim().is_empty() {
            lines.push("## Why this was chosen".to_string());
            lines.push(why.trim().to_string());
            lines.push(String::new());
        }
        if !experience.edits.trim().is_empty() {
            lines.push("## What each edit did".to_string());
            lines.push(experience.edits.trim().to_string());
            lines.push(String::new());
        }
        lines.push("## Transferable lesson".to_string());
        lines.push(format!("- **cue**: {}", experience.cue.trim()));
        lines.push(format!("- **lesson**: {}", experience.lesson.trim()));
        lines.push(format!("- **evidence**: {}", experience.evidence.trim()));
        if !experience.confidence.trim().is_empty() {
            lines.push(format!("- **confidence**: {}", experience.confidence.trim()));
        }
        lines.push(String::new());

        fs::write(d.join("EXPERIENCE.md"), lines.join("\n")).map_err(|e| e.to_string())?;
        self.rebuild_index().map_err(|e| e.to_string())?;
        Ok(Some(d))
    }

    /// Regenerate `INDEX.md` from what is currently on disk.
    pub fn rebuild_index(&self) -> std::io::Result<PathBuf> {
        let mut rows = vec![
            format!("# Library — {}", self.domain),
            String::new(),
            "Each entry is an earlier task in THIS domain whose harness was chosen, stored with its FULL component tree and why it was picked.".to_string(),
            String::new(),
        ];
        let names = self.entries();
        if names.is_empty() {
            rows.push("_(empty — this is the first task in this domain)_".to_string());
        } else {
            for name in names {
                let ed = self.dir().join("harnesses").join(&name);
                let cue = read_field(&ed.join("EXPERIENCE.md"), "cue");
                let tr = tree::read_tree(&self.surface, &ed.join("harness"), None);
                rows.push(format!("## `harnesses/{name}/`"));
                rows.push(format!(
                    "- harness: `harnesses/{name}/harness/` — {}",
                    inventory(&self.surface, &tr)
                ));
                rows.push(format!("- why:     `harnesses/{name}/EXPERIENCE.md`"));
                if !cue.is_empty() {
                    rows.push(format!("- cue:     {cue}"));
                }
                rows.push(String::new());
            }
        }
        fs::create_dir_all(self.dir())?;
        let idx = self.index();
        fs::write(&idx, rows.join("\n"))?;
        Ok(idx)
    }
}

fn inventory(surface: &SurfaceSpec, tr: &HarnessTree) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let skill_prefix = format!("{}/", surface.skill_dir);
    let plugin_prefix = surface.plugin_dir.as_ref().map(|p| format!("{p}/"));
    for rel in tr.keys() {
        if rel.starts_with(&skill_prefix) && rel.ends_with("SKILL.md") {
            *counts.entry("skills").or_default() += 1;
        } else if rel.starts_with("sub_agents/") {
            *counts.entry("sub_agents").or_default() += 1;
        } else if rel.starts_with("scripts/") {
            *counts.entry("scripts").or_default() += 1;
        } else if plugin_prefix
            .as_ref()
            .is_some_and(|p| rel.starts_with(p.as_str()))
        {
            *counts.entry("plugins").or_default() += 1;
        } else if surface.hooks_file.as_deref() == Some(rel.as_str()) {
            *counts.entry("hooks").or_default() += 1;
        }
    }
    let on = tree::always_on_text(surface, tr).len();
    let bits: Vec<String> = counts
        .into_iter()
        .filter(|(_, v)| *v > 0)
        .map(|(k, v)| format!("{v} {k}"))
        .collect();
    let summary = if bits.is_empty() {
        "always-on edits only".to_string()
    } else {
        bits.join(", ")
    };
    format!("{summary}; {on} always-on chars")
}

fn read_field(path: &Path, name: &str) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return String::new();
    };
    let prefix = format!("- **{name}**:");
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(&prefix) {
            return rest.trim().to_string();
        }
    }
    String::new()
}

/// Per-run library root `<base>/<benchmark>/k<k>-<variant>` (or explicit `tag`).
pub fn root_for(base: &Path, benchmark: &str, k: usize, variant: &str, tag: &str) -> PathBuf {
    if !tag.is_empty() {
        return base.join(benchmark).join(tag);
    }
    let name = if variant.is_empty() {
        format!("k{k}")
    } else {
        format!("k{k}-{variant}")
    };
    base.join(benchmark).join(name)
}
