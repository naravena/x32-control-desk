use tauri::Manager;
use tokio::sync::Mutex;
use x32_core::{
    presets::PresetFile,
    session::{Session, Snapshot, Write},
};
use x32_sim::{Faults, Simulator};
#[derive(Default)]
struct Host {
    session: Option<Session>,
    demo: Option<Simulator>,
}
impl Host {
    fn close(&mut self) {
        if let Some(session) = self.session.take() {
            session.close();
        }
        if let Some(demo) = self.demo.take() {
            demo.close();
        }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.close();
    }
}
#[tauri::command]
async fn connect(
    mode: String,
    endpoint: Option<String>,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<(), String> {
    let mut host = state.lock().await;
    host.close();
    let address = match mode.as_str() {
        "demo" => {
            let demo = Simulator::start(Faults::default())
                .await
                .map_err(|e| e.to_string())?;
            let address = demo.address;
            host.demo = Some(demo);
            address
        }
        "real" => endpoint
            .ok_or("Falta IP y puerto")?
            .parse()
            .map_err(|_| "IP o puerto no válidos")?,
        _ => return Err("Modo no válido".into()),
    };
    host.session = Some(Session::connect(address).await.map_err(|e| e.to_string())?);
    Ok(())
}
#[tauri::command]
async fn read_show(session_id: String, state: tauri::State<'_, Mutex<Host>>) -> Result<(), String> {
    let session = state.lock().await.session.clone().ok_or("Sin sesión")?;
    session
        .read_show(session_id)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn disconnect(state: tauri::State<'_, Mutex<Host>>) -> Result<(), String> {
    state.lock().await.close();
    Ok(())
}
#[tauri::command]
async fn snapshot(state: tauri::State<'_, Mutex<Host>>) -> Result<Option<Snapshot>, String> {
    Ok(state
        .lock()
        .await
        .session
        .as_ref()
        .map(|session| session.snapshots.borrow().clone()))
}
#[tauri::command]
async fn write(command: Write, state: tauri::State<'_, Mutex<Host>>) -> Result<(), String> {
    let session = state.lock().await.session.clone().ok_or("Sin sesión")?;
    session.write(command).await.map_err(|e| e.to_string())
}
#[tauri::command]
async fn write_fx(
    command: x32_core::fx::FxWrite,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<(), String> {
    let session = state.lock().await.session.clone().ok_or("Sin sesión")?;
    session.write_fx(command).await.map_err(|e| e.to_string())
}
#[tauri::command]
fn read_presets(app: tauri::AppHandle) -> Result<PresetFile, String> {
    let path = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("presets-v1.json");
    if !path.exists() {
        return Ok(PresetFile::default());
    }
    x32_core::presets::load(&path).map_err(|e| e.to_string())
}
#[tauri::command]
fn save_presets(app: tauri::AppHandle, file: PresetFile) -> Result<(), String> {
    let path = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("presets-v1.json");
    x32_core::presets::save(&path, &file).map_err(|e| e.to_string())
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .manage(Mutex::new(Host::default()))
        .invoke_handler(tauri::generate_handler![
            connect,
            disconnect,
            snapshot,
            write,
            read_presets,
            save_presets,
            write_fx,
            read_show
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("No se pudo iniciar X32 Control Desk: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets};
    #[test]
    fn demo_crosses_ipc_and_disconnect_clears_session() {
        let app = mock_builder()
            .manage(Mutex::new(Host::default()))
            .invoke_handler(tauri::generate_handler![
                connect, disconnect, snapshot, write
            ])
            .build(mock_context(noop_assets()))
            .expect("mock app");
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");
        let request = |cmd: &str, body: serde_json::Value| tauri::webview::InvokeRequest {
            cmd: cmd.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: "http://tauri.localhost".parse().expect("fixture URL"),
            body: tauri::ipc::InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: tauri::test::INVOKE_KEY.into(),
        };
        assert!(
            get_ipc_response(
                &window,
                request(
                    "connect",
                    serde_json::json!({"mode":"demo","endpoint":null})
                )
            )
            .is_ok()
        );
        let response = get_ipc_response(&window, request("snapshot", serde_json::json!({})))
            .expect("snapshot")
            .deserialize::<Option<Snapshot>>()
            .expect("DTO");
        assert!(response.is_some());
        assert!(get_ipc_response(&window,request("write",serde_json::json!({"command":{"sessionId":"stale","target":{"kind":"channel","index":1},"parameter":"fader","value":0}}))).is_err());
        assert!(get_ipc_response(&window, request("disconnect", serde_json::json!({}))).is_ok());
        let response = get_ipc_response(&window, request("snapshot", serde_json::json!({})))
            .expect("snapshot")
            .deserialize::<Option<Snapshot>>()
            .expect("DTO");
        assert!(response.is_none());
    }
}
