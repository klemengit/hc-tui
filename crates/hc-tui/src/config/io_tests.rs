use super::*;
use crate::test_support::TestDir;

fn load_text(text: &str) -> LoadedConfig {
    let root = TestDir::new("hctui-config-test");
    let path = root.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let loaded = load(&path);
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
    loaded
}

#[test]
fn known_deferred_sections_do_not_hide_unknown_root_keys() {
    let loaded = load_text(
        "bogus = true\nplugin = []\n[terminal]\ndefault_shell = 'sh'\n[ui]\nsidebar_width = 30\n",
    );
    assert_eq!(loaded.config.ui.sidebar_width, 30);
    assert_eq!(
        loaded.diagnostics,
        [
            "unknown config key bogus; ignoring key",
            "unknown config key plugin; ignoring key",
        ]
    );
}

#[test]
fn agent_panel_sort_defaults_to_priority_with_explicit_values_intact() {
    use crate::config::{AgentPanelSortConfig, UiConfig};
    assert_eq!(
        UiConfig::default().agent_panel_sort,
        AgentPanelSortConfig::Priority
    );
    // A config without the key gets the same new default.
    let loaded = load_text("[ui]\nsidebar_width = 30\n");
    assert_eq!(
        loaded.config.ui.agent_panel_sort,
        AgentPanelSortConfig::Priority
    );
    for (value, expected) in [
        ("spaces", AgentPanelSortConfig::Spaces),
        ("workspaces", AgentPanelSortConfig::Spaces),
        ("priority", AgentPanelSortConfig::Priority),
        ("recent", AgentPanelSortConfig::Recent),
    ] {
        let loaded = load_text(&format!("[ui]\nagent_panel_sort = '{value}'\n"));
        assert_eq!(loaded.config.ui.agent_panel_sort, expected, "{value}");
    }
}

#[test]
fn agent_panel_space_headers_loads_without_unknown_key_diagnostics() {
    assert!(!crate::config::UiConfig::default().agent_panel_space_headers);
    let loaded = load_text("[ui]\nagent_panel_space_headers = true\n");
    assert!(loaded.config.ui.agent_panel_space_headers);
    assert!(
        loaded.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        loaded.diagnostics
    );
}

#[test]
fn nest_worker_terminals_parses_true_false_and_absent() {
    assert!(crate::config::UiConfig::default().nest_worker_terminals);
    for (text, expected) in [
        ("[ui]\nnest_worker_terminals = true\n", true),
        ("[ui]\nnest_worker_terminals = false\n", false),
        ("[ui]\n", true),
    ] {
        let loaded = load_text(text);
        assert_eq!(loaded.config.ui.nest_worker_terminals, expected, "{text}");
        assert!(
            loaded.diagnostics.is_empty(),
            "unexpected diagnostics for {text}: {:?}",
            loaded.diagnostics
        );
    }
}

#[test]
fn goto_footer_rule_defaults_off_and_parses_a_bool() {
    assert!(!crate::config::UiConfig::default().goto_footer_rule);
    let loaded = load_text("[ui]\nsidebar_width = 30\n");
    assert!(!loaded.config.ui.goto_footer_rule);
    let loaded = load_text("[ui]\ngoto_footer_rule = true\n");
    assert!(loaded.config.ui.goto_footer_rule);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let loaded = load_text("[ui]\ngoto_footer_rule = 'yes'\n");
    assert!(!loaded.config.ui.goto_footer_rule);
    assert!(
        loaded
            .diagnostics
            .iter()
            .any(|d| d.starts_with("config parse error")),
        "{:?}",
        loaded.diagnostics
    );
}

#[test]
fn agent_panel_defaults_on_and_loads_without_unknown_key_diagnostics() {
    assert!(crate::config::UiConfig::default().agent_panel);
    let loaded = load_text("[ui]\nsidebar_width = 30\n");
    assert!(loaded.config.ui.agent_panel);
    let loaded = load_text("[ui]\nagent_panel = false\n");
    assert!(!loaded.config.ui.agent_panel);
    assert!(
        loaded.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        loaded.diagnostics
    );
}

#[test]
fn spaces_agents_defaults_to_none_and_parses_each_value() {
    use crate::config::{SpaceAgentsConfig, SpacesSidebarConfig};
    assert_eq!(
        SpacesSidebarConfig::default().agents,
        SpaceAgentsConfig::None
    );
    let loaded = load_text("[ui]\nsidebar_width = 30\n");
    assert_eq!(
        loaded.config.ui.sidebar.spaces.agents,
        SpaceAgentsConfig::None
    );
    for (value, expected) in [
        ("none", SpaceAgentsConfig::None),
        ("active", SpaceAgentsConfig::Active),
        ("all", SpaceAgentsConfig::All),
    ] {
        let loaded = load_text(&format!("[ui.sidebar.spaces]\nagents = '{value}'\n"));
        assert_eq!(loaded.config.ui.sidebar.spaces.agents, expected, "{value}");
        assert!(
            loaded.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            loaded.diagnostics
        );
    }
}

#[test]
fn spaces_agents_keeps_the_other_spaces_keys() {
    let loaded = load_text(
        "[ui.sidebar.spaces]\nagents = 'active'\nrow_gap = 1\nrows = [['state_icon', 'workspace']]\n",
    );
    let spaces = &loaded.config.ui.sidebar.spaces;
    assert_eq!(spaces.agents, crate::config::SpaceAgentsConfig::Active);
    assert_eq!(spaces.row_gap, 1);
    assert_eq!(spaces.rows.len(), 1);
    assert!(loaded.diagnostics.is_empty());
}

#[test]
fn an_unknown_spaces_agents_value_is_a_config_error() {
    let loaded = load_text("[ui.sidebar.spaces]\nagents = 'some'\n");
    assert_eq!(
        loaded.config.ui.sidebar.spaces.agents,
        crate::config::SpaceAgentsConfig::None
    );
    assert!(
        loaded
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.starts_with("config parse error")),
        "{:?}",
        loaded.diagnostics
    );
}

#[test]
fn agent_cycle_defaults_to_all_and_parses_each_value() {
    use crate::config::AgentCycleConfig;
    assert_eq!(
        crate::config::UiConfig::default().agent_cycle,
        AgentCycleConfig::All
    );
    assert_eq!(
        load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .agent_cycle,
        AgentCycleConfig::All
    );
    for (value, expected) in [
        ("all", AgentCycleConfig::All),
        ("active", AgentCycleConfig::Active),
    ] {
        let loaded = load_text(&format!("[ui]\nagent_cycle = '{value}'\n"));
        assert_eq!(loaded.config.ui.agent_cycle, expected, "{value}");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    }
    let loaded = load_text("[ui]\nagent_cycle = 'some'\n");
    assert_eq!(loaded.config.ui.agent_cycle, AgentCycleConfig::All);
    assert!(
        loaded
            .diagnostics
            .iter()
            .any(|d| d.starts_with("config parse error")),
        "{:?}",
        loaded.diagnostics
    );
}

#[test]
fn seen_after_ms_defaults_to_zero_and_parses() {
    assert_eq!(crate::config::UiConfig::default().seen_after_ms, 0);
    assert_eq!(
        load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .seen_after_ms,
        0
    );
    let loaded = load_text("[ui]\nseen_after_ms = 1500\n");
    assert_eq!(loaded.config.ui.seen_after_ms, 1500);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let loaded = load_text("[ui]\nseen_after_ms = -1\n");
    assert_eq!(loaded.config.ui.seen_after_ms, 0);
    assert!(!loaded.diagnostics.is_empty());
}

#[test]
fn the_agent_count_space_token_parses_plain_styled_and_with_rules() {
    use crate::config::SpaceSidebarToken as T;
    let loaded = load_text(
        "[ui.sidebar.spaces]\nrows = [['workspace', 'agent_count'], [{ token = 'agent_count', dim = true }], [{ token = 'agent_count', rules = [{ gt = 1, bold = true }] }]]\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let rows = &loaded.config.ui.sidebar.spaces.rows;
    assert_eq!(rows[0][1], T::AgentCount);
    assert!(matches!(&rows[1][0], T::Styled { token, .. } if **token == T::AgentCount));
    assert!(matches!(&rows[2][0], T::Styled { rules, .. } if rules.len() == 1));
    // The default rows do not use it.
    let defaults = crate::config::SpacesSidebarConfig::default();
    assert!(defaults.rows.iter().flatten().all(|t| *t != T::AgentCount));
}

#[test]
fn sidebar_offsets_default_to_the_herdr_layout_and_parse() {
    let defaults = load_text("[ui]\nsidebar_width = 30\n")
        .config
        .ui
        .sidebar
        .indents();
    assert_eq!(
        (
            defaults.machine_padding,
            defaults.machine_indent,
            defaults.space_padding,
            defaults.agent_indent,
            defaults.agent_panel_padding
        ),
        (1, 2, 1, 2, 1)
    );
    let loaded = load_text(
        "[ui.sidebar]\nmachine_padding = 0\nmachine_indent = 1\nspace_padding = 0\nagent_indent = 99\nagent_panel_padding = 99\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let indents = loaded.config.ui.sidebar.indents();
    assert_eq!(indents.machine_padding, 0);
    assert_eq!(indents.machine_indent, 1);
    assert_eq!(indents.agent_indent, 8, "capped");
    assert_eq!(indents.agent_panel_padding, 8, "capped");
}

#[test]
fn recent_agent_window_ms_defaults_to_1000_and_parses() {
    assert_eq!(
        load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .recent_agent_window_ms,
        1000
    );
    let loaded = load_text("[ui]\nrecent_agent_window_ms = 400\n");
    assert_eq!(loaded.config.ui.recent_agent_window_ms, 400);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
}

#[test]
fn recent_agent_is_unbound_by_default_and_ctrl_tab_is_distinct_from_tab() {
    use crate::input::{KeybindAction, KeybindMatch, resolve_direct_binding, terminal_key_of};
    let resolve = |keybinds: &crate::config::Keybinds, bytes: &str| {
        let key = crate::raw_events::parse_terminal_key_sequence(bytes).unwrap();
        match resolve_direct_binding(keybinds, &terminal_key_of(&key)) {
            Some(KeybindMatch::Action(action)) => Some(action),
            _ => None,
        }
    };
    let loaded = load_text("[ui]\nsidebar_width = 30\n");
    let keybinds = &loaded.config.live_keybinds().keybinds;
    assert!(keybinds.recent_agent.labels().is_empty());
    assert_eq!(resolve(keybinds, "\x1b[9;5u"), None);

    let loaded = load_text("[keys]\nrecent_agent = 'ctrl+tab'\n");
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let keybinds = &loaded.config.live_keybinds().keybinds;
    assert_eq!(keybinds.recent_agent.labels(), ["ctrl+tab"]);
    // Kitty keyboard protocol: Ctrl+Tab is CSI 9;5u, plain Tab stays a tab.
    assert_eq!(
        resolve(keybinds, "\x1b[9;5u"),
        Some(KeybindAction::RecentAgent)
    );
    assert_eq!(resolve(keybinds, "\t"), None);
}

#[test]
fn navigate_tree_defaults_off_with_h_and_l_for_leave_and_enter() {
    let loaded = load_text("[ui]\nsidebar_width = 30\n");
    let nav = &loaded.config.live_keybinds().keybinds.navigate;
    assert!(!nav.tree);
    assert_eq!(nav.enter.labels(), ["l"]);
    assert_eq!(nav.leave.labels(), ["h"]);
    assert_eq!(nav.next_machine.labels(), ["shift+j"]);
    assert_eq!(nav.prev_machine.labels(), ["shift+k"]);
    // The pane keys keep their own defaults and share h/l without a conflict.
    assert_eq!(nav.pane_left.labels(), ["h"]);
    assert_eq!(nav.pane_right.labels(), ["l"]);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
}

#[test]
fn navigate_tree_and_its_keys_parse_without_diagnostics() {
    let loaded = load_text(
        "[keys]\nnavigate_tree = true\nnavigate_enter = ['p', 'o']\nnavigate_leave = 'u'\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let nav = &loaded.config.live_keybinds().keybinds.navigate;
    assert!(nav.tree);
    assert_eq!(nav.enter.labels().len(), 2);
    assert_eq!(nav.leave.labels(), ["u"]);
}

#[test]
fn machine_jump_keys_are_bindable_and_conflict_checked() {
    let loaded = load_text(
        "[keys]\nnavigate_tree = true\nnavigate_next_machine = ['n', 'shift+n']\nnavigate_prev_machine = 'p'\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let nav = &loaded.config.live_keybinds().keybinds.navigate;
    assert_eq!(nav.next_machine.labels().len(), 2);
    assert_eq!(nav.prev_machine.labels(), ["p"]);
    // Same-key clash with navigate_enter: the first (enter) is kept.
    let loaded = load_text("[keys]\nnavigate_next_machine = 'l'\nnavigate_enter = 'l'\n");
    assert!(
        loaded.diagnostics.iter().any(|d| d.contains("navigate_")),
        "{:?}",
        loaded.diagnostics
    );
    // Reserved keys are refused.
    let loaded = load_text("[keys]\nnavigate_prev_machine = 'tab'\n");
    assert!(
        loaded
            .config
            .live_keybinds()
            .keybinds
            .navigate
            .prev_machine
            .labels()
            .is_empty()
    );
}

#[test]
fn navigate_enter_cannot_take_a_workspace_navigation_key() {
    let loaded = load_text("[keys]\nnavigate_enter = 'down'\n");
    assert!(
        loaded
            .diagnostics
            .iter()
            .any(|d| d.contains("navigate_enter")),
        "{:?}",
        loaded.diagnostics
    );
    let nav = &loaded.config.live_keybinds().keybinds.navigate;
    assert!(nav.enter.labels().is_empty());
}

#[test]
fn herdr_only_experimental_keys_are_accepted_and_ignored() {
    let loaded = load_text("[experimental]\npane_history = true\n");
    assert!(loaded.diagnostics.is_empty());
}

/// `[advanced]` carries Herdr's own scrollback key and hc-tui's attach
/// history. Both default without a config, parse with one, and the legacy
/// `scrollback_lines` alias keeps a Herdr-era file working.
#[test]
fn advanced_keys_default_parse_and_alias() {
    use crate::config::{
        DEFAULT_ATTACH_HISTORY_LINES, DEFAULT_SCROLLBACK_LIMIT_BYTES, MAX_ATTACH_HISTORY_LINES,
    };
    let loaded = load_text("[ui]\nsidebar_width = 30\n");
    assert_eq!(
        loaded.config.advanced.scrollback_limit_bytes,
        DEFAULT_SCROLLBACK_LIMIT_BYTES
    );
    assert_eq!(DEFAULT_SCROLLBACK_LIMIT_BYTES, 10_000_000);
    assert_eq!(
        loaded.config.advanced.attach_history_lines,
        DEFAULT_ATTACH_HISTORY_LINES
    );
    assert_eq!(DEFAULT_ATTACH_HISTORY_LINES, 5000);
    assert_eq!(loaded.config.advanced.attach_history(), 5000);
    assert!(loaded.diagnostics.is_empty());

    let loaded =
        load_text("[advanced]\nscrollback_limit_bytes = 2000000\nattach_history_lines = 1200\n");
    assert_eq!(loaded.config.advanced.scrollback_limit_bytes, 2_000_000);
    assert_eq!(loaded.config.advanced.attach_history(), 1200);
    assert!(loaded.diagnostics.is_empty());

    let loaded = load_text("[advanced]\nscrollback_lines = 42\n");
    assert_eq!(loaded.config.advanced.scrollback_limit_bytes, 42);

    // `0` is legal and means "no history"; anything past the ceiling is
    // clamped on use rather than rejected.
    let loaded = load_text("[advanced]\nattach_history_lines = 0\n");
    assert_eq!(loaded.config.advanced.attach_history(), 0);
    let loaded = load_text(&format!(
        "[advanced]\nattach_history_lines = {}\n",
        MAX_ATTACH_HISTORY_LINES * 4
    ));
    assert_eq!(
        loaded.config.advanced.attach_history(),
        MAX_ATTACH_HISTORY_LINES
    );
}

/// `[advanced]` is consumed now, so a misspelt key is diagnosed like any
/// other modelled section — Herdr's own section has no other keys to
/// tolerate.
#[test]
fn unknown_advanced_key_is_diagnosed() {
    let loaded = load_text("[advanced]\nscrollback_limit_byte = 1\n");
    assert_eq!(
        loaded.diagnostics,
        ["unknown config key advanced.scrollback_limit_byte; ignoring key"]
    );
}

#[test]
fn unknown_section_uses_the_reference_hint_once() {
    let loaded = load_text("[toast]\ndelivery = 'system'\n");
    assert_eq!(
        loaded.diagnostics,
        ["unknown config section [toast]; did you mean [ui.toast]? ignoring section"]
    );
}

#[test]
fn displaced_bom_is_recovered_and_string_bom_is_preserved() {
    let loaded = load_text("onboarding = false\n\u{feff}[ui]\nsidebar_width = 30\n");
    assert_eq!(loaded.config.ui.sidebar_width, 30);
    assert!(loaded.diagnostics.is_empty());
    let text = "[theme]\nname = '''tokyo-\u{feff}night'''\n";
    let loaded = load_text(text);
    assert_eq!(
        loaded.config.theme.name.as_deref(),
        Some("tokyo-\u{feff}night")
    );
}

#[test]
fn popup_placement_and_border_parse_with_defaults_unchanged() {
    use crate::popup_size::{PopupLayout, PopupPlacement};
    let layouts = |text: &str| {
        let loaded = load_text(text);
        let (live, mut diagnostics) = loaded.config.live_keybinds_with_diagnostics().unwrap();
        diagnostics.extend(loaded.diagnostics);
        let layouts: Vec<_> = live
            .keybinds
            .custom_commands
            .iter()
            .map(|command| (command.layout, command.width.is_some()))
            .collect();
        (layouts, diagnostics)
    };
    let entry = |extra: &str| {
        format!("[[keys.command]]\nkey = 'alt+h'\ntype = 'popup'\ncommand = 'htop'\n{extra}\n")
    };
    let (plain, diagnostics) = layouts(&entry(""));
    assert_eq!(plain, vec![(PopupLayout::default(), false)]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let (pane, diagnostics) = layouts(&entry("placement = 'pane'\nborder = false"));
    assert_eq!(
        pane,
        vec![(
            PopupLayout {
                placement: PopupPlacement::Pane,
                border: false
            },
            false
        )]
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    // width/height are ignored with a diagnostic under placement = "pane".
    let (sized, diagnostics) = layouts(&entry("placement = 'pane'\nwidth = '50%'"));
    assert_eq!(sized[0].0.placement, PopupPlacement::Pane);
    assert!(!sized[0].1);
    assert!(
        diagnostics.iter().any(|d| d.contains("placement")),
        "{diagnostics:?}"
    );

    // A bad value, a persistent float and a non-popup all keep the default.
    for extra in [
        "placement = 'left'",
        "persistent = true\nplacement = 'pane'",
    ] {
        let (kept, diagnostics) = layouts(&entry(extra));
        assert_eq!(kept[0].0, PopupLayout::default(), "{extra}");
        assert!(!diagnostics.is_empty(), "{extra}");
    }
}

#[test]
fn screen_defaults_off_and_parses() {
    let screens = |extra: &str| {
        let loaded = load_text(&format!(
            "[[keys.command]]\nkey = 'alt+h'\ntype = 'popup'\ncommand = 'htop'\n{extra}\n"
        ));
        let (live, diagnostics) = loaded.config.live_keybinds_with_diagnostics().unwrap();
        (live.keybinds.custom_commands[0].screen, diagnostics)
    };
    assert_eq!(screens(""), (false, vec![]));
    assert_eq!(screens("screen = true"), (true, vec![]));
    let (screen, diagnostics) = screens("persistent = true\nscreen = true");
    assert!(!screen);
    assert!(!diagnostics.is_empty());
}

#[test]
fn machine_defaults_to_focused_and_parses_local() {
    let machines_with_command = |action: &str, command_line: &str, extra: &str| {
        let loaded = load_text(&format!(
            "[[keys.command]]\nkey = 'alt+h'\ntype = '{action}'\ncommand = '{command_line}'\n{extra}\n"
        ));
        let (live, diagnostics) = loaded.config.live_keybinds_with_diagnostics().unwrap();
        (live.keybinds.custom_commands[0].local, diagnostics)
    };
    let machines = |action: &str, extra: &str| machines_with_command(action, "x", extra);
    assert_eq!(machines("shell", ""), (false, vec![]));
    assert_eq!(machines("shell", "machine = 'focused'"), (false, vec![]));
    assert_eq!(machines("shell", "machine = 'local'"), (true, vec![]));
    assert_eq!(machines("popup", "machine = 'local'"), (true, vec![]));
    assert_eq!(machines("popup", "machine = 'focused'"), (false, vec![]));
    // A bad value, a pane, a plugin action or a persistent float keep the
    // default, with a diagnostic. The second popup case infers persistence
    // from the interactive-shell command instead of setting it explicitly.
    for (action, command_line, extra) in [
        ("shell", "x", "machine = 'elsewhere'"),
        ("popup", "x", "machine = 'local'\npersistent = true"),
        ("popup", "bash", "machine = 'local'"),
        ("pane", "x", "machine = 'local'"),
        ("plugin_action", "x", "machine = 'local'"),
    ] {
        let (local, diagnostics) = machines_with_command(action, command_line, extra);
        assert!(!local, "{action} {command_line} {extra}");
        assert!(
            diagnostics.iter().any(|d| d.contains("machine")),
            "{action} {command_line} {extra}: {diagnostics:?}"
        );
    }
}

#[test]
fn token_format_and_separator_parse_and_reject_bad_use() {
    use crate::config::SpaceSidebarToken as T;
    let loaded = load_text(
        "[ui.sidebar.spaces]\nrows = [['workspace', { token = 'agent_count', format = '({})', separator = ' ' }]]\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let layout = loaded.config.ui.sidebar.spaces.rows[0][1].layout().unwrap();
    assert_eq!(layout.apply("2"), "(2)");
    assert_eq!(layout.separator.as_deref(), Some(" "));
    assert!(matches!(
        &loaded.config.ui.sidebar.spaces.rows[0][0],
        T::Workspace
    ));
    for bad in [
        "{ token = 'state_icon', format = '[{}]' }",
        "{ token = 'git_status', format = '[{}]' }",
        "{ token = 'workspace', format = 'no placeholder' }",
        "{ token = 'workspace', format = '{} {}' }",
    ] {
        let loaded = load_text(&format!("[ui.sidebar.spaces]\nrows = [[{bad}]]\n"));
        assert!(!loaded.diagnostics.is_empty(), "{bad}");
    }
}

#[test]
fn navigate_enter_single_defaults_to_enter_and_parses_jump() {
    use crate::config::NavigateEnterSingle as N;
    assert_eq!(
        load_text("[keys]\nnavigate_tree = true\n")
            .config
            .keys
            .navigate_enter_single,
        N::Enter
    );
    let loaded = load_text("[keys]\nnavigate_enter_single = 'jump'\n");
    assert_eq!(loaded.config.keys.navigate_enter_single, N::Jump);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let loaded = load_text("[keys]\nnavigate_enter_single = 'zap'\n");
    assert!(!loaded.diagnostics.is_empty());
}

#[test]
fn sidebar_row_styles_default_to_none_and_reject_bad_values() {
    let defaults = crate::config::SidebarConfig::default();
    assert_eq!(defaults.focused_style, Default::default());
    assert_eq!(defaults.cursor_style, Default::default());
    assert_eq!(defaults.open_style, Default::default());
    let loaded = load_text(
        "[ui.sidebar]\nfocused_style = { marker = '▌', marker_fg = 'accent', bold = true }\ncursor_style = { bg = '#336699', reverse = false }\nopen_style = { marker = '▾' }\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    assert_eq!(loaded.config.ui.sidebar.open_style.marker, Some('▾'));
    for bad in [
        "focused_style = { bg = 'nope' }",
        "focused_style = { marker = 'ab' }",
        "focused_style = { colour = 'accent' }",
    ] {
        let loaded = load_text(&format!("[ui.sidebar]\n{bad}\n"));
        assert!(!loaded.diagnostics.is_empty(), "{bad}");
    }
}

#[test]
fn show_last_agent_defaults_off_and_parses() {
    assert!(!crate::config::SpacesSidebarConfig::default().show_last_agent);
    let loaded = load_text("[ui.sidebar.spaces]\nshow_last_agent = true\n");
    assert!(loaded.config.ui.sidebar.spaces.show_last_agent);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
}

#[test]
fn the_label_token_parses_and_rejects_bad_use() {
    use crate::config::{AgentSidebarToken as A, SpaceSidebarToken as S};
    let loaded = load_text(
        "[ui.sidebar.agents]\nrows = [[{ token = 'label', name = 'just-doc', map = { live = '◇' }, map_only = true, dim = true, format = '[{}]', separator = ' ' }]]\n[ui.sidebar.spaces]\nrows = [[{ token = 'label', name = 'just-doc', priority = ['waiting', 'live'], rules = [{ equals = 'waiting', bold = true }] }]]\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let agent = &loaded.config.ui.sidebar.agents.rows[0][0];
    let A::Label(label) = agent.parts().0 else {
        panic!("{agent:?}");
    };
    assert_eq!(label.name, "just-doc");
    assert_eq!(label.display("live").as_deref(), Some("◇"));
    assert_eq!(label.display("other"), None);
    let space = &loaded.config.ui.sidebar.spaces.rows[0][0];
    let S::Label(label) = space.parts().0 else {
        panic!("{space:?}");
    };
    assert_eq!(label.pick(&["live", "waiting"]), Some("waiting"));
    assert_eq!(label.display("waiting").as_deref(), Some("waiting"));
    for bad in [
        "[ui.sidebar.spaces]\nrows = [['label']]\n",
        "[ui.sidebar.spaces]\nrows = [[{ token = 'label' }]]\n",
        "[ui.sidebar.spaces]\nrows = [[{ token = 'label', name = 'x', colour = 'red' }]]\n",
        "[ui.sidebar.spaces]\nrows = [[{ token = 'workspace', name = 'x' }]]\n",
        "[ui.sidebar.agents]\nrows = [[{ token = 'label', name = 'x', priority = ['a'] }]]\n",
    ] {
        assert!(!load_text(bad).diagnostics.is_empty(), "{bad}");
    }
}

#[test]
fn recent_agent_order_defaults_to_focus_and_parses() {
    use crate::config::RecentAgentOrderConfig;
    assert_eq!(
        load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .recent_agent_order,
        RecentAgentOrderConfig::Focus
    );
    for (value, expected) in [
        ("focus", RecentAgentOrderConfig::Focus),
        ("prompt", RecentAgentOrderConfig::Prompt),
    ] {
        let loaded = load_text(&format!("[ui]\nrecent_agent_order = '{value}'\n"));
        assert_eq!(loaded.config.ui.recent_agent_order, expected, "{value}");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    }
    let loaded = load_text("[ui]\nrecent_agent_order = 'last'\n");
    assert_eq!(
        loaded.config.ui.recent_agent_order,
        RecentAgentOrderConfig::Focus
    );
    assert!(!loaded.diagnostics.is_empty());
}

#[test]
fn goto_recent_defaults_to_off_and_parses() {
    assert_eq!(crate::config::UiConfig::default().goto_recent, 0);
    assert_eq!(
        load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .goto_recent,
        0
    );
    let loaded = load_text("[ui]\ngoto_recent = 4\n");
    assert_eq!(loaded.config.ui.goto_recent, 4);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
}

#[test]
fn recent_agent_persist_defaults_to_off_and_parses() {
    assert!(!crate::config::UiConfig::default().recent_agent_persist);
    assert!(
        !load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .recent_agent_persist
    );
    let loaded = load_text("[ui]\nrecent_agent_persist = true\n");
    assert!(loaded.config.ui.recent_agent_persist);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
}

#[test]
fn help_mode_keys_defaults_to_off_and_parses() {
    assert!(
        !load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .help_mode_keys
    );
    let loaded = load_text("[ui]\nhelp_mode_keys = true\n");
    assert!(loaded.config.ui.help_mode_keys);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
}

#[test]
fn sidebar_drag_border_defaults_to_off_and_parses() {
    assert!(
        !load_text("[ui]\nsidebar_width = 30\n")
            .config
            .ui
            .sidebar_drag_border
    );
    let loaded = load_text("[ui]\nsidebar_drag_border = true\n");
    assert!(loaded.config.ui.sidebar_drag_border);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
}

#[test]
fn compact_sidebar_tables_parse_and_default_to_nothing() {
    let loaded = load_text(
        "[ui.sidebar]\nspace_gap = 2\nstart_compact = true\n\
         [ui.sidebar.compact.spaces]\nrows = [['workspace']]\n\
         [ui.sidebar.compact.agents]\nrows = [[{ token = 'agent', bold = true }]]\n",
    );
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    let sidebar = loaded.config.ui.sidebar;
    assert_eq!(sidebar.space_gap, 2);
    assert!(sidebar.start_compact);
    assert_eq!(sidebar.compact.spaces.rows.as_ref().unwrap().len(), 1);
    assert_eq!(sidebar.compact.agents.rows.as_ref().unwrap().len(), 1);
    let defaults = crate::config::SidebarConfig::default();
    assert!(defaults.compact.spaces.rows.is_none() && defaults.compact.agents.rows.is_none());
    let loaded = load_text("[ui.sidebar.compact.spaces]\nrows = [['workspace', 'nope']]\n");
    assert!(!loaded.diagnostics.is_empty());
}

#[test]
fn ui_popup_backdrop_and_shadow_default_on_and_parse_values() {
    use crate::config::PopupBackdrop;
    let def = load_text("");
    assert_eq!(def.config.ui.popup_backdrop, PopupBackdrop::Dim);
    assert!(def.config.ui.popup_shadow);

    let off = load_text("[ui]\npopup_backdrop = 'none'\npopup_shadow = false\n");
    assert!(off.diagnostics.is_empty(), "{:?}", off.diagnostics);
    assert_eq!(off.config.ui.popup_backdrop, PopupBackdrop::None);
    assert!(!off.config.ui.popup_shadow);

    let on = load_text("[ui]\npopup_backdrop = 'dim'\npopup_shadow = true\n");
    assert!(on.diagnostics.is_empty(), "{:?}", on.diagnostics);
    assert_eq!(on.config.ui.popup_backdrop, PopupBackdrop::Dim);
    assert!(on.config.ui.popup_shadow);
}
