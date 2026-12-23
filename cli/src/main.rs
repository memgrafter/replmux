use std::error::Error;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use replmux_runtime_cli::broker::{
    KernelOperation, KernelRequest, KernelResponse, TransportMode, default_socket_path, dispatch,
    serve,
};
use replmux_runtime_cli::mcp::McpServer;
use replmux_runtime_cli::{
    ApiClient, EnvironmentSpec, ReplResponse, Runtime, RuntimeCreate, RuntimeStatus, RuntimeUpdate,
    SnapshotPolicy,
};
use serde::Serialize;
use serde_json::json;

#[derive(Debug, Parser)]
#[command(
    name = "replmux",
    version,
    about = "Manage persistent local kernels, directly or through an optional broker"
)]
struct Cli {
    #[arg(
        long,
        global = true,
        env = "REPLMUX_API_URL",
        default_value = "http://127.0.0.1:8000"
    )]
    api_url: String,

    #[arg(long, global = true, help = "Print JSON instead of a table")]
    json: bool,

    #[arg(long, global = true, env = "REPLMUX_KERNEL_DIR")]
    kernel_dir: Option<PathBuf>,

    #[arg(long, global = true, env = "REPLMUX_PYTHON")]
    python: Option<PathBuf>,

    #[arg(long, global = true, env = "REPLMUX_KERNEL_SCRIPT")]
    kernel_script: Option<PathBuf>,

    #[arg(long, global = true, default_value = "auto")]
    transport: TransportMode,

    #[arg(long, global = true, env = "REPLMUX_BROKER_SOCKET")]
    broker_socket: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Provision the default Python worker (no broker or service installation).
    Setup {
        /// Base Python with venv and pip support.
        #[arg(long, default_value = "python3")]
        base_python: PathBuf,
        /// Create a new environment without changing the old one.
        #[arg(long)]
        recreate: bool,
    },
    /// Deprecated: HTTP metadata CRUD only; does not launch kernels.
    #[command(
        hide = true,
        long_about = "Deprecated HTTP metadata CRUD. Requires the separate metadata API; does not launch kernels or use --transport. Use replmux kernel for local or broker-backed REPLs. --python configures kernel execution, not these metadata records."
    )]
    Runtime {
        #[command(subcommand)]
        command: RuntimeCommand,
    },
    /// Manage kernels using the same operations locally or through the broker.
    Kernel {
        #[command(subcommand)]
        command: KernelCommand,
    },
    Mcp,
    /// Run the optional Unix-socket broker (not the HTTP metadata API).
    Serve,
    #[command(hide = true)]
    Create {
        name: String,
    },
    #[command(hide = true)]
    List,
    #[command(hide = true)]
    Connect {
        name: String,
    },
    #[command(hide = true)]
    Delete {
        name: String,
    },
    #[command(hide = true)]
    Exec {
        name: String,
        code: String,
    },
}

#[derive(Debug, Subcommand)]
enum KernelCommand {
    Create {
        name: String,
        #[arg(long)]
        kernelspec: Option<String>,
    },
    List,
    Attach {
        name: String,
        connection_file: PathBuf,
    },
    Connect {
        name: String,
    },
    Delete {
        name: String,
    },
    Exec {
        name: String,
        code: String,
    },
    Complete {
        name: String,
        code: String,
        #[arg(long)]
        cursor: Option<usize>,
    },
    Inspect {
        name: String,
        code: String,
        #[arg(long)]
        cursor: Option<usize>,
        #[arg(long, default_value_t = 0)]
        detail_level: u8,
    },
    Info {
        name: String,
    },
    IsComplete {
        name: String,
        code: String,
    },
    Interrupt {
        name: String,
    },
    Heartbeat {
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum RuntimeCommand {
    Create(CreateArgs),
    List(ListArgs),
    Get { runtime_id: String },
    Update(UpdateArgs),
    Delete { runtime_id: String },
}

#[derive(Debug, Args)]
struct CreateArgs {
    name: String,

    #[arg(long, default_value = "python")]
    language: String,

    #[arg(long, default_value = "python")]
    environment_kind: String,

    #[arg(long, default_value = "python3")]
    executable: String,

    #[arg(long)]
    environment_digest: Option<String>,

    #[arg(long, default_value_t = 25)]
    snapshot_interval: u32,

    #[arg(long, default_value = "logical")]
    snapshot_mode: String,
}

#[derive(Debug, Args)]
struct ListArgs {
    #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..=100))]
    limit: u32,

    #[arg(long, default_value_t = 0)]
    offset: u64,

    #[arg(long)]
    status: Option<RuntimeStatus>,
}

#[derive(Debug, Args)]
struct UpdateArgs {
    runtime_id: String,

    #[arg(long)]
    name: Option<String>,

    #[arg(long)]
    language: Option<String>,

    #[arg(long)]
    status: Option<RuntimeStatus>,

    #[arg(long)]
    environment_kind: Option<String>,

    #[arg(long)]
    executable: Option<String>,

    #[arg(long)]
    environment_digest: Option<String>,

    #[arg(long)]
    snapshot_interval: Option<u32>,

    #[arg(long)]
    snapshot_mode: Option<String>,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    match cli.command {
        Command::Setup {
            base_python,
            recreate,
        } => {
            let mut command = std::process::Command::new(&base_python);
            command
                .arg("-c")
                .arg(include_str!("../assets/setup_runtime.py"))
                .arg(replmux_runtime_cli::kernel::runtime_directory())
                .arg(include_str!("../assets/python_minimal_kernel.py"));
            if recreate {
                command.arg("--recreate");
            }
            let status = command.status()?;
            if !status.success() {
                return Err(
                    "setup failed; use a Python with venv and pip support via --base-python".into(),
                );
            }
            Ok(())
        }
        Command::Runtime { command } => {
            eprintln!(
                "warning: runtime is deprecated HTTP metadata CRUD, not kernel execution; use replmux kernel for local or broker-backed REPLs"
            );
            let client = ApiClient::new(&cli.api_url)?;
            run_runtime(&client, command, cli.json)
        }
        Command::Kernel { command } => run_kernel(
            command,
            cli.json,
            cli.kernel_dir,
            cli.python,
            cli.kernel_script,
            cli.transport,
            cli.broker_socket.unwrap_or_else(default_socket_path),
        ),
        Command::Mcp => McpServer::new(
            cli.kernel_dir,
            cli.python,
            cli.kernel_script,
            cli.transport,
            cli.broker_socket.unwrap_or_else(default_socket_path),
        )
        .serve()
        .map_err(Into::into),
        Command::Serve => {
            serve(&cli.broker_socket.unwrap_or_else(default_socket_path)).map_err(Into::into)
        }
        Command::Create { name } => run_kernel(
            KernelCommand::Create {
                name,
                kernelspec: None,
            },
            cli.json,
            cli.kernel_dir,
            cli.python,
            cli.kernel_script,
            cli.transport,
            cli.broker_socket.unwrap_or_else(default_socket_path),
        ),
        Command::List => run_kernel(
            KernelCommand::List,
            cli.json,
            cli.kernel_dir,
            cli.python,
            cli.kernel_script,
            cli.transport,
            cli.broker_socket.unwrap_or_else(default_socket_path),
        ),
        Command::Connect { name } => run_kernel(
            KernelCommand::Connect { name },
            cli.json,
            cli.kernel_dir,
            cli.python,
            cli.kernel_script,
            cli.transport,
            cli.broker_socket.unwrap_or_else(default_socket_path),
        ),
        Command::Delete { name } => run_kernel(
            KernelCommand::Delete { name },
            cli.json,
            cli.kernel_dir,
            cli.python,
            cli.kernel_script,
            cli.transport,
            cli.broker_socket.unwrap_or_else(default_socket_path),
        ),
        Command::Exec { name, code } => run_kernel(
            KernelCommand::Exec { name, code },
            cli.json,
            cli.kernel_dir,
            cli.python,
            cli.kernel_script,
            cli.transport,
            cli.broker_socket.unwrap_or_else(default_socket_path),
        ),
    }
}

fn run_kernel(
    command: KernelCommand,
    json_output: bool,
    kernel_dir: Option<PathBuf>,
    python: Option<PathBuf>,
    kernel_script: Option<PathBuf>,
    transport: TransportMode,
    broker_socket: PathBuf,
) -> Result<(), Box<dyn Error>> {
    let operation = match command {
        KernelCommand::Create { name, kernelspec } => KernelOperation::Create { name, kernelspec },
        KernelCommand::List => KernelOperation::List,
        KernelCommand::Attach {
            name,
            connection_file,
        } => KernelOperation::Attach {
            name,
            connection_file,
        },
        KernelCommand::Connect { name } => KernelOperation::Connect { name },
        KernelCommand::Delete { name } => KernelOperation::Delete { name },
        KernelCommand::Exec { name, code } => KernelOperation::Exec { name, code },
        KernelCommand::Complete { name, code, cursor } => {
            KernelOperation::Complete { name, code, cursor }
        }
        KernelCommand::Inspect {
            name,
            code,
            cursor,
            detail_level,
        } => KernelOperation::Inspect {
            name,
            code,
            cursor,
            detail_level,
        },
        KernelCommand::Info { name } => KernelOperation::KernelInfo { name },
        KernelCommand::IsComplete { name, code } => KernelOperation::IsComplete { name, code },
        KernelCommand::Interrupt { name } => KernelOperation::Interrupt { name },
        KernelCommand::Heartbeat { name } => KernelOperation::Heartbeat { name },
    };
    let response = dispatch(
        KernelRequest {
            operation,
            kernel_dir,
            python,
            kernel_script,
        },
        transport,
        &broker_socket,
    )?;
    match response {
        KernelResponse::Created { name, pid } => {
            if json_output {
                print_json(&json!({"name": name, "pid": pid, "status": "running"}))?;
            } else {
                println!("Kernel '{name}' started (pid {pid})");
            }
        }
        KernelResponse::Listed { kernels } => {
            if json_output {
                print_json(&kernels)?;
            } else if kernels.is_empty() {
                println!("No kernels found.");
            } else {
                println!("{:<24} {:<10} STATUS", "NAME", "PID");
                for kernel in kernels {
                    let pid = kernel
                        .pid
                        .map_or_else(|| "?".to_owned(), |pid| pid.to_string());
                    println!("{:<24} {:<10} {}", kernel.name, pid, kernel.status);
                }
            }
        }
        KernelResponse::Attached { name } => {
            if json_output {
                print_json(&json!({"name": name, "attached": true}))?;
            } else {
                println!("Kernel '{name}' attached.");
            }
        }
        KernelResponse::Connected { connection } => print_json(&connection)?,
        KernelResponse::Deleted { name } => {
            if json_output {
                print_json(&json!({"name": name, "deleted": true}))?;
            } else {
                println!("Kernel '{name}' shut down.");
            }
        }
        KernelResponse::Executed { response } => {
            if json_output {
                print_json(&response)?;
            } else {
                print_repl_response(&response)?;
            }
        }
        KernelResponse::JupyterReply { message } => {
            if json_output {
                print_json(&message)?;
            } else {
                print_json(&message.content)?;
            }
        }
        KernelResponse::InterruptSignalSent { pid } => {
            if json_output {
                print_json(&json!({
                    "status": "signal_sent",
                    "interrupt_mode": "signal",
                    "process_group": pid,
                    "cancellation_confirmed": false,
                }))?;
            } else {
                println!("SIGINT sent to kernel process group {pid}; cancellation is not confirmed.");
            }
        }
        KernelResponse::Heartbeat { alive } => {
            if json_output {
                print_json(&json!({"alive": alive}))?;
            } else {
                println!("{}", if alive { "alive" } else { "unresponsive" });
            }
            if !alive {
                return Err("kernel heartbeat is unresponsive".into());
            }
        }
    }
    Ok(())
}

fn print_repl_response(response: &ReplResponse) -> Result<(), Box<dyn Error>> {
    if !response.ok {
        return Err(response
            .error
            .clone()
            .unwrap_or_else(|| "kernel execution failed".to_owned())
            .into());
    }
    if response.mode.as_deref() == Some("eval") {
        if let Some(result) = &response.result {
            match result {
                serde_json::Value::String(value) => println!("{value}"),
                value => println!("{value}"),
            }
        }
    }
    if !response.stdout.is_empty() {
        print!("{}", response.stdout);
    }
    if !response.stderr.is_empty() {
        eprint!("{}", response.stderr);
    }
    Ok(())
}

fn run_runtime(
    client: &ApiClient,
    command: RuntimeCommand,
    json_output: bool,
) -> Result<(), Box<dyn Error>> {
    match command {
        RuntimeCommand::Create(args) => {
            let mut request = RuntimeCreate::new(args.name);
            request.language = args.language;
            request.environment = EnvironmentSpec {
                kind: args.environment_kind,
                executable: args.executable,
                digest: args.environment_digest,
            };
            request.snapshot_policy = SnapshotPolicy {
                interval_executions: args.snapshot_interval,
                mode: args.snapshot_mode,
            };
            print_runtime(&client.create_runtime(&request)?, json_output)?;
        }
        RuntimeCommand::List(args) => {
            let runtimes = client.list_runtimes(args.limit, args.offset, args.status)?;
            if json_output {
                print_json(&runtimes)?;
            } else {
                println!(
                    "{:<35}  {:<24}  {:<11}  {:<10}  REV",
                    "ID", "NAME", "STATUS", "LANGUAGE"
                );
                for runtime in runtimes.items {
                    println!(
                        "{:<35}  {:<24}  {:<11}  {:<10}  {}",
                        runtime.id,
                        runtime.name,
                        runtime.status,
                        runtime.language,
                        runtime.revision
                    );
                }
                println!("\n{} runtime(s)", runtimes.total);
            }
        }
        RuntimeCommand::Get { runtime_id } => {
            print_runtime(&client.get_runtime(&runtime_id)?, json_output)?;
        }
        RuntimeCommand::Update(args) => {
            let needs_current = args.environment_kind.is_some()
                || args.executable.is_some()
                || args.environment_digest.is_some()
                || args.snapshot_interval.is_some()
                || args.snapshot_mode.is_some();
            let current = if needs_current {
                Some(client.get_runtime(&args.runtime_id)?)
            } else {
                None
            };
            let environment = current.as_ref().and_then(|runtime| {
                if args.environment_kind.is_none()
                    && args.executable.is_none()
                    && args.environment_digest.is_none()
                {
                    return None;
                }
                let mut value = runtime.environment.clone();
                if let Some(kind) = args.environment_kind {
                    value.kind = kind;
                }
                if let Some(executable) = args.executable {
                    value.executable = executable;
                }
                if let Some(digest) = args.environment_digest {
                    value.digest = Some(digest);
                }
                Some(value)
            });
            let snapshot_policy = current.as_ref().and_then(|runtime| {
                if args.snapshot_interval.is_none() && args.snapshot_mode.is_none() {
                    return None;
                }
                let mut value = runtime.snapshot_policy.clone();
                if let Some(interval) = args.snapshot_interval {
                    value.interval_executions = interval;
                }
                if let Some(mode) = args.snapshot_mode {
                    value.mode = mode;
                }
                Some(value)
            });
            let request = RuntimeUpdate {
                name: args.name,
                language: args.language,
                environment,
                snapshot_policy,
                status: args.status,
            };
            if request.is_empty() {
                return Err("update requires at least one field".into());
            }
            print_runtime(
                &client.update_runtime(&args.runtime_id, &request)?,
                json_output,
            )?;
        }
        RuntimeCommand::Delete { runtime_id } => {
            client.delete_runtime(&runtime_id)?;
            if json_output {
                print_json(&json!({"deleted": runtime_id}))?;
            } else {
                println!("Deleted {runtime_id}");
            }
        }
    }
    Ok(())
}

fn print_runtime(runtime: &Runtime, json_output: bool) -> Result<(), serde_json::Error> {
    if json_output {
        return print_json(runtime);
    }
    println!("id:                {}", runtime.id);
    println!("name:              {}", runtime.name);
    println!("status:            {}", runtime.status);
    println!("language:          {}", runtime.language);
    println!("executable:        {}", runtime.environment.executable);
    println!("worker generation: {}", runtime.worker_generation);
    println!("revision:          {}", runtime.revision);
    println!("created:           {}", runtime.created_at);
    println!("updated:           {}", runtime.updated_at);
    Ok(())
}

fn print_json<T: Serialize>(value: &T) -> Result<(), serde_json::Error> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn setup_has_explicit_base_python_and_recreation_options() {
        let cli = Cli::try_parse_from([
            "replmux", "setup", "--base-python", "/opt/python", "--recreate",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Setup { base_python, recreate: true }
                if base_python == PathBuf::from("/opt/python")
        ));
    }

    #[test]
    fn legacy_metadata_commands_still_parse_but_are_hidden() {
        let cli = Cli::try_parse_from(["replmux", "runtime", "create", "legacy"]).unwrap();
        assert!(matches!(cli.command, Command::Runtime { .. }));
        let command = Cli::command();
        assert!(command.find_subcommand("runtime").unwrap().is_hide_set());
        assert!(command.find_subcommand("setup").is_some());
    }
}
