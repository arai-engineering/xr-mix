mod control;
mod driver;
mod mcp;
mod params;
mod server;
mod setup;
mod store;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::Arc,
};
use store::Store;
use tokio::sync::{Mutex, RwLock};

type Values = BTreeMap<String, Value>;
#[derive(Clone, Debug, Deserialize, Serialize, schemars::JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub path: String,
    pub value: Value,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Profile {
    #[serde(default)]
    pub layers: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub loops: Vec<(String, String)>,
    #[serde(default)]
    pub groups: Vec<String>,
}

#[derive(Default, Clone, Serialize)]
pub struct State {
    pub demo: bool,
    pub connected: bool,
    pub model: String,
    pub firmware: String,
    pub epoch: u64,
    pub values: Values,
    pub meters: BTreeMap<String, Vec<f32>>,
    pub profile: Option<Profile>,
    pub scenes: Vec<String>,
    pub agents: Vec<String>,
    pub viewers: Vec<String>,
    pub armed: bool,
    pub pending: Vec<control::Proposal>,
    pub activity: Vec<String>,
}

#[derive(Clone)]
pub struct Agent(pub String);

#[derive(Clone)]
pub struct App {
    state: Arc<RwLock<State>>,
    driver: Arc<driver::Driver>,
    db: Arc<Store>,
    serial: Arc<Mutex<()>>,
}

impl App {
    fn new(db: Store, addr: Option<SocketAddr>, profile: Option<Profile>) -> Result<Self> {
        db.arm(false)?;
        let mut initial = State {
            profile,
            demo: addr.is_none(),
            ..Default::default()
        };
        db.refresh(&mut initial)?;
        let state = Arc::new(RwLock::new(initial));
        let driver = Arc::new(driver::start(addr, state.clone()));
        Ok(Self {
            state,
            driver,
            db: Arc::new(db),
            serial: Arc::default(),
        })
    }
    async fn ready(&self) -> Result<()> {
        for _ in 0..1800 {
            if self.state.read().await.connected {
                return Ok(());
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        anyhow::bail!("Mixer synchronization timed out")
    }
}

#[cfg(test)]
async fn test_app() -> App {
    let app = App::new(
        Store::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap(),
        None,
        None,
    )
    .unwrap();
    app.ready().await.unwrap();
    app
}

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Private credentials, sessions and scenes. Use a distinct directory per mixer.
    #[arg(long, env = "XR_MIX_HOME", global = true)]
    home: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Start the console and the Streamable HTTP MCP endpoint.
    Serve {
        #[arg(
            long,
            env = "XR_MIXER",
            required_unless_present = "demo",
            conflicts_with = "demo"
        )]
        mixer: Option<IpAddr>,
        #[arg(long)]
        demo: bool,
        #[arg(long)]
        mcp_only: bool,
        #[arg(long, default_value = "127.0.0.1:8787")]
        listen: SocketAddr,
        #[arg(long, env = "XR_PROFILE")]
        profile: Option<PathBuf>,
    },
    /// Print a new five-minute single-use browser pairing code.
    Pair,
    /// Revoke all browser sessions.
    Unpair,
    /// Issue or rotate one agent token (valid for 90 days).
    Agent {
        name: String,
        /// Disallow edits even when armed.
        #[arg(long)]
        read_only: bool,
    },
    Revoke {
        name: String,
    },
    /// Enable normal agent edits for 15 minutes.
    Arm,
    Disarm,
    /// Create a private TLS server identity for a specific LAN address.
    Cert {
        ip: IpAddr,
    },
    /// Export a private, timestamped mixer state backup.
    Backup {
        #[arg(long, env = "XR_MIXER")]
        mixer: IpAddr,
    },
    /// Preview or install an ordered studio patch. Never run at startup.
    Setup {
        #[arg(long, env = "XR_MIXER")]
        mixer: IpAddr,
        patch: PathBuf,
        #[arg(long)]
        apply: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    let home = cli
        .home
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".xr-mix")))
        .context("Set --home")?;
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(&home)?;
    if let Action::Cert { ip } = cli.action {
        return server::cert(&home, ip);
    }
    if let Action::Backup { mixer } | Action::Setup { mixer, .. } = cli.action {
        let app = App::new(
            Store::new(rusqlite::Connection::open_in_memory()?)?,
            Some(SocketAddr::new(mixer, 10024)),
            None,
        )?;
        app.ready().await?;
        return match cli.action {
            Action::Setup { patch, apply, .. } => {
                setup::install(app, &home, &patch, apply, SocketAddr::new(mixer, 10024)).await
            }
            _ => setup::backup(&app, &home).await,
        };
    }
    let is_demo = matches!(cli.action, Action::Serve { demo: true, .. });
    let db = Store::new(if is_demo {
        rusqlite::Connection::open_in_memory()?
    } else {
        rusqlite::Connection::open(home.join("console.sqlite"))?
    })?;
    match cli.action {
        Action::Serve {
            mixer,
            listen,
            profile,
            mcp_only,
            ..
        } => {
            ensure!(
                !is_demo || listen.ip().is_loopback(),
                "Demo must stay on loopback"
            );
            ensure!(!listen.ip().is_unspecified(), "Bind to a specific LAN IP");
            let profile = profile
                .map(|f| -> Result<Profile> { Ok(serde_json::from_slice(&std::fs::read(f)?)?) })
                .transpose()?;
            let app = App::new(db, mixer.map(|ip| SocketAddr::new(ip, 10024)), profile)?;
            server::serve(app, listen, mcp_only, &home, is_demo).await?;
        }
        Action::Pair => println!("Pairing code: {}", db.pair()?),
        Action::Unpair => db.browsers_off()?,
        Action::Agent { name, read_only } => {
            db.revoke(&name)?;
            let token = store::secret();
            db.issue(
                if read_only { "viewer" } else { "agent" },
                &name,
                &token,
                90 * 86400,
            )?;
            println!("{token}");
        }
        Action::Revoke { name } => db.revoke(&name)?,
        Action::Arm => db.arm(true)?,
        Action::Disarm => db.arm(false)?,
        _ => unreachable!(),
    }
    Ok(())
}
