-- El inquilino envía el soporte de pago y la inmobiliaria lo confirma:
-- nuevo estado 'en_revision' para los servicios.
ALTER TABLE service_bills DROP CONSTRAINT IF EXISTS service_bills_status_check;
ALTER TABLE service_bills ADD CONSTRAINT service_bills_status_check
    CHECK (status IN ('al_dia', 'por_vencer', 'vencido', 'en_revision', 'no_aplica'));
