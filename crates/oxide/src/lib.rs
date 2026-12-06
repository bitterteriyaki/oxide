//! The oxide server: accepts connections and answers them.

mod handler;

use std::sync::Arc;

use tokio::net::TcpListener;
use tracing::Instrument;

/// Accepts connections forever, handling each one in its own task. Pings
/// are answered with `motd` and `max_players`, with nobody counted online.
/// Players who pass the join checks stay connected until they leave.
pub async fn serve(listener: TcpListener, motd: &str, max_players: u32) {
    let status: Arc<[u8]> = oxide_protocol::status(motd, 0, max_players).into();
    let accept: Arc<[u8]> = handler::acceptance(max_players).into();

    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => {
                tracing::warn!("accept failed: {e}");
                continue;
            }
        };

        let span = tracing::info_span!("conn", %peer);
        let status = Arc::clone(&status);
        let accept = Arc::clone(&accept);

        tokio::spawn(
            async move {
                match handler::handle(stream, &status, &accept).await {
                    Ok(outcome) => tracing::debug!("{outcome}"),
                    Err(e) => tracing::debug!("dropped: {e}"),
                }
            }
            .instrument(span),
        );
    }
}
