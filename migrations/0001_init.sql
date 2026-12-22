-- Esquema inicial de Inmobilus para Postgres.
--
-- Aislamiento entre inmobiliarias con seguridad por filas (RLS):
-- el servidor, al empezar cada transacción, fija la inmobiliaria de la sesión con
--   SELECT set_config('app.agency_id', '<uuid>', true);
-- y Postgres solo deja ver y cambiar filas de esa inmobiliaria, aunque una
-- consulta olvide el filtro. La app se conecta con el rol inmobilus_app, que
-- no es dueño de las tablas y por eso no puede saltarse las políticas.

CREATE TABLE agencies (
    id          uuid PRIMARY KEY,
    name        text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE owners (
    id          uuid PRIMARY KEY,
    agency_id   uuid NOT NULL REFERENCES agencies(id),
    name        text NOT NULL
);

CREATE TABLE properties (
    id            uuid PRIMARY KEY,
    agency_id     uuid NOT NULL REFERENCES agencies(id),
    owner_id      uuid NOT NULL REFERENCES owners(id),
    kind          text NOT NULL CHECK (kind IN ('apartamento', 'casa')),
    address       text NOT NULL,
    neighborhood  text NOT NULL,
    city          text NOT NULL,
    tenant        text,
    rent_cop      bigint NOT NULL CHECK (rent_cop >= 0),
    condition     text NOT NULL CHECK (condition IN ('bueno', 'regular', 'necesita_reparacion')),
    predial       text NOT NULL CHECK (predial IN ('al_dia', 'pendiente', 'mora')),
    notes         text NOT NULL DEFAULT ''
);

CREATE TABLE service_bills (
    property_id  uuid NOT NULL REFERENCES properties(id) ON DELETE CASCADE,
    agency_id    uuid NOT NULL REFERENCES agencies(id),
    service      text NOT NULL CHECK (service IN ('agua', 'luz', 'gas', 'internet')),
    status       text NOT NULL CHECK (status IN ('al_dia', 'por_vencer', 'vencido', 'no_aplica')),
    amount_cop   bigint NOT NULL CHECK (amount_cop >= 0),
    due_day      smallint NOT NULL CHECK (due_day BETWEEN 0 AND 31),
    PRIMARY KEY (property_id, service)
);

CREATE TABLE history_entries (
    id           uuid PRIMARY KEY,
    property_id  uuid NOT NULL REFERENCES properties(id) ON DELETE CASCADE,
    agency_id    uuid NOT NULL REFERENCES agencies(id),
    entry_date   date NOT NULL,
    title        text NOT NULL,
    condition    text NOT NULL,
    photo_key    text
);

-- Lo único público: ofertas que la inmobiliaria decide publicar.
CREATE TABLE public_offers (
    id              uuid PRIMARY KEY,
    agency_id       uuid NOT NULL REFERENCES agencies(id),
    listing_key     text NOT NULL,
    rent_cop        bigint NOT NULL,
    admin_fee_cop   bigint NOT NULL,
    deposit_months  smallint NOT NULL,
    screening_cop   bigint NOT NULL,
    note            text NOT NULL DEFAULT ''
);

CREATE INDEX ON properties (agency_id);
CREATE INDEX ON service_bills (agency_id);
CREATE INDEX ON history_entries (agency_id);

-- Inmobiliaria de la sesión actual; NULL si no se fijó (entonces no se ve nada).
CREATE FUNCTION current_agency() RETURNS uuid
    LANGUAGE sql STABLE
    AS $$ SELECT nullif(current_setting('app.agency_id', true), '')::uuid $$;

DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['owners', 'properties', 'service_bills', 'history_entries'] LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY solo_mi_inmobiliaria ON %I USING (agency_id = current_agency()) WITH CHECK (agency_id = current_agency())',
            t);
    END LOOP;
END $$;

-- Las ofertas públicas se leen sin sesión, pero solo la dueña las cambia.
ALTER TABLE public_offers ENABLE ROW LEVEL SECURITY;
ALTER TABLE public_offers FORCE ROW LEVEL SECURITY;
CREATE POLICY ofertas_lectura_publica ON public_offers FOR SELECT USING (true);
CREATE POLICY ofertas_solo_duena ON public_offers FOR ALL
    USING (agency_id = current_agency()) WITH CHECK (agency_id = current_agency());

-- Rol con el que se conecta la app: sin privilegios de dueño ni BYPASSRLS.
DO $$ BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'inmobilus_app') THEN
        CREATE ROLE inmobilus_app NOLOGIN NOBYPASSRLS;
    END IF;
END $$;
GRANT SELECT, INSERT, UPDATE, DELETE ON owners, properties, service_bills, history_entries, public_offers TO inmobilus_app;
GRANT SELECT ON agencies TO inmobilus_app;
