//! Pruebas de la regla central: una inmobiliaria no ve ni cambia datos de otra.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use inmobilus_core::Property;
use inmobilus_server::{app, demo, Store};
use tower::ServiceExt;

async fn call(store: &Arc<Store>, method: Method, uri: &str, token: Option<&str>, body: Option<&str>) -> (StatusCode, Vec<u8>) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    if body.is_some() {
        req = req.header("content-type", "application/json");
    }
    let req = req.body(Body::from(body.unwrap_or("").to_owned())).unwrap();
    let res = app(store.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, bytes)
}

fn setup() -> (Arc<Store>, demo::Demo) {
    let store = Arc::new(Store::default());
    let d = demo::seed(&store);
    (store, d)
}

#[tokio::test]
async fn sin_token_no_hay_acceso() {
    let (store, _) = setup();
    let (s, _) = call(&store, Method::GET, "/api/properties", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = call(&store, Method::GET, "/api/properties", Some("inventado"), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn cada_inmobiliaria_lista_solo_lo_suyo() {
    let (store, d) = setup();
    let (s, body) = call(&store, Method::GET, "/api/properties", Some(&d.token_los_andes), None).await;
    assert_eq!(s, StatusCode::OK);
    let props: Vec<Property> = serde_json::from_slice(&body).unwrap();
    assert_eq!(props.len(), 3);
    assert!(props.iter().all(|p| p.agency_id == d.los_andes));

    let (_, body) = call(&store, Method::GET, "/api/properties", Some(&d.token_habitar), None).await;
    let props: Vec<Property> = serde_json::from_slice(&body).unwrap();
    assert_eq!(props.len(), 2);
    assert!(props.iter().all(|p| p.agency_id == d.habitar));
}

#[tokio::test]
async fn no_puede_leer_un_inmueble_ajeno_ni_saber_que_existe() {
    let (store, d) = setup();
    let ajeno = store.properties(d.habitar)[0].id;
    let (s, body) = call(&store, Method::GET, &format!("/api/properties/{ajeno}"), Some(&d.token_los_andes), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert!(body.is_empty());
}

#[tokio::test]
async fn no_puede_cambiar_un_inmueble_ajeno() {
    let (store, d) = setup();
    let ajeno = store.properties(d.habitar)[0].clone();
    let uri = format!("/api/properties/{}/services/internet", ajeno.id);
    let (s, _) = call(&store, Method::PUT, &uri, Some(&d.token_los_andes), Some(r#"{"status":"al_dia"}"#)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(store.property(d.habitar, ajeno.id).unwrap(), ajeno, "el inmueble no debe cambiar");
}

#[tokio::test]
async fn puede_cambiar_lo_suyo() {
    let (store, d) = setup();
    let mio = store.properties(d.los_andes)[1].id;
    let uri = format!("/api/properties/{mio}/services/agua");
    let (s, body) = call(&store, Method::PUT, &uri, Some(&d.token_los_andes), Some(r#"{"status":"al_dia"}"#)).await;
    assert_eq!(s, StatusCode::OK);
    let p: Property = serde_json::from_slice(&body).unwrap();
    assert_eq!(p.services[&inmobilus_core::ServiceKind::Agua].status, inmobilus_core::ServiceStatus::AlDia);
}

#[tokio::test]
async fn alertas_solo_de_la_propia_cartera() {
    let (store, d) = setup();
    let mios: Vec<_> = store.properties(d.los_andes).iter().map(|p| p.id).collect();
    let (_, body) = call(&store, Method::GET, "/api/alerts", Some(&d.token_los_andes), None).await;
    let alerts: Vec<inmobilus_core::Alert> = serde_json::from_slice(&body).unwrap();
    assert!(!alerts.is_empty());
    assert!(alerts.iter().all(|a| mios.contains(&a.property_id)));
}

#[tokio::test]
async fn el_inquilino_no_ve_la_cartera() {
    let (store, d) = setup();
    let (s, _) = call(&store, Method::GET, "/api/properties", Some(&d.token_inquilino), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn comparador_publico_no_expone_datos_internos() {
    let (store, _) = setup();
    let (s, body) = call(&store, Method::GET, "/api/public/compare", None, None).await;
    assert_eq!(s, StatusCode::OK);
    let text = String::from_utf8(body).unwrap();
    for interno in ["tenant", "predial", "Laura", "agency_id", "services"] {
        assert!(!text.contains(interno), "el comparador público expone {interno}");
    }
}

// ---------- Pantalla Dioxus: rutas nuevas ----------

fn primer_id(body: &[u8]) -> String {
    let v: Vec<Property> = serde_json::from_slice(body).unwrap();
    v[0].id.to_string()
}

#[tokio::test]
async fn otra_inmobiliaria_no_cambia_estado_ni_predial() {
    let (store, d) = setup();
    let (_, body) = call(&store, Method::GET, "/api/properties", Some(&d.token_habitar), None).await;
    let ajeno = primer_id(&body);
    let (s, _) = call(&store, Method::PATCH, &format!("/api/properties/{ajeno}"), Some(&d.token_los_andes), Some(r#"{"predial":"al_dia","condition":"bueno"}"#)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn inquilino_no_marca_pagos_ni_cambia_estado() {
    let (store, d) = setup();
    let (_, body) = call(&store, Method::GET, "/api/me/property", Some(&d.token_inquilino), None).await;
    let p: Property = serde_json::from_slice(&body).unwrap();
    assert_eq!(p.tenant.as_deref(), Some("Laura Pérez"));
    let id = p.id;
    let (s, _) = call(&store, Method::PUT, &format!("/api/properties/{id}/services/gas"), Some(&d.token_inquilino), Some(r#"{"status":"al_dia"}"#)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = call(&store, Method::PATCH, &format!("/api/properties/{id}"), Some(&d.token_inquilino), Some(r#"{"condition":"bueno"}"#)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = call(&store, Method::GET, &format!("/api/properties/{id}"), Some(&d.token_inquilino), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn agente_no_usa_rutas_del_inquilino() {
    let (store, d) = setup();
    for (m, uri, body) in [
        (Method::GET, "/api/me/property", None),
        (Method::POST, "/api/me/services/gas/support", None),
        (Method::POST, "/api/me/reports", Some(r#"{"text":"x"}"#)),
    ] {
        let (s, _) = call(&store, m, uri, Some(&d.token_los_andes), body).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{uri}");
    }
}

#[tokio::test]
async fn soporte_de_pago_queda_en_revision_y_no_al_dia() {
    let (store, d) = setup();
    let (s, _) = call(&store, Method::POST, "/api/me/services/agua/support", Some(&d.token_inquilino), None).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "agua ya está al día");
    let (s, body) = call(&store, Method::POST, "/api/me/services/gas/support", Some(&d.token_inquilino), None).await;
    assert_eq!(s, StatusCode::OK);
    let p: Property = serde_json::from_slice(&body).unwrap();
    assert_eq!(p.services[&inmobilus_core::ServiceKind::Gas].status, inmobilus_core::ServiceStatus::EnRevision);
    let (s, _) = call(&store, Method::POST, "/api/me/services/gas/support", Some(&d.token_inquilino), None).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "no se reenvía dos veces");
    let (s, _) = call(&store, Method::POST, "/api/me/services/telefono/support", Some(&d.token_inquilino), None).await;
    assert!(s.is_client_error());
}

#[tokio::test]
async fn textos_largos_raros_o_con_campos_extra_se_rechazan() {
    let (store, d) = setup();
    let largo = format!(r#"{{"text":"{}"}}"#, "a".repeat(501));
    let (s, _) = call(&store, Method::POST, "/api/me/reports", Some(&d.token_inquilino), Some(&largo)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(&store, Method::POST, "/api/me/reports", Some(&d.token_inquilino), Some(r#"{"text":"   "}"#)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(&store, Method::POST, "/api/me/reports", Some(&d.token_inquilino), Some(r#"{"text":"a\u0000b"}"#)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = call(&store, Method::POST, "/api/me/reports", Some(&d.token_inquilino), Some(r#"{"text":"ok","agency_id":"x"}"#)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "campo extra");
    let (_, body) = call(&store, Method::GET, "/api/properties", Some(&d.token_los_andes), None).await;
    let id = primer_id(&body);
    let (s, _) = call(&store, Method::PATCH, &format!("/api/properties/{id}"), Some(&d.token_los_andes), Some(r#"{"agency_id":"otra"}"#)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "no se puede mover de inmobiliaria");
    let enorme = format!(r#"{{"text":"{}"}}"#, "a".repeat(20_000));
    let (s, _) = call(&store, Method::POST, "/api/me/reports", Some(&d.token_inquilino), Some(&enorme)).await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn reporte_con_html_se_guarda_como_texto() {
    let (store, d) = setup();
    let x = r#"{"text":"<script>alert(1)</script>"}"#;
    let (s, body) = call(&store, Method::POST, "/api/me/reports", Some(&d.token_inquilino), Some(x)).await;
    assert_eq!(s, StatusCode::OK);
    let p: Property = serde_json::from_slice(&body).unwrap();
    // Se guarda tal cual; la app lo muestra como texto (Dioxus no interpreta HTML).
    assert_eq!(p.notes, "<script>alert(1)</script>");
}

#[tokio::test]
async fn propietarios_solo_de_la_propia_inmobiliaria() {
    let (store, d) = setup();
    let (_, body) = call(&store, Method::GET, "/api/owners", Some(&d.token_habitar), None).await;
    let t = String::from_utf8(body).unwrap();
    assert!(t.contains("Carlos Restrepo"));
    assert!(!t.contains("Marta") && !t.contains("Sabana"));
    let (s, _) = call(&store, Method::GET, "/api/owners", Some(&d.token_inquilino), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn sin_datos_de_demo_no_hay_entrada_de_demo() {
    let store = Arc::new(Store::default());
    let (s, _) = call(&store, Method::POST, "/api/demo/login", None, Some(r#"{"profile":"los_andes"}"#)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (store, _) = setup();
    let (s, _) = call(&store, Method::POST, "/api/demo/login", None, Some(r#"{"profile":"admin"}"#)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cabeceras_de_seguridad_y_rutas_desconocidas() {
    let (store, d) = setup();
    let req = Request::builder().uri("/api/properties").header("authorization", format!("Bearer {}", d.token_los_andes)).body(Body::empty()).unwrap();
    let res = app(store.clone()).oneshot(req).await.unwrap();
    let h = res.headers();
    let csp = h["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("frame-ancestors 'none'") && !csp.contains("unsafe-inline") && !csp.contains(" 'unsafe-eval'"));
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert_eq!(h["cache-control"], "no-store");
    let (s, _) = call(&store, Method::GET, "/api/no-existe", Some(&d.token_los_andes), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}
