use crate::files::{excluded, valid_relative};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub goal: String,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub non_goals: Vec<String>,
    pub requirements: Vec<Requirement>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub title: String,
    pub criterion: String,
    #[serde(default)]
    pub checks: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sensitive: bool,
    #[serde(default)]
    pub inputs: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Pending,
    InProgress,
    Blocked,
    Skipped,
    Cancelled,
    Done,
}
impl Phase {
    pub fn label(&self) -> &str {
        match self {
            Self::Pending => "pending",
            Self::InProgress => "in progress",
            Self::Blocked => "blocked",
            Self::Skipped => "skipped",
            Self::Cancelled => "cancelled",
            Self::Done => "done",
        }
    }
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub requirements: Vec<String>,
    pub status: Phase,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub mode: String,
    pub keep_checkpoints: usize,
    #[serde(default = "default_timeout")]
    pub check_timeout_secs: u64,
    #[serde(default = "default_log_limit")]
    pub check_output_bytes: usize,
}
fn default_timeout() -> u64 {
    300
}
fn default_log_limit() -> usize {
    8192
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: "auto".into(),
            keep_checkpoints: 20,
            check_timeout_secs: default_timeout(),
            check_output_bytes: default_log_limit(),
        }
    }
}

#[derive(Serialize, Deserialize, PartialEq)]
pub struct Approval {
    pub time: u64,
    pub reason: String,
    pub blueprint: Blueprint,
}

#[derive(PartialEq)]
pub struct Project {
    pub plan: Blueprint,
    pub tasks: Vec<Task>,
    pub config: Config,
    pub approvals: Vec<Approval>,
}

fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

fn next_id<'a>(prefix: char, ids: impl Iterator<Item = &'a String>) -> Result<String> {
    let last = ids
        .filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    let number = last
        .checked_add(1)
        .ok_or_else(|| anyhow::anyhow!("no {prefix} IDs remain"))?;
    Ok(format!("{prefix}{number:03}"))
}

impl Project {
    pub fn add_requirement(&mut self, criterion: &str) -> Result<()> {
        ensure!(
            !criterion.trim().is_empty(),
            "supply an observable requirement"
        );
        let id = next_id('R', self.plan.requirements.iter().map(|r| &r.id))?;
        if self.plan.goal.is_empty() {
            self.plan.goal = criterion.into();
        }
        self.plan.requirements.push(Requirement {
            id: id.clone(),
            title: criterion.into(),
            criterion: criterion.into(),
            checks: vec![],
            sensitive: false,
            inputs: vec![],
        });
        crate::storage::write("blueprint.json", &self.plan)?;
        println!("Added {id} to the draft. Review with be4fter plan.");
        Ok(())
    }

    pub fn add_task(&mut self, title: &str, requirement: Option<&str>) -> Result<()> {
        ensure!(!title.trim().is_empty(), "supply a task title");
        let req = match (requirement, self.plan.requirements.as_slice()) {
            (Some(id), reqs) => reqs
                .iter()
                .find(|r| r.id == id)
                .ok_or_else(|| anyhow::anyhow!("unknown requirement {id}"))?,
            (None, [only]) => only,
            (None, []) => anyhow::bail!("add a requirement first"),
            _ => anyhow::bail!("choose a requirement with --requirement ID"),
        };
        let id = next_id('T', self.tasks.iter().map(|t| &t.id))?;
        self.tasks.push(Task {
            id: id.clone(),
            title: title.into(),
            requirements: vec![req.id.clone()],
            status: Phase::Pending,
            depends_on: vec![],
            reason: None,
        });
        crate::storage::write("tasks.json", &self.tasks)?;
        println!("Added {id} for {}.", req.id);
        Ok(())
    }
    pub fn load() -> Result<Self> {
        use crate::storage::read;
        let s = Self {
            plan: read("blueprint.json")?,
            tasks: read("tasks.json")?,
            config: read("config.json")?,
            approvals: read("approvals.json")?,
        };
        ensure!(
            s.config.keep_checkpoints > 0,
            "keep_checkpoints must be positive"
        );
        ensure!(
            matches!(
                s.config.mode.as_str(),
                "auto" | "quick" | "standard" | "strict"
            ),
            "unknown workflow mode"
        );
        ensure!(
            (1..=86400).contains(&s.config.check_timeout_secs),
            "check_timeout_secs must be 1..86400"
        );
        ensure!(
            s.config.check_output_bytes <= 1048576,
            "check_output_bytes exceeds 1 MiB"
        );
        Ok(s)
    }
    pub fn mode(&self) -> &str {
        match self.config.mode.as_str() {
            "auto" if self.plan.requirements.len() <= 1 && self.tasks.len() <= 1 => "quick",
            "auto" => "standard",
            mode => mode,
        }
    }
    pub fn approved(&self) -> bool {
        self.approvals
            .last()
            .is_some_and(|a| a.blueprint == self.plan)
    }
    pub fn require_approved(&self) -> Result<()> {
        ensure!(
            self.approved(),
            "the blueprint is a draft; review plan and run approve with the scope decision"
        );
        self.validate()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.plan.goal.trim().is_empty() && !self.plan.requirements.is_empty(),
            "supply a goal and at least one requirement in blueprint.json"
        );
        let mut reqs = BTreeSet::new();
        for r in &self.plan.requirements {
            ensure!(
                id_ok(&r.id) && reqs.insert(&r.id),
                "invalid or duplicate requirement ID: {}",
                r.id
            );
            ensure!(
                !r.title.trim().is_empty() && !r.criterion.trim().is_empty(),
                "{} needs a title and acceptance criterion",
                r.id
            );
            for argv in &r.checks {
                ensure!(
                    argv.first().is_some_and(|s| !s.trim().is_empty())
                        && argv.iter().all(|s| !s.contains('\0')),
                    "empty or invalid check for {}",
                    r.id
                );
            }
            ensure!(
                r.inputs.iter().all(|p| valid_relative(p) && !excluded(p)),
                "inputs for {} must be eligible relative file or directory paths",
                r.id
            );
        }
        ensure!(
            !self.tasks.is_empty(),
            "add at least one task to tasks.json"
        );
        let mut tasks = BTreeSet::new();
        for t in &self.tasks {
            ensure!(
                id_ok(&t.id) && tasks.insert(&t.id) && !t.title.trim().is_empty(),
                "invalid or duplicate task: {}",
                t.id
            );
            ensure!(
                !t.requirements.is_empty() && t.requirements.iter().all(|id| reqs.contains(id)),
                "unknown or missing requirement on task {}",
                t.id
            );
        }
        self.validate_dependencies()?;
        if self.mode() == "strict" {
            ensure!(
                self.plan
                    .requirements
                    .iter()
                    .all(|r| self.tasks.iter().any(|t| t.requirements.contains(&r.id))),
                "strict mode requires a task for each requirement"
            );
            ensure!(
                self.plan.requirements.iter().any(|r| !r.checks.is_empty()),
                "strict mode requires at least one automated check"
            );
        }
        Ok(())
    }
    pub fn task(&self, id: &str) -> Result<usize> {
        self.tasks
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| anyhow::anyhow!("unknown task {id}"))
    }
    pub fn validate_dependencies(&self) -> Result<()> {
        let mut finished = BTreeSet::new();
        while finished.len() < self.tasks.len() {
            let before = finished.len();
            for task in &self.tasks {
                if task.depends_on.iter().all(|id| finished.contains(id)) {
                    finished.insert(task.id.clone());
                }
            }
            ensure!(
                finished.len() > before,
                "task dependencies contain a cycle, duplicate task ID or unknown prerequisite"
            );
        }
        Ok(())
    }
    pub fn actionable(&self, t: &Task) -> bool {
        matches!(t.status, Phase::InProgress | Phase::Pending)
            && t.depends_on.iter().all(|id| {
                self.tasks
                    .iter()
                    .any(|dep| dep.id == *id && dep.status == Phase::Done)
            })
    }
    pub fn next(&self) -> Option<&Task> {
        self.tasks
            .iter()
            .find(|t| t.status == Phase::InProgress && self.actionable(t))
            .or_else(|| {
                self.tasks
                    .iter()
                    .find(|t| t.status == Phase::Pending && self.actionable(t))
            })
    }
    pub fn progress(&self) -> (usize, usize, usize) {
        let n = self
            .tasks
            .iter()
            .filter(|t| !matches!(t.status, Phase::Skipped | Phase::Cancelled))
            .count();
        let done = self
            .tasks
            .iter()
            .filter(|t| t.status == Phase::Done)
            .count();
        (done, n, (done * 100 + n / 2).checked_div(n).unwrap_or(0))
    }
}
