use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Once};

use axum::body::Bytes;
use city_sim::protocol::{self, FrameHeader, FrameKind};
use laravel::prelude::*;
use laravel::redis;
use laravel::stream::StreamExt;
use laravel::task;
use tokio::sync::broadcast;

use super::TICK_CHANNEL;

/// Thirty seconds of ticks: long enough to cover a keyframe's age plus a slow download.
const RECENT_FRAMES: usize = 300;
const LIVE_BUFFER: usize = 256;

/// Tick frames as they arrive from the simulation, fanned out to every socket in this process.
#[derive(Clone)]
pub struct WorldFeed(Arc<Inner>);

struct Inner {
    recent: Mutex<VecDeque<(FrameHeader, Bytes)>>,
    live: broadcast::Sender<Bytes>,
    listening: Once,
}

/// What a socket gets when it joins: the frames it missed since its keyframe, then everything new.
pub struct Joined {
    pub backlog: Vec<Bytes>,
    pub live: broadcast::Receiver<Bytes>,
}

impl WorldFeed {
    pub fn new() -> Self {
        Self(Arc::new(Inner {
            recent: Mutex::new(VecDeque::with_capacity(RECENT_FRAMES)),
            live: broadcast::channel(LIVE_BUFFER).0,
            listening: Once::new(),
        }))
    }

    /// Join after the tick and epoch of the keyframe the client holds. Returns `None` when the
    /// frames following that keyframe are no longer available, and the client must fetch a newer one.
    pub fn join(&self, epoch: u16, after: u32) -> Option<Joined> {
        // Subscribing under the lock that `push` broadcasts under makes backlog and live gapless...
        let recent = self
            .0
            .recent
            .lock()
            .expect("the feed lock is never held across a panic");
        let live = self.0.live.subscribe();

        let (oldest, _) = recent.front()?;
        let (newest, _) = recent.back()?;
        if oldest.epoch != epoch || oldest.tick > after.saturating_add(1) || newest.tick < after {
            return None;
        }

        let backlog = recent
            .iter()
            .filter(|(header, _)| header.tick > after)
            .map(|(_, frame)| frame.clone())
            .collect();
        Some(Joined { backlog, live })
    }

    /// How many sockets this process is streaming the city to.
    pub fn watching(&self) -> usize {
        self.0.live.receiver_count()
    }

    pub fn push(&self, frame: Bytes) {
        let Ok(header) = FrameHeader::decode(&frame) else {
            return;
        };

        let mut recent = self
            .0
            .recent
            .lock()
            .expect("the feed lock is never held across a panic");
        if recent.back().is_some_and(|(newest, _)| newest.epoch != header.epoch) {
            recent.clear();
        }
        if recent.len() == RECENT_FRAMES {
            recent.pop_front();
        }
        recent.push_back((header, frame.clone()));
        let _ = self.0.live.send(frame);
    }

    /// Start relaying frames from Redis, the first time a socket needs them.
    pub fn listen(&self) {
        let feed = self.clone();
        self.0.listening.call_once(|| {
            task::spawn(async move {
                loop {
                    if let Err(error) = feed.relay().await {
                        tracing::warn!(%error, "the world feed lost its subscription");
                    }
                    task::sleep(1.seconds()).await;
                }
            });

            // Sockets are told the server is leaving, so that they come back at once to another one.
            let feed = self.clone();
            task::spawn(async move {
                stopping().await;
                let _ = feed.0.live.send(protocol::frame(FrameKind::GoAway, 0, 0, &[]).into());
            });
        });
    }

    async fn relay(&self) -> laravel::Result<()> {
        let mut frames = redis::default_connection()?.subscribe(TICK_CHANNEL).await?;
        while let Some(frame) = frames.next().await {
            self.push(Bytes::copy_from_slice(frame.body()));
        }
        Ok(())
    }
}

impl Default for WorldFeed {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(unix)]
async fn stopping() {
    use tokio::signal::unix::{SignalKind, signal};

    match signal(SignalKind::terminate()) {
        Ok(mut terminate) => {
            terminate.recv().await;
        }
        Err(_) => std::future::pending().await,
    }
}

#[cfg(not(unix))]
async fn stopping() {
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use city_sim::protocol::tick_frame;

    use super::*;

    fn feed_with_ticks(epoch: u16, ticks: std::ops::RangeInclusive<u32>) -> WorldFeed {
        let feed = WorldFeed::new();
        for tick in ticks {
            feed.push(tick_frame(epoch, tick, &[]).into());
        }
        feed
    }

    #[test]
    fn a_joiner_gets_the_frames_after_its_keyframe_then_live_ones() {
        let feed = feed_with_ticks(1, 10..=20);

        let mut joined = feed.join(1, 17).unwrap();
        feed.push(tick_frame(1, 21, &[]).into());

        let ticks = |frames: &[Bytes]| -> Vec<u32> {
            frames
                .iter()
                .map(|frame| FrameHeader::decode(frame).unwrap().tick)
                .collect()
        };
        assert_eq!(ticks(&joined.backlog), [18, 19, 20]);
        assert_eq!(ticks(&[joined.live.try_recv().unwrap()]), [21]);
    }

    #[test]
    fn a_joiner_with_the_newest_keyframe_has_nothing_to_catch_up_on() {
        let feed = feed_with_ticks(1, 10..=20);

        assert!(feed.join(1, 20).unwrap().backlog.is_empty());
    }

    #[test]
    fn a_stale_or_foreign_keyframe_must_be_refetched() {
        let feed = feed_with_ticks(2, 10..=20);

        assert!(feed.join(2, 5).is_none(), "frames 6 to 9 are gone");
        assert!(feed.join(2, 30).is_none(), "a keyframe from the future");
        assert!(feed.join(2, u32::MAX).is_none(), "the last tick there could be");
        assert!(feed.join(1, 15).is_none(), "a keyframe from an earlier simulation");
        assert!(WorldFeed::new().join(2, 15).is_none(), "nothing received yet");
    }

    #[test]
    fn a_new_simulation_replaces_the_old_ones_frames() {
        let feed = feed_with_ticks(1, 10..=20);
        feed.push(tick_frame(2, 1, &[]).into());

        assert!(feed.join(1, 19).is_none());
        assert!(feed.join(2, 1).unwrap().backlog.is_empty());
    }
}
