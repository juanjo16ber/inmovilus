//! Pruebas de la regla central: una inmobiliaria no ve ni cambia datos de otra.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use inmovilus_core::Property;
use inmovilus_server::{app, demo, Store};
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
    assert_eq!(p.services[&inmovilus_core::ServiceKind::Agua].status, inmovilus_core::ServiceStatus::AlDia);
}

#[tokio::test]
async fn alertas_solo_de_la_propia_cartera() {
    let (store, d) = setup();
    let mios: Vec<_> = store.properties(d.los_andes).iter().map(|p| p.id).collect();
    let (_, body) = call(&store, Method::GET, "/api/alerts", Some(&d.token_los_andes), None).await;
    let alerts: Vec<inmovilus_core::Alert> = serde_json::from_slice(&body).unwrap();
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
