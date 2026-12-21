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
use axum::routing::{get, put};
use axum::{Json, Router};
use inmovilus_core::{
    alerts, compare, AgencyId, Alert, Comparison, Listing, Property, PropertyId, ServiceKind,
    ServiceStatus,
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
}

#[derive(Default)]
pub struct Store {
    properties: RwLock<Vec<Property>>,
    listings: RwLock<Vec<Listing>>,
    /// Token de sesión → sesión. En producción: tokens firmados o una tabla
    /// de sesiones con expiración, nunca tokens en texto plano en la base.
    sessions: RwLock<HashMap<String, Session>>,
}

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

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/properties", get(list_properties))
        .route("/api/properties/{id}", get(get_property))
        .route("/api/properties/{id}/services/{kind}", put(put_service))
        .route("/api/alerts", get(get_alerts))
        .route("/api/public/compare", get(public_compare))
        .with_state(state)
}
