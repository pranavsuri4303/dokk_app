-- 0010_connection_secrets.sql — forward-only, additive.
-- Per-user provider keys become recoverable (encrypted at rest) so the server
-- can call providers on a user's behalf. key_hash (SHA-256) is retained for
-- Open WebUI wire compatibility; key_ciphertext/key_hint are NULL when a
-- connection has no key.
--
-- key_ciphertext: "v1:<base64(nonce || ciphertext || tag)>" AES-256-GCM
--   (ring), 96-bit random nonce, AAD "dokk:connection:<id>", key
--   DOKK_ENCRYPTION_KEY (base64 of 32 bytes).
-- key_hint: masked tail (e.g. "••••abcd"); never the full key.

ALTER TABLE connections ADD COLUMN key_ciphertext text;
ALTER TABLE connections ADD COLUMN key_hint text;
