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
