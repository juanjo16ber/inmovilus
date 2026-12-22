//! Datos de ejemplo para desarrollo: dos inmobiliarias con su cartera.

use inmobilus_core::{
    AgencyId, Condition, Listing, Owner, OwnerId, PredialStatus, Property, PropertyId, PropertyKind,
    PublicOffer, ServiceBill, ServiceKind, ServiceStatus,
};
use uuid::Uuid;

use crate::{Role, Session, Store};

pub struct Demo {
    pub los_andes: AgencyId,
    pub habitar: AgencyId,
    pub token_los_andes: String,
    pub token_habitar: String,
    pub token_inquilino: String,
}

fn services(s: [(ServiceStatus, u64, u8); 4]) -> std::collections::BTreeMap<ServiceKind, ServiceBill> {
    ServiceKind::ALL
        .into_iter()
        .zip(s.map(|(status, amount, due_day)| ServiceBill { status, amount, due_day }))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn prop(
    agency: AgencyId,
    owner: OwnerId,
    kind: PropertyKind,
    address: &str,
    neighborhood: &str,
    city: &str,
    tenant: Option<&str>,
    rent: u64,
    s: [(ServiceStatus, u64, u8); 4],
    condition: Condition,
    predial: PredialStatus,
) -> Property {
    Property {
        id: PropertyId::new(),
        agency_id: agency,
        owner_id: owner,
        kind,
        address: address.into(),
        neighborhood: neighborhood.into(),
        city: city.into(),
        tenant: tenant.map(Into::into),
        rent,
        services: services(s),
        condition,
        predial,
        notes: String::new(),
        history: vec![],
    }
}

/// Llena el almacenamiento con datos de ejemplo y devuelve tokens de prueba.
pub fn seed(store: &Store) -> Demo {
    use Condition::*;
    use PropertyKind::*;
    use ServiceStatus::*;

    let los_andes = AgencyId::new();
    let habitar = AgencyId::new();
    let (sabana, marta, carlos) = (OwnerId::new(), OwnerId::new(), OwnerId::new());
    store.insert_agency(los_andes, "Inmobiliaria Los Andes");
    store.insert_agency(habitar, "Habitar Propiedades");
    for (id, agency_id, name) in [
        (sabana, los_andes, "Inversiones Sabana S.A.S."),
        (marta, los_andes, "Marta Gómez"),
        (carlos, habitar, "Carlos Restrepo"),
    ] {
        store.insert_owner(Owner { id, agency_id, name: name.into() });
    }
    let mut laura = None;

    for p in [
        prop(los_andes, sabana, Apartamento, "Cra 15 # 85-20, apto 502", "Chicó", "Bogotá", Some("Laura Pérez"), 2_800_000,
            [(AlDia, 92_000, 5), (AlDia, 138_000, 12), (PorVencer, 41_000, 22), (AlDia, 99_000, 15)], Bueno, PredialStatus::AlDia),
        prop(los_andes, sabana, Apartamento, "Cl 53 # 24-10, apto 301", "Galerías", "Bogotá", Some("Andrés Molina"), 1_900_000,
            [(Vencido, 78_000, 5), (AlDia, 121_000, 12), (AlDia, 36_000, 22), (Vencido, 89_000, 15)], Regular, PredialStatus::AlDia),
        prop(los_andes, marta, Casa, "Cl 10 # 32-15", "Laureles", "Medellín", Some("Julián Cardona"), 2_600_000,
            [(AlDia, 110_000, 8), (Vencido, 175_000, 20), (Vencido, 55_000, 18), (AlDia, 95_000, 10)], Regular, PredialStatus::Mora),
        prop(habitar, carlos, Apartamento, "Cl 5 # 38-20, apto 203", "San Fernando", "Cali", Some("Diana Ospina"), 1_500_000,
            [(AlDia, 70_000, 6), (AlDia, 160_000, 14), (AlDia, 28_000, 24), (PorVencer, 85_000, 21)], Bueno, PredialStatus::AlDia),
        prop(habitar, carlos, Casa, "Cra 66 # 9-40", "El Limonar", "Cali", None, 2_000_000,
            [(AlDia, 20_000, 6), (AlDia, 18_000, 14), (NoAplica, 0, 0), (NoAplica, 0, 0)], NecesitaReparacion, PredialStatus::Mora),
    ] {
        if p.tenant.as_deref() == Some("Laura Pérez") {
            laura = Some(p.id);
        }
        store.insert_property(p);
    }

    let offer = |agency: &str, rent, months, fee, note: &str| PublicOffer {
        agency_name: agency.into(),
        rent,
        admin_fee: 300_000,
        deposit_months: months,
        screening_fee: fee,
        note: note.into(),
    };
    store.insert_listing(Listing {
        kind: Apartamento,
        neighborhood: "Chapinero Alto".into(),
        city: "Bogotá".into(),
        area_m2: 52,
        bedrooms: 2,
        offers: vec![
            offer("Habitar Propiedades", 2_800_000, 2, 90_000, "Sin parqueadero"),
            offer("Inmobiliaria Los Andes", 2_880_000, 1, 120_000, "Parqueadero incluido"),
            offer("Casa Clara Inmobiliaria", 2_950_000, 0, 150_000, "Póliza en vez de depósito"),
        ],
    });

    let token = || Uuid::new_v4().simple().to_string();
    let demo = Demo {
        los_andes,
        habitar,
        token_los_andes: token(),
        token_habitar: token(),
        token_inquilino: token(),
    };
    store.insert_session(demo.token_los_andes.clone(), Session { agency_id: los_andes, role: Role::Agente, property_id: None });
    store.insert_session(demo.token_habitar.clone(), Session { agency_id: habitar, role: Role::Agente, property_id: None });
    store.insert_session(demo.token_inquilino.clone(), Session { agency_id: los_andes, role: Role::Inquilino, property_id: laura });
    store.insert_demo_login("los_andes", &demo.token_los_andes);
    store.insert_demo_login("habitar", &demo.token_habitar);
    store.insert_demo_login("inquilina", &demo.token_inquilino);
    demo
}
