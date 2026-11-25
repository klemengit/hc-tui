//! `[keys] recent_agent`: the agents in the order they were last focused,
//! stepped through like a browser's recent-tab switch. One press focuses the
//! agent focused before this one; presses within `[ui]
//! recent_agent_window_ms` of each other step further back without
//! reordering the list, and the agent the run ends on becomes the newest.
//! With `[ui] recent_agent_order = "prompt"` the list is ordered by the last
//! Enter sent to each agent instead; focusing does not reorder it.
//! In memory, unless `[ui] recent_agent_persist = true` keeps the times in a
//! small file next to the chrome preferences (see `RecentFile`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::config::RecentAgentOrderConfig;

/// The most entries the state file keeps (the newest ones).
const MAX_SAVED: usize = 100;

/// One agent in the state file. `id` is the machine-qualified terminal
/// address (`t7`, `host-b/t7`): the core keeps an address for the terminal's
/// whole life, so it survives a restart of hc-tui. Times are ms since the
/// epoch.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub(super) struct RecentEntry {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focused_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompted_ms: Option<u64>,
}

/// The state file: `<state>/hc-tui/client-shell/<endpoint>.recent-agents.json`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub(super) struct RecentFile {
    #[serde(default)]
    pub entries: Vec<RecentEntry>,
}

/// The state file beside an endpoint's preferences file.
pub(super) fn state_path(preferences_path: &Path) -> PathBuf {
    preferences_path.with_extension("recent-agents.json")
}

fn wall_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Where `recent_agent` reads the time; tests inject their own.
pub(super) type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// One run of quick presses.
struct Step {
    /// The agents to step through, most recent first, the agent focused
    /// when the run started last (so a full lap returns to it).
    ring: Vec<String>,
    /// The ring entry focused by the last press.
    pos: usize,
    last_press: Instant,
}

pub(super) struct RecentAgents {
    /// Agent pane ids, most recently focused first.
    order: Vec<String>,
    /// Agent pane ids, most recently prompted (Enter sent) first.
    prompted: Vec<String>,
    /// When each agent was last focused / last prompted.
    focused_at: HashMap<String, Instant>,
    prompted_at: HashMap<String, Instant>,
    step: Option<Step>,
    /// The last `next_done_agent` jump: the agent it chose and the ring it
    /// walked, kept while that agent stays focused so repeats continue in
    /// the same order although focusing reorders the list.
    done_jump: Option<(String, Vec<String>)>,
    /// Counts presses, so a key handler can tell whether its key was one.
    pub(super) presses: u64,
    pub(super) clock: Clock,
    /// Where `[ui] recent_agent_persist` keeps the times; `None` when off.
    path: Option<PathBuf>,
    /// Something changed since the last write.
    dirty: bool,
    /// Machines (`""` = local) with restored entries not yet checked
    /// against that machine's live agents.
    unverified: HashSet<String>,
    /// Wall clock in ms since the epoch; tests inject their own.
    pub(super) wall_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl Default for RecentAgents {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            prompted: Vec::new(),
            focused_at: HashMap::new(),
            prompted_at: HashMap::new(),
            step: None,
            done_jump: None,
            presses: 0,
            clock: Arc::new(Instant::now),
            path: None,
            dirty: false,
            unverified: HashSet::new(),
            wall_ms: Arc::new(wall_now_ms),
        }
    }
}

fn machine(id: &str) -> &str {
    crate::project::machine_of(id).unwrap_or("")
}

impl RecentAgents {
    /// The list, most recent first.
    #[cfg(test)]
    pub(super) fn order(&self) -> &[String] {
        &self.order
    }

    fn touch(&mut self, id: &str) {
        self.dirty |= self.order.first().map(String::as_str) != Some(id);
        self.order.retain(|known| known != id);
        self.order.insert(0, id.to_owned());
        self.focused_at.insert(id.to_owned(), (self.clock)());
    }

    /// The user sent Enter to agent `id`: it becomes the newest prompted one.
    pub(super) fn prompted(&mut self, id: &str) {
        self.dirty = true;
        self.prompted.retain(|known| known != id);
        self.prompted.insert(0, id.to_owned());
        self.prompted_at.insert(id.to_owned(), (self.clock)());
    }

    /// The remembered agents under `by`, most recent first, each with the
    /// time since it was last prompted (`prompt`, when it was) or focused.
    pub(super) fn recent(
        &self,
        by: RecentAgentOrderConfig,
        spaces: &[String],
    ) -> Vec<(String, Option<Duration>)> {
        let now = (self.clock)();
        self.ranked(by, spaces)
            .into_iter()
            .map(|id| {
                let at = (by == RecentAgentOrderConfig::Prompt)
                    .then(|| self.prompted_at.get(&id))
                    .flatten()
                    .or_else(|| self.focused_at.get(&id));
                let age = at.map(|at| now.saturating_duration_since(*at));
                (id, age)
            })
            .collect()
    }

    /// Known agents, most recent first, under `by`. By focus: the focus
    /// order. By prompt: the prompted agents, then the rest of `spaces` (the
    /// agents in the sidebar's space order), so focusing never changes it.
    fn ranked(&self, by: RecentAgentOrderConfig, spaces: &[String]) -> Vec<String> {
        let mut ranked = Vec::new();
        if by == RecentAgentOrderConfig::Prompt {
            ranked.extend(self.prompted.iter().cloned());
            for id in spaces {
                if !ranked.contains(id) {
                    ranked.push(id.clone());
                }
            }
            return ranked;
        }
        for id in &self.order {
            if !ranked.contains(id) {
                ranked.push(id.clone());
            }
        }
        ranked
    }

    /// `[keys] next_done_agent`: the agent after `focused` that `is_done`,
    /// walking the `recent_agent` order (agents never in it follow, in
    /// `agents` order), wrapping. Changes no order. `None` when no other
    /// agent is done.
    pub(super) fn next_done(
        &mut self,
        agents: &[String],
        focused: Option<&str>,
        by: RecentAgentOrderConfig,
        spaces: &[String],
        is_done: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let kept = self
            .done_jump
            .take()
            .filter(|(target, _)| Some(target.as_str()) == focused)
            .map(|(_, ring)| ring);
        let mut ring = kept.unwrap_or_else(|| {
            let ranked = self.ranked(by, spaces);
            let mut ring: Vec<String> = ranked
                .iter()
                .filter(|id| agents.contains(id))
                .cloned()
                .collect();
            ring.extend(agents.iter().filter(|id| !ranked.contains(id)).cloned());
            ring
        });
        ring.retain(|id| agents.contains(id));
        let len = ring.len();
        let start = focused
            .and_then(|f| ring.iter().position(|id| id == f))
            .map_or(0, |at| at + 1);
        let target = (0..len)
            .map(|offset| &ring[(start + offset) % len])
            .find(|id| Some(id.as_str()) != focused && is_done(id))
            .cloned()?;
        self.done_jump = Some((target.clone(), ring));
        Some(target)
    }

    /// Reads the state file at `preferences_path`'s sibling and keeps
    /// writing there. A missing or corrupt file starts empty.
    pub(super) fn load(preferences_path: &Path) -> Self {
        let path = state_path(preferences_path);
        let mut recent = Self::default();
        if let Some(file) = crate::preferences::load_json::<RecentFile>(&path) {
            recent.restore(&file);
        }
        recent.path = Some(path);
        recent
    }

    /// The age of a saved time, as an `Instant` on this clock.
    fn instant_of(&self, ms: u64, now_ms: u64) -> Option<Instant> {
        (self.clock)().checked_sub(Duration::from_millis(now_ms.saturating_sub(ms)))
    }

    fn restore(&mut self, file: &RecentFile) {
        let now_ms = (self.wall_ms)();
        let mut seen = HashSet::new();
        let mut focused = Vec::new();
        let mut prompted = Vec::new();
        for entry in file.entries.iter().take(MAX_SAVED) {
            if entry.id.is_empty() || !seen.insert(entry.id.as_str()) {
                continue;
            }
            if let Some(at) = entry.focused_ms.and_then(|ms| self.instant_of(ms, now_ms)) {
                focused.push((entry.id.clone(), entry.focused_ms.unwrap_or(0), at));
            }
            if let Some(at) = entry.prompted_ms.and_then(|ms| self.instant_of(ms, now_ms)) {
                prompted.push((entry.id.clone(), entry.prompted_ms.unwrap_or(0), at));
            }
        }
        focused.sort_by_key(|e| std::cmp::Reverse(e.1));
        prompted.sort_by_key(|e| std::cmp::Reverse(e.1));
        for (id, _, at) in focused {
            self.unverified.insert(machine(&id).to_owned());
            self.order.push(id.clone());
            self.focused_at.insert(id, at);
        }
        for (id, _, at) in prompted {
            self.unverified.insert(machine(&id).to_owned());
            self.prompted.push(id.clone());
            self.prompted_at.insert(id, at);
        }
    }

    /// The state file's contents: the newest `MAX_SAVED` agents.
    pub(super) fn to_file(&self) -> RecentFile {
        let now_ms = (self.wall_ms)();
        let now = (self.clock)();
        let ms = |at: Option<&Instant>| {
            at.map(|at| {
                now_ms.saturating_sub(now.saturating_duration_since(*at).as_millis() as u64)
            })
        };
        let mut ids: Vec<&String> = self.order.iter().collect();
        ids.extend(self.prompted.iter().filter(|id| !self.order.contains(id)));
        let mut entries: Vec<RecentEntry> = ids
            .into_iter()
            .map(|id| RecentEntry {
                id: id.clone(),
                focused_ms: ms(self.focused_at.get(id)),
                prompted_ms: ms(self.prompted_at.get(id)),
            })
            .collect();
        let newest = |e: &RecentEntry| e.focused_ms.max(e.prompted_ms);
        entries.sort_by_key(|e| std::cmp::Reverse(newest(e)));
        entries.truncate(MAX_SAVED);
        RecentFile { entries }
    }

    /// Forget the agents of `machine` that are not in `live`.
    pub(super) fn retain_live(&mut self, machine_name: &str, live: &[&str]) {
        let keep = |id: &String| machine(id) != machine_name || live.contains(&id.as_str());
        let before = self.order.len() + self.prompted.len();
        self.order.retain(keep);
        self.prompted.retain(keep);
        self.focused_at.retain(|id, _| keep(id));
        self.prompted_at.retain(|id, _| keep(id));
        self.dirty |= self.order.len() + self.prompted.len() != before;
    }

    /// Writes the file when something changed. `Err` is the write failure.
    pub(super) fn flush(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        if !std::mem::take(&mut self.dirty) {
            return Ok(());
        }
        crate::preferences::store_json(&path, &self.to_file())
    }

    /// The order the agents panel shows under `agent_panel_sort =
    /// "recent"`. A run of presses does not reorder the list (the agent it
    /// landed on is committed only when it ends), so the panel holds still
    /// while the highlight steps. A run whose window has passed ends here.
    pub(super) fn display_order(
        &mut self,
        by: RecentAgentOrderConfig,
        window: Duration,
        spaces: &[String],
    ) -> Vec<String> {
        let now = (self.clock)();
        if self
            .step
            .as_ref()
            .is_some_and(|step| now.saturating_duration_since(step.last_press) >= window)
        {
            self.end_step();
        }
        self.ranked(by, spaces)
    }

    fn landed(&self) -> Option<&str> {
        self.step.as_ref().map(|step| step.ring[step.pos].as_str())
    }

    /// Focus is on agent `id`. The agent a run of presses landed on keeps
    /// the run going; any other agent ends it first.
    pub(super) fn focused(&mut self, id: &str) {
        if self.landed() == Some(id) {
            return;
        }
        self.end_step();
        self.touch(id);
    }

    /// End a run of presses: the agent it landed on becomes the newest.
    pub(super) fn end_step(&mut self) {
        if let Some(id) = self.landed().map(str::to_owned) {
            self.touch(&id);
        }
        self.step = None;
    }

    /// One press at `now`. `agents` is the current agent list (the set
    /// next/previous agent use) and `focused` the focused pane. Returns the
    /// agent to focus, or `None` when there is no other agent.
    pub(super) fn press(
        &mut self,
        agents: &[String],
        focused: Option<&str>,
        now: Instant,
        window: Duration,
        by: RecentAgentOrderConfig,
        spaces: &[String],
    ) -> Option<String> {
        self.presses += 1;
        let chained = self.step.as_ref().is_some_and(|step| {
            now.saturating_duration_since(step.last_press) < window
                && Some(step.ring[step.pos].as_str()) == focused
        });
        if !chained {
            self.end_step();
            self.order.retain(|id| agents.contains(id));
            self.prompted.retain(|id| agents.contains(id));
            let others = |id: &&String| Some(id.as_str()) != focused;
            let ranked = self.ranked(by, spaces);
            let mut ring: Vec<String> = ranked.iter().filter(others).cloned().collect();
            // Agents never focused follow, in list order.
            ring.extend(
                agents
                    .iter()
                    .filter(others)
                    .filter(|id| !ranked.contains(id))
                    .cloned(),
            );
            if ring.is_empty() {
                return None;
            }
            if let Some(current) = focused.filter(|id| agents.iter().any(|a| a == id)) {
                ring.push(current.to_owned());
            }
            self.step = Some(Step {
                pos: ring.len() - 1,
                ring,
                last_press: now,
            });
        }
        let step = self.step.as_mut()?;
        step.last_press = now;
        // The next ring entry that still exists; vanished agents are skipped.
        let len = step.ring.len();
        let next = (1..=len)
            .map(|offset| (step.pos + offset) % len)
            .find(|&i| agents.contains(&step.ring[i]))?;
        if Some(step.ring[next].as_str()) == focused {
            return None;
        }
        step.pos = next;
        Some(step.ring[next].clone())
    }
}

impl super::App {
    /// Under `agent_panel_sort = "recent"`, writes each agent's place in the
    /// `recent_agent` list into the projection for the agents panel.
    pub(super) fn apply_recent_rank(&mut self) {
        if self.shell.agent_panel_sort != crate::config::AgentPanelSortConfig::Recent {
            return;
        }
        let window = Duration::from_millis(self.shell.recent_agent_window_ms);
        let spaces = self.recent_spaces();
        let order = self
            .recent_agents
            .display_order(self.shell.recent_agent_order, window, &spaces);
        let rank: HashMap<&str, usize> = order
            .iter()
            .enumerate()
            .map(|(rank, id)| (id.as_str(), rank))
            .collect();
        let snapshots = std::iter::once(&mut self.projection.snapshot).chain(
            self.projection
                .endpoints
                .iter_mut()
                .filter_map(|endpoint| endpoint.snapshot.as_deref_mut()),
        );
        for snapshot in snapshots {
            for agent in &mut snapshot.agents {
                agent.recent_rank = rank.get(agent.pane_id.as_str()).copied();
            }
        }
    }

    /// The agents in the sidebar's space order, for the agents `[ui]
    /// recent_agent_order = "prompt"` has no prompt time for; empty under
    /// "focus", which does not use it.
    pub(super) fn recent_spaces(&self) -> Vec<String> {
        use crate::config::AgentPanelSortConfig::Spaces;
        if self.shell.recent_agent_order != RecentAgentOrderConfig::Prompt {
            return Vec::new();
        }
        if self.projection.endpoints.len() > 1 {
            crate::chrome::endpoints::online_agent_targets(
                &self.projection.endpoints,
                &self.projection.active_endpoint_id,
                Spaces,
            )
            .into_iter()
            .map(|t| t.pane_id)
            .collect()
        } else {
            crate::chrome::agents::ordered_agent_pane_ids(&self.projection.snapshot, Spaces)
        }
    }

    /// `[keys] next_done_agent`: the index, in the agents panel order the
    /// focus keys count in, of the next agent whose status is `Done`.
    pub(super) fn next_done_agent_index(&mut self) -> Option<usize> {
        use crate::chrome::status::AgentStatus;
        use crate::config::AgentPanelSortConfig as Sort;
        let sort = self.shell.agent_panel_sort;
        // (pane id, done) in the order `focus_agent` numbers them, and the
        // same agents in priority order for the tail of the ring.
        let (listed, priority): (Vec<String>, Vec<(String, bool)>) =
            if self.projection.endpoints.len() > 1 {
                let targets = |sort| {
                    crate::chrome::endpoints::online_agent_targets(
                        &self.projection.endpoints,
                        &self.projection.active_endpoint_id,
                        sort,
                    )
                };
                (
                    targets(sort).into_iter().map(|t| t.pane_id).collect(),
                    targets(Sort::Priority)
                        .into_iter()
                        .map(|t| (t.pane_id, t.status == AgentStatus::Done))
                        .collect(),
                )
            } else {
                let snapshot = &self.projection.snapshot;
                let done = |id: &str| {
                    snapshot
                        .agents
                        .iter()
                        .any(|a| a.pane_id == id && a.agent_status == AgentStatus::Done)
                };
                (
                    crate::chrome::agents::ordered_agent_pane_ids(snapshot, sort),
                    crate::chrome::agents::ordered_agent_pane_ids(snapshot, Sort::Priority)
                        .into_iter()
                        .map(|id| {
                            let d = done(&id);
                            (id, d)
                        })
                        .collect(),
                )
            };
        let ids: Vec<String> = priority.iter().map(|(id, _)| id.clone()).collect();
        let focused = self.focused.clone();
        let spaces = self.recent_spaces();
        let target = self.recent_agents.next_done(
            &ids,
            focused.as_deref(),
            self.shell.recent_agent_order,
            &spaces,
            |id| priority.iter().any(|(p, done)| p == id && *done),
        )?;
        listed.iter().position(|id| id == &target)
    }

    /// Writes the recent-agent times when `[ui] recent_agent_persist` is on
    /// and they changed. A failed write is a notice, once per change.
    pub(super) fn persist_recent_agents(&mut self) {
        if !self.shell.recent_agent_persist {
            return;
        }
        if let Err(error) = self.recent_agents.flush() {
            self.show_notice("Recent agents", &error);
        }
    }

    /// Drops restored entries for agents that no longer exist, once each
    /// machine's agent list is known.
    pub(super) fn verify_restored_recent_agents(&mut self) {
        if self.recent_agents.unverified.is_empty() {
            return;
        }
        for endpoint in &self.projection.endpoints {
            let Some(snapshot) = endpoint.snapshot.as_deref() else {
                continue;
            };
            let name = match &endpoint.endpoint_id {
                crate::chrome::snapshot::ClientEndpointId::Local => "",
                crate::chrome::snapshot::ClientEndpointId::Remote(name) => name.as_str(),
            };
            if self.recent_agents.unverified.remove(name) {
                let live: Vec<&str> = snapshot.agents.iter().map(|a| a.pane_id.as_str()).collect();
                self.recent_agents.retain_live(name, &live);
            }
        }
    }
}
