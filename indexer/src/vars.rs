use simply_kaspa_database::client::KaspaDbClient;

pub const VAR_KEY_BLOCK_CHECKPOINT: &str = "block_checkpoint";
pub const VAR_KEY_VCP_CHECKPOINT: &str = "vcp_checkpoint";
pub const VAR_KEY_VCP_PENDING_CHECKPOINT: &str = "vcp_pending_checkpoint";

pub async fn load_block_checkpoint(database: &KaspaDbClient) -> Result<Option<String>, String> {
    database.select_var_optional(VAR_KEY_BLOCK_CHECKPOINT).await.map_err(|e| e.to_string())
}

pub async fn load_vcp_checkpoint(database: &KaspaDbClient) -> Result<Option<String>, String> {
    database.select_var_optional(VAR_KEY_VCP_CHECKPOINT).await.map_err(|e| e.to_string())
}

pub async fn load_vcp_pending_checkpoint(database: &KaspaDbClient) -> Result<Option<String>, String> {
    database.select_var_optional(VAR_KEY_VCP_PENDING_CHECKPOINT).await.map_err(|e| e.to_string())
}

pub async fn save_block_checkpoint(block_hash: &String, database: &KaspaDbClient) -> Result<u64, String> {
    database.upsert_var(VAR_KEY_BLOCK_CHECKPOINT, block_hash).await.map_err(|e| e.to_string())
}

pub async fn save_vcp_checkpoint(block_hash: &String, database: &KaspaDbClient) -> Result<u64, String> {
    database.upsert_var(VAR_KEY_VCP_CHECKPOINT, block_hash).await.map_err(|e| e.to_string())
}

pub async fn save_vcp_pending_checkpoint(block_hash: &String, database: &KaspaDbClient) -> Result<u64, String> {
    database.upsert_var(VAR_KEY_VCP_PENDING_CHECKPOINT, block_hash).await.map_err(|e| e.to_string())
}
