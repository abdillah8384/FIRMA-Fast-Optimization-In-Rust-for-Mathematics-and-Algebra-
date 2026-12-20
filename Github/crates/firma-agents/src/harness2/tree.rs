//! Embedded Harness² component tree (`c1..c8`): read, validate, write, diff & diversity.
//!
//! Pure-Rust port of `google-research/harness2` `harness2/core/tree.py` with native
//! POSIX-normalized relative paths on Windows.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Editable component tree mapping normalized POSIX relative path -> file content.
pub type HarnessTree = BTreeMap<String, String>;

/// Default scripts reserved by the host runtime (need not exist inside the harness tree).
pub const RESERVED_SCRIPTS: &[&str] = &["read_doc.py", "pack.py", "unpack.py"];

/// Describes the editable surface of one agent framework (paths, caps & validation rules).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceSpec {
    pub name: String,
    pub always_on: Vec<String>,
    pub always_on_max: usize,
    pub always_on_cap_reason: String,
    pub skill_dir: String,
    /// `"must_match"` requires frontmatter `name:` to match directory name;
    /// `"optional_match"` allows omitting `name:` but rejects mismatches.
    pub skill_name_rule: String,
    pub trigger_hint: String,
    pub autotrigger_file: String,
    /// Format template using `{name}` and `{desc}`.
    pub trigger_line: String,
    pub subagent_requires_mode: bool,
    pub plugin_dir: Option<String>,
    pub hooks_file: Option<String>,
    pub hook_events: BTreeSet<String>,
    pub compile_skill_scripts: bool,
    pub reject_empty_always_on: bool,
    pub stubs: Vec<(String, String)>,
}

impl SurfaceSpec {
    /// Default editable surface embedded inside FIRMA v0.4.0.
    pub fn firma_default() -> Self {
        Self {
            name: "firma".to_string(),
            always_on: vec!["systemprompt.md".to_string(), "AGENTS.md".to_string()],
            always_on_max: 24_000,
            always_on_cap_reason: "move long procedures into skills/ and keep always-on context tight".to_string(),
            skill_dir: "skills".to_string(),
            skill_name_rule: "must_match".to_string(),
            trigger_hint: "Mention `{name}` in systemprompt.md or AGENTS.md.".to_string(),
            autotrigger_file: "AGENTS.md".to_string(),
            trigger_line: "- Use skill `{name}` when {desc}.".to_string(),
            subagent_requires_mode: true,
            plugin_dir: Some("plugins".to_string()),
            hooks_file: Some("hooks.json".to_string()),
            hook_events: [
                "PreToolUse",
                "PostToolUse",
                "SessionStart",
                "SessionEnd",
                "Stop",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            compile_skill_scripts: false,
            reject_empty_always_on: true,
            stubs: Vec::new(),
        }
    }

    /// Surface compatible with the upstream `opencode` harness layout.
    pub fn opencode() -> Self {
        Self {
            name: "opencode".to_string(),
            always_on: vec!["systemprompt.md".to_string()],
            always_on_max: 16_000,
            always_on_cap_reason: "move detailed instructions into .opencode/skills/".to_string(),
            skill_dir: ".opencode/skills".to_string(),
            skill_name_rule: "must_match".to_string(),
            trigger_hint: "Name `{name}` inside systemprompt.md.".to_string(),
            autotrigger_file: "systemprompt.md".to_string(),
            trigger_line: "- Invoke skill `{name}` when {desc}.".to_string(),
            subagent_requires_mode: true,
            plugin_dir: Some(".opencode/plugins".to_string()),
            hooks_file: None,
            hook_events: BTreeSet::new(),
            compile_skill_scripts: false,
            reject_empty_always_on: true,
            stubs: Vec::new(),
        }
    }
}

/// Summary census returned by [`validate_tree`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeCensus {
    pub always_on_chars: usize,
    pub n_files: usize,
    pub skills: usize,
    pub sub_agents: usize,
    pub scripts: usize,
    pub plugins: Option<usize>,
    pub hooks: Option<usize>,
}

/// Structural diff summary between two [`HarnessTree`]s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeDiffSummary {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub modified: Vec<String>,
    pub always_on_char_delta: isize,
}

impl TreeDiffSummary {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.modified.is_empty()
    }
}

/// Diversity metrics across a set of candidate trees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiversityReport {
    pub n: usize,
    pub n_distinct: usize,
    pub mean_line_jaccard: f64,
}

/// Normalize a relative path to POSIX `/` separators, rejecting absolute or `..` escapes.
pub fn normalize_rel(rel: &str) -> Result<String, String> {
    let mut r = rel.trim().replace('\\', "/");
    if r.starts_with('/') {
        return Err(format!("path escapes the harness: {rel:?}"));
    }
    if r.split('/').any(|seg| seg == "..") {
        return Err(format!("path escapes the harness: {rel:?}"));
    }
    while let Some(stripped) = r.strip_prefix("./") {
        r = stripped.to_string();
    }
    Ok(r.trim_matches('/').to_string())
}

fn is_valid_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn is_valid_script_filename(s: &str) -> bool {
    let Some(stem) = s.strip_suffix(".py") else {
        return false;
    };
    let mut chars = stem.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_valid_skill_script_filename(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

fn match_skill_md<'a>(surface: &SurfaceSpec, rel: &'a str) -> Option<&'a str> {
    let rest = rel.strip_prefix(&surface.skill_dir)?.strip_prefix('/')?;
    let name = rest.strip_suffix("/SKILL.md")?;
    if !name.contains('/') && is_valid_name(name) {
        Some(name)
    } else {
        None
    }
}

fn match_skill_script(surface: &SurfaceSpec, rel: &str) -> bool {
    let Some(rest) = rel
        .strip_prefix(&surface.skill_dir)
        .and_then(|s| s.strip_prefix('/'))
    else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    parts.len() == 3
        && is_valid_name(parts[0])
        && parts[1] == "scripts"
        && is_valid_skill_script_filename(parts[2])
}

fn match_subagent_md(rel: &str) -> Option<&str> {
    let rest = rel.strip_prefix("sub_agents/")?;
    let name = rest.strip_suffix("/AGENT.md")?;
    if !name.contains('/') && is_valid_name(name) {
        Some(name)
    } else {
        None
    }
}

fn match_script(rel: &str) -> bool {
    match rel.strip_prefix("scripts/") {
        Some(name) if !name.contains('/') => is_valid_script_filename(name),
        _ => false,
    }
}

fn match_plugin(surface: &SurfaceSpec, rel: &str) -> bool {
    let Some(plugin_dir) = &surface.plugin_dir else {
        return false;
    };
    let Some(rest) = rel.strip_prefix(plugin_dir).and_then(|s| s.strip_prefix('/')) else {
        return false;
    };
    match rest.strip_suffix(".ts") {
        Some(name) if !name.contains('/') => is_valid_name(name),
        _ => false,
    }
}

/// Whether `rel` is on the editable surface (never panics).
pub fn is_allowed(surface: &SurfaceSpec, rel: &str) -> bool {
    let Ok(rel) = normalize_rel(rel) else {
        return false;
    };
    if surface.always_on.iter().any(|a| a == &rel) {
        return true;
    }
    if surface.hooks_file.as_deref() == Some(rel.as_str()) {
        return true;
    }
    match_skill_md(surface, &rel).is_some()
        || match_skill_script(surface, &rel)
        || match_subagent_md(&rel).is_some()
        || match_script(&rel)
        || match_plugin(surface, &rel)
}

/// Sorted skill names present in `tree`.
pub fn skill_names(surface: &SurfaceSpec, tree: &HarnessTree) -> Vec<String> {
    let mut set = BTreeSet::new();
    for rel in tree.keys() {
        if let Some(name) = match_skill_md(surface, rel) {
            set.insert(name.to_string());
        }
    }
    set.into_iter().collect()
}

/// Sorted sub-agent names present in `tree`.
pub fn subagent_names(tree: &HarnessTree) -> Vec<String> {
    let mut set = BTreeSet::new();
    for rel in tree.keys() {
        if let Some(name) = match_subagent_md(rel) {
            set.insert(name.to_string());
        }
    }
    set.into_iter().collect()
}

/// Combined always-on text across `surface.always_on`.
pub fn always_on_text(surface: &SurfaceSpec, tree: &HarnessTree) -> String {
    surface
        .always_on
        .iter()
        .map(|k| tree.get(k).map(String::as_str).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Automatically add trigger lines in `autotrigger_file` for any skill not yet named in always-on text.
pub fn autotrigger(
    surface: &SurfaceSpec,
    tree: &mut HarnessTree,
    always_on_max: Option<usize>,
) -> Vec<String> {
    let cap = always_on_max.unwrap_or(surface.always_on_max);
    let mut fixed = Vec::new();
    let names = skill_names(surface, tree);
    for name in names {
        let body = always_on_text(surface, tree);
        if body.contains(&name) {
            continue;
        }
        let skill_path = format!("{}/{name}/SKILL.md", surface.skill_dir);
        let desc = tree
            .get(&skill_path)
            .and_then(|s| extract_frontmatter_value(s, "description"))
            .map(|s| s.trim_end_matches('.').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("the {name} workflow applies"));
        let line = surface
            .trigger_line
            .replace("{name}", &name)
            .replace("{desc}", &desc);
        if body.len() + line.len() + 2 > cap {
            continue;
        }
        let entry = tree
            .entry(surface.autotrigger_file.clone())
            .or_default();
        if entry.trim().is_empty() {
            *entry = line;
        } else {
            let trimmed = entry.trim_end().to_string();
            *entry = format!("{trimmed}\n{line}");
        }
        fixed.push(name);
    }
    fixed
}

fn extract_frontmatter_value(content: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    let slice = &content[..content.len().min(600)];
    for line in slice.lines() {
        let trimmed = line.trim_start();
        if let Some(val) = trimmed.strip_prefix(&prefix) {
            let v = val.trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Validate `hooks.json` shape against `surface.hook_events`.
pub fn check_hooks(surface: &SurfaceSpec, src: &str, errs: &mut Vec<String>) {
    let hf = surface.hooks_file.as_deref().unwrap_or("hooks.json");
    let doc: Value = match serde_json::from_str(src) {
        Ok(v) => v,
        Err(e) => {
            errs.push(format!("{hf} is not valid JSON: {e}"));
            return;
        }
    };
    let Some(hooks) = doc.get("hooks").and_then(Value::as_object) else {
        errs.push(format!(
            "{hf} needs a top-level {{\"hooks\": {{\"<Event>\": [...]}}}} object"
        ));
        return;
    };
    if hooks.is_empty() {
        errs.push(format!(
            "{hf} needs a top-level {{\"hooks\": {{\"<Event>\": [...]}}}} object"
        ));
        return;
    }
    for (event, entries) in hooks {
        if !surface.hook_events.contains(event) {
            let mut valid: Vec<&str> = surface.hook_events.iter().map(String::as_str).collect();
            valid.sort_unstable();
            errs.push(format!(
                "{hf}: unknown event {event:?}; the framework dispatches {} (PascalCase)",
                valid.join(", ")
            ));
            continue;
        }
        let Some(arr) = entries.as_array() else {
            errs.push(format!("{hf}: {event} must map to a LIST of matcher entries"));
            continue;
        };
        for (i, entry) in arr.iter().enumerate() {
            let Some(hlist) = entry.get("hooks").and_then(Value::as_array) else {
                errs.push(format!("{hf}: {event}[{i}] needs a `hooks` list"));
                continue;
            };
            for h in hlist {
                let is_cmd = h.get("type").and_then(Value::as_str) == Some("command");
                if !is_cmd {
                    errs.push(format!(
                        "{hf}: {event}[{i}] hook type must be \"command\" — async/prompt/agent hooks are skipped"
                    ));
                } else if h
                    .get("command")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true)
                {
                    errs.push(format!("{hf}: {event}[{i}] has an empty `command`"));
                }
            }
        }
    }
}

/// Validate an entire [`HarnessTree`] against `surface`.
pub fn validate_tree(
    surface: &SurfaceSpec,
    tree: &HarnessTree,
    allow_subagents: bool,
    always_on_max: Option<usize>,
    reserved_scripts: &BTreeSet<String>,
) -> Result<TreeCensus, String> {
    let mut errs = Vec::new();
    let cap = always_on_max.unwrap_or(surface.always_on_max);
    let body = always_on_text(surface, tree);

    if body.len() > cap {
        errs.push(format!(
            "always-on content is {} chars, over the {cap} cap; {}",
            body.len(),
            surface.always_on_cap_reason
        ));
    }
    if surface.reject_empty_always_on && body.trim().is_empty() {
        let first = surface
            .always_on
            .first()
            .map(String::as_str)
            .unwrap_or("systemprompt.md");
        errs.push(format!(
            "{first} is empty — an empty always-on file means no harness context"
        ));
    }

    // Check skills
    let skills = skill_names(surface, tree);
    for name in &skills {
        let path = format!("{}/{name}/SKILL.md", surface.skill_dir);
        let content = tree.get(&path).map(String::as_str).unwrap_or("");
        if extract_frontmatter_value(content, "description").is_none() {
            errs.push(format!(
                "{path} needs a `description:` in its frontmatter, or the skill is dropped silently at load"
            ));
        }
        let fm_name = extract_frontmatter_value(content, "name");
        if surface.skill_name_rule == "must_match" {
            if fm_name.as_deref() != Some(name.as_str()) {
                errs.push(format!(
                    "{path} needs frontmatter `name: {name}` matching its directory"
                ));
            }
        } else if let Some(actual) = fm_name {
            if actual != *name {
                errs.push(format!(
                    "{path} frontmatter `name: {actual}` overrides directory `{name}`"
                ));
            }
        }
        if !body.contains(name) {
            errs.push(format!(
                "skill '{name}' is never named in always-on text, so the agent will not know to invoke it. {}",
                surface.trigger_hint.replace("{name}", name)
            ));
        }
    }

    // Check sub-agents
    let subs = subagent_names(tree);
    if !subs.is_empty() && !allow_subagents {
        errs.push(format!(
            "sub_agents are not available on this deployment: {subs:?}"
        ));
    }
    for name in &subs {
        let path = format!("sub_agents/{name}/AGENT.md");
        let content = tree.get(&path).map(String::as_str).unwrap_or("");
        if surface.subagent_requires_mode
            && extract_frontmatter_value(content, "mode").as_deref() != Some("subagent")
        {
            errs.push(format!("{path} needs frontmatter `mode: subagent`"));
        }
        if extract_frontmatter_value(content, "description").is_none() {
            errs.push(format!("{path} needs a `description:`"));
        }
    }

    // Check hooks.json if present
    if let Some(hf) = &surface.hooks_file {
        if let Some(src) = tree.get(hf) {
            check_hooks(surface, src, &mut errs);
        }
    }

    // Check script references in always-on files and skills
    let have: BTreeSet<&str> = tree
        .keys()
        .map(String::as_str)
        .filter(|rel| match_script(rel) || match_skill_script(surface, rel))
        .collect();
    for (rel, src) in tree {
        let check_this = match_skill_md(surface, rel).is_some()
            || surface.always_on.iter().any(|a| a == rel);
        if !check_this {
            continue;
        }
        for token in find_python_script_refs(src) {
            let basename = token.rsplit('/').next().unwrap_or(&token);
            if reserved_scripts.contains(basename) {
                continue;
            }
            if !have.contains(token.as_str()) {
                errs.push(format!(
                    "{rel} invokes `{token}` but that file is not in the harness"
                ));
            }
        }
    }

    if !errs.is_empty() {
        return Err(errs.join(" | "));
    }

    Ok(TreeCensus {
        always_on_chars: body.len(),
        n_files: tree.len(),
        skills: skills.len(),
        sub_agents: subs.len(),
        scripts: tree.keys().filter(|k| match_script(k)).count(),
        plugins: surface
            .plugin_dir
            .as_ref()
            .map(|_| tree.keys().filter(|k| match_plugin(surface, k)).count()),
        hooks: surface
            .hooks_file
            .as_ref()
            .map(|hf| usize::from(tree.contains_key(hf))),
    })
}

fn find_python_script_refs(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let words: Vec<&str> = src.split_whitespace().collect();
    for w in words.windows(2) {
        if w[0] == "python" || w[0] == "python3" {
            let candidate = w[1].trim_matches(|c: char| matches!(c, '`' | '\'' | '"' | ',' | ';' | ')' | '.'));
            if candidate.ends_with(".py") && candidate.contains("scripts/") {
                out.push(candidate.to_string());
            }
        }
    }
    out
}

/// Diff two trees structurally.
pub fn diff_summary(surface: &SurfaceSpec, before: &HarnessTree, after: &HarnessTree) -> TreeDiffSummary {
    let added = after
        .keys()
        .filter(|k| !before.contains_key(*k))
        .cloned()
        .collect();
    let removed = before
        .keys()
        .filter(|k| !after.contains_key(*k))
        .cloned()
        .collect();
    let modified = after
        .iter()
        .filter_map(|(k, v)| before.get(k).filter(|old| *old != v).map(|_| k.clone()))
        .collect();
    let delta =
        always_on_text(surface, after).len() as isize - always_on_text(surface, before).len() as isize;
    TreeDiffSummary {
        added,
        removed,
        modified,
        always_on_char_delta: delta,
    }
}

/// Pairwise line-Jaccard similarity over candidate trees.
pub fn diversity(trees: &BTreeMap<String, HarnessTree>) -> DiversityReport {
    let names: Vec<&String> = trees.keys().collect();
    if names.len() < 2 {
        return DiversityReport {
            n: names.len(),
            n_distinct: names.len(),
            mean_line_jaccard: 1.0,
        };
    }

    let line_sets: Vec<BTreeSet<String>> = names
        .iter()
        .map(|n| {
            trees[*n]
                .iter()
                .flat_map(|(rel, content)| {
                    content
                        .lines()
                        .filter(|ln| !ln.trim().is_empty())
                        .map(move |ln| format!("{rel}:{ln}"))
                })
                .collect()
        })
        .collect();

    let mut sims = Vec::new();
    for i in 0..line_sets.len() {
        for j in (i + 1)..line_sets.len() {
            let inter = line_sets[i].intersection(&line_sets[j]).count();
            let union = line_sets[i].union(&line_sets[j]).count();
            sims.push(if union == 0 { 1.0 } else { inter as f64 / union as f64 });
        }
    }

    let distinct: BTreeSet<&HarnessTree> = trees.values().collect();
    let mean = sims.iter().sum::<f64>() / sims.len() as f64;
    DiversityReport {
        n: names.len(),
        n_distinct: distinct.len(),
        mean_line_jaccard: (mean * 10_000.0).round() / 10_000.0,
    }
}

/// Read every file on the editable surface from `dir`, returning normalized POSIX keys.
pub fn read_tree(
    surface: &SurfaceSpec,
    dir: &Path,
    mut rejected: Option<&mut Vec<String>>,
) -> HarnessTree {
    let mut out = HarnessTree::new();
    if !dir.is_dir() {
        return out;
    }
    let stubs: BTreeSet<&str> = surface.stubs.iter().map(|(r, _)| r.as_str()).collect();
    let mut files = Vec::new();
    collect_files(dir, &mut files);
    files.sort();

    for path in files {
        if path
            .components()
            .any(|c| matches!(c, Component::Normal(s) if s == "__pycache__"))
        {
            continue;
        }
        let Ok(rel_path) = path.strip_prefix(dir) else {
            continue;
        };
        let rel = rel_path
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if stubs.contains(rel.as_str()) {
            continue;
        }
        if !is_allowed(surface, &rel) {
            if let Some(rej) = rejected.as_deref_mut() {
                rej.push(rel);
            }
            continue;
        }
        let bytes = fs::read(&path).unwrap_or_default();
        out.insert(rel, String::from_utf8_lossy(&bytes).into_owned());
    }
    out
}

/// Materialize an exact editable tree to `dest` (replacing only editable files).
pub fn write_tree(
    surface: &SurfaceSpec,
    tree: &HarnessTree,
    dest: &Path,
    include_stubs: bool,
) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dest)?;
    let stubs: BTreeSet<&str> = surface.stubs.iter().map(|(r, _)| r.as_str()).collect();
    let mut existing = Vec::new();
    collect_files(dest, &mut existing);
    for path in existing {
        if let Ok(rel_path) = path.strip_prefix(dest) {
            let rel = rel_path
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if is_allowed(surface, &rel) || stubs.contains(rel.as_str()) {
                let _ = fs::remove_file(&path);
            }
        }
    }
    for a in &surface.always_on {
        let p = dest.join(a);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        if !tree.contains_key(a) && !p.exists() {
            fs::write(&p, "")?;
        }
    }
    for (rel, content) in tree {
        let norm = normalize_rel(rel)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let p = dest.join(&norm);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&p, content)?;
    }
    if include_stubs {
        for (rel, body) in &surface.stubs {
            let p = dest.join(rel);
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent)?;
            }
            if !p.exists() {
                fs::write(&p, body)?;
            }
        }
    }
    Ok(dest.to_path_buf())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

/// Cross-platform atomic lock directory guard (replaces POSIX-only `fcntl.flock`).
pub fn with_dir_lock<T, F: FnOnce() -> T>(lock_path: &Path, f: F) -> std::io::Result<T> {
    let lock_dir = lock_path.with_extension("lockdir");
    if let Some(parent) = lock_dir.parent() {
        fs::create_dir_all(parent)?;
    }
    for attempt in 0..200 {
        match fs::create_dir(&lock_dir) {
            Ok(()) => {
                let res = f();
                let _ = fs::remove_dir(&lock_dir);
                return Ok(res);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if attempt == 199 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        format!("timed out waiting for lock {}", lock_dir.display()),
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

/// Return the default reserved script set as a `BTreeSet<String>`.
pub fn default_reserved_scripts() -> BTreeSet<String> {
    RESERVED_SCRIPTS.iter().map(|s| (*s).to_string()).collect()
}
