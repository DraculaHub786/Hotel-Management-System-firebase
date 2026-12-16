use axum::response::sse::{Event, KeepAlive, Sse};
use chrono::Utc;
use dashmap::DashMap;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct SyncEvent {
    pub id: String,
    pub channel: String,
    pub event: String,
    pub data: Value,
    pub timestamp: String,
}

#[derive(Default)]
pub struct SyncHub {
    channels: DashMap<String, broadcast::Sender<SyncEvent>>,
}

impl SyncHub {
    pub fn new() -> Self {
        Self::default()
    }

    fn sender_for(&self, channel: &str) -> broadcast::Sender<SyncEvent> {
        self.channels
            .entry(channel.to_string())
            .or_insert_with(|| {
                let (tx, _) = broadcast::channel(256);
                tx
            })
            .clone()
    }

    pub fn publish(&self, channel: &str, event: &str, data: Value) {
        let evt = SyncEvent {
            id: Uuid::new_v4().simple().to_string()[..12].to_string(),
            channel: channel.to_string(),
            event: event.to_string(),
            data,
            timestamp: Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        };
        if let Some(tx) = self.channels.get(channel) {
            let _ = tx.send(evt);
        }
    }

    pub fn subscribe(
        &self,
        allowed_channels: Vec<String>,
    ) -> Sse<impl futures::Stream<Item = Result<Event, Infallible>>> {
        let (merged_tx, merged_rx) = tokio::sync::mpsc::channel::<SyncEvent>(256);

        for ch in &allowed_channels {
            let mut rx = self.sender_for(ch).subscribe();
            let tx_clone = merged_tx.clone();
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(ev) => {
                            if tx_clone.send(ev).await.is_err() {
                                break;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }

        let init_json = json!({
            "status": "connected",
            "channels": allowed_channels,
        })
        .to_string();
        let initial = futures::stream::once(async move {
            Ok::<Event, Infallible>(Event::default().event("connected").data(init_json))
        });

        let updates = tokio_stream::wrappers::ReceiverStream::new(merged_rx).map(|ev| {
            let payload = json!({
                "id": ev.id,
                "channel": ev.channel,
                "event": ev.event,
                "data": ev.data,
                "timestamp": ev.timestamp,
            })
            .to_string();
            Ok::<Event, Infallible>(Event::default().id(ev.id).event(ev.event).data(payload))
        });

        let _unused = std::mem::size_of::<BroadcastStream<SyncEvent>>();
        Sse::new(initial.chain(updates)).keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("ping"),
        )
    }
}

pub fn resolve_allowed_channels(
    requested: Vec<String>,
    user_role: &str,
    staff_role: Option<&str>,
    user_email: Option<&str>,
    room_number: Option<&str>,
) -> Vec<String> {
    let mut allowed = HashSet::new();
    for ch in requested {
        if ch == "announcements" {
            allowed.insert(ch);
        } else if matches!(user_role, "admin" | "super_admin" | "manager") {
            allowed.insert(ch);
        } else if user_role == "guest" {
            if let Some(rn) = room_number {
                if ch == format!("guest:{rn}") {
                    allowed.insert(ch);
                    continue;
                }
            }
            if let Some(em) = user_email {
                if ch == format!("guest:{em}") {
                    allowed.insert(ch);
                }
            }
        } else {
            let eff = staff_role.unwrap_or(user_role);
            let ok = match eff {
                "front_desk" => matches!(ch.as_str(), "front_desk" | "housekeeping" | "pos"),
                "kitchen" | "chef" => matches!(ch.as_str(), "kitchen" | "pos"),
                "housekeeping" => matches!(ch.as_str(), "housekeeping" | "front_desk"),
                "pos" => matches!(ch.as_str(), "pos" | "kitchen"),
                "maintenance" => ch == "maintenance",
                "events" => matches!(ch.as_str(), "events" | "banquets"),
                "concierge" => ch == "concierge" || ch.starts_with("guest:"),
                _ => false,
            };
            if ok {
                allowed.insert(ch);
            }
        }
    }
    if allowed.is_empty() {
        allowed.insert("announcements".to_string());
    }
    allowed.into_iter().collect()
}
