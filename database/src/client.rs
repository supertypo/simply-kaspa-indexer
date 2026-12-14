use log::{LevelFilter, debug, info, trace, warn};
use rand::RngExt;
use regex::Regex;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Error, Pool, Postgres};
use std::future::Future;
use std::str::FromStr;
use std::time::Duration;

use crate::models::address_transaction::AddressTransaction;
use crate::models::block::Block;
use crate::models::block_parent::BlockParent;
use crate::models::query::database_details::DatabaseDetails;
use crate::models::query::table_details::TableDetails;
use crate::models::script_transaction::ScriptTransaction;
use crate::models::transaction::Transaction;
use crate::models::transaction_acceptance::TransactionAcceptance;
use crate::models::types::hash::Hash;
use crate::query;

const DEADLOCK_MAX_ATTEMPTS: u32 = 3;

#[derive(Clone)]
pub struct KaspaDbClient {
    pool: Pool<Postgres>,
}

impl KaspaDbClient {
    const SCHEMA_VERSION: u8 = 23;

    pub async fn new(url: &str, pool_size: u32) -> Result<KaspaDbClient, Error> {
        let url_cleaned = redact_url(url);
        debug!("Connecting to PostgreSQL {}", url_cleaned);
        let connect_opts = PgConnectOptions::from_str(url)?.log_slow_statements(LevelFilter::Debug, Duration::from_secs(60));
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(30))
            .max_connections(pool_size)
            .connect_with(connect_opts)
            .await?;
        info!("Connected to PostgreSQL {}", url_cleaned);
        Ok(KaspaDbClient { pool })
    }

    pub async fn close(&mut self) -> Result<(), Error> {
        self.pool.close().await;
        Ok(())
    }

    pub async fn create_schema(&self, upgrade_db: bool) -> Result<(), Error> {
        match &self.select_var("schema_version").await {
            Ok(v) => {
                let mut version = v.parse::<u8>().expect("Expected valid schema version");
                if version < Self::SCHEMA_VERSION {
                    if version == 1 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v1_to_v2.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 2 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v2_to_v3.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 3 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v3_to_v4.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 4 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v4_to_v5.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 5 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v5_to_v6.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 6 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v6_to_v7.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 7 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v7_to_v8.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 8 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v8_to_v9.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 9 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v9_to_v10.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 10 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v10_to_v20.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}, this will take a while. ^", 20);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version = 20;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 20 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v20_to_v21.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 21 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v21_to_v22.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    if version == 22 {
                        let ddl = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/v22_to_v23.sql"));
                        if upgrade_db {
                            warn!("\n{ddl}\nUpgrading schema from v{version} to v{}. ^", version + 1);
                            query::misc::execute_ddl(ddl, &self.pool).await?;
                            info!("\x1b[32mSchema upgrade completed successfully\x1b[0m");
                            version += 1;
                        } else {
                            panic!("\n{ddl}\nFound outdated schema v{version}. Set flag '-u' to upgrade, or apply manually ^")
                        }
                    }
                    trace!("Schema version is v{version}")
                }
                version = self.select_var("schema_version").await?.parse::<u8>().unwrap();
                if version < Self::SCHEMA_VERSION {
                    panic!("Found old & unsupported schema v{version}")
                }
                if version > Self::SCHEMA_VERSION {
                    panic!("Found newer & unsupported schema v{version}")
                }
                info!("Schema v{} is up to date", version)
            }
            Err(_) => {
                warn!("Applying schema v{}", Self::SCHEMA_VERSION);
                query::misc::execute_ddl(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/up.sql")), &self.pool)
                    .await?;
                info!("\x1b[32mSchema applied successfully\x1b[0m");
            }
        };
        Ok(())
    }

    pub async fn drop_schema(&self) -> Result<(), Error> {
        query::misc::execute_ddl(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/schema/down.sql")), &self.pool).await
    }

    pub async fn select_database_details(&self) -> Result<DatabaseDetails, Error> {
        query::select::select_database_details(&self.pool).await
    }

    pub async fn select_all_table_details(&self) -> Result<Vec<TableDetails>, Error> {
        query::select::select_all_table_details(&self.pool).await
    }

    pub async fn select_var(&self, key: &str) -> Result<String, Error> {
        query::select::select_var(key, &self.pool).await
    }

    pub async fn select_var_optional(&self, key: &str) -> Result<Option<String>, Error> {
        query::select::select_var_optional(key, &self.pool).await
    }

    pub async fn insert_blocks(&self, blocks: &[Block]) -> Result<u64, Error> {
        retry_on_deadlock("blocks", || query::insert::insert_blocks(blocks, &self.pool)).await
    }

    pub async fn insert_block_parents(&self, block_parents: &[BlockParent]) -> Result<u64, Error> {
        retry_on_deadlock("block_parents", || query::insert::insert_block_parents(block_parents, &self.pool)).await
    }

    pub async fn insert_transactions(&self, transactions: &[Transaction], upsert_inputs: bool) -> Result<u64, Error> {
        retry_on_deadlock("transactions", || query::insert::insert_transactions(transactions, upsert_inputs, &self.pool)).await
    }

    pub async fn insert_address_transactions(&self, address_transactions: &[AddressTransaction]) -> Result<u64, Error> {
        retry_on_deadlock("addresses_transactions", || query::insert::insert_address_transactions(address_transactions, &self.pool))
            .await
    }

    pub async fn insert_script_transactions(&self, script_transactions: &[ScriptTransaction]) -> Result<u64, Error> {
        retry_on_deadlock("scripts_transactions", || query::insert::insert_script_transactions(script_transactions, &self.pool)).await
    }

    pub async fn insert_transaction_acceptances(&self, transaction_acceptances: &[TransactionAcceptance]) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances", || {
            query::insert::insert_transaction_acceptances(transaction_acceptances, &self.pool)
        })
        .await
    }

    pub async fn upsert_var(&self, key: &str, value: &String) -> Result<u64, Error> {
        query::upsert::upsert_var(key, value, &self.pool).await
    }

    pub async fn delete_transaction_acceptances(&self, block_hashes: &[Hash]) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances", || query::delete::delete_transaction_acceptances(block_hashes, &self.pool)).await
    }

    pub async fn prune_block_parent(&self, blue_score_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("block_parents (prune)", || query::delete::prune_block_parent(blue_score_lt, batch_size, &self.pool)).await
    }

    pub async fn prune_transactions_acceptances_using_blocks(&self, blue_score_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances (prune by blocks)", || {
            query::delete::prune_transactions_acceptances_using_blocks(blue_score_lt, batch_size, &self.pool)
        })
        .await
    }

    pub async fn prune_transactions_acceptances_using_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("transactions_acceptances (prune by transactions)", || {
            query::delete::prune_transactions_acceptances_using_transactions(block_time_lt, batch_size, &self.pool)
        })
        .await
    }

    pub async fn prune_blocks(&self, blue_score_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("blocks (prune)", || query::delete::prune_blocks(blue_score_lt, batch_size, &self.pool)).await
    }

    pub async fn prune_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("transactions (prune)", || query::delete::prune_transactions(block_time_lt, batch_size, &self.pool)).await
    }

    pub async fn prune_addresses_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("addresses_transactions (prune)", || {
            query::delete::prune_addresses_transactions(block_time_lt, batch_size, &self.pool)
        })
        .await
    }

    pub async fn prune_scripts_transactions(&self, block_time_lt: i64, batch_size: i32) -> Result<u64, Error> {
        retry_on_deadlock("scripts_transactions (prune)", || {
            query::delete::prune_scripts_transactions(block_time_lt, batch_size, &self.pool)
        })
        .await
    }
}

/// Strips credentials from a connection url for logging: the userinfo password and any password parameter
pub fn redact_url(url: &str) -> String {
    let url = Regex::new(r"(?i)(postgres(?:ql)?://[^:/?#]*:)[^/?#]*(@)").expect("Failed to parse url").replace(url, "$1$2");
    Regex::new(r"(?i)(password=)[^&\s]*").expect("Failed to parse url").replace_all(&url, "$1").into_owned()
}

async fn retry_on_deadlock<F, Fut>(key: &str, mut f: F) -> Result<u64, Error>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<u64, Error>>,
{
    for attempt in 1..=DEADLOCK_MAX_ATTEMPTS {
        match f().await {
            Ok(n) => return Ok(n),
            Err(e) if is_deadlock(&e) && attempt < DEADLOCK_MAX_ATTEMPTS => {
                let backoff_ms = rand::rng().random_range(10..=50);
                warn!("Deadlock on {key} (attempt {attempt}/{DEADLOCK_MAX_ATTEMPTS}), retrying after {backoff_ms}ms: {e}");
                tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn is_deadlock(e: &Error) -> bool {
    matches!(e, Error::Database(db) if db.code().as_deref() == Some("40P01"))
}

#[cfg(test)]
mod tests {
    use super::redact_url;

    #[test]
    fn redacts_userinfo_password() {
        assert_eq!(redact_url("postgres://user:secret@host:5432/db"), "postgres://user:@host:5432/db");
        assert_eq!(redact_url("postgresql://user:secret@host:5432/db"), "postgresql://user:@host:5432/db");
    }

    #[test]
    fn redacts_passwords_with_at_signs_and_empty_user() {
        assert_eq!(redact_url("postgres://user@host:secret@host:5432/db"), "postgres://user@host:@host:5432/db");
        assert_eq!(redact_url("postgres://user:p@ss@host:5432/db"), "postgres://user:@host:5432/db");
        assert_eq!(redact_url("postgres://:secret@host/db"), "postgres://:@host/db");
        assert_eq!(redact_url("POSTGRES://user:secret@[::1]:5432/db"), "POSTGRES://user:@[::1]:5432/db");
    }

    #[test]
    fn redacts_password_parameter() {
        assert_eq!(
            redact_url("postgres://host/db?user=user&password=secret&sslmode=require"),
            "postgres://host/db?user=user&password=&sslmode=require"
        );
    }

    #[test]
    fn keeps_url_without_password() {
        assert_eq!(redact_url("postgres://user@host/db"), "postgres://user@host/db");
        assert_eq!(redact_url("postgres://user@host:5432/db?a=b@c"), "postgres://user@host:5432/db?a=b@c");
    }
}
