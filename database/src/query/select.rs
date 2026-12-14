use crate::models::query::database_details::DatabaseDetails;
use crate::models::query::table_details::TableDetails;
use sqlx::{Error, Pool, Postgres, Row};

pub async fn select_database_details(pool: &Pool<Postgres>) -> Result<DatabaseDetails, Error> {
    sqlx::query_as::<_, DatabaseDetails>(
        "
        SELECT 
            current_database() database_name,
            current_schema() schema_name,
            pg_database_size(current_database()) database_size,
            (SELECT count(*) FROM pg_stat_activity WHERE state = 'active' AND pid <> pg_backend_pid()) active_queries,
            (SELECT count(*) FROM pg_locks WHERE NOT granted) blocked_queries,
            (SELECT count(*) FROM pg_stat_activity) active_connections,
            (SELECT setting::int FROM pg_settings WHERE name = 'max_connections') max_connections,
            (SELECT deadlocks FROM pg_stat_database WHERE datname = current_database()) deadlocks;
    ",
    )
    .fetch_one(pool)
    .await
}

pub async fn select_all_table_details(pool: &Pool<Postgres>) -> Result<Vec<TableDetails>, Error> {
    sqlx::query_as::<_, TableDetails>(
        "
        SELECT
            cls.relname name,
            pg_total_relation_size(cls.relname::text) total_size,
            pg_indexes_size(cls.relname::text) indexes_size,
            cls.reltuples::bigint approximate_row_count
        FROM pg_class cls
        JOIN pg_namespace nsp ON cls.relnamespace = nsp.oid
        WHERE nsp.nspname = current_schema()
        AND cls.relkind = 'r'
        ORDER BY cls.relname
    ",
    )
    .fetch_all(pool)
    .await
}

pub async fn select_var(key: &str, pool: &Pool<Postgres>) -> Result<String, Error> {
    sqlx::query("SELECT value FROM vars WHERE key = $1").bind(key).fetch_one(pool).await?.try_get(0)
}

pub async fn select_var_optional(key: &str, pool: &Pool<Postgres>) -> Result<Option<String>, Error> {
    sqlx::query("SELECT value FROM vars WHERE key = $1").bind(key).fetch_optional(pool).await?.map(|r| r.try_get(0)).transpose()
}
