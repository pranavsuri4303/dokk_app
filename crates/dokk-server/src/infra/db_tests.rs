//! Database integration tests. These run against a live Postgres instance
//! gated behind `DOKK_TEST_DATABASE_URL`. When the env var is absent, the
//! test is skipped.

#[cfg(test)]
mod tests {
    use crate::require_db;

    /// Smoke test: run `sqlx::migrate!("./migrations").run()` against a live
    /// Postgres and assert that core auth tables exist. This is the FIRST
    /// live exercise of migration 0001 in CI.
    #[tokio::test]
    async fn migration_smoke_test() {
        use sqlx::postgres::PgPoolOptions;
        let database_url = require_db!();
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .expect("should connect to test database");

        // Run migrations.
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrations should run successfully");

        // Assert core tables exist. sqlx 0.9 enforces static queries via
        // SqlSafeStr, so each table check is a separate static string.
        for (table, query) in [
            ("users", "SELECT 1 FROM users LIMIT 0"),
            ("credentials", "SELECT 1 FROM credentials LIMIT 0"),
            ("api_keys", "SELECT 1 FROM api_keys LIMIT 0"),
            ("sessions", "SELECT 1 FROM sessions LIMIT 0"),
            ("chats", "SELECT 1 FROM chats LIMIT 0"),
            ("messages", "SELECT 1 FROM messages LIMIT 0"),
        ] {
            sqlx::query(query)
                .execute(&pool)
                .await
                .unwrap_or_else(|e| panic!("table '{table}' should exist: {e}"));
        }
    }
}
