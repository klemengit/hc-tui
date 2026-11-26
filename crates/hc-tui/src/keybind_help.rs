// Derived from herdr src/input/keybind_help.rs (Apache-2.0).
use std::borrow::Cow;

use crossterm::event::{KeyCode, KeyModifiers};

use crate::{
    app::input::TerminalKey,
    config::{ActionKeybinds, IndexedKeybind, Keybinds},
};

pub(crate) type KeybindHelpEntry = (String, Cow<'static, str>);
pub(crate) type KeybindHelpGroup = (Cow<'static, str>, Vec<KeybindHelpEntry>);

/// The character a key types, for overlay shortcuts and text fields.
pub(crate) fn keybind_help_text_char(key: &TerminalKey) -> Option<char> {
    let combo = crate::input::terminal_key_of(key);
    if !combo.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
        return None;
    }
    // Text the host says the key produced is authoritative: kitty hosts may
    // report Shift+/ as `/` with text `?` and no shifted alternate.
    if let Some(text) = key.text_commit.as_deref() {
        let mut chars = text.chars();
        if let (Some(character), None) = (chars.next(), chars.next())
            && !character.is_control()
        {
            return Some(character);
        }
    }
    if let Some(character) = key.shifted_codepoint {
        return Some(character);
    }
    let KeyCode::Char(character) = combo.code else {
        return None;
    };
    Some(character)
}

fn entry(key: impl Into<String>, label: &'static str) -> KeybindHelpEntry {
    (key.into(), Cow::Borrowed(label))
}

fn binding_label(bindings: &ActionKeybinds) -> String {
    bindings.label().unwrap_or_else(|| "unset".to_owned())
}

fn bindings_or_unbound(bindings: &ActionKeybinds) -> String {
    bindings.label().unwrap_or_else(|| "unbound".to_owned())
}

fn indexed_label(bindings: &[IndexedKeybind]) -> String {
    if bindings.is_empty() {
        return "unset".to_owned();
    }
    let mut parts = Vec::new();
    let mut index = 0;
    while index < bindings.len() {
        if let Some(prefix) = indexed_range_prefix(&bindings[index..]) {
            parts.push(format!("{prefix}1..9"));
            index += 9;
        } else {
            parts.push(bindings[index].label.clone());
            index += 1;
        }
    }
    parts.join(" / ")
}

fn indexed_range_prefix(bindings: &[IndexedKeybind]) -> Option<&str> {
    let run = bindings.get(..9)?;
    let prefix = run[0].label.strip_suffix('1')?;
    for (offset, binding) in run.iter().enumerate() {
        let digit = char::from(b'1' + offset as u8);
        if binding.label.strip_suffix(digit) != Some(prefix) {
            return None;
        }
    }
    Some(prefix)
}

pub(crate) fn keybind_help_groups(
    keybinds: &Keybinds,
    prefixes: &[crate::config::KeyCombo],
    mode_keys: bool,
) -> Vec<KeybindHelpGroup> {
    let mut groups: Vec<KeybindHelpGroup> = vec![
        (
            Cow::Borrowed("global"),
            vec![
                entry(crate::config::format_prefix_combos(prefixes), "prefix mode"),
                entry("ctrl+g", "lock / unlock keyboard shortcuts"),
                entry(binding_label(&keybinds.help), "keybinds"),
                entry(binding_label(&keybinds.settings), "settings"),
                entry(binding_label(&keybinds.detach), "detach"),
                entry(binding_label(&keybinds.reload_config), "reload config"),
                entry(
                    binding_label(&keybinds.open_notification_target),
                    "open notification target",
                ),
            ],
        ),
        (
            Cow::Borrowed("navigation"),
            vec![
                entry("esc", "back"),
                entry(
                    format!(
                        "{} / {}",
                        binding_label(&keybinds.navigate.workspace_up),
                        binding_label(&keybinds.navigate.workspace_down)
                    ),
                    "workspace list",
                ),
                entry(
                    format!(
                        "{} / {} / {} / {} / left / right",
                        binding_label(&keybinds.navigate.pane_left),
                        binding_label(&keybinds.navigate.pane_down),
                        binding_label(&keybinds.navigate.pane_up),
                        binding_label(&keybinds.navigate.pane_right)
                    ),
                    "move focus",
                ),
                entry("tab / shift+tab", "cycle pane"),
                entry("enter", "open workspace"),
                entry("1..9", "switch workspace"),
            ],
        ),
        (
            Cow::Borrowed("workspaces / tabs"),
            vec![
                entry(
                    binding_label(&keybinds.workspace_picker),
                    "workspace navigation",
                ),
                entry(binding_label(&keybinds.goto), "session navigator"),
                entry(binding_label(&keybinds.new_workspace), "new workspace"),
                entry(binding_label(&keybinds.new_worktree), "new worktree"),
                entry(binding_label(&keybinds.open_worktree), "open worktree"),
                entry(
                    binding_label(&keybinds.remove_worktree),
                    "delete worktree checkout",
                ),
                entry(
                    binding_label(&keybinds.rename_workspace),
                    "rename workspace",
                ),
                entry(binding_label(&keybinds.close_workspace), "close workspace"),
                entry(
                    binding_label(&keybinds.previous_workspace),
                    "previous workspace",
                ),
                entry(binding_label(&keybinds.next_workspace), "next workspace"),
                entry(
                    indexed_label(&keybinds.switch_workspace),
                    "switch workspace 1-9",
                ),
                entry(binding_label(&keybinds.previous_agent), "previous agent"),
                entry(binding_label(&keybinds.next_agent), "next agent"),
                entry(binding_label(&keybinds.recent_agent), "recent agent"),
                entry(binding_label(&keybinds.next_done_agent), "next done agent"),
                entry(binding_label(&keybinds.pin_agent), "pin agent"),
                entry(binding_label(&keybinds.next_pinned_agent), "next pinned agent"),
                entry(binding_label(&keybinds.toggle_compact), "compact sidebar"),
                entry(indexed_label(&keybinds.focus_agent), "focus agent 1-9"),
                entry(binding_label(&keybinds.new_tab), "new tab"),
                entry(binding_label(&keybinds.rename_tab), "rename tab"),
                entry(binding_label(&keybinds.previous_tab), "previous tab"),
                entry(binding_label(&keybinds.next_tab), "next tab"),
                entry(binding_label(&keybinds.move_tab_previous), "move tab left"),
                entry(binding_label(&keybinds.move_tab_next), "move tab right"),
                entry(indexed_label(&keybinds.switch_tab), "switch tab 1-9"),
                entry(binding_label(&keybinds.close_tab), "close tab"),
            ],
        ),
        (
            Cow::Borrowed("panes"),
            vec![
                entry(binding_label(&keybinds.split_vertical), "split vertical"),
                entry(
                    binding_label(&keybinds.split_horizontal),
                    "split horizontal",
                ),
                entry(binding_label(&keybinds.close_pane), "close pane"),
                entry(binding_label(&keybinds.rename_pane), "rename pane"),
                entry(binding_label(&keybinds.edit_scrollback), "edit scrollback"),
                entry(binding_label(&keybinds.clear_pane), "clear pane"),
                entry(binding_label(&keybinds.copy_mode), "copy mode"),
                entry(binding_label(&keybinds.zoom), "zoom pane"),
                entry(binding_label(&keybinds.resize_mode), "resize mode"),
                entry(
                    binding_label(&keybinds.resize_pane_left),
                    "resize pane left",
                ),
                entry(
                    binding_label(&keybinds.resize_pane_down),
                    "resize pane down",
                ),
                entry(binding_label(&keybinds.resize_pane_up), "resize pane up"),
                entry(
                    binding_label(&keybinds.resize_pane_right),
                    "resize pane right",
                ),
                entry(binding_label(&keybinds.toggle_sidebar), "toggle sidebar"),
                entry(binding_label(&keybinds.focus_pane_left), "focus pane left"),
                entry(binding_label(&keybinds.focus_pane_down), "focus pane down"),
                entry(binding_label(&keybinds.focus_pane_up), "focus pane up"),
                entry(
                    binding_label(&keybinds.focus_pane_right),
                    "focus pane right",
                ),
                entry(binding_label(&keybinds.cycle_pane_next), "cycle pane next"),
                entry(
                    binding_label(&keybinds.cycle_pane_previous),
                    "cycle pane previous",
                ),
                entry(binding_label(&keybinds.last_pane), "last pane"),
            ],
        ),
    ];

    if !keybinds.custom_commands.is_empty() {
        groups.push((
            Cow::Borrowed("custom"),
            keybinds
                .custom_commands
                .iter()
                .map(|binding| {
                    (
                        binding.label.clone(),
                        binding
                            .description
                            .clone()
                            .map(Cow::Owned)
                            .unwrap_or(Cow::Borrowed("custom command")),
                    )
                })
                .collect(),
        ));
    }
    if keybinds.navigate.tree
        && let Some((_, entries)) = groups.iter_mut().find(|(name, _)| name == "navigation")
    {
        entries.push(entry(
            format!(
                "{} / {}",
                binding_label(&keybinds.navigate.enter),
                binding_label(&keybinds.navigate.leave)
            ),
            "open / close space",
        ));
        entries.push(entry(
            format!(
                "{} / {}",
                binding_label(&keybinds.navigate.pane_down),
                binding_label(&keybinds.navigate.pane_up)
            ),
            "next / previous row",
        ));
        entries.push(entry(
            format!(
                "{} / {}",
                binding_label(&keybinds.navigate.next_machine),
                binding_label(&keybinds.navigate.prev_machine)
            ),
            "next / previous machine",
        ));
    }
    if mode_keys
        && let Some((name, _)) = groups.iter_mut().find(|(name, _)| name == "navigation")
    {
        // `workspace_picker` enters navigate mode.
        *name = Cow::Owned(format!(
            "navigation · {}",
            bindings_or_unbound(&keybinds.workspace_picker)
        ));
    }
    groups.push((
        Cow::Borrowed("hc-tui"),
        vec![entry(binding_label(&keybinds.update), "update")],
    ));
    groups
}

pub(crate) fn filter_keybind_help_groups(
    groups: Vec<KeybindHelpGroup>,
    query: &str,
) -> Vec<KeybindHelpGroup> {
    if query.is_empty() {
        return groups;
    }
    let query = query.to_lowercase();
    groups
        .into_iter()
        .filter_map(|(group, entries)| {
            let entries = entries
                .into_iter()
                .filter(|(key, label)| {
                    key.to_lowercase().contains(&query) || label.to_lowercase().contains(&query)
                })
                .collect::<Vec<_>>();
            (!entries.is_empty()).then_some((group, entries))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keybinds(text: &str) -> (Keybinds, Vec<crate::config::KeyCombo>) {
        let root = crate::test_support::TestDir::new("hctui-help-test");
        let path = root.join("config.toml");
        std::fs::write(&path, text).unwrap();
        let live = crate::config::load(&path).config.live_keybinds();
        (live.keybinds, live.prefix)
    }

    fn navigation_header(text: &str, mode_keys: bool) -> String {
        let (keybinds, prefix) = keybinds(text);
        keybind_help_groups(&keybinds, &prefix, mode_keys)
            .into_iter()
            .map(|(name, _)| name.into_owned())
            .find(|name| name.starts_with("navigation"))
            .unwrap()
    }

    #[test]
    fn mode_header_shows_the_entering_key_only_when_enabled() {
        let text = "[keys]\nworkspace_picker = 'alt+e'\n";
        assert_eq!(navigation_header(text, false), "navigation");
        assert_eq!(navigation_header(text, true), "navigation · alt+e");
    }

    #[test]
    fn mode_header_says_unbound_without_a_key() {
        let text = "[keys]\nworkspace_picker = []\n";
        assert_eq!(navigation_header(text, true), "navigation · unbound");
    }
}
