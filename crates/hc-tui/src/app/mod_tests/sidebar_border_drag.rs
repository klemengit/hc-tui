//! `[ui] sidebar_drag_border`: the pane border next to the sidebar drags
//! the sidebar width, on the single-machine and multi-machine sidebars.

use super::endpoint_nav::two_machine_app;
use super::*;
use crate::app::input::{MouseButton, MouseEventKind};
use crate::config::PaneBordersConfig;
use hc_vt::Mods;

fn down(col: u16, row: u16) -> input::MouseInput {
    input::MouseInput {
        kind: MouseEventKind::Down(MouseButton::Left),
        col,
        row,
        mods: Mods::NONE,
        sgr_position: None,
    }
}

fn drawn(mut app: App, option: bool, outer: bool) -> App {
    app.shell.pane_borders = PaneBordersConfig::Always;
    app.shell.pane_outer_borders = outer;
    app.shell.sidebar_drag_border = option;
    app.focused = Some("t1".into());
    app.refresh_projection();
    draw_to(&mut app, 100, 24);
    app
}

fn press(app: &mut App, col: u16, row: u16) {
    app.mouse_press(&down(col, row), None);
}

fn check(make: fn() -> App) {
    // Option off: the border column is not the divider.
    let mut app = drawn(make(), false, true);
    let div = app.hit_map.sidebar_divider;
    press(&mut app, div.right(), 5);
    assert!(app.chrome_drag.is_none());

    // Option on, outer border drawn: grabs the width.
    let mut app = drawn(make(), true, true);
    let div = app.hit_map.sidebar_divider;
    let width = app.sidebar_width;
    let focused = app.focused.clone();
    press(&mut app, div.right(), 5);
    assert!(matches!(
        app.chrome_drag,
        Some(mouse::ChromeDrag::SidebarWidthBorder)
    ));
    assert_eq!(app.sidebar_width, width.clamp(18, 36));
    assert_eq!(app.focused, focused);
    app.mouse_drag((div.right() + 4, 5));
    assert_eq!(app.sidebar_width, div.x + 4 + 1);
    app.mouse_release((div.right() + 4, 5));
    assert!(app.chrome_drag.is_none());
    // A second press inside the double-click window resets the width.
    draw_to(&mut app, 100, 24);
    let moved = app.hit_map.sidebar_divider;
    assert_eq!(moved.x, div.x + 4);
    press(&mut app, moved.right(), 5);
    press(&mut app, moved.right(), 5);
    assert!(!app.sidebar_width_manual);

    // Pane content (no outer border): unchanged.
    let mut app = drawn(make(), true, false);
    let div = app.hit_map.sidebar_divider;
    press(&mut app, div.right(), 5);
    assert!(app.chrome_drag.is_none());

    // The border column further right is not the divider.
    let mut app = drawn(make(), true, true);
    let div = app.hit_map.sidebar_divider;
    press(&mut app, div.right() + 1, 5);
    assert!(app.chrome_drag.is_none());
}

#[tokio::test]
async fn pane_border_next_to_the_sidebar_drags_its_width() {
    check(|| app_with(&["t1", "t2"]));
}

#[tokio::test]
async fn pane_border_next_to_the_endpoint_sidebar_drags_its_width() {
    check(two_machine_app);
}
