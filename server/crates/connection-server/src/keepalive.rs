//! WebSocket keepalive using Ping/Pong

use crate::server::WsSender;
use axum::extract::ws::Message;
use bytes::Bytes;
use std::time::Duration;
use tracing::debug;

/// Run keepalive loop for a WebSocket connection
pub async fn run_keepalive(tx: WsSender) {
    let mut interval = tokio::time::interval(Duration::from_secs(30));

    loop {
        interval.tick().await;

        // Send Ping frame
        let ping_msg = Message::Ping(Bytes::new());

        if tx.send(ping_msg.into_data().to_vec()).is_err() {
            debug!("Connection closed, stopping keepalive");
            break;
        }

        debug!("Sent ping");

        // Wait for Pong with timeout
        tokio::time::sleep(Duration::from_secs(10)).await;

        // Note: In a full implementation, we'd track pong receipt
        // For now, we rely on the send error to detect dead connections
    }
}
