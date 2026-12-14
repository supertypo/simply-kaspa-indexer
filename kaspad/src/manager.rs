use deadpool::managed::{Manager, Metrics, RecycleError, RecycleResult};
use kaspa_rpc_core::RpcNetworkType;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_wrpc_client::client::ConnectOptions;
use kaspa_wrpc_client::error::Error;
use kaspa_wrpc_client::prelude::*;
use kaspa_wrpc_client::{KaspaRpcClient, WrpcEncoding};
use log::{debug, error, info, warn};
use std::sync::Arc;
use std::time::Duration;

pub struct KaspadManager {
    pub network_id: NetworkId,
    pub rpc_url: Option<String>,
}

impl Manager for KaspadManager {
    type Type = Arc<KaspaRpcClient>;
    type Error = Error;

    async fn create(&self) -> Result<Self::Type, Self::Error> {
        debug!("Creating connection");
        Ok(Arc::new(connect_client(self.network_id, self.rpc_url.clone()).await?))
    }

    async fn recycle(&self, conn: &mut Self::Type, _: &Metrics) -> RecycleResult<Self::Error> {
        debug!("Recycling connection");
        if conn.is_connected() {
            Ok(())
        } else {
            let err_msg = "Kaspad connection lost";
            warn!("{err_msg}");
            // Otherwise the dropped client keeps reconnecting in the background
            disconnect(conn).await;
            Err(RecycleError::Message(err_msg.into()))
        }
    }
}

pub async fn connect_client(network_id: NetworkId, rpc_url: Option<String>) -> Result<KaspaRpcClient, Error> {
    let url = if let Some(url) = &rpc_url { url } else { &Resolver::default().get_url(WrpcEncoding::Borsh, network_id).await? };

    debug!("Connecting to Kaspad {}", url);
    let client = KaspaRpcClient::new_with_args(WrpcEncoding::Borsh, Some(url), None, Some(network_id), None)?;
    if let Err(e) = client.connect(Some(connect_options())).await {
        warn!("Kaspad connection failed: {e}");
        disconnect(&client).await;
        return Err(e);
    }
    // A rejected client must be disconnected, dropping it leaves the socket and its tasks running
    match validate(&client, network_id, url).await {
        Ok(()) => Ok(client),
        Err(e) => {
            disconnect(&client).await;
            Err(e)
        }
    }
}

async fn validate(client: &KaspaRpcClient, network_id: NetworkId, url: &str) -> Result<(), Error> {
    let server_info = client.get_server_info().await?;
    let connected_network = format!(
        "{}{}",
        server_info.network_id.network_type,
        server_info.network_id.suffix.map(|s| format!("-{}", s)).unwrap_or_default()
    );
    info!("Connected to Kaspad {}, version: {}, network: {}", url, server_info.server_version, connected_network);

    if network_id != server_info.network_id {
        let err_msg = format!("Network mismatch, expected '{}', actual '{}'", network_id, connected_network);
        error!("{err_msg}");
        Err(Error::Custom(err_msg))
    } else if !server_info.is_synced
        || server_info.network_id.network_type == RpcNetworkType::Mainnet && server_info.virtual_daa_score < 107107107
    {
        let err_msg = format!("Kaspad {} is NOT synced", server_info.server_version);
        warn!("{err_msg}");
        Err(Error::Custom(err_msg))
    } else {
        Ok(())
    }
}

/// Bounded, the library can wait forever for a close response if the server drops the socket at the same time
async fn disconnect(client: &KaspaRpcClient) {
    if tokio::time::timeout(Duration::from_secs(5), client.disconnect()).await.is_err() {
        warn!("Kaspad disconnect timed out");
    }
}

fn connect_options() -> ConnectOptions {
    ConnectOptions {
        block_async_connect: true,
        strategy: ConnectStrategy::Fallback,
        url: None,
        connect_timeout: Some(Duration::from_secs(5)),
        retry_interval: None,
    }
}
