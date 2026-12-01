mod composition;
mod vars;

use std::process::ExitCode;

use infrastructure::postgres;
use vars::{VarError, Vars};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let vars = Vars::new(|key| std::env::var(key).ok());
    let invalid = |error: VarError| format!("invalid configuration: {error}");
    let bind_address = vars
        .parsed_or("SERVER_BIND_ADDRESS", "127.0.0.1:9002", "a socket address")
        .map_err(invalid)?;
    let database_url = vars.required("DATABASE_URL").map_err(invalid)?;

    let pool = postgres::connect(&database_url).await?;
    let server = composition::server(&vars, &pool).await.map_err(invalid)?;
    server.serve(bind_address).await
}
