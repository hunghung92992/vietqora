use crate::routes::mod015::alerts::gate;
use crate::state::AppState;
use axum::{
    Extension, Router,
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::sse::{Event, KeepAlive, Sse},
    routing::get,
};
use std::convert::Infallible;
use tokio_stream::Stream;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/events/stream", get(stream))
}

async fn stream(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<
    (
        HeaderMap,
        Sse<impl Stream<Item = Result<Event, Infallible>>>,
    ),
    ApiError,
> {
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    gate(&mut tx, &c).await?;
    tx.commit().await?;

    let tenant = c.tenant_id;
    let rx = s.alert_events.subscribe();
    let events = BroadcastStream::new(rx).filter_map(move |item| match item {
        Ok(e) if e.tenant_id == tenant => Some(Ok(Event::default()
            .event(e.event_type)
            .json_data(e.payload)
            .unwrap_or_else(|_| Event::default()))),
        _ => None,
    });
    let sse = Sse::new(events).keep_alive(
        KeepAlive::new()
            .interval(std::time::Duration::from_secs(25))
            .text("heartbeat"),
    );
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert("x-accel-buffering", HeaderValue::from_static("no"));
    Ok((headers, sse))
}
