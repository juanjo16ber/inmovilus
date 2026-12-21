//! Inmovilus: una sola app en Dioxus para la web, el computador y el celular.
//! Toda la seguridad la decide el servidor; la app solo muestra lo que recibe.

mod api;
mod ui;

use dioxus::prelude::*;
use inmovilus_core::{
    Alert, AlertKind, Condition, PredialStatus, Property, ServiceKind, ServiceStatus, Severity,
};

use api::{ApiError, Me, Role};
use ui::*;

const CSS: Asset = asset!("/assets/app.css");

fn main() {
    dioxus::launch(App);
}

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
enum Route {
    #[route("/")]
    Raiz {},
    #[route("/entrar")]
    Entrar {},
    #[route("/comparar")]
    Comparar {},
    #[layout(Marco)]
        #[route("/inicio")]
        Inicio {},
        #[route("/arriendos")]
        Arriendos {},
        #[route("/propietarios")]
        Propietarios {},
        #[route("/alertas")]
        Alertas {},
        #[route("/inmuebles/:id")]
        Inmueble { id: String },
        #[route("/mi-arriendo")]
        MiArriendo {},
        #[route("/servicios")]
        Servicios {},
        #[route("/reportar")]
        Reportar {},
        #[route("/historial")]
        Historial {},
    #[end_layout]
    #[route("/:..resto")]
    NoEncontrada { resto: Vec<String> },
}

/// Quién está dentro (lo dice el servidor, no la app).
static YO: GlobalSignal<Option<Me>> = Signal::global(|| None);
/// Se incrementa tras cada cambio para volver a pedir los datos.
static VERSION: GlobalSignal<u32> = Signal::global(|| 0);
/// Mensaje temporal con opción de deshacer.
static AVISO: GlobalSignal<Option<Aviso>> = Signal::global(|| None);

#[derive(Clone, PartialEq)]
struct Aviso {
    texto: String,
    deshacer: Option<(String, ServiceKind, ServiceStatus)>,
}

fn avisar(texto: impl Into<String>) {
    *AVISO.write() = Some(Aviso { texto: texto.into(), deshacer: None });
}
fn recargar() {
    *VERSION.write() += 1;
}

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: CSS }
        Router::<Route> {}
    }
}

#[component]
fn Raiz() -> Element {
    let nav = navigator();
    use_effect(move || {
        nav.replace(if api::token().is_some() { Route::Inicio {} } else { Route::Entrar {} });
    });
    rsx! {}
}

#[component]
fn NoEncontrada(resto: Vec<String>) -> Element {
    rsx! {
        main { class: "solo",
            div { class: "vacio-g",
                Logo {}
                h1 { "No encontrado" }
                p { "Esta página no existe o no tienes acceso a ella." }
                Link { class: "btn", to: Route::Raiz {}, "Volver al inicio" }
            }
        }
    }
}

// ---------- Entrar ----------

#[component]
fn Entrar() -> Element {
    let nav = navigator();
    let mut error = use_signal(|| None::<String>);
    let mut entrando = use_signal(|| false);
    let entrar = move |perfil: &'static str| {
        spawn(async move {
            entrando.set(true);
            match api::demo_login(perfil).await {
                Ok(()) => {
                    *YO.write() = api::me().await.ok();
                    let destino = match YO.read().as_ref().map(|m| m.role) {
                        Some(Role::Inquilino) => Route::MiArriendo {},
                        _ => Route::Inicio {},
                    };
                    nav.replace(destino);
                }
                Err(ApiError::NoEncontrado) => error.set(Some("La entrada de demostración no está activa. El inicio de sesión con passkey llega en la siguiente versión.".into())),
                Err(e) => error.set(Some(e.to_string())),
            }
            entrando.set(false);
        });
    };
    let perfiles: [(&str, &str, &str); 3] = [
        ("los_andes", "Agente de Inmobiliaria Los Andes", "Agente"),
        ("habitar", "Agente de Habitar Propiedades", "Agente"),
        ("inquilina", "Laura Pérez", "Inquilina"),
    ];
    rsx! {
        main { class: "entrar",
            section { class: "ent-arte",
                Art { kind: inmovilus_core::PropertyKind::Apartamento, seed: "entrar".to_string() }
                div { class: "ent-txt",
                    span { class: "marca", Logo {} "Inmovilus" }
                    p { "Arriendos al día: servicios, estado de cada inmueble y predial, en un solo lugar." }
                }
            }
            section { class: "ent-form",
                h1 { "Entrar" }
                p { class: "mute", "Demostración: elige con quién entrar. En la versión final se entra con passkey y el rol lo asigna el servidor." }
                if let Some(e) = error() { p { class: "banda bad", role: "alert", "{e}" } }
                div { class: "lista-u",
                    for (perfil, nombre, rol) in perfiles {
                        button { class: "usuario", r#type: "button", disabled: entrando(), onclick: move |_| entrar(perfil),
                            span { class: "av {color_of(nombre)}", "{initials(nombre)}" }
                            span { b { "{nombre}" } small { "{rol}" } }
                            Icon { n: "next" }
                        }
                    }
                }
                Link { class: "btn g", to: Route::Comparar {}, Icon { n: "search" } "Buscar vivienda y comparar precios" }
            }
        }
    }
}

// ---------- Marco: barra lateral (computador) y barra inferior (celular) ----------

#[component]
fn Marco() -> Element {
    let nav = navigator();
    let route = use_route::<Route>();
    // Sin sesión no se entra. Los datos igual los protege el servidor.
    let yo = use_resource(move || async move {
        if api::token().is_none() {
            return Err(ApiError::NoAutorizado);
        }
        if let Some(m) = YO.peek().clone() {
            return Ok(m);
        }
        let m = api::me().await?;
        *YO.write() = Some(m.clone());
        Ok(m)
    });
    let alertas = use_resource(move || async move {
        let _ = VERSION();
        match YO().map(|m| m.role) {
            Some(Role::Agente) => api::alerts().await.map(|a| a.iter().filter(|x| x.severity >= Severity::Urgente).count()).unwrap_or(0),
            _ => 0,
        }
    });
    let me = match &*yo.read() {
        None => return rsx! { main { class: "solo", p { class: "mute", "Cargando…" } } },
        Some(Err(_)) => {
            nav.replace(Route::Entrar {});
            return rsx! {};
        }
        Some(Ok(m)) => m.clone(),
    };
    // Cada rol solo ve sus secciones.
    let agente_en_inquilino = me.role == Role::Agente && matches!(route, Route::MiArriendo {} | Route::Servicios {} | Route::Reportar {} | Route::Historial {});
    let inquilino_en_agente = me.role == Role::Inquilino && !matches!(route, Route::MiArriendo {} | Route::Servicios {} | Route::Reportar {} | Route::Historial {});
    if agente_en_inquilino {
        nav.replace(Route::Inicio {});
    }
    if inquilino_en_agente {
        nav.replace(Route::MiArriendo {});
    }
    let items: Vec<(Route, &str, &str)> = match me.role {
        Role::Agente => vec![(Route::Inicio {}, "Inicio", "home"), (Route::Arriendos {}, "Arriendos", "key"), (Route::Propietarios {}, "Propietarios", "build"), (Route::Alertas {}, "Alertas", "bell")],
        Role::Inquilino => vec![(Route::MiArriendo {}, "Mi arriendo", "home"), (Route::Servicios {}, "Servicios", "agua"), (Route::Reportar {}, "Reportar", "tool"), (Route::Historial {}, "Historial", "cam")],
    };
    let activo = |r: &Route| match (&route, r) {
        (Route::Inmueble { .. }, Route::Arriendos {}) => true,
        (a, b) => a == b,
    };
    let urg = alertas().unwrap_or(0);
    let rol = if me.role == Role::Agente { "Agente" } else { "Inquilino" };
    let salir = move |_| {
        api::set_token(None);
        *YO.write() = None;
        nav.replace(Route::Entrar {});
    };
    let enlaces = items.iter().map(|(r, t, i)| {
        let es = activo(r);
        let alerta = *t == "Alertas" && urg > 0;
        rsx! {
            Link { to: r.clone(), "aria-current": if es { "page" } else { "false" },
                Icon { n: i } span { "{t}" }
                if alerta { span { class: "n", "{urg}" } }
            }
        }
    }).collect::<Vec<_>>();
    rsx! {
        a { class: "saltar", href: "#contenido", "Saltar al contenido" }
        div { class: "app",
            aside { class: "lado",
                Link { class: "marca", to: Route::Raiz {}, Logo {} "Inmovilus" }
                nav { class: "nav", "aria-label": "Secciones", {enlaces.iter().cloned()} }
                Link { class: "nav-ext", to: Route::Comparar {}, Icon { n: "search" } span { "Comparar precios" } }
                div { class: "cuenta",
                    div { class: "yo",
                        span { class: "av {color_of(&me.agency_name)}", "{initials(&me.agency_name)}" }
                        div { b { "{me.agency_name}" } small { "{rol}" } }
                    }
                    button { class: "salir", r#type: "button", onclick: salir, Icon { n: "out" } "Salir" }
                }
            }
            div { class: "col",
                header { class: "arriba",
                    Link { class: "marca", to: Route::Raiz {}, Logo {} "Inmovilus" }
                    button { class: "icono", r#type: "button", "aria-label": "Salir", onclick: salir, Icon { n: "out" } }
                }
                div { class: "aisla", Icon { n: "lock" } span { b { "{me.agency_name}" } " · Solo ves los datos de tu inmobiliaria." } }
                main { id: "contenido",
                    AvisoBarra {}
                    Outlet::<Route> {}
                    p { class: "pie", "Datos de ejemplo, inventados. Los recordatorios son simulados: no se envía nada." }
                }
            }
        }
        nav { class: "barra", "aria-label": "Secciones", {enlaces.into_iter()} }
    }
}

#[component]
fn AvisoBarra() -> Element {
    let Some(a) = AVISO() else { return rsx! {} };
    let deshacer = a.deshacer.clone();
    rsx! {
        div { class: "aviso", role: "status",
            Icon { n: "check" }
            span { "{a.texto}" }
            if let Some((id, k, previo)) = deshacer {
                button { class: "btn s lin", r#type: "button",
                    onclick: move |_| {
                        let id = id.clone();
                        spawn(async move {
                            match api::set_service(&id, k, previo).await {
                                Ok(_) => avisar("Cambio deshecho"),
                                Err(e) => avisar(e.to_string()),
                            }
                            recargar();
                        });
                    },
                    "Deshacer"
                }
            }
            button { class: "btn s lin", r#type: "button", "aria-label": "Cerrar aviso", onclick: move |_| *AVISO.write() = None, Icon { n: "x" } }
        }
    }
}

/// Muestra carga, error o el contenido de un recurso.
macro_rules! cargar {
    ($res:expr, $v:ident => $body:expr) => {{
        let guardia = $res.read();
        let salida: Element = match &*guardia {
            None => rsx! { p { class: "mute", "Cargando…" } },
            Some(Err(ApiError::NoAutorizado)) => {
                navigator().replace(Route::Entrar {});
                rsx! {}
            }
            Some(Err(e)) => rsx! { div { class: "vacio borde", role: "alert", "{e}" } },
            Some(Ok($v)) => $body,
        };
        drop(guardia);
        salida
    }};
}

// ---------- Acciones ----------

fn marcar_pagado(p: &Property, k: ServiceKind) {
    let id = p.id.to_string();
    let previo = p.services.get(&k).map(|b| b.status).unwrap_or(ServiceStatus::PorVencer);
    spawn(async move {
        match api::set_service(&id, k, ServiceStatus::AlDia).await {
            Ok(_) => *AVISO.write() = Some(Aviso { texto: format!("{} marcado como pagado", k.label()), deshacer: Some((id, k, previo)) }),
            Err(e) => avisar(e.to_string()),
        }
        recargar();
    });
}

fn cambiar(id: String, cambio: api::Cambio, texto: &'static str) {
    spawn(async move {
        match api::patch_property(&id, &cambio).await {
            Ok(_) => avisar(texto),
            Err(e) => avisar(e.to_string()),
        }
        recargar();
    });
}

// ---------- Agente ----------

fn datos_agente() -> Resource<Result<(Vec<Property>, Vec<Alert>), ApiError>> {
    use_resource(move || async move {
        let _ = VERSION();
        let p = api::properties().await?;
        let a = api::alerts().await?;
        Ok((p, a))
    })
}

#[component]
fn Kpi(class: &'static str, valor: String, texto: &'static str, to: Route) -> Element {
    rsx! { Link { class: "kpi {class}", to, span { "{texto}" } b { "{valor}" } } }
}

#[component]
fn Inicio() -> Element {
    let datos = datos_agente();
    cargar!(datos, d => {
        let (props, alertas) = d;
        let urg = alertas.iter().filter(|a| a.severity >= Severity::Urgente).count();
        let arr: Vec<_> = props.iter().filter(|p| p.is_rented()).collect();
        let al_dia = arr.iter().filter(|p| !p.services.values().any(|s| owes(s.status))).count();
        let vencidos = alertas.iter().filter(|a| matches!(a.kind, AlertKind::ServicioVencido { .. })).count();
        let prediales = props.iter().filter(|p| p.predial != PredialStatus::AlDia).count();
        let canon: u64 = arr.iter().map(|p| p.rent).sum();
        let mut peores: Vec<_> = props.iter().collect();
        peores.sort_by_key(|p| p.score());
        let canon_txt = format!("$ {:.1} M", canon as f64 / 1e6).replace('.', ",");
        rsx! {
            section { class: "hola",
                h1 { if urg > 0 { "{urg} pendientes urgentes" } else { "Todo está al día" } }
                p { "{props.len()} inmuebles · {arr.len()} arrendados" }
            }
            div { class: "kpis",
                Kpi { class: "", valor: canon_txt, texto: "Canon mensual", to: Route::Arriendos {} }
                Kpi { class: "ok", valor: format!("{al_dia} de {}", arr.len()), texto: "Servicios al día", to: Route::Arriendos {} }
                Kpi { class: "bad", valor: vencidos.to_string(), texto: "Servicios vencidos", to: Route::Alertas {} }
                Kpi { class: "warn", valor: prediales.to_string(), texto: "Prediales por pagar", to: Route::Propietarios {} }
            }
            div { class: "dos",
                section {
                    div { class: "sect", h2 { "Para hoy" } Link { class: "mas", to: Route::Alertas {}, "Ver todo" Icon { n: "next" } } }
                    Bandeja { inmuebles: props.clone(), alertas: alertas.iter().take(5).cloned().collect::<Vec<_>>() }
                }
                section {
                    div { class: "sect", h2 { "Requieren atención" } Link { class: "mas", to: Route::Arriendos {}, "Ver arriendos" Icon { n: "next" } } }
                    div { class: "tarjetas una", for p in peores.into_iter().take(2) { Tarjeta { key: "{p.id}", p: p.clone() } } }
                }
            }
        }
    })
}

#[component]
fn Bandeja(inmuebles: Vec<Property>, alertas: Vec<Alert>) -> Element {
    if alertas.is_empty() {
        return rsx! { div { class: "caja vacio", span { class: "gran", Icon { n: "check" } } b { "Todo al día" } p { "No hay pendientes." } } };
    }
    rsx! {
        div { class: "caja bandeja",
            for a in alertas {
                if let Some(p) = inmuebles.iter().find(|p| p.id == a.property_id) {
                    FilaAlerta { p: p.clone(), a: a.clone() }
                }
            }
        }
    }
}

#[component]
fn FilaAlerta(p: Property, a: Alert) -> Element {
    let inq = p.tenant.clone().unwrap_or_default();
    let (icono, clase, titulo, detalle): (&str, &str, String, String) = match &a.kind {
        AlertKind::ServicioVencido { service, amount } => (svc_icon(*service), "bad", format!("{} vencido · {}", service.label(), pesos(*amount)), format!("{} · {inq}", name(&p))),
        AlertKind::SoporteEnRevision { service, amount } => (svc_icon(*service), "warn", format!("{}: confirmar soporte · {}", service.label(), pesos(*amount)), format!("{} · {inq}", name(&p))),
        AlertKind::ServicioPorVencer { service, due_day } => (svc_icon(*service), "warn", format!("{} vence el día {due_day}", service.label()), format!("{} · {inq}", name(&p))),
        AlertKind::PredialEnMora => ("doc", "bad", "Predial en mora".into(), name(&p)),
        AlertKind::PredialPendiente => ("doc", "warn", "Predial pendiente".into(), name(&p)),
        AlertKind::NecesitaReparacion => ("tool", "bad", "Necesita reparación".into(), if p.notes.is_empty() { name(&p) } else { format!("{} · {}", name(&p), p.notes) }),
    };
    let id = p.id.to_string();
    let pc = p.clone();
    rsx! {
        div { class: "tarea",
            span { class: "ic {clase}", Icon { n: icono } }
            Link { class: "t-txt", to: Route::Inmueble { id: id.clone() }, b { "{titulo}" } small { "{detalle}" } }
            div { class: "acts",
                match a.kind {
                    AlertKind::ServicioVencido { service, .. } | AlertKind::ServicioPorVencer { service, .. } | AlertKind::SoporteEnRevision { service, .. } => {
                        let confirmar = matches!(a.kind, AlertKind::SoporteEnRevision { .. });
                        let nombre = inq.clone();
                        rsx! {
                            button { class: "btn s", r#type: "button", onclick: move |_| marcar_pagado(&pc, service), Icon { n: "check" } if confirmar { "Confirmar" } else { "Pagado" } }
                            button { class: "btn s g", r#type: "button", onclick: move |_| avisar(format!("Recordatorio de {} para {nombre} (simulado, no se envió nada)", service.label().to_lowercase())), Icon { n: "send" } "Recordar" }
                        }
                    }
                    AlertKind::PredialEnMora | AlertKind::PredialPendiente => rsx! {
                        button { class: "btn s", r#type: "button", onclick: move |_| cambiar(id.clone(), api::Cambio { predial: Some(PredialStatus::AlDia), ..Default::default() }, "Predial marcado como pagado"), Icon { n: "check" } "Predial pagado" }
                    },
                    AlertKind::NecesitaReparacion => rsx! { Link { class: "btn s g", to: Route::Inmueble { id: id.clone() }, "Ver" } },
                }
            }
        }
    }
}

#[component]
fn Tarjeta(p: Property) -> Element {
    let seed = p.id.to_string();
    let sub = match &p.tenant {
        Some(n) => format!("{n} · {}", pesos(p.rent)),
        None => "Desocupado".into(),
    };
    rsx! {
        Link { class: "tarjeta", to: Route::Inmueble { id: seed.clone() },
            div { class: "foto",
                Art { kind: p.kind, seed: seed.clone() }
                span { class: "tag", Pill { class: cond_class(p.condition), text: cond_text(p.condition).to_string() } }
                Ring { v: p.score() }
            }
            div { class: "t-cuerpo",
                h3 { "{name(&p)}" }
                p { class: "sub", "{p.address}, {p.city}" }
                p { class: "sub", "{sub}" }
                ul { class: "puntos", "aria-label": "Servicios",
                    for (k, b) in p.services.iter() {
                        li { class: "punto {svc_class(b.status)}", title: "{k.label()}: {svc_text(b.status)}",
                            Icon { n: svc_icon(*k) } span { "{k.label()}" } span { class: "sr", ": {svc_text(b.status)}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Arriendos() -> Element {
    let datos = datos_agente();
    let mut q = use_signal(String::new);
    let mut filtro = use_signal(|| "todos");
    cargar!(datos, d => {
        let (props, _) = d;
        let ql = q().trim().to_lowercase();
        let total = props.iter().filter(|p| p.is_rented()).count();
        let mut l: Vec<_> = props.iter().filter(|p| p.is_rented())
            .filter(|p| ql.is_empty() || format!("{} {} {} {}", p.address, p.neighborhood, p.city, p.tenant.as_deref().unwrap_or("")).to_lowercase().contains(&ql))
            .filter(|p| match filtro() {
                "vencido" => p.has_service(ServiceStatus::Vencido),
                "pendiente" => p.has_service(ServiceStatus::PorVencer) || p.has_service(ServiceStatus::EnRevision),
                "estado" => p.condition != Condition::Bueno,
                _ => true,
            }).collect();
        l.sort_by_key(|p| p.score());
        rsx! {
            section { class: "hola", h1 { "Arriendos" } p { "{total} arrendados. Primero los que más atención necesitan." } }
            div { class: "buscar", role: "search",
                label { class: "sr", r#for: "q", "Buscar" }
                input { id: "q", r#type: "search", value: "{q}", maxlength: 80, autocomplete: "off", placeholder: "Dirección, barrio o inquilino", oninput: move |e| q.set(e.value()) }
            }
            nav { class: "chips", "aria-label": "Filtros",
                for (k, t) in [("todos", "Todos"), ("vencido", "Vencidos"), ("pendiente", "Por vencer"), ("estado", "Por arreglar")] {
                    button { class: "chip", r#type: "button", "aria-pressed": if filtro() == k { "true" } else { "false" }, onclick: move |_| filtro.set(k), "{t}" }
                }
            }
            if l.is_empty() {
                div { class: "vacio borde", "Ningún arriendo coincide. "
                    button { class: "btn s g", r#type: "button", onclick: move |_| { q.set(String::new()); filtro.set("todos"); }, "Quitar filtros" }
                }
            } else {
                div { class: "tarjetas", for p in l { Tarjeta { key: "{p.id}", p: p.clone() } } }
            }
        }
    })
}

#[component]
fn Propietarios() -> Element {
    let datos = use_resource(move || async move {
        let _ = VERSION();
        Ok::<_, ApiError>((api::properties().await?, api::owners().await?))
    });
    let mut filtro = use_signal(|| "todos");
    cargar!(datos, d => {
        let (props, owners) = d;
        let grupos: Vec<_> = owners.iter()
            .map(|o| (o, props.iter().filter(|p| p.owner_id == o.id).collect::<Vec<_>>()))
            .filter(|(_, l)| !l.is_empty())
            .filter(|(_, l)| match filtro() {
                "mora" => l.iter().any(|p| p.predial != PredialStatus::AlDia),
                "estado" => l.iter().any(|p| p.condition != Condition::Bueno),
                _ => true,
            }).collect();
        let al_dia = props.iter().filter(|p| p.predial == PredialStatus::AlDia).count();
        rsx! {
            section { class: "hola", h1 { "Propietarios" } p { "{owners.len()} propietarios · {props.len()} inmuebles · {al_dia} con predial al día" } }
            nav { class: "chips", "aria-label": "Filtros",
                for (k, t) in [("todos", "Todos"), ("mora", "Predial atrasado"), ("estado", "Por arreglar")] {
                    button { class: "chip", r#type: "button", "aria-pressed": if filtro() == k { "true" } else { "false" }, onclick: move |_| filtro.set(k), "{t}" }
                }
            }
            if grupos.is_empty() { div { class: "vacio borde", "Nadie coincide con el filtro." } }
            for (o, l) in grupos {
                section { class: "caja dueno", key: "{o.id}",
                    div { class: "dueno-c",
                        span { class: "av g {color_of(&o.name)}", "{initials(&o.name)}" }
                        div { h3 { "{o.name}" } small { "{l.len()} inmuebles" } }
                        div { class: "medidores",
                            Medidor { t: "Predial al día", n: l.iter().filter(|p| p.predial == PredialStatus::AlDia).count(), de: l.len() }
                            Medidor { t: "Buen estado", n: l.iter().filter(|p| p.condition == Condition::Bueno).count(), de: l.len() }
                            Medidor { t: "Arrendados", n: l.iter().filter(|p| p.is_rented()).count(), de: l.len() }
                        }
                    }
                    ul { class: "filas",
                        for p in l {
                            li { key: "{p.id}",
                                Link { class: "fila", to: Route::Inmueble { id: p.id.to_string() },
                                    div { b { "{name(p)}" } small { "{p.address}, {p.city} · {p.tenant.as_deref().unwrap_or(\"Desocupado\")}" } }
                                    div { class: "pills",
                                        Pill { class: pred_class(p.predial), text: format!("Predial {}", pred_text(p.predial).to_lowercase()) }
                                        Pill { class: cond_class(p.condition), text: cond_text(p.condition).to_string() }
                                    }
                                    Icon { n: "next" }
                                }
                            }
                        }
                    }
                }
            }
        }
    })
}

#[component]
fn Medidor(t: &'static str, n: usize, de: usize) -> Element {
    rsx! {
        div { class: "medidor", span { "{t}" } b { "{n} de {de}" }
            meter { min: "0", max: "{de}", low: "{de as f64 * 0.5}", high: "{de as f64 * 0.99}", optimum: "{de}", value: "{n}", "{n} de {de}" }
        }
    }
}

#[component]
fn Alertas() -> Element {
    let datos = datos_agente();
    cargar!(datos, d => {
        let (props, alertas) = d;
        let (u, r): (Vec<_>, Vec<_>) = alertas.iter().cloned().partition(|a| a.severity >= Severity::Urgente);
        rsx! {
            section { class: "hola", h1 { "Alertas" } p { "Servicios vencidos o por vencer, soportes por confirmar, prediales sin pagar e inmuebles por reparar." } }
            if u.is_empty() && r.is_empty() { Bandeja { inmuebles: props.clone(), alertas: vec![] } }
            if !u.is_empty() { h2 { class: "grupo", "Urgentes " span { class: "cuenta bad", "{u.len()}" } } Bandeja { inmuebles: props.clone(), alertas: u } }
            if !r.is_empty() { h2 { class: "grupo", "Esta semana " span { class: "cuenta warn", "{r.len()}" } } Bandeja { inmuebles: props.clone(), alertas: r } }
        }
    })
}

#[component]
fn Linea(p: Property) -> Element {
    if p.history.is_empty() {
        return rsx! { p { class: "mute", "Todavía no hay registros." } };
    }
    rsx! {
        ol { class: "linea",
            for (i, e) in p.history.iter().enumerate().rev() {
                li { key: "{i}",
                    b { "{e.title}" }
                    div { class: "meta", small { "{fecha(&e.date)}" } Pill { class: cond_class(e.condition), text: cond_text(e.condition).to_string() } }
                }
            }
        }
    }
}

#[component]
fn Inmueble(id: String) -> Element {
    let id2 = id.clone();
    let datos = use_resource(move || {
        let id = id2.clone();
        async move {
            let _ = VERSION();
            api::property(&id).await
        }
    });
    cargar!(datos, p => {
        let p = p.clone();
        rsx! { Ficha { key: "{p.id}", p } }
    })
}

#[component]
fn Ficha(p: Property) -> Element {
    let mut estado = use_signal(|| p.condition);
    let mut predial = use_signal(|| p.predial);
    let mut nota = use_signal(|| p.notes.clone());
    let id = p.id.to_string();
    let rentado = p.is_rented();
    let guardar = {
        let id = id.clone();
        move |e: FormEvent| {
            e.prevent_default();
            let n = nota().trim().to_string();
            if n.chars().count() > 500 {
                avisar("Las observaciones pueden tener hasta 500 caracteres.");
                return;
            }
            cambiar(id.clone(), api::Cambio { condition: Some(estado()), predial: Some(predial()), notes: Some(n) }, "Cambios guardados");
        }
    };
    rsx! {
        Link { class: "atras", to: Route::Arriendos {}, Icon { n: "back" } "Arriendos" }
        section { class: "ficha",
            div { class: "ficha-foto", Art { kind: p.kind, seed: id.clone() } Ring { v: p.score() } }
            div { class: "ficha-txt",
                h1 { "{name(&p)}" }
                p { class: "sub", "{p.address}, {p.city}" }
                div { class: "pills",
                    Pill { class: cond_class(p.condition), text: cond_text(p.condition).to_string() }
                    Pill { class: pred_class(p.predial), text: format!("Predial {}", pred_text(p.predial).to_lowercase()) }
                }
                dl { class: "datos",
                    div { dt { if rentado { "Inquilino" } else { "Estado" } } dd { "{p.tenant.as_deref().unwrap_or(\"Desocupado\")}" } }
                    div { dt { if rentado { "Canon mensual" } else { "Canon sugerido" } } dd { "{pesos(p.rent)}" } }
                    div { dt { "Puntaje" } dd { "{p.score()} de 100" } }
                }
            }
        }
        div { class: "dos ficha-c",
            section { class: "caja",
                h2 { Icon { n: "agua" } "Servicios del mes" }
                ul { class: "servicios",
                    for (k, b) in p.services.iter() {
                        li { class: "srv {svc_class(b.status)}",
                            span { class: "srv-i", Icon { n: svc_icon(*k) } }
                            div { b { "{k.label()}" } small { if b.status == ServiceStatus::NoAplica { "No aplica" } else { "{pesos(b.amount)} · vence el día {b.due_day}" } } }
                            Pill { class: svc_class(b.status), text: svc_text(b.status).to_string() }
                            if rentado && owes(b.status) {
                                {
                                    let pc = p.clone();
                                    let k = *k;
                                    rsx! { div { class: "srv-a", button { class: "btn s", r#type: "button", onclick: move |_| marcar_pagado(&pc, k), Icon { n: "check" } if b.status == ServiceStatus::EnRevision { "Confirmar pago" } else { "Marcar pagado" } } } }
                                }
                            }
                        }
                    }
                }
            }
            section { class: "caja",
                h2 { Icon { n: "tool" } "Estado y predial" }
                form { class: "form", onsubmit: guardar,
                    label { r#for: "estado", "Estado general" }
                    select { id: "estado", onchange: move |e| { if let Some(c) = CONDITIONS.into_iter().find(|c| cond_slug(*c) == e.value()) { estado.set(c) } },
                        for c in CONDITIONS { option { value: cond_slug(c), selected: estado() == c, "{cond_text(c)}" } }
                    }
                    label { r#for: "predial", "Impuesto predial" }
                    select { id: "predial", onchange: move |e| { if let Some(x) = PREDIALES.into_iter().find(|x| pred_slug(*x) == e.value()) { predial.set(x) } },
                        for x in PREDIALES { option { value: pred_slug(x), selected: predial() == x, "{pred_text(x)}" } }
                    }
                    label { r#for: "nota", "Observaciones" }
                    textarea { id: "nota", maxlength: 500, rows: 3, placeholder: "Ej.: humedad en el baño, revisión el 15 de enero", value: "{nota}", oninput: move |e| nota.set(e.value()) }
                    button { class: "btn", r#type: "submit", "Guardar cambios" }
                }
            }
        }
        section { class: "caja",
            h2 { Icon { n: "cam" } "Historial de entregas y reportes" }
            Linea { p: p.clone() }
        }
    }
}

// ---------- Inquilino ----------

fn mi_inmueble() -> Resource<Result<Property, ApiError>> {
    use_resource(move || async move {
        let _ = VERSION();
        api::my_property().await
    })
}

#[component]
fn EstadoPagos(p: Property) -> Element {
    let debe: Vec<_> = p.services.iter().filter(|(_, b)| matches!(b.status, ServiceStatus::PorVencer | ServiceStatus::Vencido)).collect();
    let revision = p.services.values().filter(|b| b.status == ServiceStatus::EnRevision).count();
    if debe.is_empty() {
        return rsx! {
            div { class: "banda ok", span { class: "gran", Icon { n: "check" } }
                div { b { "Estás al día con los servicios" } if revision > 0 { small { "{revision} soporte(s) en revisión por tu inmobiliaria." } } }
            }
        };
    }
    rsx! {
        div { class: "banda warn", span { class: "gran", Icon { n: "clock" } }
            div {
                b { if debe.len() == 1 { "Tienes un pago pendiente" } else { "Tienes {debe.len()} pagos pendientes" } }
                for (k, b) in debe { small { "{k.label()}: {pesos(b.amount)}, vence el día {b.due_day}" } }
            }
            Link { class: "btn s", to: Route::Servicios {}, "Ver" }
        }
    }
}

#[component]
fn ServiciosCaja(p: Property) -> Element {
    rsx! {
        section { class: "caja",
            h2 { Icon { n: "agua" } "Servicios de este mes" }
            ul { class: "servicios",
                for (k, b) in p.services.iter() {
                    li { class: "srv {svc_class(b.status)}",
                        span { class: "srv-i", Icon { n: svc_icon(*k) } }
                        div { b { "{k.label()}" } small { if b.status == ServiceStatus::NoAplica { "No aplica" } else { "{pesos(b.amount)} · vence el día {b.due_day}" } } }
                        Pill { class: svc_class(b.status), text: svc_text(b.status).to_string() }
                        if matches!(b.status, ServiceStatus::PorVencer | ServiceStatus::Vencido) {
                            {
                                let k = *k;
                                rsx! {
                                    div { class: "srv-a",
                                        button { class: "btn s", r#type: "button",
                                            onclick: move |_| { spawn(async move {
                                                match api::send_support(k).await {
                                                    Ok(_) => avisar(format!("Avisaste el pago de {}. Tu inmobiliaria lo confirmará.", k.label().to_lowercase())),
                                                    Err(e) => avisar(e.to_string()),
                                                }
                                                recargar();
                                            }); },
                                            Icon { n: "send" } "Ya pagué: avisar"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            p { class: "nota-p", Icon { n: "lock" } "Tú avisas el pago y tu inmobiliaria lo confirma." }
        }
    }
}

#[component]
fn MiArriendo() -> Element {
    let datos = mi_inmueble();
    cargar!(datos, p => {
        let primer = p.tenant.as_deref().and_then(|n| n.split_whitespace().next()).unwrap_or("").to_string();
        let seed = p.id.to_string();
        rsx! {
            section { class: "hola", h1 { "Hola, {primer}" } p { "{name(p)} · {p.address}, {p.city}" } }
            div { class: "dos",
                div {
                    section { class: "caja hero",
                        div { class: "ficha-foto", Art { kind: p.kind, seed } }
                        dl { class: "datos",
                            div { dt { "Canon mensual" } dd { "{pesos(p.rent)}" } }
                            div { dt { "Estado" } dd { Pill { class: cond_class(p.condition), text: cond_text(p.condition).to_string() } } }
                        }
                    }
                    EstadoPagos { p: p.clone() }
                }
                div { ServiciosCaja { p: p.clone() } }
            }
        }
    })
}

#[component]
fn Servicios() -> Element {
    let datos = mi_inmueble();
    cargar!(datos, p => rsx! {
        section { class: "hola", h1 { "Servicios" } p { "{name(p)} · {p.address}" } }
        EstadoPagos { p: p.clone() }
        ServiciosCaja { p: p.clone() }
    })
}

#[component]
fn Reportar() -> Element {
    let nav = navigator();
    let mut texto = use_signal(String::new);
    let mut enviando = use_signal(|| false);
    let enviar = move |e: FormEvent| {
        e.prevent_default();
        let t = texto().trim().to_string();
        if t.is_empty() || t.chars().count() > 500 {
            avisar("Escribe qué pasó (hasta 500 caracteres).");
            return;
        }
        spawn(async move {
            enviando.set(true);
            match api::report(&t).await {
                Ok(_) => {
                    avisar("Daño reportado a tu inmobiliaria");
                    texto.set(String::new());
                    recargar();
                    nav.push(Route::Historial {});
                }
                Err(e) => avisar(e.to_string()),
            }
            enviando.set(false);
        });
    };
    let n = texto().chars().count();
    rsx! {
        section { class: "hola", h1 { "Reportar un daño" } p { "Tu inmobiliaria lo recibe y queda en el historial del apartamento." } }
        section { class: "caja",
            form { class: "form", onsubmit: enviar,
                label { r#for: "rep", "¿Qué pasó?" }
                textarea { id: "rep", required: true, maxlength: 500, rows: 4, placeholder: "Ej.: gotea la llave del lavaplatos", value: "{texto}", oninput: move |e| texto.set(e.value()) }
                small { class: "mute", "{n} de 500" }
                button { class: "btn", r#type: "submit", disabled: enviando(), Icon { n: "send" } "Enviar a mi inmobiliaria" }
            }
        }
    }
}

#[component]
fn Historial() -> Element {
    let datos = mi_inmueble();
    cargar!(datos, p => rsx! {
        section { class: "hola", h1 { "Historial del apartamento" } p { "Entregas, revisiones, reportes y pagos avisados." } }
        section { class: "caja", Linea { p: p.clone() } }
    })
}

// ---------- Comparar (público) ----------

#[component]
fn Comparar() -> Element {
    let datos = use_resource(api::compare);
    let mut ciudad = use_signal(|| None::<String>);
    let con_sesion = api::token().is_some();
    rsx! {
        header { class: "publico",
            Link { class: "marca", to: Route::Raiz {}, Logo {} "Inmovilus" }
            if con_sesion {
                Link { class: "btn s lin", to: Route::Raiz {}, Icon { n: "back" } "Volver a mi cuenta" }
            } else {
                Link { class: "btn s lin", to: Route::Entrar {}, Icon { n: "user" } "Entrar" }
            }
        }
        main { class: "ancho", id: "contenido",
            section { class: "hola",
                h1 { "Compara antes de arrendar" }
                p { "La misma vivienda puede costar distinto según la inmobiliaria. Aquí solo ves lo que cada una publica: canon, administración, depósito y estudio. Nunca datos de inquilinos, pagos ni predial." }
            }
            {cargar!(datos, lista => {
                let mut ciudades: Vec<String> = lista.iter().map(|(l, _)| l.city.clone()).collect();
                ciudades.sort();
                ciudades.dedup();
                let visibles: Vec<_> = lista.iter().filter(|(l, _)| ciudad().as_ref().is_none_or(|c| &l.city == c)).cloned().collect();
                rsx! {
                    nav { class: "chips", "aria-label": "Ciudad",
                        button { class: "chip", r#type: "button", "aria-pressed": if ciudad().is_none() { "true" } else { "false" }, onclick: move |_| ciudad.set(None), "Todas" }
                        for c in ciudades {
                            {
                                let sel = ciudad().as_deref() == Some(c.as_str());
                                let c2 = c.clone();
                                rsx! { button { class: "chip", r#type: "button", "aria-pressed": if sel { "true" } else { "false" }, onclick: move |_| ciudad.set(Some(c2.clone())), "{c}" } }
                            }
                        }
                    }
                    div { class: "leyenda", i { class: "m" } "Pagas al mes" i { class: "e" } "Se suma al entrar" }
                    for (n, (l, c)) in visibles.into_iter().enumerate() {
                        {
                            let max_e = c.offers.iter().map(|o| o.move_in()).max().unwrap_or(1).max(1);
                            let min_m = c.offers.iter().map(|o| o.monthly()).min().unwrap_or(0);
                            let max_m = c.offers.iter().map(|o| o.monthly()).max().unwrap_or(0);
                            rsx! {
                                section { class: "caja comp", key: "{n}",
                                    div { class: "comp-c",
                                        div { class: "comp-foto", Art { kind: l.kind, seed: format!("cmp{n}{}", l.neighborhood) } }
                                        div {
                                            h2 { "{kind_text(l.kind)} en {l.neighborhood}" }
                                            p { class: "sub", "{l.city} · {l.area_m2} m² · {l.bedrooms} habitaciones" }
                                            p { "Publicado por {c.offers.len()} inmobiliarias. Diferencia al mes: " b { "{pesos(max_m - min_m)}" } }
                                        }
                                    }
                                    div { class: "ofertas",
                                        for (i, o) in c.offers.iter().enumerate() {
                                            {
                                                let mejor = c.cheapest_monthly == Some(i);
                                                let entrada = c.cheapest_move_in == Some(i);
                                                let barras = format!(
                                                    r#"<rect width="100" height="6" rx="3" class="fondo"/><rect width="{:.1}" height="6" rx="3" class="e"/><rect width="{:.1}" height="6" rx="3" class="m"/>"#,
                                                    o.move_in() as f64 / max_e as f64 * 100.0,
                                                    o.monthly() as f64 / max_e as f64 * 100.0
                                                );
                                                rsx! {
                                                    div { class: if mejor { "oferta mejor" } else { "oferta" }, key: "{i}",
                                                        div { class: "of-c", span { class: "av p {color_of(&o.agency_name)}", "{initials(&o.agency_name)}" } b { "{o.agency_name}" } }
                                                        div { class: "pills",
                                                            if mejor { Pill { class: "ok", text: "Más barata al mes".to_string() } }
                                                            if entrada { Pill { class: "warn", text: "Menor costo de entrada".to_string() } }
                                                        }
                                                        dl { class: "nums",
                                                            div { dt { "Pagas al mes" } dd { "{pesos(o.monthly())}" } small { "Canon {pesos(o.rent)}" if o.admin_fee > 0 { " + admin. {pesos(o.admin_fee)}" } } }
                                                            div { dt { "Para entrar" } dd { "{pesos(o.move_in())}" } small { if o.deposit_months > 0 { "{o.deposit_months} canon de depósito" } else { "Sin depósito" } " · estudio {pesos(o.screening_fee)}" } }
                                                        }
                                                        svg { class: "barra-c", view_box: "0 0 100 6", preserve_aspect_ratio: "none", role: "img", "aria-label": "Mensual {pesos(o.monthly())}, entrada {pesos(o.move_in())}", dangerous_inner_html: barras }
                                                        if !o.note.is_empty() { small { class: "sub", "{o.note}" } }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            })}
            p { class: "pie", "Ofertas de ejemplo, inventadas. El costo de entrada es primer mes más depósito más estudio." }
        }
    }
}
