//! Origins-only connection parsing and checks before persistence is admitted.

use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::timeout;
use tokio_postgres::config::{Config, Host, SslMode};
use tokio_postgres::{Client, NoTls};

use super::StorageError;

const CONNECTION_DEADLINE: Duration = Duration::from_secs(3);
const MAX_CONFIG_BYTES: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabasePurpose {
    Migrate,
    Runtime,
}

impl DatabasePurpose {
    fn role(self) -> &'static str {
        match self {
            Self::Migrate => "tbg_origins_migrator",
            Self::Runtime => "tbg_origins_runtime",
        }
    }
}

/// The contained connection settings include a credential and never implement Debug.
pub struct DatabaseConfig {
    config: Config,
    purpose: DatabasePurpose,
    database: &'static str,
}

impl DatabaseConfig {
    pub fn parse(url: &str, purpose: DatabasePurpose) -> Result<Self, StorageError> {
        if url.len() > MAX_CONFIG_BYTES
            || !(url.starts_with("postgres://") || url.starts_with("postgresql://"))
            || url.contains('#')
            || url
                .split_once('?')
                .is_some_and(|(_, query)| query != "sslmode=disable")
        {
            return Err(StorageError::UnsafeConfiguration);
        }
        let parsed: Config = url.parse().map_err(|_| StorageError::UnsafeConfiguration)?;
        let [Host::Tcp(host)] = parsed.get_hosts() else {
            return Err(StorageError::UnsafeConfiguration);
        };
        let address: IpAddr = host
            .parse()
            .map_err(|_| StorageError::UnsafeConfiguration)?;
        if !address.is_loopback()
            || !parsed.get_hostaddrs().is_empty()
            || parsed.get_user() != Some(purpose.role())
            || parsed.get_options().is_some()
        {
            return Err(StorageError::UnsafeConfiguration);
        }

        let (database, port) = (
            match parsed.get_dbname() {
                Some("tbg_origins") => "tbg_origins",
                Some("tbg_origins_test") => "tbg_origins_test",
                _ => return Err(StorageError::UnsafeConfiguration),
            },
            match parsed.get_ports() {
                [port] if *port > 0 => *port,
                [] => 5432,
                _ => return Err(StorageError::UnsafeConfiguration),
            },
        );
        if !matches!(parsed.get_ssl_mode(), SslMode::Disable | SslMode::Prefer) {
            return Err(StorageError::UnsafeConfiguration);
        }

        // Only the validated endpoint and credentials cross into a fresh driver config.
        let mut config = Config::new();
        config
            .host(address.to_string())
            .port(port)
            .dbname(database)
            .user(purpose.role())
            .ssl_mode(SslMode::Disable)
            .options("-c search_path=pg_catalog")
            .application_name("tbg-origins")
            .connect_timeout(CONNECTION_DEADLINE);
        if let Some(password) = parsed.get_password() {
            config.password(password);
        }
        Ok(Self {
            config,
            purpose,
            database,
        })
    }

    /// Apply the same connection guard and require the disposable test database.
    pub fn parse_test(url: &str, purpose: DatabasePurpose) -> Result<Self, StorageError> {
        let config = Self::parse(url, purpose)?;
        if config.database != "tbg_origins_test" {
            return Err(StorageError::UnsafeConfiguration);
        }
        Ok(config)
    }

    pub(super) async fn connect(
        &self,
        purpose: DatabasePurpose,
        health: Option<Arc<AtomicBool>>,
        authority_lost: Option<watch::Sender<bool>>,
    ) -> Result<Client, StorageError> {
        if self.purpose != purpose {
            return Err(StorageError::UnsafeConfiguration);
        }
        let (client, connection) = timeout(CONNECTION_DEADLINE, self.config.connect(NoTls))
            .await
            .map_err(|_| StorageError::Unavailable)?
            .map_err(|_| StorageError::Unavailable)?;
        tokio::spawn(async move {
            let failed = connection.await.is_err();
            if (failed || authority_lost.is_some())
                && let Some(health) = health
            {
                health.store(false, Ordering::Release);
            }
            if let Some(lost) = authority_lost {
                lost.send_replace(true);
            }
        });

        timeout(CONNECTION_DEADLINE, self.check_server(&client))
            .await
            .map_err(|_| StorageError::Unavailable)??;
        Ok(client)
    }

    async fn check_server(&self, client: &Client) -> Result<(), StorageError> {
        let row = client
            .query_one(
                "SELECT current_database()::text, current_user::text,
                        current_setting('server_version_num')::integer / 10000 = 18
                            AND NOT pg_is_in_recovery()
                            AND current_setting('transaction_read_only') = 'off'
                            AND current_setting('fsync') = 'on'
                            AND current_setting('full_page_writes') = 'on',
                        NOT (r.rolsuper OR r.rolcreaterole OR r.rolcreatedb
                             OR r.rolreplication OR r.rolbypassrls),
                        pg_get_userbyid(d.datdba) = 'tbg_origins_migrator',
                        NOT pg_has_role(current_user, 'tbg_origins_migrator', 'MEMBER')
                 FROM pg_roles r JOIN pg_database d ON d.datname = current_database()
                 WHERE r.rolname = current_user",
                &[],
            )
            .await
            .map_err(|_| StorageError::Incompatible)?;
        let role_isolated = self.purpose == DatabasePurpose::Migrate
            || row.try_get::<_, bool>(5).ok() == Some(true);
        if !role_isolated
            || row.try_get::<_, bool>(4).ok() != Some(true)
            || row.try_get::<_, &str>(0).ok() != Some(self.database)
            || row.try_get::<_, &str>(1).ok() != Some(self.purpose.role())
            || row.try_get::<_, bool>(2).ok() != Some(true)
            || row.try_get::<_, bool>(3).ok() != Some(true)
        {
            return Err(StorageError::Incompatible);
        }
        client
            .batch_execute(
                "SET search_path TO pg_catalog;
                 SET synchronous_commit TO local;
                 SET statement_timeout TO '2s';
                 SET lock_timeout TO '1s';
                 SET idle_in_transaction_session_timeout TO '3s';",
            )
            .await
            .map_err(|_| StorageError::Incompatible)?;
        Ok(())
    }
}
