use std::sync::Arc;

use inmovilus_server::{app, demo, Store};

#[tokio::main]
async fn main() {
    let store = Arc::new(Store::default());

    // Datos de ejemplo solo si se pide explícitamente.
    if std::env::var("INMOVILUS_DEMO").as_deref() == Ok("1") {
        let d = demo::seed(&store);
        println!("Modo demo. Tokens de prueba (no usar en producción):");
        println!("  Inmobiliaria Los Andes: {}", d.token_los_andes);
        println!("  Habitar Propiedades:    {}", d.token_habitar);
    }

    let addr = std::env::var("INMOVILUS_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("no se pudo abrir el puerto");
    println!("Inmovilus escuchando en http://{addr}");
    axum::serve(listener, app(store))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("el servidor se detuvo con un error");
}
