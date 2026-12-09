use std::path::{Path, PathBuf};

use anyhow::Context;
use chargesim::api;
use chargesim::config::Config;
use chargesim::supervisor::Simulator;
use clap::{Parser, Subcommand};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

/// OCPP 1.6J 充電樁模擬器
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// 啟動場站，直到按下 Ctrl+C
    Run {
        /// 場站設定檔（TOML）
        #[arg(long)]
        config: PathBuf,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    // stdout 留給 CLI 輸出，log 走 stderr；可用 RUST_LOG 調整等級。
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
    match cli.command {
        Command::Run { config } => run(&config).await,
    }
}

async fn run(path: &Path) -> anyhow::Result<()> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("無法讀取 {}", path.display()))?;
    let config = Config::parse(&text)?;
    // 先佔用 port，失敗時還沒有任何樁連上 CSMS。
    let listener = TcpListener::bind(config.api.listen)
        .await
        .with_context(|| format!("無法監聽 {}", config.api.listen))?;
    println!("網頁介面：http://{}", listener.local_addr()?);

    let station = Simulator::start(config).await?;
    let shutdown = station.clone();
    axum::serve(listener, api::router(station.clone()))
        .with_graceful_shutdown(async move {
            wait_for_ctrl_c().await;
            shutdown.shutdown().await;
        })
        .await?;
    println!("正在關閉所有充電樁…");
    station.shutdown().await;
    Ok(())
}

async fn wait_for_ctrl_c() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "無法監聽 Ctrl+C，立即關閉");
    }
}
