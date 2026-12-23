//! Optional sample workspace offered on first launch, stored in the
//! app's own `data.json` format so it loads through the normal model.

use crate::model::AppState;

const SAMPLE_JSON: &str = include_str!("../assets/sample_workspace.json");

/// Collection id of the sample; the first request in it opens after loading.
pub const SAMPLE_FOLDER_ID: &str = "sample-workspace";

fn sample_state() -> AppState {
    serde_json::from_str(SAMPLE_JSON).expect("embedded sample workspace is valid data.json")
}

/// Add the sample, replacing any earlier copy, and make its environment active.
pub fn install(state: &mut AppState) {
    remove(state);
    let sample = sample_state();
    state.active_env_id = sample.environments.first().map(|e| e.id.clone());
    state.folders.extend(sample.folders);
    state.environments.extend(sample.environments);
    state.runner_presets.extend(sample.runner_presets);
}

/// Drop the sample collection, environments and runner preset. False if none were present.
pub fn remove(state: &mut AppState) -> bool {
    // Fixed ids in the embedded file are what make reset and removal exact.
    let sample = sample_state();
    let before = state.folders.len() + state.environments.len() + state.runner_presets.len();
    state
        .folders
        .retain(|f| !sample.folders.iter().any(|s| s.id == f.id));
    state
        .environments
        .retain(|e| !sample.environments.iter().any(|s| s.id == e.id));
    state
        .runner_presets
        .retain(|p| !sample.runner_presets.iter().any(|s| s.id == p.id));
    if state
        .active_env_id
        .as_ref()
        .is_some_and(|id| sample.environments.iter().any(|s| &s.id == id))
    {
        state.active_env_id = None;
    }
    before != state.folders.len() + state.environments.len() + state.runner_presets.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::curl;
    use crate::model::{Folder, RunnerPresetScope};
    use crate::runner;

    fn sample_folder(state: &AppState) -> &Folder {
        state
            .folders
            .iter()
            .find(|f| f.id == SAMPLE_FOLDER_ID)
            .expect("sample collection")
    }

    #[test]
    fn embedded_sample_deserializes() {
        let state = sample_state();
        assert_eq!(state.folders.len(), 1);
        assert!(!sample_folder(&state).requests.is_empty());
        assert!(!sample_folder(&state).description.is_empty());
    }

    #[test]
    fn sample_demonstrates_variables() {
        let state = sample_state();
        for env in &state.environments {
            let keys: Vec<&str> = env.variables.iter().map(|v| v.key.as_str()).collect();
            for key in ["base_url", "user", "plan", "echoed_user"] {
                assert!(keys.contains(&key), "{} is missing {}", env.name, key);
            }
        }
        assert!(sample_folder(&state)
            .requests
            .iter()
            .all(|r| r.url.starts_with("{{base_url}}")));
    }

    #[test]
    fn sample_demonstrates_assertions_and_extractors() {
        let state = sample_state();
        let requests = &sample_folder(&state).requests;
        assert!(requests.iter().all(|r| !r.assertions.is_empty()));
        let extracted: Vec<&str> = requests
            .iter()
            .flat_map(|r| r.extractors.iter().map(|e| e.variable.as_str()))
            .collect();
        assert_eq!(extracted, ["echoed_user"]);
        assert!(requests
            .iter()
            .any(|r| r.headers.iter().any(|h| h.value == "{{echoed_user}}")));
    }

    #[test]
    fn sample_requests_round_trip_through_curl() {
        let state = sample_state();
        for request in &sample_folder(&state).requests {
            let parsed = curl::parse_curl(&curl::to_curl(request)).expect("curl parses");
            assert_eq!(parsed.method, request.method, "{}", request.name);
        }
    }

    #[test]
    fn sample_runner_preset_has_data_rows_for_the_sample_collection() {
        let state = sample_state();
        let preset = state.runner_presets.first().expect("runner preset");
        assert!(matches!(
            &preset.scope,
            RunnerPresetScope::Folder { folder_id, .. } if folder_id == SAMPLE_FOLDER_ID
        ));
        assert!(state
            .environments
            .iter()
            .any(|e| Some(&e.id) == preset.env_id.as_ref()));
        let rows = runner::parse_data_rows(&preset.data_rows, "csv").unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r.contains_key("user")));
    }

    #[test]
    fn sample_holds_no_secrets() {
        let state = sample_state();
        let requests = &sample_folder(&state).requests;
        assert!(requests
            .iter()
            .all(|r| r.auth == crate::model::Auth::None && r.cookies.is_empty()));
        assert!(state
            .environments
            .iter()
            .all(|e| e.variables.iter().all(|v| !v.secret) && e.cookies.is_empty()));
    }

    #[test]
    fn install_twice_resets_instead_of_duplicating() {
        let mut state = AppState::default();
        install(&mut state);
        state.folders[0].requests.clear();
        install(&mut state);
        assert_eq!(state.folders.len(), 1);
        assert_eq!(state.environments.len(), 2);
        assert_eq!(state.runner_presets.len(), 1);
        assert!(!state.folders[0].requests.is_empty());
        assert_eq!(state.active_env_id.as_deref(), Some("sample-env-httpbin"));
    }

    #[test]
    fn remove_keeps_user_data() {
        let mut state = AppState::default();
        state.folders.push(Folder {
            id: "mine".to_string(),
            name: "My Requests".to_string(),
            requests: vec![],
            subfolders: vec![],
            description: String::new(),
            sync: Default::default(),
        });
        install(&mut state);
        assert!(remove(&mut state));
        assert_eq!(state.folders.len(), 1);
        assert_eq!(state.folders[0].id, "mine");
        assert!(state.environments.is_empty());
        assert!(state.runner_presets.is_empty());
        assert_eq!(state.active_env_id, None);
        assert!(!remove(&mut state));
    }
}
