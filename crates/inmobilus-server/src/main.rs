use std::sync::Arc;

use inmobilus_server::{app_with_files, demo, Store};

#[tokio::main]
async fn main() {
    let store = Arc::new(Store::default());

    // Datos de ejemplo solo si se pide explícitamente.
    if std::env::var("INMOBILUS_DEMO").as_deref() == Ok("1") {
        let d = demo::seed(&store);
        println!("Modo demo. Tokens de prueba (no usar en producción):");
        println!("  Inmobiliaria Los Andes: {}", d.token_los_andes);
        println!("  Habitar Propiedades:    {}", d.token_habitar);
    }

    let addr = std::env::var("INMOBILUS_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("no se pudo abrir el puerto");
    println!("Inmobilus escuchando en http://{addr}");
    // Carpeta de la app web compilada (dx bundle --platform web). Opcional.
    let files = std::env::var_os("INMOBILUS_APP_DIR").map(std::path::PathBuf::from);
    axum::serve(listener, app_with_files(store, files))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("el servidor se detuvo con un error");
}
