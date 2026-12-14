use log::warn;
use std::process;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use tokio::signal::unix::{SignalKind, signal};
#[cfg(windows)]
use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_shutdown};
use tokio::sync::broadcast;
use tokio::sync::broadcast::Sender;

#[derive(Clone)]
pub struct SignalHandler {
    shutdown_tx: Sender<()>,
    shutdown_sent: Arc<AtomicBool>,
}

impl SignalHandler {
    pub fn new() -> SignalHandler {
        let (shutdown_tx, _) = broadcast::channel(1);
        SignalHandler { shutdown_tx, shutdown_sent: Arc::new(AtomicBool::new(false)) }
    }

    /// Resolves when shutdown is requested, at once if it already was.
    /// The flag is checked after subscribing, a subscriber that arrives after the single send would wait forever.
    pub async fn wait_shutdown(&self) {
        let mut shutdown_rx = self.shutdown_tx.subscribe();
        if self.is_shutdown() {
            return;
        }
        let _ = shutdown_rx.recv().await;
    }

    pub fn is_shutdown(&self) -> bool {
        self.shutdown_sent.load(Ordering::SeqCst)
    }

    pub fn spawn(self) -> Self {
        let h = self.clone();
        tokio::spawn(async move {
            h.run().await;
        });
        self
    }

    async fn run(&self) {
        #[cfg(unix)]
        {
            let mut sigterm = signal(SignalKind::terminate()).expect("Failed to set up SIGTERM handler");
            let mut sigint = signal(SignalKind::interrupt()).expect("Failed to set up SIGINT handler");
            loop {
                tokio::select! {
                    _ = sigint.recv() => {
                        self.handle_signal("SIGINT");
                    },
                    _ = sigterm.recv() => {
                        self.handle_signal("SIGTERM");
                    },
                }
            }
        }
        #[cfg(windows)]
        {
            let mut ctrl_c = ctrl_c().expect("Failed to set up Ctrl+C handler");
            let mut ctrl_break = ctrl_break().expect("Failed to set up Ctrl+Break handler");
            let mut ctrl_close = ctrl_close().expect("Failed to set up Close handler");
            let mut ctrl_shutdown = ctrl_shutdown().expect("Failed to set up Shutdown handler");
            loop {
                tokio::select! {
                    _ = ctrl_c.recv() => {
                        self.handle_signal("Ctrl+C");
                    },
                    _ = ctrl_break.recv() => {
                        self.handle_signal("Ctrl+Break");
                    },
                    _ = ctrl_close.recv() => {
                        self.handle_signal("Close");
                    },
                    _ = ctrl_shutdown.recv() => {
                        self.handle_signal("Shutdown");
                    },
                }
            }
        }
    }

    fn handle_signal(&self, signal: &str) {
        if self.shutdown_sent.load(Ordering::SeqCst) {
            warn!("{} received, terminating...", signal);
            process::exit(1);
        }
        warn!("{} received, stopping... (repeat for forced close)", signal);
        self.shutdown_sent.store(true, Ordering::SeqCst);
        let _ = self.shutdown_tx.send(());
    }
}

impl Default for SignalHandler {
    fn default() -> Self {
        Self::new()
    }
}
