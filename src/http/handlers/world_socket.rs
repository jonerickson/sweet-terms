use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code};
use city_sim::protocol::{self, FrameKind};
use laravel::prelude::*;
use tokio::sync::broadcast::error::RecvError;

use crate::realtime::{Joined, WorldFeed};

/// A client sends nothing but small pings.
const LARGEST_MESSAGE_BYTES: usize = 1024;
/// A socket that cannot take a frame in this long is gone, whatever the connection says.
const SEND_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);

/// The keyframe a client holds, identifying where in the stream it needs to join.
#[laravel::query]
pub struct Join {
    epoch: u16,
    after: u32,
}

pub async fn show(Query(join): Query<Join>, feed: Inject<WorldFeed>, upgrade: WebSocketUpgrade) -> Response {
    feed.listen();
    let feed = WorldFeed::clone(&feed);

    let upgrade = upgrade.max_message_size(LARGEST_MESSAGE_BYTES);

    Response::new(upgrade.on_upgrade(move |socket| stream_world(socket, feed, join)))
}

async fn stream_world(mut socket: WebSocket, feed: WorldFeed, join: Join) {
    let Some(Joined { backlog, mut live }) = feed.join(join.epoch, join.after) else {
        let _ = send(&mut socket, resync()).await;
        let _ = socket.send(Message::Close(None)).await;
        return;
    };

    for frame in backlog {
        if send(&mut socket, frame).await.is_err() {
            return;
        }
    }

    loop {
        tokio::select! {
            frame = live.recv() => {
                let frame = match frame {
                    Ok(frame) if frame.first() == Some(&(FrameKind::GoAway as u8)) => {
                        let _ = send(&mut socket, frame).await;
                        let _ = socket.send(Message::Close(Some(restarting()))).await;
                        break;
                    }
                    // The simulation restarted: what this client holds describes a city that is gone.
                    Ok(frame) if epoch_of(&frame) != Some(join.epoch) => resync(),
                    Ok(frame) => frame,
                    // A socket too slow to keep up starts over from a fresh keyframe...
                    Err(RecvError::Lagged(_)) => resync(),
                    Err(RecvError::Closed) => break,
                };
                let is_resync = frame.first() == Some(&(FrameKind::Resync as u8));
                if send(&mut socket, frame).await.is_err() || is_resync {
                    break;
                }
            }
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Binary(ping))) => {
                    let pong = protocol::frame(FrameKind::Pong, 0, 0, &ping);
                    if send(&mut socket, pong.into()).await.is_err() {
                        break;
                    }
                }
                // Dropping the socket is the reply: carrying on would stream to a client that has
                // said goodbye, and the browser holds the connection open until it hears back.
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
}

async fn send(socket: &mut WebSocket, frame: Bytes) -> Result<(), axum::Error> {
    match tokio::time::timeout(SEND_WITHIN, socket.send(Message::Binary(frame))).await {
        Ok(sent) => sent,
        Err(elapsed) => Err(axum::Error::new(elapsed)),
    }
}

fn epoch_of(frame: &[u8]) -> Option<u16> {
    Some(u16::from_le_bytes([*frame.get(2)?, *frame.get(3)?]))
}

fn restarting() -> CloseFrame {
    CloseFrame {
        code: close_code::RESTART,
        reason: "restarting".into(),
    }
}

fn resync() -> Bytes {
    protocol::frame(FrameKind::Resync, 0, 0, &[]).into()
}
