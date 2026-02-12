use crate::{db, models::*};
use messenger_common::UserId;
use sqlx::PgPool;
use tracing::{info, warn};

pub struct PushService {
    pg_pool: PgPool,
    dev_mode: bool,
}

impl PushService {
    pub fn new(pg_pool: PgPool, dev_mode: bool) -> Self {
        Self { pg_pool, dev_mode }
    }

    /// Send a push notification to a user's devices
    pub async fn send_notification(&self, notification: PushNotification) -> anyhow::Result<()> {
        let devices = db::get_user_devices(&self.pg_pool, notification.recipient_id).await?;

        for device in devices {
            if let Some(ref token) = device.push_token {
                if self.dev_mode {
                    info!(
                        "DEV PUSH to {} ({:?}): {} - {}",
                        token, device.platform, notification.title, notification.body
                    );
                } else {
                    // TODO: Real FCM/APNs push in production
                    warn!(
                        "Production push not implemented yet, would send to {}",
                        token
                    );
                }
            }
        }

        Ok(())
    }

    /// Register a new device for push notifications
    pub async fn register_device(
        &self,
        user_id: UserId,
        req: RegisterDeviceRequest,
    ) -> anyhow::Result<DeviceInfo> {
        let device = db::register_device(
            &self.pg_pool,
            user_id,
            req.device_name.as_deref(),
            &req.platform,
            req.push_token.as_deref(),
        )
        .await?;

        info!("Registered device {} for user {}", device.id, user_id);
        Ok(device)
    }

    /// Unregister a device
    pub async fn unregister_device(
        &self,
        device_id: uuid::Uuid,
        user_id: UserId,
    ) -> anyhow::Result<()> {
        db::remove_device(&self.pg_pool, device_id, user_id).await?;
        info!("Unregistered device {} for user {}", device_id, user_id);
        Ok(())
    }

    /// List user's devices
    pub async fn list_devices(&self, user_id: UserId) -> anyhow::Result<Vec<DeviceInfo>> {
        db::list_devices(&self.pg_pool, user_id).await
    }
}
