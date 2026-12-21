//! Cliente de la API de Inmovilus.
//!
//! La app nunca decide qué datos puede ver: los pide con el token de sesión y el
//! servidor responde solo lo de su inmobiliaria. Un 404 puede ser "no existe"
//! o "es de otra inmobiliaria"; la app no los distingue.

use inmovilus_core::{
    Alert, Comparison, Condition, Listing, Owner, PredialStatus, Property, ServiceKind,
    ServiceStatus,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Agente,
    Inquilino,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Me {
    pub role: Role,
    pub agency_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// Sin sesión o sesión vencida: volver a entrar.
    NoAutorizado,
    /// No existe o no es tuyo.
    NoEncontrado,
    Invalido,
    Red,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ApiError::NoAutorizado => "Tu sesión terminó. Vuelve a entrar.",
            ApiError::NoEncontrado => "No existe o no tienes acceso.",
            ApiError::Invalido => "Revisa los datos e inténtalo de nuevo.",
            ApiError::Red => "No hay conexión con el servidor.",
        })
    }
}

pub type R<T> = Result<T, ApiError>;

// ---------- Token de sesión ----------
// En la web se guarda en sessionStorage: se borra al cerrar la pestaña.
// La política de seguridad del servidor no permite scripts de otros sitios.

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn token() -> Option<String> {
    storage()?.get_item("inmovilus-token").ok()?
}
#[cfg(target_arch = "wasm32")]
pub fn set_token(t: Option<&str>) {
    if let Some(s) = storage() {
        let _ = match t {
            Some(t) => s.set_item("inmovilus-token", t),
            None => s.remove_item("inmovilus-token"),
        };
    }
}
#[cfg(target_arch = "wasm32")]
fn base() -> String {
    web_sys::window().and_then(|w| w.location().origin().ok()).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
static TOKEN: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
#[cfg(not(target_arch = "wasm32"))]
pub fn token() -> Option<String> {
    TOKEN.lock().ok()?.clone()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn set_token(t: Option<&str>) {
    if let Ok(mut g) = TOKEN.lock() {
        *g = t.map(str::to_owned);
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn base() -> String {
    std::env::var("INMOVILUS_API").unwrap_or_else(|_| "http://127.0.0.1:3000".into())
}

// ---------- Peticiones ----------

async fn send<T: DeserializeOwned>(req: reqwest::RequestBuilder) -> R<T> {
    let req = match token() {
        Some(t) => req.bearer_auth(t),
        None => req,
    };
    let res = req.send().await.map_err(|_| ApiError::Red)?;
    match res.status().as_u16() {
        200..=299 => res.json().await.map_err(|_| ApiError::Red),
        401 => {
            set_token(None);
            Err(ApiError::NoAutorizado)
        }
        403 | 404 => Err(ApiError::NoEncontrado),
        422 | 400 | 413 | 415 => Err(ApiError::Invalido),
        _ => Err(ApiError::Red),
    }
}

fn c() -> reqwest::Client {
    reqwest::Client::new()
}
fn url(p: &str) -> String {
    format!("{}{p}", base())
}

pub async fn demo_login(profile: &str) -> R<()> {
    #[derive(Deserialize)]
    struct T {
        token: String,
    }
    let t: T = send(c().post(url("/api/demo/login")).json(&serde_json::json!({ "profile": profile }))).await?;
    set_token(Some(&t.token));
    Ok(())
}

pub async fn me() -> R<Me> {
    send(c().get(url("/api/me"))).await
}
pub async fn properties() -> R<Vec<Property>> {
    send(c().get(url("/api/properties"))).await
}
pub async fn property(id: &str) -> R<Property> {
    send(c().get(url(&format!("/api/properties/{id}")))).await
}
pub async fn owners() -> R<Vec<Owner>> {
    send(c().get(url("/api/owners"))).await
}
pub async fn alerts() -> R<Vec<Alert>> {
    send(c().get(url("/api/alerts"))).await
}
pub async fn compare() -> R<Vec<(Listing, Comparison)>> {
    send(c().get(url("/api/public/compare"))).await
}

pub fn kind_slug(k: ServiceKind) -> &'static str {
    match k {
        ServiceKind::Agua => "agua",
        ServiceKind::Luz => "luz",
        ServiceKind::Gas => "gas",
        ServiceKind::Internet => "internet",
    }
}

pub async fn set_service(id: &str, k: ServiceKind, status: ServiceStatus) -> R<Property> {
    send(c().put(url(&format!("/api/properties/{id}/services/{}", kind_slug(k)))).json(&serde_json::json!({ "status": status }))).await
}

#[derive(Serialize, Default)]
pub struct Cambio {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub predial: Option<PredialStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

pub async fn patch_property(id: &str, cambio: &Cambio) -> R<Property> {
    send(c().patch(url(&format!("/api/properties/{id}"))).json(cambio)).await
}

pub async fn my_property() -> R<Property> {
    send(c().get(url("/api/me/property"))).await
}
pub async fn send_support(k: ServiceKind) -> R<Property> {
    send(c().post(url(&format!("/api/me/services/{}/support", kind_slug(k))))).await
}
pub async fn report(text: &str) -> R<Property> {
    send(c().post(url("/api/me/reports")).json(&serde_json::json!({ "text": text }))).await
}
