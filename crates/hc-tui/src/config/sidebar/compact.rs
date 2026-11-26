//! hc-tui's own `[ui.sidebar.compact]` tables: the row layouts that
//! replace the normal ones while the sidebar is in compact mode.

use serde::Deserialize;

use super::{
    AgentSidebarRows, AgentsSidebarConfig, SpaceSidebarRows, SpacesSidebarConfig,
    validate_sidebar_rows,
};

/// hc-tui's own table `[ui.sidebar.compact.spaces]`: the space rows
/// shown in compact mode. Absent: the normal rows stay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CompactSpacesConfig {
    #[serde(deserialize_with = "deserialize_optional_rows")]
    pub rows: Option<SpaceSidebarRows>,
}

/// hc-tui's own table `[ui.sidebar.compact.agents]`: the agent rows
/// shown in compact mode. Absent: the normal rows stay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CompactAgentsConfig {
    #[serde(deserialize_with = "deserialize_optional_rows")]
    pub rows: Option<AgentSidebarRows>,
}

fn deserialize_optional_rows<'de, D, T>(deserializer: D) -> Result<Option<Vec<Vec<T>>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    let rows = Option::<Vec<Vec<T>>>::deserialize(deserializer)?;
    if let Some(rows) = &rows {
        validate_sidebar_rows(rows).map_err(serde::de::Error::custom)?;
    }
    Ok(rows)
}

/// hc-tui's own `[ui.sidebar.compact]` tables.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CompactSidebarConfig {
    pub spaces: CompactSpacesConfig,
    pub agents: CompactAgentsConfig,
    /// `[ui.sidebar.compact] machine_gap`: blank lines before each machine
    /// header in compact mode. Absent: 0.
    pub machine_gap: Option<u16>,
}

impl CompactSidebarConfig {
    /// The space settings in compact mode: the normal ones with the
    /// compact rows, if any.
    pub fn spaces_over(&self, normal: &SpacesSidebarConfig) -> SpacesSidebarConfig {
        let mut spaces = normal.clone();
        if let Some(rows) = &self.spaces.rows {
            spaces.rows = rows.clone();
        }
        spaces
    }

    /// The agent settings in compact mode. Compact rows replace the
    /// per-agent layouts too, so one layout applies to every agent.
    pub fn agents_over(&self, normal: &AgentsSidebarConfig) -> AgentsSidebarConfig {
        let mut agents = normal.clone();
        if let Some(rows) = &self.agents.rows {
            agents.rows = rows.clone();
            agents.rows_by_agent.clear();
        }
        agents
    }
}
