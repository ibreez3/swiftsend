mod directory;
mod relay;
mod storage;
mod error;

use directory::registry::Registry;
use directory::auth::AuthService;
use directory::presence::PresenceService;
use directory::trace::TraceService;
use directory::service::DirectoryService;

use swiftsend_proto::signaling::directory_server::DirectoryServer;
use tonic::transport::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter("swiftsend_server=debug,info")
        .init();

    let addr = "0.0.0.0:4433".parse()?;
    tracing::info!("SwiftSend server starting on {}", addr);

    let conn = rusqlite::Connection::open("swiftsend.db")?;
    let registry = Registry::new(conn)?;
    let auth = AuthService::new();
    let presence = PresenceService::new();
    let trace = TraceService::new(registry.db());
    let service = DirectoryService::new(registry, auth, presence, trace);

    Server::builder()
        .add_service(DirectoryServer::new(service))
        .serve(addr)
        .await?;

    Ok(())
}
