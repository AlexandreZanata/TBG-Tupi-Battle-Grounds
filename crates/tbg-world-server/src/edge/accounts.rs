//! Forward bounded account requests, holding new requests until the chosen authority is writable.
use super::{Shared, bad};
use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use std::{io, net::SocketAddr, time::Duration};
use tokio::{net::TcpStream, time::timeout};

fn strip_connection_headers(headers: &mut HeaderMap) {
    let named: Vec<_> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(','))
        .filter_map(|s| header::HeaderName::from_bytes(s.trim().as_bytes()).ok())
        .collect();
    for name in named {
        headers.remove(name);
    }
    for name in [
        "connection",
        "upgrade",
        "keep-alive",
        "transfer-encoding",
        "te",
        "trailer",
        "proxy-authenticate",
        "proxy-authorization",
        "proxy-connection",
    ] {
        headers.remove(name);
    }
}
pub(super) async fn proxy(State(edge): State<Shared>, request: Request) -> Response {
    if !matches!(*request.method(), Method::GET | Method::POST | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let Ok(_limit) = edge.account_slots.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let (mut parts, body) = request.into_parts();
    let bytes = match timeout(Duration::from_secs(5), to_bytes(body, 2048)).await {
        Ok(Ok(bytes)) => bytes,
        _ => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
    };
    strip_connection_headers(&mut parts.headers);
    parts.headers.remove(header::CONTENT_LENGTH);
    let Ok((slot, _admitted)) = edge.serving().await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let req = Request::from_parts(parts, Body::from(bytes));
    match timeout(
        Duration::from_secs(8),
        exchange(edge.slots[slot].accounts, req),
    )
    .await
    {
        Ok(Ok(r)) => r,
        _ => StatusCode::BAD_GATEWAY.into_response(),
    }
}

pub(super) async fn exchange(addr: SocketAddr, request: Request) -> io::Result<Response> {
    let tcp = TcpStream::connect(addr).await?;
    let (mut send, conn) = http1::handshake(TokioIo::new(tcp))
        .await
        .map_err(io::Error::other)?;
    tokio::spawn(async move {
        let _ = conn.await;
    });
    let response = send.send_request(request).await.map_err(io::Error::other)?;
    let (mut parts, body) = response.into_parts();
    strip_connection_headers(&mut parts.headers);
    let bytes = to_bytes(Body::new(body), 2 * 1024 * 1024)
        .await
        .map_err(|_| bad("oversize account response"))?;
    Ok(Response::from_parts(parts, Body::from(bytes)))
}

pub(super) async fn inspect(State(edge): State<Shared>, request: Request) -> Response {
    let active = edge.route.borrow().active;
    match timeout(
        Duration::from_secs(2),
        exchange(edge.slots[active].health, request),
    )
    .await
    {
        Ok(Ok(response)) => response,
        _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
