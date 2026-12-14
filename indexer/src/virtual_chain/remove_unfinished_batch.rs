use std::str::FromStr;
use std::time::Duration;

use crate::vars::{load_vcp_checkpoint, load_vcp_pending_checkpoint};
use crate::virtual_chain::remove_chain_blocks::remove_chain_blocks;
use deadpool::managed::{Object, Pool};
use kaspa_hashes::Hash as KaspaHash;
use kaspa_rpc_core::RpcError;
use kaspa_rpc_core::api::rpc::RpcApi;
use log::{error, info, warn};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_kaspad::manager::KaspadManager;
use simply_kaspa_signal::signal_handler::SignalHandler;
use tokio::time::sleep;

/// A vcp_pending_checkpoint that differs from vcp_checkpoint marks a batch that may be partly saved.
/// Blocks of that batch that were reorged out since are not in the replay from vcp_checkpoint,
/// because kaspad reports removed blocks only relative to the start hash. They are queried from the pending one.
pub async fn remove_unfinished_batch(
    batch_scale: f64,
    ignore_checkpoint: bool,
    signal_handler: &SignalHandler,
    kaspad_pool: &Pool<KaspadManager, Object<KaspadManager>>,
    database: &KaspaDbClient,
) {
    let Some(pending_checkpoint) = load_vcp_pending_checkpoint(database).await.expect("Loading vcp_pending_checkpoint FAILED") else {
        return;
    };
    let pending_checkpoint = KaspaHash::from_str(&pending_checkpoint).expect("Saved vcp_pending_checkpoint is invalid!");
    let checkpoint = load_vcp_checkpoint(database)
        .await
        .expect("Loading vcp_checkpoint FAILED")
        .map(|h| KaspaHash::from_str(&h).expect("Saved vcp_checkpoint is invalid!"));
    if checkpoint == Some(pending_checkpoint) {
        return;
    }
    warn!("Last vcp batch ending at {pending_checkpoint} did not complete, checking for reorged-out blocks");

    let removed = loop {
        if signal_handler.is_shutdown() {
            return;
        }
        let kaspad = match kaspad_pool.get().await {
            Ok(k) => k,
            Err(e) => {
                error!("Failed getting kaspad connection from pool: {e}");
                sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        match kaspad.get_virtual_chain_from_block(pending_checkpoint, false, None).await {
            Ok(res) => break res.removed_chain_block_hashes,
            Err(RpcError::RpcSubsystem(e)) if is_permanent(&e) => {
                error!("Unable to check unfinished vcp batch, skipping: {e}");
                return;
            }
            Err(e) => {
                error!("Failed getting virtual chain from vcp_pending_checkpoint {pending_checkpoint}: {e}");
                sleep(Duration::from_secs(5)).await;
            }
        }
    };
    // With --ignore-checkpoint the replay does not start at the saved checkpoint, all removed blocks are stale
    let stale = stale_blocks(removed, if ignore_checkpoint { None } else { checkpoint });
    if stale.is_empty() {
        info!("No reorged-out blocks in unfinished vcp batch");
        return;
    }
    let rows_removed = remove_chain_blocks(batch_scale, &stale, database).await;
    warn!("Removed {rows_removed} acceptances of {} reorged-out blocks in unfinished vcp batch", stale.len());
}

/// The wRPC client maps every call error to RpcSubsystem, only errors from the node itself have the prefix.
/// A missing or pruned block cannot be retried, other node errors (like a node in IBD) can.
fn is_permanent(error: &str) -> bool {
    error.starts_with("RPC response error") && (error.contains("cannot find") || error.contains("retention root"))
}

/// Removed blocks are ordered from the pending checkpoint backwards. The replay covers the checkpoint and below.
fn stale_blocks(removed: Vec<KaspaHash>, checkpoint: Option<KaspaHash>) -> Vec<KaspaHash> {
    removed.into_iter().take_while(|h| Some(*h) != checkpoint).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(n: u64) -> KaspaHash {
        KaspaHash::from_u64_word(n)
    }

    #[test]
    fn stops_before_the_checkpoint() {
        assert_eq!(stale_blocks(vec![hash(5), hash(4), hash(3), hash(2)], Some(hash(3))), vec![hash(5), hash(4)]);
    }

    #[test]
    fn keeps_all_when_the_checkpoint_is_still_on_chain() {
        assert_eq!(stale_blocks(vec![hash(5), hash(4)], Some(hash(1))), vec![hash(5), hash(4)]);
    }

    #[test]
    fn keeps_all_without_a_checkpoint() {
        assert_eq!(stale_blocks(vec![hash(5), hash(4)], None), vec![hash(5), hash(4)]);
    }

    #[test]
    fn only_missing_blocks_are_permanent() {
        assert!(is_permanent("RPC response error RpcError(\"cannot find header 00ff\")"));
        assert!(is_permanent("RPC response error \"the queried hash does not have retention root on its chain\""));
        assert!(!is_permanent("RPC response error \"consensus is currently in a transitional ibd state\""));
        assert!(!is_permanent("WebSocket disconnected"));
    }

    #[test]
    fn empty_when_the_checkpoint_is_first() {
        assert!(stale_blocks(vec![hash(3), hash(2)], Some(hash(3))).is_empty());
    }
}
