//! `[ui.sidebar] space_gap`, `start_compact`, `[ui.sidebar.compact.*]` and
//! `[keys] toggle_compact`.

use super::endpoint_nav::{pending_attach, spaced_agent, two_machine_app};
use super::*;
use crate::config::SpaceAgentsConfig;
use crate::input::KeybindAction as A;
use crate::test_support::TestDir;

const ROOMY: &str = "[ui.sidebar]\nspace_gap = 1\n";
const WITH_COMPACT: &str = "[ui.sidebar]\nspace_gap = 1\nstart_compact = true\n\
[ui.sidebar.spaces]
agents = 'all'
[ui.sidebar.compact.spaces]\nrows = [['workspace']]\n\
[ui.sidebar.compact.agents]\nrows = [['tab']]\n";

fn load(toml: &str) -> crate::config::Config {
    let dir = TestDir::new("hctui-compact-config");
    let path = dir.join("config.toml");
    std::fs::write(&path, toml).unwrap();
    let loaded = crate::config::load(&path);
    assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
    loaded.config
}

fn shell(toml: &str) -> ClientShellConfig {
    ClientShellConfig::from_config(&load(toml), None, None, std::path::PathBuf::new())
}

/// Lines with the running version shown as `v0.1.19`, so a release does not
/// change what the tests expect.
fn versionless(lines: Vec<String>) -> Vec<String> {
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    lines
        .into_iter()
        .map(|line| line.replace(&version, "v0.1.19"))
        .collect()
}

fn sidebar(app: &mut App, height: u16) -> Vec<String> {
    screen_lines(&draw_to(app, 100, height))
        .into_iter()
        .map(|line| {
            line.chars()
                .take(30)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn single(toml: &str) -> App {
    let mut app = app_with_terms(vec![spaced_agent("t1", "one"), spaced_agent("t2", "two")]);
    app.shell = shell(toml);
    app.shell.agent_panel = false;
    app.shell.spaces.agents = SpaceAgentsConfig::All;
    app.focused = Some("t1".into());
    app.refresh_projection();
    app
}

fn multi(toml: &str) -> App {
    let mut app = two_machine_app();
    pending_attach(&mut app);
    app.shell = shell(toml);
    app.shell.agent_panel = false;
    app.shell.spaces.agents = SpaceAgentsConfig::All;
    app.focused = Some("t1".into());
    app.refresh_projection();
    app
}

fn click(app: &mut App, col: u16, row: u16) {
    app.on_input(
        input::UiEvent::Mouse(input::MouseInput {
            kind: crate::app::input::MouseEventKind::Down(crate::app::input::MouseButton::Left),
            col,
            row,
            mods: hc_vt::Mods::NONE,
            sgr_position: None,
        }),
        100,
    );
}

#[test]
fn defaults_add_no_gap_no_compact_and_no_key() {
    let ui = crate::config::UiConfig::default();
    assert_eq!(ui.sidebar.space_gap, 0);
    assert!(!ui.sidebar.start_compact);
    assert!(ui.sidebar.compact.spaces.rows.is_none());
    assert!(ui.sidebar.compact.agents.rows.is_none());
    assert!(
        crate::config::Keybinds::default()
            .toggle_compact
            .labels()
            .is_empty()
    );
    let shell = shell("");
    assert!(!shell.compact);
    assert!(shell.compact_spaces.is_none() && shell.compact_agents.is_none());
}

#[tokio::test]
async fn defaults_render_the_same_with_no_new_setting() {
    let lines = versionless(sidebar(&mut single(""), 30));
    assert_eq!(
        lines[..6],
        [
            " spaces          v0.1.19 │  ta",
            "                         │",
            " ● one                   │",
            "   ● one · tab           │",
            " ● two                   │",
            "   ● two · tab           │",
        ]
    );
}

#[tokio::test]
async fn space_gap_separates_spaces_but_not_before_the_first() {
    let lines = sidebar(&mut single(ROOMY), 30);
    assert_eq!(lines[1], "                         │");
    assert!(lines[2].contains("● one"), "{lines:#?}");
    assert!(lines[3].contains("one · tab"), "{lines:#?}");
    assert_eq!(lines[4], "                         │", "{lines:#?}");
    assert!(lines[5].contains("● two"), "{lines:#?}");
}

#[tokio::test]
async fn space_gap_adds_to_row_gap() {
    let lines = sidebar(
        &mut single("[ui.sidebar]\nspace_gap = 1\n[ui.sidebar.spaces]\nrow_gap = 1\n"),
        30,
    );
    assert!(
        lines[4].trim_end_matches('│').trim().is_empty(),
        "{lines:#?}"
    );
    assert!(
        lines[5].trim_end_matches('│').trim().is_empty(),
        "{lines:#?}"
    );
    assert!(lines[6].contains("● two"), "{lines:#?}");
}

#[tokio::test]
async fn space_gap_also_separates_machines_in_the_multi_machine_list() {
    let lines = sidebar(&mut multi(ROOMY), 30);
    let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).unwrap();
    // No gap between a machine header and its first space.
    assert_eq!(at("● one"), at("▾ Local") + 1, "{lines:#?}");
    // A blank line between spaces and before the next machine.
    assert_eq!(at("● two"), at("one · tab") + 2, "{lines:#?}");
    assert_eq!(at("▾ host-a"), at("two · tab") + 2, "{lines:#?}");
}

#[tokio::test]
async fn machine_gap_separates_machines_but_not_before_the_first() {
    let lines = sidebar(&mut multi("[ui.sidebar]\nmachine_gap = 2\n"), 30);
    let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).unwrap();
    assert_eq!(at("▾ Local"), 2, "{lines:#?}");
    assert_eq!(at("● one"), at("▾ Local") + 1, "{lines:#?}");
    assert_eq!(at("● two"), at("one · tab") + 1, "{lines:#?}");
    assert_eq!(at("▾ host-a"), at("two · tab") + 3, "{lines:#?}");
}

#[tokio::test]
async fn machine_gap_replaces_space_gap_before_a_machine() {
    let lines = sidebar(
        &mut multi("[ui.sidebar]\nspace_gap = 2\nmachine_gap = 1\n"),
        30,
    );
    let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).unwrap();
    assert_eq!(at("● two"), at("one · tab") + 3, "{lines:#?}");
    assert_eq!(at("▾ host-a"), at("two · tab") + 2, "{lines:#?}");
}

#[tokio::test]
async fn machine_gap_zero_keeps_space_gap_before_a_machine() {
    let lines = sidebar(&mut multi(ROOMY), 30);
    let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).unwrap();
    assert_eq!(at("▾ host-a"), at("two · tab") + 2, "{lines:#?}");
}

#[tokio::test]
async fn compact_mode_ignores_the_roomy_machine_gap() {
    let lines = sidebar(
        &mut multi("[ui.sidebar]\nspace_gap = 1\nmachine_gap = 1\nstart_compact = true\n"),
        30,
    );
    let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).unwrap();
    // Compact: no space gap and no machine gap when none is set for it.
    assert_eq!(at("● two"), at("one · tab") + 1, "{lines:#?}");
    assert_eq!(at("▾ host-a"), at("two · tab") + 1, "{lines:#?}");
}

#[tokio::test]
async fn compact_machine_gap_applies_in_compact_mode_only() {
    let cfg = "[ui.sidebar]\nmachine_gap = 3\nstart_compact = true\n\
               [ui.sidebar.compact]\nmachine_gap = 1\n\
               [ui.sidebar.compact.spaces]\nrows = [[\"workspace\"]]\n";
    let lines = sidebar(&mut multi(cfg), 30);
    let at = |needle: &str| lines.iter().position(|l| l.contains(needle)).unwrap();
    assert_eq!(at("▾ host-a"), at("   two") + 2, "{lines:#?}");
    let roomy = sidebar(&mut multi(&cfg.replace("start_compact = true", "")), 30);
    let at = |needle: &str| roomy.iter().position(|l| l.contains(needle)).unwrap();
    assert_eq!(at("▾ host-a"), at("two · tab") + 4, "{roomy:#?}");
}

#[tokio::test]
async fn compact_mode_replaces_the_rows_and_drops_the_gap() {
    let roomy = sidebar(
        &mut single(&WITH_COMPACT.replace("start_compact = true", "")),
        30,
    );
    let compact = sidebar(&mut single(WITH_COMPACT), 30);
    assert!(roomy[2].contains("●"), "{roomy:#?}");
    assert!(roomy.iter().any(|l| l.contains("one · tab")), "{roomy:#?}");
    // Space rows are the bare name, agent rows the tab, no gap lines.
    assert_eq!(
        compact[2].trim_end_matches('│').trim(),
        "one",
        "{compact:#?}"
    );
    assert!(
        !compact.iter().any(|l| l.contains("one · tab")),
        "{compact:#?}"
    );
    assert!(compact[4].contains("two"), "{compact:#?}");
}

#[tokio::test]
async fn compact_without_its_own_rows_keeps_the_normal_rows() {
    let mut app = single("[ui.sidebar]\nspace_gap = 1\nstart_compact = true\n");
    let lines = sidebar(&mut app, 30);
    assert!(lines[2].contains("● one"), "{lines:#?}");
    assert!(lines[3].contains("one · tab"), "{lines:#?}");
    assert!(lines[4].contains("● two"), "no gap in compact: {lines:#?}");
}

#[tokio::test]
async fn gap_lines_are_not_click_targets() {
    let mut app = single("[ui.sidebar]\nspace_gap = 2\n");
    sidebar(&mut app, 30);
    let first = app.hit_map.workspaces[0].rect;
    let second = app.hit_map.workspaces[1].rect;
    let agent = app.hit_map.space_agents[0].0;
    assert_eq!(first.y + first.height, agent.y);
    assert_eq!(agent.y + agent.height + 2, second.y);
    let before = app.projection.snapshot.focused_workspace_id.clone();
    for row in agent.y + agent.height..second.y {
        assert!(
            !app.hit_map
                .workspaces
                .iter()
                .any(|h| h.rect.y <= row && row < h.rect.y + h.rect.height)
        );
        click(&mut app, 5, row);
        assert!(app.workspace_press.is_none(), "row {row} is a gap");
        assert_eq!(app.projection.snapshot.focused_workspace_id, before);
    }
    click(&mut app, 5, second.y);
    assert!(app.workspace_press.is_some());
}

#[tokio::test]
async fn the_navigate_cursor_reaches_the_last_space_through_gaps() {
    let names = ["one", "two", "three", "four", "five", "six"];
    let mut app = app_with_terms(
        names
            .iter()
            .map(|n| spaced_agent(&format!("t{n}"), n))
            .collect(),
    );
    app.shell = shell("[ui.sidebar]\nspace_gap = 2\n");
    app.shell.agent_panel = false;
    app.refresh_projection();
    app.live.keybinds.navigate.tree = true;
    app.enter_workspace_picker();
    app.sync_target();
    sidebar(&mut app, 10);
    for _ in 0..5 {
        app.on_input(
            input::UiEvent::Key(term_key(
                hc_vt::Key::Char('j'),
                hc_vt::Mods::NONE,
                hc_vt::Action::Press,
            )),
            100,
        );
    }
    let lines = sidebar(&mut app, 10);
    assert!(lines.iter().any(|l| l.contains("six")), "{lines:#?}");
    assert!(
        !lines.iter().any(|l| l.contains("● one")),
        "scrolled: {lines:#?}"
    );
}

#[tokio::test]
async fn toggle_switches_modes_and_shows_a_notice() {
    let mut app = single(WITH_COMPACT.replace("start_compact = true", "").as_str());
    assert!(!app.shell.compact);
    app.on_action(A::ToggleCompact, 100);
    assert!(app.shell.compact);
    assert_eq!(
        app.notice.as_ref().map(|n| n.body.as_str()),
        Some("Compact sidebar")
    );
    let lines = sidebar(&mut app, 30);
    assert_eq!(lines[2].trim_end_matches('│').trim(), "one", "{lines:#?}");
    app.on_action(A::ToggleCompact, 100);
    assert!(!app.shell.compact);
    assert_eq!(
        app.notice.as_ref().map(|n| n.body.as_str()),
        Some("Roomy sidebar")
    );
}

#[test]
fn the_key_is_configurable() {
    let config = load("[keys]\ntoggle_compact = 'ctrl+g'\n");
    assert!(
        !config
            .live_keybinds()
            .keybinds
            .toggle_compact
            .labels()
            .is_empty()
    );
}

fn app_with_prefs(path: &std::path::Path, toml: &str) -> App {
    let mut app = app();
    app.shell = shell(toml).with_preferences_path(path.to_path_buf());
    let live = load(toml).live_keybinds();
    let shell = app.shell.clone();
    let mut fresh = {
        let (accepted, _rx) = mpsc::channel(1);
        let (rpc, sub) = crate::testcore::openers(accepted);
        let watcher = Watcher::with_openers(rpc, sub, hc_proto::watch::WatchParams::default());
        let open: OpenAttach = Arc::new(|_| unreachable!("no attach in this test"));
        App::new(watcher, open, live, shell, Arc::new(Probe::default()))
    };
    fresh.sidebar_width = fresh.shell.sidebar_width;
    fresh
}

#[tokio::test]
async fn the_choice_persists_per_endpoint_and_wins_over_the_config() {
    let root = TestDir::new("hctui-compact-prefs");
    let path = root.join("prefs.json");
    let mut app = app_with_prefs(&path, "");
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap_or_default()
            .contains("sidebar_compact"),
        "nothing is written before a choice"
    );
    app.on_action(A::ToggleCompact, 100);
    assert_eq!(
        crate::preferences::load(&path).unwrap().sidebar_compact,
        Some(true)
    );

    // Config says roomy, the saved choice says compact.
    let restarted = app_with_prefs(&path, "[ui.sidebar]\nstart_compact = false\n");
    assert!(restarted.shell.compact);
    assert!(restarted.sidebar_compact_manual);
    // Another endpoint starts from the config.
    let other = app_with_prefs(
        &root.join("other.json"),
        "[ui.sidebar]\nstart_compact = true\n",
    );
    assert!(other.shell.compact);
    assert!(!other.sidebar_compact_manual);

    // Toggling back is saved too and wins over `start_compact = true`.
    let mut app = app_with_prefs(&path, "[ui.sidebar]\nstart_compact = true\n");
    app.on_action(A::ToggleCompact, 100);
    assert_eq!(
        crate::preferences::load(&path).unwrap().sidebar_compact,
        Some(false)
    );
    assert!(
        !app_with_prefs(&path, "[ui.sidebar]\nstart_compact = true\n")
            .shell
            .compact
    );
}

#[tokio::test]
async fn a_manual_choice_survives_a_config_reload() {
    let mut app = single("");
    app.on_action(A::ToggleCompact, 100);
    assert!(app.shell.compact);
    app.reload_config();
    assert!(app.shell.compact);
}

#[tokio::test]
async fn the_agents_panel_follows_the_compact_agent_rows() {
    let toml = "[ui.sidebar.compact.agents]\nrows = [['tab']]\n";
    let panel = |compact: bool| {
        let mut app = app_with_terms(vec![spaced_agent("t1", "one")]);
        app.shell = shell(toml);
        app.shell.compact = compact;
        app.refresh_projection();
        sidebar(&mut app, 30)
    };
    assert!(panel(false).iter().any(|l| l.contains("one · tab")));
    let compact = panel(true);
    assert!(
        !compact.iter().any(|l| l.contains("one · tab")),
        "{compact:#?}"
    );
    assert!(
        compact
            .iter()
            .any(|l| l.trim_end_matches('│').trim() == "tab"),
        "{compact:#?}"
    );
}
