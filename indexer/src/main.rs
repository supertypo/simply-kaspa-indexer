use clap::Parser;
use crossbeam_queue::ArrayQueue;
use deadpool::managed::{Object, Pool};
use futures_util::future::try_join_all;
use kaspa_hashes::Hash as KaspaHash;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_wrpc_client::prelude::{NetworkId, NetworkType};
use log::{error, info, trace, warn};
use simply_kaspa_cli::cli_args::{CliArgs, CliDisable, CliEnable};
use simply_kaspa_database::client::{KaspaDbClient, redact_url};
use simply_kaspa_indexer::blocks::fetch_blocks::KaspaBlocksFetcher;
use simply_kaspa_indexer::blocks::process_blocks::process_blocks;
use simply_kaspa_indexer::checkpoint::{CheckpointBlock, CheckpointOrigin, process_checkpoints};
use simply_kaspa_indexer::prune::pruner;
use simply_kaspa_indexer::settings::Settings;
use simply_kaspa_indexer::transactions::process_transactions::process_transactions;
use simply_kaspa_indexer::vars::{load_block_checkpoint, load_vcp_checkpoint};
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::fetch_virtual_chain;
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::process_virtual_chain;
use simply_kaspa_indexer::virtual_chain::remove_unfinished_batch::remove_unfinished_batch;
use simply_kaspa_indexer::web::model::metrics::Metrics;
use simply_kaspa_indexer::web::web_server::WebServer;
use simply_kaspa_kaspad::manager::KaspadManager;
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::env;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{RwLock, mpsc};
use tokio::task;

#[tokio::main]
async fn main() {
    println!();
    println!("**************************************************************");
    println!("******************** Simply Kaspa Indexer ********************");
    println!("--------------------------------------------------------------");
    println!("----- https://github.com/supertypo/simply-kaspa-indexer/ -----");
    println!("--------------------------------------------------------------");
    let cli_args = CliArgs::parse();
    configure_logging(&cli_args);

    let mut cli_args_redacted = cli_args.clone();
    cli_args_redacted.database_url = redact_url(&cli_args.database_url);
    cli_args_redacted.rpc_url = cli_args.rpc_url.as_ref().map(|_| "**hidden**".to_string());
    trace!("{:?}", cli_args_redacted);
    if cli_args.batch_scale < 0.1 || cli_args.batch_scale > 10.0 {
        panic!("Invalid batch-scale");
    }
    if cli_args.batch_concurrency < 1 || cli_args.batch_concurrency > 10 {
        panic!("Invalid batch-concurrency");
    }
    info!("{} {}", env!("CARGO_PKG_NAME"), cli_args.version());

    let network_id = NetworkId::from_str(&cli_args.network).unwrap();
    let kaspad_manager = KaspadManager { network_id, rpc_url: cli_args.rpc_url.clone() };
    let kaspad_pool: Pool<KaspadManager> = Pool::builder(kaspad_manager).max_size(10).build().unwrap();

    let pool_size = cli_args.batch_concurrency as u32 * 10;
    let database = KaspaDbClient::new(&cli_args.database_url, pool_size).await.expect("Database connection FAILED");

    if cli_args.initialize_db {
        info!("Initializing database");
        database.drop_schema().await.expect("Unable to drop schema");
    }
    database.create_schema(cli_args.upgrade_db).await.expect("Unable to create schema");

    start_processing(cli_args, kaspad_pool, database).await;
}

async fn start_processing(cli_args: CliArgs, kaspad_pool: Pool<KaspadManager, Object<KaspadManager>>, database: KaspaDbClient) {
    let signal_handler = SignalHandler::new().spawn();

    let block_dag_info = loop {
        if signal_handler.is_shutdown() {
            return;
        }
        if let Ok(kaspad) = kaspad_pool.get().await
            && let Ok(bdi) = kaspad.get_block_dag_info().await
        {
            break bdi;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    };

    if let Some(enable) = &cli_args.enable {
        info!("Enable functionality is set, the following functionality will be enabled: {:?}", enable);
    }
    if cli_args.is_enabled(CliEnable::TransactionsInputsResolve) {
        warn!("TransactionsInputsResolve is a NO-OP and will be removed in the future - inputs are always resolved");
    }
    if let Some(disable) = &cli_args.disable {
        info!("Disable functionality is set, the following functionality will be disabled: {:?}", disable);
    }
    if let Some(exclude_fields) = &cli_args.exclude_fields {
        info!("Exclude fields is set, the following fields will be excluded: {:?}", exclude_fields);
    }
    if let Some(ignore_self_sends) = &cli_args.ignore_self_sends {
        for group in ignore_self_sends.iter() {
            info!("Ignoring self-sends for group: {}", group);
        }
    }

    let net_bps = match block_dag_info.network {
        NetworkId { network_type: NetworkType::Mainnet, suffix: None } => 10,
        _ => 10,
    };
    let net_tps_max = net_bps as u16 * 300;
    info!("Assuming {} block(s) per second for cache sizes", net_bps);

    let block_checkpoint: KaspaHash;
    if let Some(ignore_checkpoint) = cli_args.ignore_checkpoint.clone() {
        warn!("Checkpoint ignored due to user request (-i). This might lead to inconsistencies.");
        if ignore_checkpoint == "p" {
            block_checkpoint = block_dag_info.pruning_point_hash;
            info!("Starting from pruning_point {}", block_checkpoint);
        } else if ignore_checkpoint == "v" {
            block_checkpoint = *block_dag_info.virtual_parent_hashes.first().expect("Virtual parent not found");
            info!("Starting from virtual_parent {}", block_checkpoint);
        } else {
            block_checkpoint = KaspaHash::from_str(ignore_checkpoint.as_str()).expect("Supplied block hash is invalid");
            info!("Starting from user supplied block {}", block_checkpoint);
        }
    } else if let Some(saved_block_checkpoint) = load_block_checkpoint(&database).await.expect("Loading block_checkpoint FAILED") {
        block_checkpoint = KaspaHash::from_str(saved_block_checkpoint.as_str()).expect("Saved block_checkpoint is invalid!");
        info!("Starting from block_checkpoint {}", block_checkpoint);
    } else {
        block_checkpoint = block_dag_info.pruning_point_hash;
        warn!("Block checkpoint not found, starting from pruning_point {}", block_checkpoint);
    }

    let vcp_checkpoint: KaspaHash;
    if cli_args.ignore_checkpoint.is_some() {
        vcp_checkpoint = block_checkpoint;
    } else if let Some(saved_vcp_checkpoint) = load_vcp_checkpoint(&database).await.expect("Loading vcp_checkpoint FAILED") {
        vcp_checkpoint = KaspaHash::from_str(saved_vcp_checkpoint.as_str()).expect("Saved vcp_checkpoint is invalid!");
        info!("Starting from vcp_checkpoint {}", vcp_checkpoint);
    } else {
        vcp_checkpoint = block_checkpoint;
        info!("VCP starting from block_checkpoint {}", vcp_checkpoint);
    }

    let fetch_checkpoint_block = async |hash: KaspaHash| -> CheckpointBlock {
        let block = kaspad_pool.get().await.unwrap().get_block(hash, false).await.expect(
            "Failed to fetch checkpoint block from kaspad. \
                The block may have been pruned. Connect to an archive node, \
                or use --ignore-checkpoint=p to resume from the current pruning point",
        );
        CheckpointBlock {
            origin: CheckpointOrigin::Initial,
            hash: block.header.hash.into(),
            timestamp: block.header.timestamp,
            daa_score: block.header.daa_score,
            blue_score: block.header.blue_score,
        }
    };
    let block_checkpoint_block = fetch_checkpoint_block(block_checkpoint).await;
    let vcp_checkpoint_block = fetch_checkpoint_block(vcp_checkpoint).await;

    let queue_capacity = (cli_args.batch_scale * 1000f64) as usize;
    let blocks_queue = Arc::new(ArrayQueue::new(queue_capacity));
    let txs_queue = Arc::new(ArrayQueue::new(queue_capacity));
    let checkpoint_queue = Arc::new(ArrayQueue::new(30000));

    let mapper = KaspaDbMapper::new(cli_args.clone());

    if !cli_args.is_disabled(CliDisable::VirtualChainProcessing) {
        remove_unfinished_batch(cli_args.batch_scale, cli_args.ignore_checkpoint.is_some(), &signal_handler, &kaspad_pool, &database)
            .await;
    }

    let settings = Settings { cli_args: cli_args.clone(), net_bps, net_tps_max, block_checkpoint, vcp_checkpoint };

    let mut metrics = Metrics::new(env!("CARGO_PKG_NAME").to_string(), cli_args.version(), cli_args.commit_id());
    let mut settings_clone = settings.clone();
    settings_clone.cli_args.rpc_url = settings_clone.cli_args.rpc_url.map(|_| "**hidden**".to_string());
    settings_clone.cli_args.database_url = "**hidden**".to_string();
    metrics.settings = Some(settings_clone);
    metrics.queues.blocks_capacity = blocks_queue.capacity() as u64;
    metrics.queues.transactions_capacity = txs_queue.capacity() as u64;
    metrics.block_checkpoint.origin = Some(format!("{:?}", block_checkpoint_block.origin));
    metrics.block_checkpoint.block = Some(block_checkpoint_block.into());
    metrics.vcp_checkpoint.origin = Some(format!("{:?}", vcp_checkpoint_block.origin));
    metrics.vcp_checkpoint.block = Some(vcp_checkpoint_block.into());
    metrics.components.transaction_processor.enabled = !settings.cli_args.is_disabled(CliDisable::TransactionProcessing);
    metrics.components.virtual_chain_processor.enabled = !settings.cli_args.is_disabled(CliDisable::VirtualChainProcessing);
    metrics.components.virtual_chain_processor.only_blocks = settings.cli_args.is_disabled(CliDisable::TransactionAcceptance);
    let metrics = Arc::new(RwLock::new(metrics));

    let webserver =
        Arc::new(WebServer::new(settings.clone(), signal_handler.clone(), metrics.clone(), kaspad_pool.clone(), database.clone()));
    let webserver_task = task::spawn(async move { webserver.run().await.unwrap() });

    let mut block_fetcher = KaspaBlocksFetcher::new(
        settings.clone(),
        signal_handler.clone(),
        metrics.clone(),
        kaspad_pool.clone(),
        blocks_queue.clone(),
        txs_queue.clone(),
    );

    let mut tasks = vec![
        webserver_task,
        task::spawn(async move { block_fetcher.start().await }),
        task::spawn(process_blocks(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            blocks_queue.clone(),
            checkpoint_queue.clone(),
            database.clone(),
            mapper.clone(),
        )),
        task::spawn(process_checkpoints(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            checkpoint_queue.clone(),
            database.clone(),
        )),
    ];
    if !settings.cli_args.is_disabled(CliDisable::TransactionProcessing) {
        tasks.push(task::spawn(process_transactions(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            txs_queue.clone(),
            checkpoint_queue.clone(),
            database.clone(),
            mapper.clone(),
        )))
    }
    if !settings.cli_args.is_disabled(CliDisable::VirtualChainProcessing) {
        let (vcp_sender, vcp_receiver) = mpsc::channel(1);
        tasks.push(task::spawn(fetch_virtual_chain(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            kaspad_pool.clone(),
            vcp_sender,
        )));
        tasks.push(task::spawn(process_virtual_chain(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            database.clone(),
            mapper.clone(),
            vcp_receiver,
        )));
    }

    tasks.push(task::spawn(async move {
        if let Err(e) = pruner(settings.clone(), signal_handler.clone(), metrics.clone(), database.clone()).await {
            error!("Database pruner failed: {e}");
        }
    }));

    try_join_all(tasks).await.unwrap();
}

fn configure_logging(cli_args: &CliArgs) {
    env_logger::Builder::new()
        .target(env_logger::Target::Stdout)
        .format_target(false)
        .format_timestamp_millis()
        .parse_filters(&cli_args.log_level)
        .write_style(if cli_args.log_no_color { env_logger::WriteStyle::Never } else { env_logger::WriteStyle::Always })
        .init();
}
