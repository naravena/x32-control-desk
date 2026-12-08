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
async fn discover() -> Result<Vec<x32_core::discovery::Mixer>, String> {
    let (_cancel, cancelled) = tokio::sync::watch::channel(false);
    x32_core::discovery::discover(
        std::net::SocketAddr::from(([255, 255, 255, 255], 10023)),
        std::time::Duration::from_secs(1),
        cancelled,
    )
    .await
    .map_err(|error| error.to_string())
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
    host.session = Some(
        if host.demo.is_some() {
            Session::connect_demo(address).await
        } else {
            Session::connect(address).await
        }
        .map_err(|e| e.to_string())?,
    );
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
async fn read_meter(
    block: u16,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<tauri::ipc::Response, String> {
    let host = state.lock().await;
    let session = host.session.as_ref().ok_or("Sin sesión")?;
    let bytes = session
        .meters
        .borrow()
        .get(&block)
        .cloned()
        .ok_or("Medidor desconocido")?;
    Ok(tauri::ipc::Response::new(bytes))
}
#[tauri::command]
async fn read_details(
    session_id: String,
    target: x32_core::state::Target,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<(), String> {
    let session = state.lock().await.session.clone().ok_or("Sin sesión")?;
    session
        .read_details(session_id, target)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn write_detail(
    command: x32_core::details::DetailWrite,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<(), String> {
    let session = state.lock().await.session.clone().ok_or("Sin sesión")?;
    session
        .write_detail(command)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn apply_preset(
    request: x32_core::presets::ApplyPreset,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<x32_core::presets::ApplyResult, String> {
    let session = state.lock().await.session.clone().ok_or("Sin sesión")?;
    session
        .apply_preset(request)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn events(
    session_id: String,
    after: String,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<x32_core::events::StateBatch, String> {
    state
        .lock()
        .await
        .session
        .as_ref()
        .ok_or("Sin sesión")?
        .state_since(&session_id, &after)
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn set_rta(
    session_id: String,
    active: bool,
    state: tauri::State<'_, Mutex<Host>>,
) -> Result<(), String> {
    state
        .lock()
        .await
        .session
        .as_ref()
        .ok_or("Sin sesión")?
        .set_rta(&session_id, active)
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
    let path = app.path().app_data_dir().map_err(|e| e.to_string())?;
    x32_core::presets::load_latest(&path).map_err(|e| e.to_string())
}
#[tauri::command]
fn save_presets(app: tauri::AppHandle, file: PresetFile) -> Result<(), String> {
    let path = app.path().app_data_dir().map_err(|e| e.to_string())?;
    x32_core::presets::save_generation(&path, &file)
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn import_presets(text: String) -> Result<PresetFile, String> {
    x32_core::presets::from_tsv(&text).map_err(|e| e.to_string())
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let handler: Box<dyn Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync> =
        Box::new(tauri::generate_handler![
            connect,
            disconnect,
            snapshot,
            write,
            read_presets,
            save_presets,
            write_fx,
            read_show,
            read_meter,
            import_presets,
            read_details,
            write_detail,
            apply_preset,
            events,
            set_rta,
            discover
        ]);
    let result = tauri::Builder::default()
        .manage(Mutex::new(Host::default()))
        .on_window_event(|window, event| {
            #[cfg(mobile)]
            if matches!(event, tauri::WindowEvent::Suspended) {
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    app.state::<Mutex<Host>>().lock().await.close();
                });
            }
            #[cfg(not(mobile))]
            let _ = (window, event);
        })
        .invoke_handler(move |invoke| {
            if !valid_version(invoke.message.payload()) {
                invoke.resolver.reject("Versión de contrato incompatible");
                return true;
            }
            handler(invoke)
        })
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("No se pudo iniciar X32 Control Desk: {error}");
    }
}
fn valid_version(body: &tauri::ipc::InvokeBody) -> bool {
    matches!(body,tauri::ipc::InvokeBody::Json(value) if value.get("version").and_then(serde_json::Value::as_u64)==Some(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets};
    #[test]
    fn demo_crosses_ipc_and_disconnect_clears_session() {
        let handler: Box<
            dyn Fn(tauri::ipc::Invoke<tauri::test::MockRuntime>) -> bool + Send + Sync,
        > = Box::new(tauri::generate_handler![
            connect, disconnect, snapshot, write, read_meter
        ]);
        let app = mock_builder()
            .manage(Mutex::new(Host::default()))
            .invoke_handler(move |invoke| {
                if !valid_version(invoke.message.payload()) {
                    invoke.resolver.reject("Versión de contrato incompatible");
                    return true;
                }
                handler(invoke)
            })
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
            body: tauri::ipc::InvokeBody::Json({
                let mut body = body;
                body["version"] = serde_json::json!(1);
                body
            }),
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
        let mut incompatible = request(
            "connect",
            serde_json::json!({"mode":"demo","endpoint":null}),
        );
        incompatible.body = tauri::ipc::InvokeBody::Json(
            serde_json::json!({"version":0,"mode":"demo","endpoint":null}),
        );
        assert!(get_ipc_response(&window, incompatible).is_err());
        tauri::async_runtime::block_on(async {
            let session = app
                .state::<Mutex<Host>>()
                .lock()
                .await
                .session
                .clone()
                .expect("session");
            let mut meters = session.meters.clone();
            tokio::time::timeout(std::time::Duration::from_secs(2), async {
                loop {
                    if meters.borrow().contains_key(&1) {
                        break;
                    }
                    meters.changed().await.expect("meter channel");
                }
            })
            .await
            .expect("synthetic meter subscription");
        });
        let response = get_ipc_response(
            &window,
            request("read_meter", serde_json::json!({"block":1})),
        )
        .expect("raw IPC");
        assert!(
            matches!(response,tauri::ipc::InvokeResponseBody::Raw(bytes) if bytes.starts_with(b"X32M")&&bytes.len()==160)
        );
        assert!(get_ipc_response(&window,request("write",serde_json::json!({"command":{"sessionId":"stale","target":{"kind":"channel","index":1},"parameter":"fader","value":0}}))).is_err());
        assert!(get_ipc_response(&window, request("disconnect", serde_json::json!({}))).is_ok());
        let response = get_ipc_response(&window, request("snapshot", serde_json::json!({})))
            .expect("snapshot")
            .deserialize::<Option<Snapshot>>()
            .expect("DTO");
        assert!(response.is_none());
    }
}
