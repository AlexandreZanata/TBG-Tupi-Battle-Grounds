//! Adapt a public WebSocket or private edge stream to the same bounded on-wire session driver.

use super::{
    connection::{End, write},
    metrics::Counters,
};
use axum::extract::ws::{Message, WebSocket};
use tokio::time::Instant;

pub(super) enum Socket<'a> {
    Public(&'a mut WebSocket),
    #[cfg(unix)]
    Private(super::hot_edge::Channel),
}
impl Socket<'_> {
    pub async fn recv(&mut self) -> Option<Result<Message, axum::Error>> {
        match self {
            Self::Public(socket) => socket.recv().await,
            #[cfg(unix)]
            Self::Private(channel) => channel.read().await.map(|b| Ok(Message::Binary(b.into()))),
        }
    }
    pub async fn write(
        &mut self,
        bytes: Vec<u8>,
        deadline: Instant,
        metrics: &Counters,
    ) -> Result<(), End> {
        match self {
            Self::Public(socket) => write(socket, bytes, deadline, metrics).await,
            #[cfg(unix)]
            Self::Private(channel) => {
                let n = bytes.len();
                channel
                    .send(crate::edge_wire::FromRuntime::Server(bytes), deadline)
                    .await?;
                metrics.sent(n);
                Ok(())
            }
        }
    }
    pub async fn committed(&mut self, seq: u64, deadline: Instant) -> Result<(), End> {
        #[cfg(unix)]
        if let Self::Private(c) = self {
            return c
                .send(crate::edge_wire::FromRuntime::Committed(seq), deadline)
                .await;
        }
        Ok(())
    }
    pub async fn frozen(&mut self, seq: u64, deadline: Instant) -> Result<(), End> {
        #[cfg(unix)]
        if let Self::Private(c) = self {
            return c
                .send(
                    crate::edge_wire::FromRuntime::Frozen { processed: seq },
                    deadline,
                )
                .await;
        }
        Err(End::Unavailable)
    }
}
