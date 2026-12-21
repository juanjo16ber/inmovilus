# Inmovilus

App de arriendos para inmobiliarias, propietarios e inquilinos: servicios al día
(agua, luz, gas, internet), estado de cada inmueble con historial de fotos,
predial por propietario y un comparador público de precios entre inmobiliarias.

Todo en Rust. Software de servicios (SaaS): cada inmobiliaria es un cliente aislado.

## Regla de seguridad principal

**Una inmobiliaria nunca puede ver ni cambiar datos de otra.** Se cumple en tres capas:

1. La inmobiliaria sale del token de sesión, nunca de lo que mande el cliente.
2. Toda consulta del servidor filtra por esa inmobiliaria. Un inmueble ajeno responde
   404, igual que uno que no existe.
3. En Postgres, seguridad por filas (`migrations/0001_init.sql`) repite la regla.

Las pruebas en `crates/inmovilus-server/tests/aislamiento.rs` lo verifican.

## Estructura

| Carpeta | Qué hay |
| --- | --- |
| `crates/inmovilus-core` | Modelo: inmuebles, servicios, predial, estado, alertas, puntaje y comparador de precios. |
| `crates/inmovilus-server` | API HTTP (Axum). Almacenamiento en memoria por ahora. |
| `crates/inmovilus-app` | App en Dioxus: un solo código para web, computador y celular. Usa esta API. |
| `migrations` | Esquema de Postgres con seguridad por filas. |

## App (Dioxus)

Pantallas del agente (inicio con pendientes, arriendos, propietarios, alertas, ficha de cada
inmueble), del inquilino (mi arriendo, servicios, reportar daño, historial) y el comparador
público de precios. Barra lateral en computador, barra inferior en celular, modo oscuro.

El inquilino **no** marca pagos: avisa que pagó, el servicio queda "en revisión" y la
inmobiliaria lo confirma.

```sh
# Una vez: herramientas
rustup target add wasm32-unknown-unknown
cargo install dioxus-cli@0.7.10 --locked     # o cargo binstall dioxus-cli@0.7.10

# Compilar la app web y servirla junto con la API (mismo origen, sin CORS)
cd crates/inmovilus-app && dx bundle --platform web --release --profile wasm-release --out-dir ../../dist
cd ../.. && INMOVILUS_DEMO=1 INMOVILUS_APP_DIR=dist/public cargo run -p inmovilus-server
# abrir http://127.0.0.1:3000 y elegir un perfil de demostración
```

La app web pesa unos 960 KB (unos 385 KB comprimidos) la primera vez; luego el navegador la guarda.
Para computador y celular: `dx serve --platform desktop` o `--platform android` / `ios`
(falta configurar los kits de Android e iOS).

### Seguridad de la app
- Política de contenido (CSP): solo archivos propios, sin scripts ni estilos en línea, sin iframes.
- El token va en `sessionStorage` (se borra al cerrar la pestaña). Con passkeys pasará a cookie `HttpOnly`.
- Todo texto se muestra como texto: un reporte con `<script>` no se ejecuta (probado en navegador).
- La entrada de demostración (`/api/demo/login`) solo existe con `INMOVILUS_DEMO=1`.

## Comandos

```sh
cargo test                                   # todas las pruebas
INMOVILUS_DEMO=1 cargo run -p inmovilus-server   # servidor con datos de ejemplo en :3000
```

Con el modo demo, la consola muestra tokens de prueba:

```sh
curl -H "Authorization: Bearer <token>" http://127.0.0.1:3000/api/properties
curl http://127.0.0.1:3000/api/public/compare
```

## Pendiente antes de producción

- Inicio de sesión real (contraseñas con Argon2 o proveedor externo) y tokens con expiración.
- Conectar Postgres y fijar `app.agency_id` en cada transacción.
- Fotos en almacenamiento privado con enlaces que expiran.
- HTTPS, límites de peticiones y registro de auditoría.
