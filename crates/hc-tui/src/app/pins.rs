//! `[keys] pin_agent` and `next_pinned_agent`: a hand-made working set of
//! agents with a fixed order. Pinning appends to the end, unpinning closes
//! the gap, and nothing else ever reorders the list. `[ui]
//! agent_panel_pins` shows the pinned agents first in the agents panel.
//! The pins are explicit user state, so they always persist, in a file
//! beside the chrome preferences (see `PinFile`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The state file: `<state>/hc-tui/client-shell/<endpoint>.pins.json`.
/// `pins` holds the machine-qualified terminal addresses (`t7`,
/// `host-b/t7`) in pin order.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub(super) struct PinFile {
    #[serde(default)]
    pub pins: Vec<String>,
}

/// The state file beside an endpoint's preferences file.
pub(super) fn state_path(preferences_path: &Path) -> PathBuf {
    preferences_path.with_extension("pins.json")
}

#[derive(Default)]
pub(super) struct Pins {
    ids: Vec<String>,
    /// Where the pins are kept; `None` without a preferences path.
    path: Option<PathBuf>,
    dirty: bool,
}

impl Pins {
    /// Reads the state file at `preferences_path`'s sibling and keeps
    /// writing there. A missing or corrupt file starts empty.
    pub(super) fn load(preferences_path: &Path) -> Self {
        let path = state_path(preferences_path);
        let mut ids: Vec<String> = Vec::new();
        for id in crate::preferences::load_json::<PinFile>(&path)
            .map(|file| file.pins)
            .unwrap_or_default()
        {
            if !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
        }
        Self {
            ids,
            path: Some(path),
            dirty: false,
        }
    }

    /// The pins, first pinned first.
    pub(super) fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Pins `id` at the end, or unpins it. Returns its 1-based number when
    /// it is now pinned.
    pub(super) fn toggle(&mut self, id: &str) -> Option<usize> {
        self.dirty = true;
        if let Some(at) = self.ids.iter().position(|known| known == id) {
            self.ids.remove(at);
            return None;
        }
        self.ids.push(id.to_owned());
        Some(self.ids.len())
    }

    /// The pin after `focused` among the `available` agents, wrapping; the
    /// first pin when `focused` is not pinned. `None` without pins.
    pub(super) fn next(&self, focused: Option<&str>, available: &[String]) -> Option<String> {
        let live: Vec<&String> = self
            .ids
            .iter()
            .filter(|id| available.contains(id))
            .collect();
        let at = focused.and_then(|f| live.iter().position(|id| id.as_str() == f));
        let next = at.map_or(0, |at| (at + 1) % live.len().max(1));
        live.get(next).map(|id| (*id).clone())
    }

    /// Drops the pins of `machine_name` that are not in `live`.
    pub(super) fn retain_live(&mut self, machine_name: &str, live: &[&str]) {
        let before = self.ids.len();
        self.ids.retain(|id| {
            crate::project::machine_of(id).unwrap_or("") != machine_name
                || live.contains(&id.as_str())
        });
        self.dirty |= self.ids.len() != before;
    }

    /// Writes the file when something changed. `Err` is the write failure.
    pub(super) fn flush(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        if !std::mem::take(&mut self.dirty) {
            return Ok(());
        }
        crate::preferences::store_json(
            &path,
            &PinFile {
                pins: self.ids.clone(),
            },
        )
    }
}

impl super::App {
    /// `[keys] pin_agent`: pin the focused agent at the end, or unpin it.
    pub(super) fn toggle_pin(&mut self) {
        let Some(focused) = self.focused.clone() else {
            return;
        };
        let is_agent = self.projection.endpoints.iter().any(|endpoint| {
            endpoint
                .snapshot
                .as_deref()
                .is_some_and(|s| s.agents.iter().any(|a| a.pane_id == focused))
        });
        if !is_agent {
            self.show_notice("Pin agent", "Not an agent");
            return;
        }
        let limit = self.shell.pin_limit;
        if limit > 0
            && self.pins.ids().len() >= limit
            && !self.pins.ids().contains(&focused)
        {
            self.show_notice("Pin agent", &format!("{limit} pins: unpin one first"));
            return;
        }
        let body = match self.pins.toggle(&focused) {
            Some(number) => format!("Pinned {number}"),
            None => "Unpinned".to_owned(),
        };
        self.persist_pins();
        self.show_notice("Pin agent", &body);
        self.apply_pin_rank();
    }

    /// `[keys] next_pinned_agent`: the index, in the agents panel order the
    /// focus keys count in, of the next pinned agent. `None` without pins.
    pub(super) fn next_pinned_agent_index(&mut self) -> Option<usize> {
        let sort = self.shell.agent_panel_sort;
        let listed: Vec<String> = if self.projection.endpoints.len() > 1 {
            crate::chrome::endpoints::online_agent_targets(
                &self.projection.endpoints,
                &self.projection.active_endpoint_id,
                sort,
            )
            .into_iter()
            .map(|t| t.pane_id)
            .collect()
        } else {
            crate::chrome::agents::ordered_agent_pane_ids(&self.projection.snapshot, sort)
        };
        let target = self.pins.next(self.focused.as_deref(), &listed)?;
        listed.iter().position(|id| id == &target)
    }

    /// Writes the pins when they changed. A failed write is a notice.
    pub(super) fn persist_pins(&mut self) {
        if let Err(error) = self.pins.flush() {
            self.show_notice("Pinned agents", &error);
        }
    }

    /// Under `[ui] agent_panel_pins`, writes each agent's place in the pin
    /// list into the projection for the agents panel.
    pub(super) fn apply_pin_rank(&mut self) {
        let on = self.shell.agent_panel_pins;
        let snapshots = std::iter::once(&mut self.projection.snapshot).chain(
            self.projection
                .endpoints
                .iter_mut()
                .filter_map(|endpoint| endpoint.snapshot.as_deref_mut()),
        );
        for snapshot in snapshots {
            for agent in &mut snapshot.agents {
                agent.pin_rank = on
                    .then(|| self.pins.ids().iter().position(|id| id == &agent.pane_id))
                    .flatten();
            }
        }
    }

    /// Drops the pins of agents that no longer exist, for each machine that
    /// is online and lists agents. An offline machine keeps its pins.
    pub(super) fn prune_pins(&mut self) {
        use crate::chrome::snapshot::{ClientEndpointId, ClientEndpointStatus};
        if self.pins.ids().is_empty() {
            return;
        }
        for endpoint in &self.projection.endpoints {
            let Some(snapshot) = endpoint.snapshot.as_deref() else {
                continue;
            };
            if endpoint.status != ClientEndpointStatus::Online || snapshot.agents.is_empty() {
                continue;
            }
            let name = match &endpoint.endpoint_id {
                ClientEndpointId::Local => "",
                ClientEndpointId::Remote(name) => name.as_str(),
            };
            let live: Vec<&str> = snapshot.agents.iter().map(|a| a.pane_id.as_str()).collect();
            self.pins.retain_live(name, &live);
        }
        self.persist_pins();
    }
}
