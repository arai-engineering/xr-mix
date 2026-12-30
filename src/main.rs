mod advisor;
mod control;
mod dashboard;
mod discovery;
mod driver;
mod fx;
mod mcp;
mod params;
mod server;
mod sessions;
mod setup;
mod snapshots;
mod store;
mod telemetry;
mod terminal;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{self, IsTerminal},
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
    pub mixer_ip: Option<IpAddr>,
    #[serde(skip)]
    pub connection_error: String,
    pub model: String,
    pub firmware: String,
    pub epoch: u64,
    pub values: Values,
    pub meters: BTreeMap<String, Vec<f32>>,
    #[serde(skip)]
    pub telemetry: telemetry::History,
    #[serde(skip)]
    reports: BTreeMap<String, advisor::Report>,
    pub profile: Option<Profile>,
    pub scenes: Vec<String>,
    pub agents: Vec<String>,
    pub viewers: Vec<String>,
    pub reviewers: Vec<String>,
    pub armed: bool,
    pub proposals_only: bool,
    #[serde(skip)]
    pub arm_until: i64,
    #[serde(skip)]
    pub access: Vec<store::Access>,
    #[serde(skip)]
    pub mcp_activity: Vec<String>,
    pub pending: Vec<control::Proposal>,
    pub activity: Vec<String>,
}

// Captured at authentication, before the request can wait for an earlier write.
#[derive(Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    identity: String,
    session: i64,
}

#[derive(Clone)]
pub struct App {
    state: Arc<RwLock<State>>,
    driver: Arc<driver::Driver>,
    db: Arc<Store>,
    serial: Arc<Mutex<()>>,
    clients: Arc<std::sync::atomic::AtomicUsize>,
}

impl App {
    fn new(db: Store, addr: Option<SocketAddr>, profile: Option<Profile>) -> Result<Self> {
        db.arm(false)?;
        let mut initial = State {
            profile,
            demo: addr.is_none(),
            mixer_ip: addr.map(|a| a.ip()),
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
            clients: Arc::default(),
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

// CI supplies the exact version for this merge or preview. Source builds
// without a CI stamp use the package version for this release series.
const VERSION: &str = match option_env!("XR_MIX_BUILD_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

#[derive(Parser)]
#[command(version = VERSION, about)]
struct Cli {
    /// Private credentials, sessions and scenes. Use a distinct directory per mixer.
    #[arg(long, env = "XR_MIX_HOME", global = true)]
    home: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// List compatible XR16 and XR16W mixers on this network without connecting.
    Discover {
        /// Check this IP as well as LAN broadcasts. Defaults to the last synchronized mixer.
        #[arg(long, env = "XR_MIXER")]
        mixer: Option<IpAddr>,
        /// Emit a JSON array, including when there are no replies.
        #[arg(long)]
        json: bool,
    },
    /// Start the console and the Streamable HTTP MCP endpoint.
    Serve {
        /// Connect directly to this IP. Omit to discover mixers on the LAN.
        #[arg(long, env = "XR_MIXER", conflicts_with = "demo")]
        mixer: Option<IpAddr>,
        /// Always show the interactive mixer picker, even for one result.
        #[arg(long, conflicts_with_all = ["demo", "no_tui"])]
        choose: bool,
        /// Print plain logs instead of the interactive terminal dashboard.
        #[arg(long)]
        no_tui: bool,
        /// Open the local console in the default browser on startup.
        #[arg(long, conflicts_with = "mcp_only")]
        open: bool,
        /// Simulate a mixer without sending any network probes.
        #[arg(long)]
        demo: bool,
        /// Disable the browser service. Use --no-tui for line-oriented commands.
        #[arg(long)]
        mcp_only: bool,
        #[arg(long, default_value = "127.0.0.1:8787")]
        listen: SocketAddr,
        #[arg(long, env = "XR_PROFILE")]
        profile: Option<PathBuf>,
    },
    /// Print a new five-minute admin code for the host browser.
    Pair,
    /// Revoke all browser sessions.
    Unpair,
    /// Issue or rotate one agent token (valid for 90 days).
    Agent {
        name: String,
        /// Disallow edits even when armed.
        #[arg(long)]
        read_only: bool,
        /// Allow only evidence-based processing proposals for explicit approval.
        #[arg(long, conflicts_with = "read_only")]
        proposal_only: bool,
    },
    Revoke {
        name: String,
    },
    /// Enable normal agent edits for 15 minutes.
    Arm {
        /// Allow measured proposals only. Direct agent writes stay disabled.
        #[arg(long)]
        proposals_only: bool,
    },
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
    /// Preview a hardware snapshot action. Keep all physical outputs isolated during use.
    Snapshot {
        #[arg(long, env = "XR_MIXER")]
        mixer: IpAddr,
        #[command(flatten)]
        options: snapshots::Options,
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
    let cli = Cli::parse();
    let interactive = matches!(cli.action, Action::Serve { no_tui: false, .. })
        && io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && !std::env::var("TERM").is_ok_and(|v| v == "dumb");
    if !interactive {
        tracing_subscriber::fmt()
            .with_target(false)
            .with_writer(std::io::stderr)
            .init();
    }
    let home = cli
        .home
        .or_else(|| std::env::home_dir().map(|h| h.join(".xr-mix")))
        .context("Set --home")?;
    if let Action::Discover { json, mixer } = cli.action {
        let path = home.join("console.sqlite");
        let preferred = if mixer.is_none() && path.is_file() {
            let conn = rusqlite::Connection::open_with_flags(
                path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            Store::read_last_mixer(&conn)?
        } else {
            mixer
        };
        let found = discovery::scan(preferred).await?;
        if json {
            println!("{}", serde_json::to_string_pretty(&found)?);
        } else if found.is_empty() {
            println!("No XR16 or XR16W replied. Check Wi-Fi or use serve --mixer <IP>.");
        } else {
            println!(
                "{:<16}  {:<7}  {:<10}  NAME",
                "ADDRESS", "MODEL", "FIRMWARE"
            );
            for m in found {
                println!(
                    "{:<16}  {:<7}  {:<10}  {}",
                    m.ip, m.model, m.firmware, m.name
                );
            }
        }
        return Ok(());
    }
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
    if let Action::Backup { mixer } | Action::Setup { mixer, .. } | Action::Snapshot { mixer, .. } =
        cli.action
    {
        let app = App::new(
            Store::new(rusqlite::Connection::open_in_memory()?)?,
            Some(SocketAddr::new(mixer, 10024)),
            None,
        )?;
        app.ready().await?;
        return match cli.action {
            Action::Snapshot { options, .. } => {
                snapshots::run(&app, &home, SocketAddr::new(mixer, 10024), options).await
            }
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
            choose,
            open,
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
            ensure!(
                !choose || interactive,
                "--choose needs an interactive terminal"
            );
            let mut terminal = interactive.then(terminal::Screen::new).transpose()?;
            let run = async {
                let target = if !is_demo && (choose || mixer.is_none()) {
                    let preferred = mixer.or(db.last_mixer()?);
                    let Some(ip) = terminal::select(terminal.as_mut(), preferred, choose).await?
                    else {
                        return Ok(());
                    };
                    Some(ip)
                } else {
                    mixer
                };
                let app = App::new(db, target.map(|ip| SocketAddr::new(ip, 10024)), profile)?;
                server::serve(app, listen, mcp_only, &home, terminal.as_mut(), open).await
            };
            if interactive {
                tokio::select! {
                    result = run => result?,
                    _ = terminal::interrupted() => (),
                }
            } else {
                run.await?;
            }
        }
        Action::Pair => println!("Local admin code: {}", db.pair()?),
        Action::Unpair => db.browsers_off()?,
        Action::Agent {
            name,
            read_only,
            proposal_only,
        } => {
            let token = store::secret();
            db.issue(
                if read_only {
                    "viewer"
                } else if proposal_only {
                    "advisor"
                } else {
                    "agent"
                },
                &name,
                &token,
                90 * 86400,
            )?;
            println!("{token}");
        }
        Action::Revoke { name } => db.revoke(&name)?,
        Action::Arm { proposals_only } => db.set_arm(true, proposals_only)?,
        Action::Disarm => db.arm(false)?,
        _ => unreachable!(),
    }
    Ok(())
}
