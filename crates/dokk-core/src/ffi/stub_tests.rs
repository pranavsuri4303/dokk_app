//! Every R6 stub must return `DokkError::Unimplemented` naming its owning
//! lane/wave — the contract ~40 lanes rely on to find their seam. Stubs read
//! no state: an unconfigured controller still reports `Unimplemented`.

use super::{DokkController, DokkError};

macro_rules! assert_stub {
    ($method:ident, $($needle:expr),+) => {{
        let c = DokkController::new(String::new(), None);
        let err = c.$method().unwrap_err();
        let DokkError::Unimplemented { hint } = &err else {
            panic!("{} must be Unimplemented, got {err:?}", stringify!($method));
        };
        $(
            assert!(
                hint.contains($needle),
                "{} hint must name {:?}: {hint}",
                stringify!($method),
                $needle
            );
        )+
    }};
}

#[test]
fn every_stub_reports_unimplemented_with_owning_lane() {
    assert_stub!(login, "auths", "Lane 1.4");
    assert_stub!(list_folders, "folders", "Lane 1.2");
    assert_stub!(list_pins, "pins", "Lane 1.2");
    assert_stub!(realtime_connect, "realtime", "Lane 1.1", "Lane 1.4");
    assert_stub!(list_knowledge, "knowledge", "Wave 2a-1");
    assert_stub!(list_prompts, "prompts", "Wave 2a-1");
    assert_stub!(list_memories, "memories", "Wave 2a-1");
    assert_stub!(list_notes, "notes", "Wave 2a-1");
    assert_stub!(list_files, "files", "Wave 2a-1");
    assert_stub!(list_search, "search", "Wave 2a-1");
    assert_stub!(list_tasks, "tasks", "Wave 2a-2");
    assert_stub!(list_utils, "utils", "Wave 2a-2");
    assert_stub!(list_channels, "channels", "Wave 2b-1");
    assert_stub!(list_comments, "comments", "Wave 2b-1");
    assert_stub!(list_notifications, "notifications", "Wave 2b-1");
    assert_stub!(list_users, "users", "Wave 2b-1");
    assert_stub!(list_groups, "groups", "Wave 2b-1");
    assert_stub!(list_teams, "teams", "Wave 2b-1");
    assert_stub!(list_images, "images", "Wave 2b-2");
    assert_stub!(list_audio, "audio", "Wave 2b-2");
    assert_stub!(list_videos, "videos", "Wave 2b-2");
    assert_stub!(list_artifacts, "artifacts", "Wave 2b-2");
    assert_stub!(list_canvases, "canvases", "Wave 2b-2");
    assert_stub!(list_tools, "tools", "Wave 2c-1");
    assert_stub!(list_mcp, "mcp", "Wave 2c-1");
    assert_stub!(list_skills, "skills", "Wave 2c-1");
    assert_stub!(list_functions, "functions", "Wave 2c-1");
    assert_stub!(list_evaluations, "evaluations", "Wave 2c-1");
    assert_stub!(list_apps, "apps", "Wave 2c-1");
    assert_stub!(list_automations, "automations", "Wave 2c-2");
    assert_stub!(list_calendars, "calendars", "Wave 2c-2");
    assert_stub!(list_pipelines, "pipelines", "Wave 2c-2");
    assert_stub!(list_system_model, "system_model", "Wave 2c-2");
    assert_stub!(list_templates, "templates", "Wave 2c-2");
    assert_stub!(list_sessions, "sessions", "Wave 2c-2");
    assert_stub!(list_configs, "configs", "Wave 2c-3");
    assert_stub!(list_activity, "activity", "Wave 2c-3");
    assert_stub!(list_mfa, "mfa", "Wave 2c-3");
    assert_stub!(list_machines, "machines", "Wave 2c-3");
    assert_stub!(list_runtimes, "runtimes", "Wave 2c-3");
    assert_stub!(list_tether, "tether", "Wave 2c-3");
    assert_stub!(list_health, "health", "Wave 2c-3");
    assert_stub!(list_analytics, "analytics", "Wave 2c-3");
    assert_stub!(list_scim, "scim", "Wave 2c-3");
    assert_stub!(list_saml, "saml", "Wave 2c-3");
}
