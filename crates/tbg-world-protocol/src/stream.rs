//! Keep the snapshot baseline that one ordered server-to-client stream shares between its ends.

use std::sync::Arc;

use crate::{
    ServerMsg, Snapshot, WireError,
    delta::{self, Baseline, SNAPSHOT_DELTA},
    server::{decode_frame, encode_snapshot},
};

/// The writer's side: one per connection. Each snapshot is written as a delta
/// from the last one written, or whole when there is none.
#[derive(Debug, Default)]
pub struct SnapshotEncoder {
    baseline: Option<Baseline>,
}

impl SnapshotEncoder {
    /// Encode the frame for `view` and make it the baseline. Call only for a
    /// frame that will be written: the peer's decoder follows every frame.
    pub fn encode(&mut self, view: Arc<Snapshot>) -> Result<Vec<u8>, WireError> {
        view.validate()?;
        let delta = self
            .baseline
            .as_ref()
            .filter(|base| base.region_epoch() == view.region_epoch)
            .and_then(|base| delta::encode(base, &view).ok().map(|bytes| (base, bytes)));
        let (bytes, next) = match delta {
            Some((base, bytes)) => (bytes, base.follow(view)),
            // No baseline, another epoch, or a delta over the frame limit.
            None => (encode_snapshot(&view)?, Baseline::fresh(view)),
        };
        self.baseline = Some(next);
        Ok(bytes)
    }

    /// Forget the baseline once a `RegionBegin` is written; the peer forgets
    /// it on reading one, and the next snapshot is written whole.
    pub fn reset(&mut self) {
        self.baseline = None;
    }
}

/// The reader's side: decodes one connection's server frames in order.
#[derive(Debug, Default)]
pub struct ServerDecoder {
    baseline: Option<Baseline>,
}

impl ServerDecoder {
    /// Decode the next frame of the stream. Every frame must pass through,
    /// including snapshots the application then discards.
    pub fn decode(&mut self, bytes: &[u8]) -> Result<ServerMsg, WireError> {
        let message = decode_frame(bytes, self.baseline.as_ref())?;
        match &message {
            ServerMsg::Snapshot(view) => {
                let view = Arc::new(view.clone());
                self.baseline = Some(match (&self.baseline, bytes.get(6)) {
                    (Some(base), Some(&SNAPSHOT_DELTA)) => base.follow(view),
                    _ => Baseline::fresh(view),
                });
            }
            ServerMsg::RegionBegin(_) => self.baseline = None,
            _ => {}
        }
        Ok(message)
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
