//! Modelo de dominio de Inmobilus.
//!
//! Todo dato de administración pertenece a una inmobiliaria ([`AgencyId`]).
//! Las capas superiores (servidor y base de datos) deben filtrar siempre por
//! ese identificador: este crate no hace consultas, solo define los tipos y
//! las reglas de negocio puras (alertas, puntaje y comparación de precios).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(AgencyId);
id_type!(OwnerId);
id_type!(PropertyId);

/// Pesos colombianos, sin decimales.
pub type Cop = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceKind {
    Agua,
    Luz,
    Gas,
    Internet,
}

impl ServiceKind {
    pub const ALL: [ServiceKind; 4] = [Self::Agua, Self::Luz, Self::Gas, Self::Internet];

    pub fn label(self) -> &'static str {
        match self {
            Self::Agua => "Agua",
            Self::Luz => "Luz",
            Self::Gas => "Gas",
            Self::Internet => "Internet",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    AlDia,
    PorVencer,
    Vencido,
    /// El inquilino envió el soporte de pago; la inmobiliaria debe confirmarlo.
    /// El inquilino nunca marca un pago como hecho.
    EnRevision,
    NoAplica,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceBill {
    pub status: ServiceStatus,
    /// Valor de la factura del mes.
    pub amount: Cop,
    /// Día del mes en que vence (1 a 31).
    pub due_day: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Bueno,
    Regular,
    NecesitaReparacion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PredialStatus {
    AlDia,
    Pendiente,
    Mora,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyKind {
    Apartamento,
    Casa,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owner {
    pub id: OwnerId,
    pub agency_id: AgencyId,
    pub name: String,
}

/// Registro del historial del inmueble (entregas, revisiones, reportes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Fecha en formato AAAA-MM-DD.
    pub date: String,
    pub title: String,
    pub condition: Condition,
    /// Clave de la foto en el almacenamiento de archivos, si hay.
    pub photo_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Property {
    pub id: PropertyId,
    pub agency_id: AgencyId,
    pub owner_id: OwnerId,
    pub kind: PropertyKind,
    pub address: String,
    pub neighborhood: String,
    pub city: String,
    /// Nombre del inquilino; `None` si está desocupado.
    pub tenant: Option<String>,
    pub rent: Cop,
    pub services: BTreeMap<ServiceKind, ServiceBill>,
    pub condition: Condition,
    pub predial: PredialStatus,
    pub notes: String,
    pub history: Vec<HistoryEntry>,
}

impl Property {
    pub fn is_rented(&self) -> bool {
        self.tenant.is_some()
    }

    pub fn has_service(&self, status: ServiceStatus) -> bool {
        self.services.values().any(|s| s.status == status)
    }

    /// Puntaje de 0 a 100: servicios 50 %, estado 30 %, predial 20 %.
    pub fn score(&self) -> u8 {
        let applicable: Vec<_> = self
            .services
            .values()
            .filter(|s| s.status != ServiceStatus::NoAplica)
            .collect();
        let services = if applicable.is_empty() {
            1.0
        } else {
            applicable
                .iter()
                .map(|s| match s.status {
                    ServiceStatus::AlDia => 1.0,
                    ServiceStatus::PorVencer | ServiceStatus::EnRevision => 0.5,
                    _ => 0.0,
                })
                .sum::<f64>()
                / applicable.len() as f64
        };
        let condition = match self.condition {
            Condition::Bueno => 1.0,
            Condition::Regular => 0.5,
            Condition::NecesitaReparacion => 0.0,
        };
        let predial = match self.predial {
            PredialStatus::AlDia => 1.0,
            PredialStatus::Pendiente => 0.5,
            PredialStatus::Mora => 0.0,
        };
        ((services * 0.5 + condition * 0.3 + predial * 0.2) * 100.0).round() as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Urgente,
    Critica,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AlertKind {
    ServicioVencido { service: ServiceKind, amount: Cop },
    ServicioPorVencer { service: ServiceKind, due_day: u8 },
    SoporteEnRevision { service: ServiceKind, amount: Cop },
    PredialPendiente,
    PredialEnMora,
    NecesitaReparacion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    pub property_id: PropertyId,
    pub severity: Severity,
    pub kind: AlertKind,
}

/// Pendientes de una cartera, de lo más grave a lo menos grave.
///
/// Los servicios solo cuentan para inmuebles arrendados: uno desocupado
/// no tiene inquilino a quien recordarle el pago.
pub fn alerts(properties: &[Property]) -> Vec<Alert> {
    let mut out = Vec::new();
    for p in properties {
        if p.is_rented() {
            for (kind, bill) in &p.services {
                let alert = match bill.status {
                    ServiceStatus::Vencido => Some((
                        Severity::Critica,
                        AlertKind::ServicioVencido { service: *kind, amount: bill.amount },
                    )),
                    ServiceStatus::PorVencer => Some((
                        Severity::Info,
                        AlertKind::ServicioPorVencer { service: *kind, due_day: bill.due_day },
                    )),
                    ServiceStatus::EnRevision => Some((
                        Severity::Urgente,
                        AlertKind::SoporteEnRevision { service: *kind, amount: bill.amount },
                    )),
                    _ => None,
                };
                if let Some((severity, kind)) = alert {
                    out.push(Alert { property_id: p.id, severity, kind });
                }
            }
        }
        match p.predial {
            PredialStatus::Mora => out.push(Alert {
                property_id: p.id,
                severity: Severity::Urgente,
                kind: AlertKind::PredialEnMora,
            }),
            PredialStatus::Pendiente => out.push(Alert {
                property_id: p.id,
                severity: Severity::Info,
                kind: AlertKind::PredialPendiente,
            }),
            PredialStatus::AlDia => {}
        }
        if p.condition == Condition::NecesitaReparacion {
            out.push(Alert {
                property_id: p.id,
                severity: Severity::Urgente,
                kind: AlertKind::NecesitaReparacion,
            });
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.severity));
    out
}

/// Lo que una inmobiliaria publica de una vivienda. Solo datos públicos:
/// nunca inquilinos, pagos ni predial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicOffer {
    pub agency_name: String,
    pub rent: Cop,
    pub admin_fee: Cop,
    /// Depósito expresado en cánones (0 si se usa póliza).
    pub deposit_months: u8,
    pub screening_fee: Cop,
    pub note: String,
}

impl PublicOffer {
    /// Lo que se paga cada mes: canon más administración.
    pub fn monthly(&self) -> Cop {
        self.rent + self.admin_fee
    }

    /// Lo que se paga para entrar: primer mes, depósito y estudio.
    pub fn move_in(&self) -> Cop {
        self.monthly() + self.rent * self.deposit_months as Cop + self.screening_fee
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    pub kind: PropertyKind,
    pub neighborhood: String,
    pub city: String,
    pub area_m2: u16,
    pub bedrooms: u8,
    pub offers: Vec<PublicOffer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    /// Ofertas de la más barata al mes a la más cara.
    pub offers: Vec<PublicOffer>,
    pub cheapest_monthly: Option<usize>,
    pub cheapest_move_in: Option<usize>,
}

pub fn compare(listing: &Listing) -> Comparison {
    let mut offers = listing.offers.clone();
    offers.sort_by_key(|o| o.monthly());
    let cheapest_monthly = (!offers.is_empty()).then_some(0);
    let cheapest_move_in = offers
        .iter()
        .enumerate()
        .min_by_key(|(_, o)| o.move_in())
        .map(|(i, _)| i);
    Comparison { offers, cheapest_monthly, cheapest_move_in }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bill(status: ServiceStatus) -> ServiceBill {
        ServiceBill { status, amount: 100_000, due_day: 10 }
    }

    fn property(tenant: Option<&str>, statuses: [ServiceStatus; 4]) -> Property {
        Property {
            id: PropertyId::new(),
            agency_id: AgencyId::new(),
            owner_id: OwnerId::new(),
            kind: PropertyKind::Apartamento,
            address: "Cl 1 # 2-3".into(),
            neighborhood: "Chapinero".into(),
            city: "Bogotá".into(),
            tenant: tenant.map(Into::into),
            rent: 2_000_000,
            services: ServiceKind::ALL.into_iter().zip(statuses.map(bill)).collect(),
            condition: Condition::Bueno,
            predial: PredialStatus::AlDia,
            notes: String::new(),
            history: vec![],
        }
    }

    use ServiceStatus::*;

    #[test]
    fn puntaje_perfecto_y_peor() {
        let mut p = property(Some("Ana"), [AlDia; 4]);
        assert_eq!(p.score(), 100);
        p.services.values_mut().for_each(|s| s.status = Vencido);
        p.condition = Condition::NecesitaReparacion;
        p.predial = PredialStatus::Mora;
        assert_eq!(p.score(), 0);
    }

    #[test]
    fn puntaje_ignora_servicios_que_no_aplican() {
        let p = property(Some("Ana"), [AlDia, AlDia, NoAplica, NoAplica]);
        assert_eq!(p.score(), 100);
    }

    #[test]
    fn alertas_ordenadas_por_gravedad() {
        let mut p = property(Some("Ana"), [PorVencer, Vencido, AlDia, AlDia]);
        p.predial = PredialStatus::Mora;
        let a = alerts(&[p]);
        assert_eq!(a.len(), 3);
        assert_eq!(a[0].severity, Severity::Critica);
        assert_eq!(a[1].kind, AlertKind::PredialEnMora);
        assert_eq!(a[2].severity, Severity::Info);
    }

    #[test]
    fn desocupado_no_genera_alertas_de_servicios() {
        let p = property(None, [Vencido; 4]);
        assert!(alerts(&[p]).is_empty());
    }

    #[test]
    fn comparacion_de_precios() {
        let offer = |name: &str, rent, months, fee| PublicOffer {
            agency_name: name.into(),
            rent,
            admin_fee: 300_000,
            deposit_months: months,
            screening_fee: fee,
            note: String::new(),
        };
        let listing = Listing {
            kind: PropertyKind::Apartamento,
            neighborhood: "Chapinero Alto".into(),
            city: "Bogotá".into(),
            area_m2: 52,
            bedrooms: 2,
            offers: vec![
                offer("Casa Clara", 2_950_000, 0, 150_000),
                offer("Habitar", 2_800_000, 2, 90_000),
                offer("Los Andes", 2_880_000, 1, 120_000),
            ],
        };
        let c = compare(&listing);
        assert_eq!(c.offers[0].agency_name, "Habitar");
        assert_eq!(c.offers[0].monthly(), 3_100_000);
        assert_eq!(c.offers[0].move_in(), 8_790_000);
        assert_eq!(c.cheapest_monthly, Some(0));
        assert_eq!(c.offers[c.cheapest_move_in.unwrap()].agency_name, "Casa Clara");
    }

    #[test]
    fn soporte_en_revision_es_urgente_y_vale_medio() {
        let p = property(Some("Ana"), [EnRevision, AlDia, AlDia, AlDia]);
        let a = alerts(std::slice::from_ref(&p));
        assert_eq!(a[0].severity, Severity::Urgente);
        assert!(matches!(a[0].kind, AlertKind::SoporteEnRevision { service: ServiceKind::Agua, .. }));
        assert_eq!(p.score(), 94);
    }

    #[test]
    fn json_usa_nombres_en_espanol() {
        let json = serde_json::to_string(&ServiceStatus::PorVencer).unwrap();
        assert_eq!(json, "\"por_vencer\"");
    }
}
