use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use city_sim::protocol::{self, FrameKind};
use laravel::prelude::*;
use tokio::time::MissedTickBehavior;

const TICK: Duration = Duration::from_millis(100);

// Spike payload: stands in for a tick's departure records until the simulation feeds this socket...
const PLACEHOLDER_PAYLOAD: [u8; 2048] = [0; 2048];

pub async fn show(upgrade: WebSocketUpgrade) -> Response {
    Response::new(upgrade.on_upgrade(stream_ticks))
}

async fn stream_ticks(mut socket: WebSocket) {
    let mut ticker = tokio::time::interval(TICK);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut tick = 0;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                let frame = protocol::frame(FrameKind::Tick, 0, tick, &PLACEHOLDER_PAYLOAD);
                if socket.send(Message::Binary(frame.into())).await.is_err() {
                    break;
                }
                tick += 1;
            }
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Binary(ping))) => {
                    let pong = protocol::frame(FrameKind::Pong, 0, tick, &ping);
                    if socket.send(Message::Binary(pong.into())).await.is_err() {
                        break;
                    }
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => break,
            },
        }
    }
}
