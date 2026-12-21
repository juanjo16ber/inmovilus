//! API HTTP de Inmovilus.
//!
//! Regla de seguridad central: **ninguna inmobiliaria puede leer ni cambiar
//! datos de otra.** Se cumple en tres capas:
//!
//! 1. El extractor [`Session`] saca la inmobiliaria del token de la petición.
//!    Nunca se acepta un `agency_id` que venga del cliente.
//! 2. Todos los métodos de [`Store`] reciben esa inmobiliaria y filtran por ella.
//!    Un inmueble de otra inmobiliaria responde 404, igual que uno que no
//!    existe, para no revelar que existe.
//! 3. En Postgres, `migrations/0001_init.sql` activa seguridad por filas (RLS)
//!    con la misma regla, por si una consulta olvida el filtro.
//!
//! El almacenamiento en memoria de este archivo es para desarrollo y pruebas.

pub mod demo;

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use inmovilus_core::{
    alerts, compare, AgencyId, Alert, Comparison, Condition, HistoryEntry, Listing, Owner,
    PredialStatus, Property, PropertyId, ServiceKind, ServiceStatus,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Agente,
    Inquilino,
}

/// Quién hace la petición. Solo se obtiene a partir de un token válido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    pub agency_id: AgencyId,
    pub role: Role,
    /// Para un inquilino: el único inmueble que puede ver. `None` para agentes.
    pub property_id: Option<PropertyId>,
}

#[derive(Default)]
pub struct Store {
    properties: RwLock<Vec<Property>>,
    listings: RwLock<Vec<Listing>>,
    /// Token de sesión → sesión. En producción: tokens firmados o una tabla
    /// de sesiones con expiración, nunca tokens en texto plano en la base.
    sessions: RwLock<HashMap<String, Session>>,
    owners: RwLock<Vec<Owner>>,
    agencies: RwLock<HashMap<AgencyId, String>>,
    /// Perfil de demostración → token. Vacío en producción: entonces
    /// `/api/demo/login` responde 404.
    demo_logins: RwLock<HashMap<String, String>>,
}

/// Límite de texto libre (notas, reportes).
pub const MAX_TEXT: usize = 500;

impl Store {
    pub fn insert_property(&self, p: Property) {
        self.properties.write().unwrap().push(p);
    }

    pub fn insert_listing(&self, l: Listing) {
        self.listings.write().unwrap().push(l);
    }

    pub fn insert_session(&self, token: String, session: Session) {
        self.sessions.write().unwrap().insert(token, session);
    }

    fn session(&self, token: &str) -> Option<Session> {
        self.sessions.read().unwrap().get(token).copied()
    }

    pub fn properties(&self, agency: AgencyId) -> Vec<Property> {
        self.properties
            .read()
            .unwrap()
            .iter()
            .filter(|p| p.agency_id == agency)
            .cloned()
            .collect()
    }

    pub fn property(&self, agency: AgencyId, id: PropertyId) -> Option<Property> {
        self.properties
            .read()
            .unwrap()
            .iter()
            .find(|p| p.agency_id == agency && p.id == id)
            .cloned()
    }

    pub fn set_service(
        &self,
        agency: AgencyId,
        id: PropertyId,
        kind: ServiceKind,
        status: ServiceStatus,
    ) -> Option<Property> {
        let mut all = self.properties.write().unwrap();
        let p = all.iter_mut().find(|p| p.agency_id == agency && p.id == id)?;
        let bill = p.services.get_mut(&kind)?;
        bill.status = status;
        Some(p.clone())
    }

    pub fn insert_owner(&self, o: Owner) {
        self.owners.write().unwrap().push(o);
    }

    pub fn insert_agency(&self, id: AgencyId, name: &str) {
        self.agencies.write().unwrap().insert(id, name.to_owned());
    }

    pub fn insert_demo_login(&self, profile: &str, token: &str) {
        self.demo_logins.write().unwrap().insert(profile.to_owned(), token.to_owned());
    }

    pub fn owners(&self, agency: AgencyId) -> Vec<Owner> {
        self.owners.read().unwrap().iter().filter(|o| o.agency_id == agency).cloned().collect()
    }

    fn agency_name(&self, agency: AgencyId) -> String {
        self.agencies.read().unwrap().get(&agency).cloned().unwrap_or_default()
    }

    /// Cambia un inmueble SOLO si es de esa inmobiliaria.
    fn update<R>(&self, agency: AgencyId, id: PropertyId, f: impl FnOnce(&mut Property) -> R) -> Option<R> {
        let mut all = self.properties.write().unwrap();
        let p = all.iter_mut().find(|p| p.agency_id == agency && p.id == id)?;
        Some(f(p))
    }

    pub fn listings(&self) -> Vec<Listing> {
        self.listings.read().unwrap().clone()
    }
}

pub type AppState = Arc<Store>;

impl FromRequestParts<AppState> for Session {
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(StatusCode::UNAUTHORIZED)?;
        state.session(token).ok_or(StatusCode::UNAUTHORIZED)
    }
}

/// Solo el personal de la inmobiliaria administra la cartera.
fn require_agent(s: Session) -> Result<AgencyId, StatusCode> {
    match s.role {
        Role::Agente => Ok(s.agency_id),
        Role::Inquilino => Err(StatusCode::FORBIDDEN),
    }
}

/// El inquilino solo llega a su propio inmueble, que sale del token.
fn require_tenant(s: Session) -> Result<(AgencyId, PropertyId), StatusCode> {
    match (s.role, s.property_id) {
        (Role::Inquilino, Some(p)) => Ok((s.agency_id, p)),
        _ => Err(StatusCode::FORBIDDEN),
    }
}

fn clean_text(t: &str) -> Result<String, StatusCode> {
    let t = t.trim();
    if t.chars().count() > MAX_TEXT || t.chars().any(|c| c.is_control() && c != '\n') {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok(t.to_owned())
}

fn today() -> String {
    // Fecha del servidor en UTC, AAAA-MM-DD, sin dependencias extra.
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    // Algoritmo civil_from_days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[derive(Serialize)]
struct Me {
    role: Role,
    agency_name: String,
}

async fn me(State(st): State<AppState>, s: Session) -> Json<Me> {
    Json(Me { role: s.role, agency_name: st.agency_name(s.agency_id) })
}

async fn list_owners(State(st): State<AppState>, s: Session) -> Result<Json<Vec<Owner>>, StatusCode> {
    Ok(Json(st.owners(require_agent(s)?)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PropertyUpdate {
    condition: Option<Condition>,
    predial: Option<PredialStatus>,
    notes: Option<String>,
}

async fn patch_property(
    State(st): State<AppState>,
    s: Session,
    Path(id): Path<PropertyId>,
    Json(body): Json<PropertyUpdate>,
) -> Result<Json<Property>, StatusCode> {
    let agency = require_agent(s)?;
    let notes = body.notes.as_deref().map(clean_text).transpose()?;
    st.update(agency, id, |p| {
        if let Some(c) = body.condition { p.condition = c; }
        if let Some(pr) = body.predial { p.predial = pr; }
        if let Some(n) = notes { p.notes = n; }
        p.clone()
    })
    .map(Json)
    .ok_or(StatusCode::NOT_FOUND)
}

async fn my_property(State(st): State<AppState>, s: Session) -> Result<Json<Property>, StatusCode> {
    let (agency, id) = require_tenant(s)?;
    st.property(agency, id).map(Json).ok_or(StatusCode::NOT_FOUND)
}

/// El inquilino avisa que pagó: queda "en revisión" hasta que la inmobiliaria confirme.
async fn send_support(
    State(st): State<AppState>,
    s: Session,
    Path(kind): Path<ServiceKind>,
) -> Result<Json<Property>, StatusCode> {
    let (agency, id) = require_tenant(s)?;
    st.update(agency, id, |p| {
        let bill = p.services.get_mut(&kind).ok_or(StatusCode::NOT_FOUND)?;
        if !matches!(bill.status, ServiceStatus::PorVencer | ServiceStatus::Vencido) {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        bill.status = ServiceStatus::EnRevision;
        let condition = p.condition;
        p.history.push(HistoryEntry {
            date: today(),
            title: format!("Soporte de pago de {}", kind.label().to_lowercase()),
            condition,
            photo_key: None,
        });
        Ok(p.clone())
    })
    .ok_or(StatusCode::NOT_FOUND)?
    .map(Json)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    text: String,
}

async fn report_damage(
    State(st): State<AppState>,
    s: Session,
    Json(body): Json<Report>,
) -> Result<Json<Property>, StatusCode> {
    let (agency, id) = require_tenant(s)?;
    let text = clean_text(&body.text)?;
    if text.is_empty() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    st.update(agency, id, |p| {
        if p.condition == Condition::Bueno {
            p.condition = Condition::Regular;
        }
        p.history.push(HistoryEntry {
            date: today(),
            title: format!("Reporte del inquilino: {text}"),
            condition: p.condition,
            photo_key: None,
        });
        p.notes = text;
        p.clone()
    })
    .map(Json)
    .ok_or(StatusCode::NOT_FOUND)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DemoLogin {
    profile: String,
}

#[derive(Serialize)]
struct Token {
    token: String,
}

/// Solo existe con datos de demostración; en producción no hay perfiles y responde 404.
async fn demo_login(State(st): State<AppState>, Json(body): Json<DemoLogin>) -> Result<Json<Token>, StatusCode> {
    st.demo_logins
        .read()
        .unwrap()
        .get(&body.profile)
        .map(|t| Json(Token { token: t.clone() }))
        .ok_or(StatusCode::NOT_FOUND)
}

async fn list_properties(State(st): State<AppState>, s: Session) -> Result<Json<Vec<Property>>, StatusCode> {
    Ok(Json(st.properties(require_agent(s)?)))
}

async fn get_property(
    State(st): State<AppState>,
    s: Session,
    Path(id): Path<PropertyId>,
) -> Result<Json<Property>, StatusCode> {
    st.property(require_agent(s)?, id).map(Json).ok_or(StatusCode::NOT_FOUND)
}

#[derive(Deserialize)]
struct ServiceUpdate {
    status: ServiceStatus,
}

async fn put_service(
    State(st): State<AppState>,
    s: Session,
    Path((id, kind)): Path<(PropertyId, ServiceKind)>,
    Json(body): Json<ServiceUpdate>,
) -> Result<Json<Property>, StatusCode> {
    st.set_service(require_agent(s)?, id, kind, body.status)
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn get_alerts(State(st): State<AppState>, s: Session) -> Result<Json<Vec<Alert>>, StatusCode> {
    Ok(Json(alerts(&st.properties(require_agent(s)?))))
}

/// Público: solo ofertas publicadas, nunca datos internos.
async fn public_compare(State(st): State<AppState>) -> Json<Vec<(Listing, Comparison)>> {
    Json(st.listings().into_iter().map(|l| { let c = compare(&l); (l, c) }).collect())
}

/// Cabeceras de seguridad para la API y para la app web (Dioxus compilada a WebAssembly).
/// Sin scripts de otros sitios, sin estilos ni scripts en línea, sin iframes.
pub const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; \
img-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; \
frame-ancestors 'none'; form-action 'self'";

fn security_headers(r: Router) -> Router {
    use axum::http::HeaderValue;
    use tower_http::set_header::SetResponseHeaderLayer as H;
    let h = |name, value: &'static str| H::if_not_present(name, HeaderValue::from_static(value));
    r.layer(h(header::CONTENT_SECURITY_POLICY, CSP))
        .layer(h(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(h(header::REFERRER_POLICY, "no-referrer"))
        .layer(h(header::STRICT_TRANSPORT_SECURITY, "max-age=63072000; includeSubDomains"))
        .layer(h(header::HeaderName::from_static("cross-origin-opener-policy"), "same-origin"))
        .layer(h(header::HeaderName::from_static("permissions-policy"), "camera=(self), geolocation=(), microphone=()"))
}

/// API más los archivos de la app web, si se indica la carpeta compilada por `dx bundle`.
/// Toda ruta que no sea de la API ni un archivo devuelve `index.html` (la app decide la pantalla).
pub fn app_with_files(state: AppState, dir: Option<std::path::PathBuf>) -> Router {
    let api = api(state);
    let r = match dir {
        Some(d) => {
            let index = d.join("index.html");
            api.fallback_service(tower_http::services::ServeDir::new(d).fallback(tower_http::services::ServeFile::new(index)))
        }
        None => api,
    };
    security_headers(r.layer(tower_http::compression::CompressionLayer::new()))
}

pub fn app(state: AppState) -> Router {
    security_headers(api(state))
}

fn api(state: AppState) -> Router {
    Router::new()
        .route("/api/properties", get(list_properties))
        .route("/api/me", get(me))
        .route("/api/me/property", get(my_property))
        .route("/api/me/services/{kind}/support", post(send_support))
        .route("/api/me/reports", post(report_damage))
        .route("/api/owners", get(list_owners))
        .route("/api/demo/login", post(demo_login))
        .route("/api/properties/{id}", get(get_property).patch(patch_property))
        .route("/api/properties/{id}/services/{kind}", put(put_service))
        .route("/api/alerts", get(get_alerts))
        .route("/api/public/compare", get(public_compare))
        .route("/api/{*resto}", axum::routing::any(|| async { StatusCode::NOT_FOUND }))
        .layer(axum::extract::DefaultBodyLimit::max(16 * 1024))
        .layer(tower_http::set_header::SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store"),
        ))
        .with_state(state)
}
