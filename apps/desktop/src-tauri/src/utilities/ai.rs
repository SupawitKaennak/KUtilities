use std::sync::Arc;
use tauri::State;
#[tauri::command]
pub async fn ai_models() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(kutilities_ai_assistant::models)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ai_ask(model: String, prompt: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || kutilities_ai_assistant::ask(&model, &prompt))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn ai_server_status(
    state: State<'_, Arc<kutilities_ai_assistant::LocalServer>>,
) -> kutilities_ai_assistant::ServerStatus {
    state.status()
}
#[tauri::command]
pub async fn ai_start_server(
    state: State<'_, Arc<kutilities_ai_assistant::LocalServer>>,
) -> Result<(), String> {
    let server = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || server.start())
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ai_stop_server(
    state: State<'_, Arc<kutilities_ai_assistant::LocalServer>>,
) -> Result<(), String> {
    let server = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || server.stop())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ai_cloud_ask(request: super::cloud_ai::Request) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || super::cloud_ai::ask(request))
        .await.map_err(|_| "AI request failed".to_string())?
}

#[tauri::command]
pub async fn ai_cloud_models(provider:super::model_catalog::CatalogProvider,api_key:String)->Result<Vec<super::model_catalog::ModelEntry>,String>{
 tauri::async_runtime::spawn_blocking(move||super::model_catalog::list(provider,api_key)).await.map_err(|_|"Model list request failed".to_string())?
}
