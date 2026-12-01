//! `[keys] recent_agent`: the most recently focused other agent, with quick
//! repeats stepping further back (`[ui] recent_agent_window_ms`).

use super::endpoint_nav::{app_multi, pending_attach};
use super::*;
use crate::input::KeybindAction as A;
use crate::sidebar::fixture::{agent, machine};
use std::sync::Mutex;
use std::time::Duration;

fn spaced(address: &str, word: &str, space: &str) -> hc_proto::terminal::Terminal {
    let mut term = agent(address, word);
    term.labels.insert("herdr.space".into(), space.into());
    term.labels.insert("herdr.tab".into(), "tab".into());
    term
}

/// Three agents on one machine and a clock the test moves by hand.
fn app_three() -> (App, Arc<Mutex<Instant>>) {
    let mut app = app_with_terms(vec![
        spaced("t1", "idle", "one"),
        spaced("t2", "working", "one"),
        spaced("t3", "blocked", "two"),
    ]);
    pending_attach(&mut app);
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    app.recent_agents.clock = Arc::new(move || *clock.lock().unwrap());
    (app, now)
}

fn visit(app: &mut App, id: &str) {
    app.focus_pane(id.into());
}

fn later(now: &Arc<Mutex<Instant>>, ms: u64) {
    *now.lock().unwrap() += Duration::from_millis(ms);
}

fn press(app: &mut App) -> Option<String> {
    app.on_action(A::RecentAgent, 100);
    app.focused.clone()
}

fn order(app: &App) -> Vec<&str> {
    app.recent_agents
        .order()
        .iter()
        .map(String::as_str)
        .collect()
}

#[test]
fn recent_agent_is_unbound_by_default() {
    let keybinds = crate::config::Keybinds::default();
    assert!(keybinds.recent_agent.labels().is_empty());
    assert_eq!(
        crate::config::UiConfig::default().recent_agent_window_ms,
        1000
    );
}

#[tokio::test]
async fn one_press_returns_to_the_previous_agent_and_the_next_toggles_back() {
    let (mut app, now) = app_three();
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    assert_eq!(order(&app), ["t3", "t2", "t1"]);
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
    later(&now, 1500);
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
    later(&now, 1500);
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
}

#[tokio::test]
async fn quick_presses_step_further_back_and_wrap() {
    let (mut app, now) = app_three();
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
    later(&now, 300);
    // A full lap returns to where the run started.
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
}

#[tokio::test]
async fn the_list_is_not_reordered_while_stepping_and_commits_after_the_window() {
    let (mut app, now) = app_three();
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    press(&mut app);
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
    assert_eq!(order(&app), ["t3", "t2", "t1"]);
    // The window passes: the next press first commits t1 as the newest.
    later(&now, 1001);
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
    assert_eq!(order(&app), ["t1", "t3", "t2"]);
}

#[tokio::test]
async fn focusing_another_agent_ends_the_run() {
    let (mut app, now) = app_three();
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    press(&mut app);
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
    visit(&mut app, "t2");
    assert_eq!(order(&app), ["t2", "t1", "t3"]);
    later(&now, 100);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn another_key_ends_the_run() {
    let (mut app, now) = app_three();
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    press(&mut app);
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
    app.on_key(
        term_key(
            hc_vt::Key::Char('x'),
            hc_vt::Mods::NONE,
            hc_vt::Action::Press,
        ),
        100,
    );
    assert_eq!(order(&app), ["t1", "t3", "t2"]);
    later(&now, 100);
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
}

#[tokio::test]
async fn a_vanished_agent_is_skipped() {
    let (mut app, now) = app_three();
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    let mut view = app.view.clone();
    view.inventory_mut().replace(
        2,
        vec![spaced("t1", "idle", "one"), spaced("t3", "blocked", "two")],
    );
    app.view = view;
    app.refresh_projection();
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
    later(&now, 1500);
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
    assert!(!order(&app).contains(&"t2"));
}

#[tokio::test]
async fn with_no_other_agent_a_press_does_nothing() {
    let mut app = app_with_terms(vec![spaced("t1", "working", "one")]);
    pending_attach(&mut app);
    visit(&mut app, "t1");
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn recent_agent_crosses_machines() {
    let mut app = app_multi(
        vec![
            spaced("t1", "working", "one"),
            spaced("host-a/t3", "working", "three"),
        ],
        vec![machine("host-a", "connected")],
    );
    pending_attach(&mut app);
    visit(&mut app, "host-a/t3");
    visit(&mut app, "t1");
    assert_eq!(press(&mut app).as_deref(), Some("host-a/t3"));
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
}

fn enter(app: &mut App, mods: hc_vt::Mods) {
    app.on_key(term_key(hc_vt::Key::Enter, mods, hc_vt::Action::Press), 100);
}

fn by_prompt() -> (App, Arc<Mutex<Instant>>) {
    let (mut app, now) = app_three();
    app.shell.recent_agent_order = crate::config::RecentAgentOrderConfig::Prompt;
    (app, now)
}

#[tokio::test]
async fn prompt_order_ignores_focus_and_follows_enter() {
    let (mut app, now) = by_prompt();
    visit(&mut app, "t1");
    enter(&mut app, hc_vt::Mods::NONE);
    visit(&mut app, "t2");
    enter(&mut app, hc_vt::Mods::NONE);
    // t3 is only visited, never prompted.
    visit(&mut app, "t3");
    later(&now, 2000);
    // Most recently prompted other agent: t2, not the visited t3's focus order.
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
    later(&now, 2000);
    // On t2 now; t3 was not prompted so t1 (prompted) comes first.
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn prompt_order_visiting_does_not_reorder() {
    let (mut app, now) = by_prompt();
    visit(&mut app, "t1");
    enter(&mut app, hc_vt::Mods::NONE);
    visit(&mut app, "t2");
    enter(&mut app, hc_vt::Mods::NONE);
    visit(&mut app, "t1");
    visit(&mut app, "t3");
    visit(&mut app, "t2");
    later(&now, 2000);
    // t1 was visited after t2's prompt, but t1 was prompted first.
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn prompt_order_steps_deeper_without_reordering() {
    let (mut app, now) = by_prompt();
    for id in ["t1", "t2", "t3"] {
        visit(&mut app, id);
        enter(&mut app, hc_vt::Mods::NONE);
    }
    later(&now, 2000);
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
}

#[tokio::test]
async fn prompt_order_only_plain_enter_counts() {
    let (mut app, now) = by_prompt();
    visit(&mut app, "t1");
    enter(&mut app, hc_vt::Mods::NONE);
    visit(&mut app, "t2");
    enter(&mut app, hc_vt::Mods::SHIFT);
    visit(&mut app, "t3");
    later(&now, 2000);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn focus_order_ignores_prompts() {
    let (mut app, now) = app_three();
    visit(&mut app, "t1");
    enter(&mut app, hc_vt::Mods::NONE);
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    later(&now, 2000);
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
}

// ---- `[ui] goto_recent`: the Recent block of the Go to list ----

fn goto_app(n: usize) -> (App, Arc<Mutex<Instant>>) {
    let (mut app, now) = app_three();
    app.shell.goto_recent = n;
    (app, now)
}

fn selected_pane(app: &App) -> Option<String> {
    use crate::chrome::navigator::NavigatorTarget as T;
    match app.navigator.as_ref()?.selected.as_ref()? {
        T::Pane { pane_id, .. } | T::Recent { pane_id, .. } => Some(pane_id.clone()),
        _ => None,
    }
}

fn goto_screen(app: &mut App) -> String {
    screen_lines(&draw_to(app, 120, 40)).join("\n")
}

#[tokio::test]
async fn goto_recent_off_shows_no_block() {
    let (mut app, _) = goto_app(0);
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    app.on_action(A::OpenNavigator, 100);
    let navigator = app.navigator.as_ref().unwrap();
    assert!(navigator.recent.is_empty());
    assert_eq!(selected_pane(&app).as_deref(), Some("t2"));
    assert!(!goto_screen(&mut app).contains("recent ·"));
}

#[tokio::test]
async fn goto_recent_lists_mru_without_the_focused_agent() {
    let (mut app, now) = goto_app(2);
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    later(&now, 5 * 60 * 1000);
    app.on_action(A::OpenNavigator, 100);
    // Newest first, t3 (focused) excluded, limited to 2: t2 then t1.
    let ids: Vec<_> = app
        .navigator
        .as_ref()
        .unwrap()
        .recent
        .iter()
        .map(|entry| entry.pane_id.as_str())
        .collect();
    assert_eq!(ids, ["t2", "t1"]);
    // The cursor starts on the first recent row, like one Ctrl+Tab.
    assert_eq!(selected_pane(&app).as_deref(), Some("t2"));
    let body = goto_screen(&mut app);
    assert!(body.contains("1-2 recent"), "{body}");
    assert!(body.contains("5 min"), "{body}");
    assert!(body.contains("─"), "{body}");
    app.on_key(
        term_key(hc_vt::Key::Enter, hc_vt::Mods::NONE, hc_vt::Action::Press),
        100,
    );
    assert_eq!(app.focused.as_deref(), Some("t2"));
    assert!(app.navigator.is_none());
}

#[tokio::test]
async fn goto_recent_digit_jumps_and_updates_the_list() {
    let (mut app, _) = goto_app(2);
    visit(&mut app, "t1");
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    app.on_action(A::OpenNavigator, 100);
    app.on_key(
        term_key(
            hc_vt::Key::Char('2'),
            hc_vt::Mods::NONE,
            hc_vt::Action::Press,
        ),
        100,
    );
    assert_eq!(app.focused.as_deref(), Some("t1"));
    assert!(app.navigator.is_none());
    assert_eq!(order(&app)[0], "t1");
}

#[tokio::test]
async fn goto_recent_follows_prompt_order() {
    let (mut app, _) = goto_app(1);
    app.shell.recent_agent_order = crate::config::RecentAgentOrderConfig::Prompt;
    visit(&mut app, "t1");
    enter(&mut app, hc_vt::Mods::NONE);
    visit(&mut app, "t2");
    visit(&mut app, "t3");
    app.on_action(A::OpenNavigator, 100);
    assert_eq!(selected_pane(&app).as_deref(), Some("t1"));
}

#[test]
fn age_text_units() {
    use crate::chrome::navigator::age_text;
    let secs = Duration::from_secs;
    assert_eq!(age_text(secs(5)), "now");
    assert_eq!(age_text(secs(120)), "2 min");
    assert_eq!(age_text(secs(3600)), "1 h");
    assert_eq!(age_text(secs(2 * 86400)), "2 d");
}

// ---- `[ui] recent_agent_persist`: the times survive a restart ----

use crate::app::recent_agents::{RecentAgents, RecentEntry, RecentFile, state_path};
use crate::test_support::TestDir;

/// A tracker with a fixed clock and wall time, writing beside `prefs`.
fn persisted(prefs: &std::path::Path) -> RecentAgents {
    let mut recent = RecentAgents::load(prefs);
    let base = Instant::now();
    recent.clock = Arc::new(move || base + Duration::from_secs(1000));
    recent.wall_ms = Arc::new(|| 5_000_000);
    recent
}

#[test]
fn persist_round_trips_order_and_times() {
    let dir = TestDir::new("recent-persist");
    let prefs = dir.path().join("local-1.json");
    let mut first = persisted(&prefs);
    first.focused("t1");
    first.focused("t2");
    first.prompted("t1");
    first.flush().unwrap();
    assert!(state_path(&prefs).exists());

    let second = persisted(&prefs);
    let by = crate::config::RecentAgentOrderConfig::Prompt;
    let spaces: Vec<String> = ["t1", "t2", "t3"].map(String::from).into();
    let ids = |r: &RecentAgents, by| {
        r.recent(by, &spaces)
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    // t1 was prompted; t2 and the never-prompted t3 follow in space order.
    assert_eq!(ids(&second, by), ["t1", "t2", "t3"]);
    assert_eq!(
        ids(&second, crate::config::RecentAgentOrderConfig::Focus),
        ["t2", "t1"]
    );
    assert!(second.recent(by, &[]).iter().all(|(_, age)| age.is_some()));
}

#[test]
fn persist_ignores_missing_and_corrupt_files() {
    let dir = TestDir::new("recent-corrupt");
    let prefs = dir.path().join("local-1.json");
    let by = crate::config::RecentAgentOrderConfig::Focus;
    assert!(persisted(&prefs).recent(by, &[]).is_empty());
    for bad in ["", "not json", "{\"entries\": 3}", "[1,2]"] {
        std::fs::write(state_path(&prefs), bad).unwrap();
        assert!(persisted(&prefs).recent(by, &[]).is_empty(), "{bad}");
    }
}

#[test]
fn persist_drops_agents_that_no_longer_exist() {
    let dir = TestDir::new("recent-stale");
    let prefs = dir.path().join("local-1.json");
    let mut recent = persisted(&prefs);
    for id in ["t1", "t2", "host-b/t9"] {
        recent.focused(id);
    }
    recent.prompted("t2");
    recent.retain_live("", &["t1"]);
    let by = crate::config::RecentAgentOrderConfig::Prompt;
    let spaces = ["t1".to_owned(), "host-b/t9".to_owned()];
    let ids: Vec<_> = recent
        .recent(by, &spaces)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    // t2 is gone; the other machine's agent is untouched.
    assert_eq!(ids, ["t1", "host-b/t9"]);
}

#[tokio::test]
async fn persist_stale_entries_are_pruned_once_agents_are_known() {
    let dir = TestDir::new("recent-app");
    let prefs = dir.path().join("local-1.json");
    let file = RecentFile {
        entries: ["t3", "t9"]
            .iter()
            .map(|id| RecentEntry {
                id: (*id).into(),
                focused_ms: Some(1),
                prompted_ms: None,
            })
            .collect(),
    };
    crate::preferences::store_json(&state_path(&prefs), &file).unwrap();
    let (mut app, _) = app_three();
    app.recent_agents = RecentAgents::load(&prefs);
    app.refresh_projection();
    app.focused = Some("t1".into());
    app.refresh_projection();
    let ids: Vec<_> = app.recent_agents.order().to_vec();
    assert!(ids.contains(&"t3".to_owned()) && !ids.contains(&"t9".to_owned()));
}

#[test]
fn persist_keeps_only_the_newest_hundred() {
    let dir = TestDir::new("recent-cap");
    let prefs = dir.path().join("local-1.json");
    let mut recent = persisted(&prefs);
    for n in 0..150 {
        recent.focused(&format!("t{n}"));
    }
    let file = recent.to_file();
    assert_eq!(file.entries.len(), 100);
    assert_eq!(file.entries[0].id, "t149");
}

#[tokio::test]
async fn persist_is_off_by_default_and_writes_nothing() {
    assert!(!crate::config::UiConfig::default().recent_agent_persist);
    let dir = TestDir::new("recent-off");
    let prefs = dir.path().join("local-1.json");
    let (mut app, _) = app_three();
    assert!(!app.shell.recent_agent_persist);
    // Even a tracker that has a path writes only via the opt-in gate.
    app.recent_agents = RecentAgents::load(&prefs);
    visit(&mut app, "t1");
    enter(&mut app, hc_vt::Mods::NONE);
    assert!(!state_path(&prefs).exists());
    // On: the same keystroke writes the file.
    app.shell.recent_agent_persist = true;
    enter(&mut app, hc_vt::Mods::NONE);
    assert!(state_path(&prefs).exists());
}

fn panel(app: &App) -> Vec<String> {
    crate::chrome::agents::ordered_agent_pane_ids(
        &app.projection.snapshot,
        app.shell.agent_panel_sort,
    )
}

fn sorted_by_recent(app: &mut App) {
    app.shell.agent_panel_sort = crate::config::AgentPanelSortConfig::Recent;
    app.refresh_projection();
}

#[tokio::test]
async fn recent_sort_lists_agents_in_the_recent_agent_order() {
    let (mut app, _now) = app_three();
    sorted_by_recent(&mut app);
    visit(&mut app, "t3");
    visit(&mut app, "t2");
    visit(&mut app, "t1");
    // Priority would put the blocked t3 first.
    assert_eq!(panel(&app), ["t1", "t2", "t3"]);
    visit(&mut app, "t3");
    assert_eq!(panel(&app), ["t3", "t1", "t2"]);
}

#[tokio::test]
async fn recent_sort_puts_never_focused_agents_last_in_priority_order() {
    let (mut app, _now) = app_three();
    sorted_by_recent(&mut app);
    visit(&mut app, "t1");
    // t3 is blocked and t2 working: the order of the default sort.
    assert_eq!(panel(&app), ["t1", "t3", "t2"]);
}

#[tokio::test]
async fn recent_sort_keeps_the_focused_agent_at_its_prompt_rank() {
    let (mut app, _now) = app_three();
    app.shell.recent_agent_order = crate::config::RecentAgentOrderConfig::Prompt;
    sorted_by_recent(&mut app);
    visit(&mut app, "t1");
    app.recent_agents.prompted("t2");
    app.recent_agents.prompted("t3");
    app.apply_recent_rank();
    visit(&mut app, "t2");
    // Prompted agents lead; the focused t2 stays at its rank, not first.
    assert_eq!(panel(&app), ["t3", "t2", "t1"]);
    assert_eq!(app.focused.as_deref(), Some("t2"));
}

#[tokio::test]
async fn recent_sort_holds_still_while_stepping_then_resorts() {
    let (mut app, now) = app_three();
    sorted_by_recent(&mut app);
    visit(&mut app, "t3");
    visit(&mut app, "t2");
    visit(&mut app, "t1");
    assert_eq!(panel(&app), ["t1", "t2", "t3"]);
    assert_eq!(press(&mut app).as_deref(), Some("t2"));
    assert_eq!(panel(&app), ["t1", "t2", "t3"]);
    later(&now, 300);
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
    // The highlight is on t3, the rows have not moved.
    assert_eq!(panel(&app), ["t1", "t2", "t3"]);
    let focused: Vec<_> = app
        .projection
        .snapshot
        .agents
        .iter()
        .filter(|a| a.focused)
        .map(|a| a.pane_id.as_str())
        .collect();
    assert_eq!(focused, ["t3"]);
    // The window passes: t3 becomes the newest.
    later(&now, 1001);
    app.refresh_projection();
    assert_eq!(panel(&app), ["t3", "t1", "t2"]);
}

#[tokio::test]
async fn the_sort_toggle_includes_recent_only_when_it_is_in_use() {
    use crate::config::AgentPanelSortConfig as S;
    let (mut app, _now) = app_three();
    app.flip_agent_sort();
    assert_eq!(app.shell.agent_panel_sort, S::Spaces);
    app.flip_agent_sort();
    assert_eq!(app.shell.agent_panel_sort, S::Priority);
    app.agent_panel_sort_recent = true;
    app.flip_agent_sort();
    assert_eq!(app.shell.agent_panel_sort, S::Spaces);
    app.flip_agent_sort();
    assert_eq!(app.shell.agent_panel_sort, S::Recent);
    app.flip_agent_sort();
    assert_eq!(app.shell.agent_panel_sort, S::Priority);
}

// `[keys] next_done_agent`: the next finished, unseen agent in recent order.

/// t1, t3, t4 are done (unseen), t2 working, t5 idle (seen).
fn app_done() -> App {
    let mut app = app_with_terms(vec![
        unseen(spaced("t1", "done", "one")),
        spaced("t2", "working", "one"),
        unseen(spaced("t3", "done", "one")),
        unseen(spaced("t4", "done", "two")),
        spaced("t5", "idle", "two"),
    ]);
    pending_attach(&mut app);
    app
}

fn unseen(mut term: hc_proto::terminal::Terminal) -> hc_proto::terminal::Terminal {
    term.turn = 5;
    term.labels.insert("herdr.seen".into(), "0".into());
    term
}

fn next_done(app: &mut App) -> Option<String> {
    app.on_action(A::NextDoneAgent, 100);
    app.focused.clone()
}

#[test]
fn next_done_agent_is_unbound_by_default() {
    assert!(
        crate::config::Keybinds::default()
            .next_done_agent
            .labels()
            .is_empty()
    );
}

#[tokio::test]
async fn next_done_agent_follows_recent_order_and_wraps_over_seen_and_working() {
    let mut app = app_done();
    for id in ["t4", "t1", "t3", "t5"] {
        visit(&mut app, id);
    }
    assert_eq!(order(&app), ["t5", "t3", "t1", "t4"]);
    // t5 is seen and t2 working: neither is a target.
    assert_eq!(next_done(&mut app).as_deref(), Some("t3"));
    assert_eq!(next_done(&mut app).as_deref(), Some("t1"));
    assert_eq!(next_done(&mut app).as_deref(), Some("t4"));
    assert_eq!(next_done(&mut app).as_deref(), Some("t3"));
    // Only what a normal focus does: the last agent is now the newest.
    assert_eq!(order(&app), ["t3", "t4", "t1", "t5"]);
}

#[tokio::test]
async fn next_done_agent_puts_agents_never_focused_after_in_priority_order() {
    let mut app = app_done();
    visit(&mut app, "t4");
    visit(&mut app, "t5");
    assert_eq!(next_done(&mut app).as_deref(), Some("t4"));
    // t1 and t3 were never focused; both follow in the panel's order.
    let panel = crate::chrome::agents::ordered_agent_pane_ids(
        &app.projection.snapshot,
        crate::config::AgentPanelSortConfig::Priority,
    );
    let first = panel.iter().find(|id| *id == "t1" || *id == "t3").unwrap();
    assert_eq!(next_done(&mut app).as_deref(), Some(first.as_str()));
}

#[tokio::test]
async fn next_done_agent_honours_the_prompt_order() {
    let mut app = app_done();
    app.shell.recent_agent_order = crate::config::RecentAgentOrderConfig::Prompt;
    visit(&mut app, "t5");
    app.recent_agents.prompted("t1");
    app.recent_agents.prompted("t4");
    app.recent_agents.prompted("t5");
    assert_eq!(next_done(&mut app).as_deref(), Some("t4"));
    assert_eq!(next_done(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn next_done_agent_with_none_done_only_shows_a_notice() {
    let mut app = app_with_terms(vec![
        spaced("t1", "idle", "one"),
        spaced("t2", "working", "one"),
    ]);
    pending_attach(&mut app);
    visit(&mut app, "t1");
    assert_eq!(next_done(&mut app).as_deref(), Some("t1"));
    assert_eq!(order(&app), ["t1"]);
    assert_eq!(
        app.notice.as_ref().map(|n| n.body.as_str()),
        Some("No finished agents")
    );
}

#[tokio::test]
async fn prompt_order_puts_unprompted_agents_in_space_order_whatever_is_focused() {
    let (mut app, now) = app_three();
    app.shell.recent_agent_order = crate::config::RecentAgentOrderConfig::Prompt;
    // Space order: t1, t2 (space one), t3 (space two).
    app.recent_agents.prompted("t3");
    let ranking = |app: &App| {
        app.recent_agents
            .recent(app.shell.recent_agent_order, &app.recent_spaces())
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ranking(&app), ["t3", "t1", "t2"]);
    for id in ["t2", "t1", "t2"] {
        visit(&mut app, id);
        assert_eq!(ranking(&app), ["t3", "t1", "t2"], "after focusing {id}");
    }
    // The first press goes to the top-ranked other agent; from there the
    // next press (after a pause) goes to the top again, not to the agent
    // visited last.
    assert_eq!(press(&mut app).as_deref(), Some("t3"));
    later(&now, 1500);
    assert_eq!(press(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn prompt_order_panel_does_not_move_when_focus_changes() {
    let (mut app, _now) = app_three();
    app.shell.recent_agent_order = crate::config::RecentAgentOrderConfig::Prompt;
    sorted_by_recent(&mut app);
    visit(&mut app, "t2");
    let before = panel(&app);
    visit(&mut app, "t3");
    visit(&mut app, "t1");
    assert_eq!(panel(&app), before);
    assert_eq!(before, ["t1", "t2", "t3"]);
}

// ---- `[keys] pin_agent` / `next_pinned_agent`: the hand-made working set ----

fn pin(app: &mut App, id: &str) -> Option<String> {
    visit(app, id);
    app.on_action(A::PinAgent, 100);
    app.notice.as_ref().map(|n| n.body.clone())
}

fn pins(app: &App) -> Vec<&str> {
    app.pins.ids().iter().map(String::as_str).collect()
}

fn next_pinned(app: &mut App) -> Option<String> {
    app.on_action(A::NextPinnedAgent, 100);
    app.focused.clone()
}

#[test]
fn pin_keys_are_unbound_by_default() {
    let keybinds = crate::config::Keybinds::default();
    assert!(keybinds.pin_agent.labels().is_empty());
    assert!(keybinds.next_pinned_agent.labels().is_empty());
    assert!(!crate::config::UiConfig::default().agent_panel_pins);
}

#[tokio::test]
async fn pin_agent_appends_and_unpinning_closes_the_gap() {
    let (mut app, _now) = app_three();
    assert_eq!(pin(&mut app, "t2").as_deref(), Some("Pinned 1"));
    app.notice = None;
    assert_eq!(pin(&mut app, "t3").as_deref(), Some("Pinned 2"));
    app.notice = None;
    assert_eq!(pin(&mut app, "t1").as_deref(), Some("Pinned 3"));
    assert_eq!(pins(&app), ["t2", "t3", "t1"]);
    app.notice = None;
    assert_eq!(pin(&mut app, "t3").as_deref(), Some("Unpinned"));
    assert_eq!(pins(&app), ["t2", "t1"]);
    // A new pin goes to the end, not into the gap.
    app.notice = None;
    assert_eq!(pin(&mut app, "t3").as_deref(), Some("Pinned 3"));
    assert_eq!(pins(&app), ["t2", "t1", "t3"]);
    // Focusing agents reorders nothing.
    visit(&mut app, "t2");
    assert_eq!(pins(&app), ["t2", "t1", "t3"]);
}

#[tokio::test]
async fn next_pinned_agent_cycles_in_pin_order_and_wraps() {
    let (mut app, _now) = app_three();
    visit(&mut app, "t1");
    assert_eq!(next_pinned(&mut app).as_deref(), Some("t1"));
    assert_eq!(
        app.notice.as_ref().map(|n| n.body.as_str()),
        Some("No pinned agents")
    );
    for id in ["t3", "t1"] {
        pin(&mut app, id);
    }
    assert_eq!(pins(&app), ["t3", "t1"]);
    // Not pinned: the first pin. Then the fixed order, wrapping.
    visit(&mut app, "t2");
    assert_eq!(next_pinned(&mut app).as_deref(), Some("t3"));
    assert_eq!(next_pinned(&mut app).as_deref(), Some("t1"));
    assert_eq!(next_pinned(&mut app).as_deref(), Some("t3"));
    // The recent order the visits made does not matter.
    assert_eq!(next_pinned(&mut app).as_deref(), Some("t1"));
}

#[tokio::test]
async fn pinned_agents_lead_the_panel_above_a_rule() {
    use crate::chrome::agents::{PanelRow, panel_rows};
    let (mut app, _now) = app_three();
    pin(&mut app, "t2");
    pin(&mut app, "t1");
    // Off by default: the panel ignores the pins.
    assert_eq!(panel(&app), ["t3", "t2", "t1"]);
    app.shell.agent_panel_pins = true;
    app.refresh_projection();
    app.apply_pin_rank();
    assert_eq!(panel(&app), ["t2", "t1", "t3"]);
    let rows = panel_rows(&app.projection.snapshot, &app.shell, &Default::default());
    let shape: Vec<String> = rows
        .iter()
        .map(|row| match row {
            PanelRow::Agent(a) => format!("{}:{:?}", a.pane_id, a.pin),
            PanelRow::Rule => "rule".into(),
            PanelRow::Space { .. } => "space".into(),
        })
        .collect();
    assert_eq!(shape, ["t2:Some(0)", "t1:Some(1)", "rule", "t3:None"]);
}

#[tokio::test]
async fn pins_persist_and_round_trip() {
    let dir = TestDir::new("pins-roundtrip");
    let prefs = dir.path().join("local-1.json");
    let (mut app, _now) = app_three();
    app.pins = crate::app::pins::Pins::load(&prefs);
    pin(&mut app, "t3");
    pin(&mut app, "t1");
    // Always written, whatever `recent_agent_persist` says.
    assert!(!app.shell.recent_agent_persist);
    assert!(crate::app::pins::state_path(&prefs).exists());
    let loaded = crate::app::pins::Pins::load(&prefs);
    assert_eq!(loaded.ids(), ["t3", "t1"]);
    // Unpinning is written too.
    pin(&mut app, "t3");
    assert_eq!(crate::app::pins::Pins::load(&prefs).ids(), ["t1"]);
}

#[tokio::test]
async fn pins_of_agents_that_no_longer_exist_are_dropped() {
    let dir = TestDir::new("pins-stale");
    let prefs = dir.path().join("local-1.json");
    std::fs::write(
        crate::app::pins::state_path(&prefs),
        r#"{"pins": ["t1", "t9", "t2"]}"#,
    )
    .unwrap();
    let (mut app, _now) = app_three();
    app.pins = crate::app::pins::Pins::load(&prefs);
    assert_eq!(pins(&app), ["t1", "t9", "t2"]);
    app.refresh_projection();
    assert_eq!(pins(&app), ["t1", "t2"]);
    assert_eq!(crate::app::pins::Pins::load(&prefs).ids(), ["t1", "t2"]);
}

#[tokio::test]
async fn pin_limit_refuses_a_new_pin_but_always_allows_unpinning() {
    assert_eq!(crate::config::UiConfig::default().pin_limit, 0);
    let (mut app, _now) = app_three();
    app.shell.pin_limit = 2;
    pin(&mut app, "t1");
    pin(&mut app, "t2");
    app.notice = None;
    assert_eq!(
        pin(&mut app, "t3").as_deref(),
        Some("2 pins: unpin one first")
    );
    assert_eq!(pins(&app), ["t1", "t2"]);
    app.notice = None;
    assert_eq!(pin(&mut app, "t1").as_deref(), Some("Unpinned"));
    app.notice = None;
    assert_eq!(pin(&mut app, "t3").as_deref(), Some("Pinned 2"));
}
