//! Back and Forward wiring: the topbar Forward button is enabled exactly when the navigation
//! history has a place to reach, and the button and `view.forward` both return to the place Back
//! just left (not a view recorded beside it).

use std::time::Duration;

use serde_json::{Value, json};

use crate::LightcraftApp;
use crate::headless::Headless;
use crate::state::ViewMode;

const T: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_secs(120);

fn demo() -> Headless {
    let services = crate::Services { png: None, ..Default::default() };
    let mut app = LightcraftApp::new(lightcraft_engine::Session::with_demo(), services);
    app.ui.view = ViewMode::PhotoGrid;
    Headless::new(app, [1300.0, 900.0], 1.0)
}

fn run(h: &mut Headless, command: &str) {
    let r = h.request("engine.execute", json!({"command": command, "params": {}}), T);
    assert_eq!(r["ok"], true, "{command}: {r}");
    h.settle(SETTLE);
}

fn click(h: &mut Headless, id: &str) -> Value {
    let r = h.request("ui.clickWidget", json!({"id": id}), T);
    h.settle(SETTLE);
    r
}

/// The topbar Forward button follows `view.forward`: disabled with nothing ahead, enabled after
/// Back, and clicking it lands on the place just left.
#[test]
fn the_forward_button_and_command_return_to_the_place_back_left() {
    let mut h = demo();
    h.settle(SETTLE);
    run(&mut h, "view.photoGrid");
    assert_eq!(h.app.ui.view, ViewMode::PhotoGrid);
    assert!(!h.app.ui.nav.can_forward(), "nothing to go forward to yet");
    assert!(h.app.widgets.iter().any(|(w, _)| w == "icon:forward"), "the topbar Forward button is on screen");

    // Disabled: the press reaches a button that does not act, so the view stays.
    click(&mut h, "icon:forward");
    assert_eq!(h.app.ui.view, ViewMode::PhotoGrid, "a disabled Forward changes nothing");

    run(&mut h, "view.detail");
    assert_eq!(h.app.ui.view, ViewMode::Detail);
    run(&mut h, "view.back");
    assert_eq!(h.app.ui.view, ViewMode::PhotoGrid, "Back leaves Detail for the grid it came from");
    assert!(h.app.ui.nav.can_forward(), "Back enables the Forward button");

    // Enabled: the button runs view.forward and reaches the Detail just left.
    click(&mut h, "icon:forward");
    assert_eq!(h.app.ui.view, ViewMode::Detail, "Forward returns to the place Back just left");
}

/// A launch can open straight into Detail with no navigation recorded yet: Back from there still
/// leaves the Detail reachable with Forward, on the same photo (#8).
#[test]
fn back_from_a_launch_in_detail_enables_forward() {
    let services = crate::Services { png: None, ..Default::default() };
    let mut app = LightcraftApp::new(lightcraft_engine::Session::with_demo(), services);
    app.ui.view = ViewMode::Detail;
    app.ui.nav = Default::default();
    let mut h = Headless::new(app, [1300.0, 900.0], 1.0);
    h.settle(SETTLE);
    let photo = h.app.session.active();
    assert!(!h.app.ui.nav.can_forward(), "nothing recorded yet");

    run(&mut h, "view.back");
    assert_eq!(h.app.ui.view, ViewMode::PhotoGrid, "Back leaves Detail for the grid");
    assert!(h.app.ui.nav.can_forward(), "Forward returns to the Detail Back left");
    assert!(h.app.widgets.iter().any(|(w, _)| w == "icon:forward"), "the topbar Forward button is on screen");

    click(&mut h, "icon:forward");
    assert_eq!(h.app.ui.view, ViewMode::Detail, "Forward returns to the Detail it left");
    assert_eq!(h.app.session.active(), photo, "on the photo it left");
}

/// Back from a view that steps its own cursor (Compare) applies the recorded place, so Forward
/// reaches that view again rather than a view hardcoded beside the cursor.
#[test]
fn back_from_compare_applies_the_recorded_place_for_forward() {
    let mut h = demo();
    h.settle(SETTLE);
    run(&mut h, "view.detail");
    run(&mut h, "view.compare");
    assert_eq!(h.app.ui.view, ViewMode::Compare);
    run(&mut h, "view.back");
    assert_eq!(h.app.ui.view, ViewMode::Detail, "Back from Compare is Detail");
    assert!(h.app.ui.nav.can_forward(), "the place just left is reachable forward");
    run(&mut h, "view.forward");
    assert_eq!(h.app.ui.view, ViewMode::Compare, "Forward returns to Compare");
}

/// Compare entered straight from the grid or Survey goes Back to that view, not a hardcoded
/// Detail, and Forward reaches Compare again. Entering from Detail (the test above) could pass
/// with a hardcoded Detail, so this covers the views that expose the difference.
#[test]
fn back_from_compare_returns_to_the_view_it_was_entered_from() {
    for (enter, original) in [("view.photoGrid", ViewMode::PhotoGrid), ("view.survey", ViewMode::Survey)] {
        let mut h = demo();
        h.settle(SETTLE);
        run(&mut h, enter);
        assert_eq!(h.app.ui.view, original, "{enter} is on show");

        run(&mut h, "view.compare");
        assert_eq!(h.app.ui.view, ViewMode::Compare);
        assert!(h.app.ui.nav.can_back(), "Compare can go back to {enter}");

        run(&mut h, "view.back");
        assert_eq!(h.app.ui.view, original, "Back from Compare returns to {enter}, not a hardcoded Detail");
        assert!(h.app.ui.nav.can_forward(), "the place just left is reachable forward");

        run(&mut h, "view.forward");
        assert_eq!(h.app.ui.view, ViewMode::Compare, "Forward returns to Compare after Back to {enter}");
    }
}

#[test]
fn forward_restores_the_last_photo_viewed_in_detail() {
    let mut h = demo();
    run(&mut h, "view.detail");
    let first = h.app.session.active();
    let next = h.app.session.visible().iter().copied().find(|&id| Some(id) != first).unwrap();
    h.app.run("library.select", json!({"ids": [next.0]})).unwrap();
    assert_eq!(h.app.session.active(), Some(next));
    run(&mut h, "view.back");
    assert_eq!(h.app.ui.view, ViewMode::PhotoGrid);
    run(&mut h, "view.forward");
    assert_eq!(h.app.ui.view, ViewMode::Detail);
    assert_eq!(h.app.session.active(), Some(next));
}
