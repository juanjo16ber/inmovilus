//! Piezas visuales. Los dibujos (íconos, fachada, anillo) se arman SOLO con
//! texto fijo de este archivo y números; nunca con datos que escribe una persona.

use dioxus::prelude::*;
use inmovilus_core::{Condition, PredialStatus, Property, PropertyKind, ServiceKind, ServiceStatus};

pub fn icon_path(n: &str) -> &'static str {
    match n {
        "home" => r#"<path d="M3 11 12 4l9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>"#,
        "key" => r#"<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9m-3 3 3 3m-6 0 2 2"/>"#,
        "build" => r#"<path d="M4 21V5l8-3v19M12 8l8 3v10M8 7v.01M8 11v.01M8 15v.01M16 14v.01M16 18v.01M2 21h20"/>"#,
        "bell" => r#"<path d="M6 8a6 6 0 1 1 12 0c0 7 3 8 3 8H3s3-1 3-8M10 20a2 2 0 0 0 4 0"/>"#,
        "agua" => r#"<path d="M12 3s7 7.5 7 12a7 7 0 0 1-14 0c0-4.5 7-12 7-12z"/>"#,
        "luz" => r#"<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>"#,
        "gas" => r#"<path d="M12 22c4 0 7-2.7 7-7 0-5-5-7-5-12-3 2-4 5-4 7-1-1-2-2-2-4-2 2-3 5-3 9 0 4.3 3 7 7 7z"/>"#,
        "internet" => r#"<path d="M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 20h.01"/>"#,
        "check" => r#"<path d="m5 12 5 5L20 7"/>"#,
        "alert" => r#"<path d="M12 3 2 20h20zM12 10v4M12 17h.01"/>"#,
        "clock" => r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#,
        "tool" => r#"<path d="M14 6a4 4 0 0 0 5 5l-9 9a2 2 0 0 1-3-3l9-9a4 4 0 0 1-2-2z"/>"#,
        "doc" => r#"<path d="M6 2h9l5 5v15H6zM14 2v6h6M9 13h6M9 17h6"/>"#,
        "cam" => r#"<path d="M4 7h3l2-3h6l2 3h3v13H4z"/><circle cx="12" cy="13" r="4"/>"#,
        "send" => r#"<path d="M22 2 11 13M22 2l-7 20-4-9-9-4z"/>"#,
        "search" => r#"<circle cx="11" cy="11" r="7"/><path d="m21 21-5-5"/>"#,
        "lock" => r#"<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>"#,
        "back" => r#"<path d="M15 18 9 12l6-6"/>"#,
        "next" => r#"<path d="m9 18 6-6-6-6"/>"#,
        "out" => r#"<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9"/>"#,
        "user" => r#"<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>"#,
        "x" => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
        _ => "",
    }
}

#[component]
pub fn Icon(n: &'static str) -> Element {
    rsx! { svg { class: "i", view_box: "0 0 24 24", "aria-hidden": "true", dangerous_inner_html: icon_path(n) } }
}

#[component]
pub fn Logo() -> Element {
    rsx! {
        svg { class: "logo-i", view_box: "0 0 40 40", "aria-hidden": "true",
            dangerous_inner_html: r##"<rect width="40" height="40" rx="11" fill="#b0442b"/><path d="M9 20 20 10l11 10v11H9z" fill="#fff"/><rect x="17" y="23" width="6" height="8" rx="1" fill="#b0442b"/>"##
        }
    }
}

pub fn svc_icon(k: ServiceKind) -> &'static str {
    match k {
        ServiceKind::Agua => "agua",
        ServiceKind::Luz => "luz",
        ServiceKind::Gas => "gas",
        ServiceKind::Internet => "internet",
    }
}

pub fn svc_text(s: ServiceStatus) -> &'static str {
    match s {
        ServiceStatus::AlDia => "Al día",
        ServiceStatus::PorVencer => "Por vencer",
        ServiceStatus::Vencido => "Vencido",
        ServiceStatus::EnRevision => "Soporte en revisión",
        ServiceStatus::NoAplica => "No aplica",
    }
}
pub fn svc_class(s: ServiceStatus) -> &'static str {
    match s {
        ServiceStatus::AlDia => "ok",
        ServiceStatus::PorVencer | ServiceStatus::EnRevision => "warn",
        ServiceStatus::Vencido => "bad",
        ServiceStatus::NoAplica => "no",
    }
}
pub fn owes(s: ServiceStatus) -> bool {
    matches!(s, ServiceStatus::PorVencer | ServiceStatus::Vencido | ServiceStatus::EnRevision)
}

pub const CONDITIONS: [Condition; 3] = [Condition::Bueno, Condition::Regular, Condition::NecesitaReparacion];
pub fn cond_text(c: Condition) -> &'static str {
    match c {
        Condition::Bueno => "Buen estado",
        Condition::Regular => "Regular",
        Condition::NecesitaReparacion => "Necesita reparación",
    }
}
pub fn cond_class(c: Condition) -> &'static str {
    match c {
        Condition::Bueno => "ok",
        Condition::Regular => "warn",
        Condition::NecesitaReparacion => "bad",
    }
}
pub fn cond_slug(c: Condition) -> &'static str {
    match c {
        Condition::Bueno => "bueno",
        Condition::Regular => "regular",
        Condition::NecesitaReparacion => "necesita_reparacion",
    }
}

pub const PREDIALES: [PredialStatus; 3] = [PredialStatus::AlDia, PredialStatus::Pendiente, PredialStatus::Mora];
pub fn pred_text(p: PredialStatus) -> &'static str {
    match p {
        PredialStatus::AlDia => "Al día",
        PredialStatus::Pendiente => "Pendiente",
        PredialStatus::Mora => "En mora",
    }
}
pub fn pred_class(p: PredialStatus) -> &'static str {
    match p {
        PredialStatus::AlDia => "ok",
        PredialStatus::Pendiente => "warn",
        PredialStatus::Mora => "bad",
    }
}
pub fn pred_slug(p: PredialStatus) -> &'static str {
    match p {
        PredialStatus::AlDia => "al_dia",
        PredialStatus::Pendiente => "pendiente",
        PredialStatus::Mora => "mora",
    }
}

pub fn kind_text(k: PropertyKind) -> &'static str {
    match k {
        PropertyKind::Apartamento => "Apartamento",
        PropertyKind::Casa => "Casa",
    }
}

pub fn name(p: &Property) -> String {
    format!("{} en {}", kind_text(p.kind), p.neighborhood)
}

pub fn pesos(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::from("$ ");
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// "2026-12-20" → "20 dic 2026". Si no tiene ese formato, se muestra tal cual.
pub fn fecha(f: &str) -> String {
    const M: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
    let p: Vec<_> = f.split('-').collect();
    match (p.first(), p.get(1).and_then(|m| m.parse::<usize>().ok()), p.get(2).and_then(|d| d.parse::<u8>().ok())) {
        (Some(y), Some(m @ 1..=12), Some(d)) => format!("{d} {} {y}", M[m - 1]),
        _ => f.to_string(),
    }
}

pub fn initials(s: &str) -> String {
    s.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_uppercase()).take(2).collect()
}
pub fn color_of(s: &str) -> &'static str {
    const C: [&str; 5] = ["c1", "c2", "c3", "c4", "c5"];
    C[s.bytes().map(|b| b as usize).sum::<usize>() % C.len()]
}

#[component]
pub fn Pill(class: &'static str, text: String) -> Element {
    let i = match class {
        "ok" => "check",
        "warn" => "clock",
        "bad" => "alert",
        _ => "",
    };
    rsx! { span { class: "pill {class}", if !i.is_empty() { Icon { n: i } } "{text}" } }
}

/// Dibujo de la fachada. El tono sale de una lista fija según el id.
pub fn art_svg(kind: PropertyKind, seed: &str) -> String {
    const TONOS: [&str; 8] = ["#e9a37f", "#c9b49a", "#f0d7a8", "#b9c4c9", "#d7a2a2", "#f3c98b", "#a7c7b5", "#9cc9d9"];
    let h: usize = seed.bytes().map(|b| b as usize).sum();
    let t = TONOS[h % TONOS.len()];
    let g = format!("sk{}", h % 100_000);
    let sky = format!(r##"<defs><linearGradient id="{g}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffd9b8"/><stop offset="1" stop-color="#f4a07c"/></linearGradient></defs><rect width="400" height="200" fill="url(#{g})"/><circle cx="64" cy="50" r="20" fill="#fff3d6"/><path d="M0 150 Q80 118 160 138 T400 128 V200 H0z" fill="#d9846a" opacity=".5"/>"##);
    if kind == PropertyKind::Casa {
        format!(r##"{sky}<rect y="168" width="400" height="32" fill="#7f9a5c"/><ellipse cx="200" cy="170" rx="110" ry="6" fill="#0002"/><path d="M120 100 200 50l80 50v70H120z" fill="{t}"/><path d="M200 50l80 50v70h-80z" fill="#0000001c"/><path d="M106 106 200 42l94 64-10 6-84-58-84 58z" fill="#9e3b25"/><rect x="186" y="122" width="28" height="48" rx="2" fill="#5b3a2c"/><rect x="138" y="118" width="30" height="24" fill="#cfe9f4"/><rect x="232" y="118" width="30" height="24" fill="#b6dbe9"/><circle cx="80" cy="150" r="20" fill="#6e8c4c"/><circle cx="330" cy="152" r="16" fill="#6e8c4c"/>"##)
    } else {
        let mut w = String::new();
        for r in 0..6 {
            for c in 0..4 {
                let f = if (r * 4 + c + h) % 7 == 0 { "#ffd479" } else { "#d4ecf5" };
                w.push_str(&format!(r#"<rect x="{}" y="{}" width="12" height="11" fill="{f}"/>"#, 158 + c * 22, 44 + r * 20));
            }
        }
        format!(r##"{sky}<rect x="90" y="92" width="56" height="86" fill="#d9b8a4"/><rect x="262" y="78" width="60" height="100" fill="#cfa891"/><rect x="148" y="30" width="104" height="148" fill="{t}"/><rect x="200" y="30" width="52" height="148" fill="#0000001a"/><rect x="144" y="26" width="112" height="8" fill="#00000026"/>{w}<rect x="186" y="156" width="28" height="22" fill="#4d3428"/><rect y="176" width="400" height="24" fill="#8c7b70"/>"##)
    }
}

#[component]
pub fn Art(kind: PropertyKind, seed: String) -> Element {
    rsx! { svg { class: "arte", view_box: "0 0 400 200", preserve_aspect_ratio: "xMidYMax slice", "aria-hidden": "true", dangerous_inner_html: art_svg(kind, &seed) } }
}

#[component]
pub fn Ring(v: u8) -> Element {
    let r = 19.0_f64;
    let c = 2.0 * std::f64::consts::PI * r;
    let col = if v >= 80 { "#0f7a5a" } else if v >= 50 { "#b86e00" } else { "#b3202b" };
    let inner = format!(
        r##"<circle cx="23" cy="23" r="22" fill="#fff"/><circle cx="23" cy="23" r="19" fill="none" stroke="#0000001a" stroke-width="4"/><circle cx="23" cy="23" r="19" fill="none" stroke="{col}" stroke-width="4" stroke-linecap="round" stroke-dasharray="{:.1} {:.1}" transform="rotate(-90 23 23)"/><text x="23" y="27.5" text-anchor="middle" font-weight="700" font-size="13" fill="#1d1613">{v}</text>"##,
        c * v as f64 / 100.0,
        c
    );
    rsx! { svg { class: "anillo", view_box: "0 0 46 46", role: "img", "aria-label": "Puntaje {v} de 100", dangerous_inner_html: inner } }
}
