use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "geo", about = "Единый CLI-комбайн гео-платформы")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Инструменты поиска природного водорода
    #[command(subcommand)]
    H2(h2_engine::cli::H2Commands),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::H2(cmd) => h2_engine::cli::handle(cmd).await?,
    }

    Ok(())
}
