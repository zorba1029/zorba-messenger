//! WebSocket keepalive using Ping/Pong

use crate::server::WsSender;
use axum::extract::ws::Message;
use bytes::Bytes;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, warn};

/// Run keepalive loop for a WebSocket connection.
/// Sends Ping every 30s and checks that a Pong was received before sending the next one.
pub async fn run_keepalive(tx: WsSender, pong_received: Arc<AtomicBool>) {
    let mut interval = tokio::time::interval(Duration::from_secs(30));
    let mut first_ping = true;

    loop {
        interval.tick().await;

        // Check if we got a Pong for the previous Ping (skip on first iteration)
        if !first_ping && !pong_received.load(Ordering::Acquire) {
            warn!("No pong received, connection is dead");
            break;
        }
        first_ping = false;

        // Reset flag before sending new Ping
        pong_received.store(false, Ordering::Release);

        // Send Ping frame
        let ping_msg = Message::Ping(Bytes::new());
        match tx.try_send(ping_msg.into_data().to_vec()) {
            Ok(()) => {
                debug!("Sent ping");
            }
            Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => {
                warn!("Channel full, skipping ping");
            }
            Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {
                debug!("Connection closed, stopping keepalive");
                break;
            }
        }
    }
}
