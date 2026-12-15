// SPDX-License-Identifier: AGPL-3.0-or-later

//! `jura`: command-line client for the Jura Trace local REST API.
//!
//! A thin client. Every analysis runs in the server (the Jura Trace app, or
//! `jura-trace-api`); this binary uploads, waits, prints the response and
//! exits with a code from the published contract (`exit.rs`).
//!
//! Design: `docs/design/v1.2.0-headless-api-and-cli.md` sections 5, 7 and 8.

mod client;
mod config;
mod exit;
mod inputs;
mod pretty;
mod setup;
mod verdict;

use std::io::{IsTerminal, Write};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand, ValueEnum};
use serde_json::Value;

use client::Client;
use config::KeySource;
use exit::{Exit, Failure};
use verdict::FailOn;

#[derive(Parser)]
#[command(
    name = "jura",
    version,
    about = "Command-line client for the Jura Trace local REST API",
    long_about = "Command-line client for the Jura Trace local REST API.\n\n\
        The analysis runs in Jura Trace (the app, or jura-trace-api), on this \
        machine by default. Results are evidence for a person to weigh, not a \
        finding that content is genuine or false.\n\n\
        To start: `jura auth setup` stores a key for this computer.\n\n\
        Exit codes: 0 done (whatever the verdict), 1 usage, 2 unreachable, 3 auth, \
        4 local file, 5 unsupported content, 6 server error, 7 timeout, \
        8 incomplete, 20 --fail-on threshold met. With several files, the \
        earliest failure's code, else 20 if any file met --fail-on, else 0."
)]
struct Cli {
    #[command(flatten)]
    global: Global,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Global {
    /// API address. Also JURA_API_URL. Default http://127.0.0.1:8300
    #[arg(long, global = true, value_name = "URL")]
    api_url: Option<String>,
    /// API key. Also JURA_API_KEY, or the OS keyring (`jura auth set-key`).
    /// The least safe of the three: it lands in shell history.
    #[arg(long, global = true, value_name = "KEY")]
    api_key: Option<String>,
    /// Output format. `text` is for people and may change in any release;
    /// scripts use `json`, which is the API response body, or `ndjson`, one
    /// line per input naming the input and its exit code.
    #[arg(long, global = true, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// With --format json, one line per document instead of pretty-printed.
    #[arg(long, global = true)]
    compact: bool,
    /// Seconds to wait for each response; 0 waits indefinitely.
    #[arg(long, global = true, value_name = "SECS", default_value_t = 600)]
    timeout: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Text,
    Json,
    /// One line per input for `verify`:
    /// {"input": ..., "exit": n, "response": <the API body>} on success,
    /// {"input": ..., "exit": n, "error": {"message": ...}} on failure.
    Ndjson,
}

#[derive(Subcommand)]
enum Command {
    /// Check files, folders or a URL, and print the results.
    ///
    /// Exits 0 whenever an analysis was produced, including a low-trust one.
    /// Use --fail-on to exit 20 on a band, and --require-complete to exit 8 on
    /// a degraded result.
    ///
    /// Folders and wildcard patterns (such as *.jpg, quoted or not, in any
    /// shell, PowerShell included) are expanded by jura. Files found that way
    /// are limited to the types Check reads (JPEG, PNG, TIFF, WebP, HEIC,
    /// AVIF and PDF, and MP4, MOV and M4A for Content Credentials only); others are skipped and counted, and hidden files are
    /// left out. A file named directly is always sent. Files are checked one
    /// at a time, in sorted order, and a summary goes to stderr.
    ///
    /// With several files the exit code is the earliest failure's (1 to 8), else
    /// 20 if any file met --fail-on, else 0. Every file is tried, except that
    /// an unreachable server (2) or a refused key (3) stops the run.
    Verify(VerifyArgs),
    /// Add Content Credentials (a C2PA manifest) naming you as the creator,
    /// and write the signed copy.
    ///
    /// Signs JPEG, PNG, TIFF and WebP images. The original is never changed.
    /// The signed copy goes beside it as <name>_signed.<ext> unless --output
    /// says otherwise.
    Sign(SignArgs),
    /// Print the versions of this client, the server and its API.
    Version,
    /// Store, inspect or test the API key.
    #[command(subcommand)]
    Auth(AuthCommand),
}

#[derive(Args)]
struct SignArgs {
    /// The file to sign: a JPEG, PNG, TIFF or WebP image.
    #[arg(value_name = "PATH")]
    path: PathBuf,
    /// The creator or rights holder to name in the credentials.
    #[arg(long, value_name = "NAME")]
    creator: String,
    /// How the file was made, written into the credentials as the IPTC
    /// digital source type. There is no default: the signer must say.
    #[arg(long, value_enum, value_name = "HOW")]
    made_with: MadeWith,
    /// The AI tool used, for ai-assisted or ai-generated (up to 80
    /// characters). Ignored for the other choices.
    #[arg(long, value_name = "NAME")]
    model: Option<String>,
    /// An SPDX licence identifier to record, such as CC-BY-4.0.
    #[arg(long, value_name = "SPDX")]
    license: Option<String>,
    /// Where to write the signed copy.
    #[arg(long, short = 'o', value_name = "PATH")]
    output: Option<PathBuf>,
    /// Replace the output file if it exists.
    #[arg(long)]
    force: bool,
    /// Ask for a trusted timestamp in the signature. Only needed when the
    /// installation is in Standard network mode and nobody has chosen; it
    /// must agree with a choice already made.
    #[arg(long, conflicts_with = "no_timestamp")]
    timestamp: bool,
    /// Sign without a trusted timestamp (no network request). The same
    /// conditions as --timestamp.
    #[arg(long)]
    no_timestamp: bool,
    /// Leave the picture's GPS location and camera serial numbers out of
    /// the signed copy. Off by default: the copy keeps every field. The
    /// original file is never changed.
    #[arg(long)]
    remove_location: bool,
}

/// How the signed file was made.
#[derive(Clone, Copy, clap::ValueEnum)]
enum MadeWith {
    /// A camera or scanner, without AI.
    Capture,
    /// People using software, without AI.
    DigitalCreation,
    /// People with help from AI.
    AiAssisted,
    /// Made by AI.
    AiGenerated,
}

impl MadeWith {
    /// The value the sign route takes.
    fn api_value(self) -> &'static str {
        match self {
            MadeWith::Capture => "capture",
            MadeWith::DigitalCreation => "digital_creation",
            MadeWith::AiAssisted => "ai_assisted",
            MadeWith::AiGenerated => "ai_generated",
        }
    }
}

#[derive(Args)]
struct VerifyArgs {
    /// Files, folders or wildcard patterns, checked one after another.
    #[arg(
        value_name = "PATH",
        required_unless_present = "url",
        conflicts_with = "url"
    )]
    paths: Vec<PathBuf>,
    /// Look in subfolders of each folder too. Without it, a folder is read
    /// one level deep and its subfolders are counted, not opened.
    #[arg(long, short = 'r', conflicts_with = "url")]
    recursive: bool,
    /// Ask the server to download and analyse this URL instead.
    #[arg(long, value_name = "URL")]
    url: Option<String>,
    /// quick, standard or deep. The server's default is deep for files and
    /// standard for a URL.
    #[arg(long, value_enum)]
    mode: Option<Mode>,
    /// Exit 20 when the verdict band is this or worse. An inconclusive
    /// verdict exits 8.
    #[arg(long, value_enum, value_name = "BAND")]
    fail_on: Option<FailOn>,
    /// Exit 8 when some analysis services were unavailable.
    #[arg(long)]
    require_complete: bool,
    /// Wait until the analysis engine is ready before sending, for up to
    /// SECS (default 300).
    #[arg(long, value_name = "SECS", num_args = 0..=1, default_missing_value = "300")]
    wait_ready: Option<u64>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    Quick,
    Standard,
    Deep,
}

impl Mode {
    fn as_str(self) -> &'static str {
        match self {
            Mode::Quick => "quick",
            Mode::Standard => "standard",
            Mode::Deep => "deep",
        }
    }
}

#[derive(Subcommand)]
enum AuthCommand {
    /// Make a key for this computer and store it in the OS keyring, in one
    /// step.
    ///
    /// Runs the jura-trace-api installed beside jura to add a key to the
    /// Jura Trace app's database (safe while the app is open), stores the
    /// key without showing it, then checks that the API accepts it. The key
    /// is named after this computer, as Settings, API Keys will show it.
    ///
    /// Exits 0 when a key is stored (also when nothing is answering yet to
    /// check it), 1 when setup could not finish, 3 when the API refused the
    /// key.
    Setup {
        /// The key's name, as shown in Settings, API Keys. Default: this
        /// computer's name.
        #[arg(long, value_name = "LABEL")]
        name: Option<String>,
        /// Replace a key already stored in the OS keyring. The old key stays
        /// active until you revoke it in Settings, API Keys.
        #[arg(long)]
        force: bool,
        /// Also print the key, alone, on stdout. For machines with no OS
        /// keyring: export JURA_API_KEY="$(jura auth setup --print-key)".
        #[arg(long)]
        print_key: bool,
        /// The database to add the key to, for a jura-trace-api started with
        /// --db. Default: the Jura Trace app's database.
        #[arg(long, value_name = "PATH")]
        db: Option<PathBuf>,
    },
    /// Store a key in the OS keyring. Pass `-` to read it from stdin, which
    /// keeps it out of shell history.
    SetKey {
        #[arg(value_name = "KEY")]
        key: String,
    },
    /// Show which key is in use and where it came from.
    ShowKey {
        /// Print the whole key, not a masked form.
        #[arg(long)]
        reveal: bool,
    },
    /// Check that a key is configured and that the server accepts it.
    Status,
    /// Remove the key from the OS keyring.
    ClearKey,
}

fn main() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            // clap exits 2 for usage errors, which this contract gives to
            // "unreachable". Help and --version are not errors.
            let _ = e.print();
            let code = if e.use_stderr() {
                Exit::Usage
            } else {
                Exit::Success
            };
            std::process::exit(code.code());
        }
    };
    let code = match run(cli) {
        Ok(code) => code,
        Err(f) => {
            eprintln!("jura: {f}");
            f.exit
        }
    };
    std::process::exit(code.code());
}

struct Ctx {
    global: Global,
}

impl Ctx {
    fn api_url(&self) -> String {
        self.global
            .api_url
            .clone()
            .or_else(|| std::env::var("JURA_API_URL").ok().filter(|v| !v.is_empty()))
            .unwrap_or_else(|| config::DEFAULT_API_URL.to_string())
    }

    fn key(&self) -> Option<(String, KeySource)> {
        let env = std::env::var("JURA_API_KEY").ok();
        config::resolve_key(
            self.global.api_key.as_deref(),
            env.as_deref(),
            config::keyring_get,
        )
    }

    /// True when a key from --api-key or JURA_API_KEY would be used before
    /// the keyring.
    fn key_overridden(&self) -> bool {
        let set = |v: Option<String>| v.is_some_and(|v| !v.trim().is_empty());
        set(self.global.api_key.clone()) || set(std::env::var("JURA_API_KEY").ok())
    }

    fn client(&self) -> Result<Client, Failure> {
        let timeout = (self.global.timeout > 0).then(|| Duration::from_secs(self.global.timeout));
        Client::new(&self.api_url(), self.key().map(|(k, _)| k), timeout)
    }

    /// Print a response body: verbatim JSON, or text for a person.
    fn print(&self, label: &str, resp: &client::Response) {
        let out = match self.global.format {
            Format::Json if self.global.compact => resp.raw.trim().to_string(),
            // `verify` writes its own NDJSON lines; elsewhere it is compact JSON.
            Format::Ndjson => pretty::compact(resp.raw.trim()),
            Format::Json => pretty::pretty(resp.raw.trim()),
            Format::Text => verdict::text(label, &resp.json).trim_end().to_string(),
        };
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(stdout, "{out}");
    }
}

fn run(cli: Cli) -> Result<Exit, Failure> {
    if cli.global.compact && cli.global.format == Format::Text {
        return Err(Failure::new(Exit::Usage, "--compact needs --format json"));
    }
    let ctx = Ctx { global: cli.global };
    match cli.command {
        Command::Verify(args) => verify(&ctx, args),
        Command::Sign(args) => sign(&ctx, args),
        Command::Version => version(&ctx),
        Command::Auth(cmd) => auth(&ctx, cmd),
    }
}

enum Input {
    Url(String),
    File(PathBuf),
}

fn verify(ctx: &Ctx, args: VerifyArgs) -> Result<Exit, Failure> {
    let client = ctx.client()?;
    if let Some(secs) = args.wait_ready {
        wait_ready(&client, Duration::from_secs(secs))?;
    }
    let mode = args.mode.map(Mode::as_str);
    let mut batch = Batch::default();

    // Every input is attempted. The exit code is the first failure's, if any
    // (codes 1 to 8 mean no usable result), otherwise 20 if any verdict
    // met --fail-on, otherwise 0. A server that cannot be reached, or will
    // not take the key, fails the same way for every input, so it stops the
    // run. Folders and patterns are expanded as the run goes, one file at a
    // time, so counters are kept, never the results.
    let expanded =
        match &args.url {
            Some(url) => {
                let _ = check_one(ctx, &args, &mut batch, Input::Url(url.clone()), |_| {
                    client.verify_url(url, mode)
                });
                false
            }
            None => {
                let mut ex =
                    inputs::Expander::new(args.recursive, inputs::Rules::native(), |found| {
                        match found {
                            inputs::Found::Check(path) => {
                                check_one(ctx, &args, &mut batch, Input::File(path.clone()), |_| {
                                    client.verify_file(&path, mode)
                                })
                            }
                            inputs::Found::Skipped(_) => {
                                batch.skipped += 1;
                                ControlFlow::Continue(())
                            }
                            inputs::Found::Subfolder(_) => {
                                batch.subfolders += 1;
                                ControlFlow::Continue(())
                            }
                            inputs::Found::Problem(label, f) => {
                                batch.problems += 1;
                                batch.fail(ctx, &label, f)
                            }
                            inputs::Found::Note(note) => {
                                eprintln!("jura: {note}");
                                ControlFlow::Continue(())
                            }
                        }
                    });
                let _ = ex.run(&args.paths);
                ex.expanded
            }
        };
    if expanded || batch.attempted > 1 {
        batch.summary();
    }
    Ok(match (batch.first_failure, batch.threshold_met) {
        (Some(code), _) => code,
        (None, true) => Exit::Verdict,
        (None, false) => Exit::Success,
    })
}

/// Counters for a run of `verify`.
#[derive(Default)]
struct Batch {
    attempted: usize,
    done: usize,
    failed: usize,
    /// Arguments that gave nothing to check (a pattern with no match, a
    /// folder with no file Check reads, a folder that could not be read).
    problems: usize,
    met: usize,
    skipped: usize,
    subfolders: usize,
    first_failure: Option<Exit>,
    threshold_met: bool,
    stopped: bool,
}

impl Batch {
    /// Record a failure for `label`: its NDJSON line if that format is on,
    /// a line on stderr, and the code. Stops on 2 and 3.
    fn fail(&mut self, ctx: &Ctx, label: &str, f: Failure) -> ControlFlow<()> {
        if ctx.global.format == Format::Ndjson {
            ndjson_line(label, f.exit, None, Some(&f.message));
        }
        self.record_failure(label, &f)
    }

    fn record_failure(&mut self, label: &str, f: &Failure) -> ControlFlow<()> {
        // A local file message already names the file.
        if f.message.starts_with(label) {
            eprintln!("jura: {f}");
        } else {
            eprintln!("jura: {label}: {f}");
        }
        self.first_failure.get_or_insert(f.exit);
        if matches!(f.exit, Exit::Unreachable | Exit::Auth) {
            self.stopped = true;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn summary(&self) {
        let files = |n: usize| if n == 1 { "file" } else { "files" };
        let mut line = format!(
            "jura: {} {} sent: {} done, {} failed",
            self.attempted,
            files(self.attempted),
            self.done,
            self.failed
        );
        if self.met > 0 {
            line.push_str(&format!(" ({} met --fail-on)", self.met));
        }
        line.push('.');
        if self.problems > 0 {
            line.push_str(&format!(
                " {} {} gave nothing to check.",
                self.problems,
                if self.problems == 1 {
                    "folder or pattern"
                } else {
                    "folders or patterns"
                }
            ));
        }
        if self.stopped {
            line.push_str(" Stopped early: the rest were not tried.");
        }
        if self.skipped > 0 {
            line.push_str(&format!(
                " Skipped {} {} that Check does not read (it reads {}).",
                self.skipped,
                files(self.skipped),
                inputs::SUPPORTED_LABEL
            ));
        }
        if self.subfolders > 0 {
            line.push_str(&format!(
                " {} {} not opened; add --recursive to include {}.",
                self.subfolders,
                if self.subfolders == 1 {
                    "subfolder was"
                } else {
                    "subfolders were"
                },
                if self.subfolders == 1 { "it" } else { "them" }
            ));
        }
        eprintln!("{line}");
    }
}

/// Send one input and print its result. Waits and tries again, up to three
/// times, when the server's rate limit is reached, so a long run does not
/// fail every file after the hundredth in a minute.
fn check_one(
    ctx: &Ctx,
    args: &VerifyArgs,
    batch: &mut Batch,
    input: Input,
    send: impl Fn(&Input) -> Result<client::Response, Failure>,
) -> ControlFlow<()> {
    let label = match &input {
        Input::Url(url) => url.clone(),
        Input::File(path) => path.display().to_string(),
    };
    batch.attempted += 1;
    let mut sent = send(&input);
    for _ in 0..3 {
        match &sent {
            Err(f) if f.exit == Exit::Server && f.message.contains("RateLimitExceeded") => {
                let secs = retry_after(&f.message);
                eprintln!("jura: the server's rate limit was reached; waiting {secs} s");
                std::thread::sleep(Duration::from_secs(secs));
                sent = send(&input);
            }
            _ => break,
        }
    }
    let ndjson = ctx.global.format == Format::Ndjson;
    match sent {
        Ok(resp) => {
            let judged = verdict::judge(&resp.json, args.fail_on, args.require_complete);
            if ndjson {
                let exit = judged.as_ref().map_or_else(|f| f.exit, |e| *e);
                ndjson_line(&label, exit, Some(&resp.raw), None);
            } else {
                ctx.print(&label, &resp);
            }
            match judged {
                Ok(exit) => {
                    batch.done += 1;
                    if exit == Exit::Verdict {
                        batch.met += 1;
                        batch.threshold_met = true;
                    }
                    ControlFlow::Continue(())
                }
                Err(f) => {
                    batch.failed += 1;
                    batch.record_failure(&label, &f)
                }
            }
        }
        Err(f) => {
            batch.failed += 1;
            batch.fail(ctx, &label, f)
        }
    }
}

/// The wait the server asks for in "Retry after N seconds", between 1 and
/// 60 seconds; 60 if it does not say.
fn retry_after(message: &str) -> u64 {
    message
        .split("Retry after ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(60)
        .clamp(1, 60)
}

/// One NDJSON line. The API body is embedded as the server sent it, with
/// whitespace removed and nothing reordered.
fn ndjson_line(input: &str, exit: Exit, response: Option<&str>, error: Option<&str>) {
    let input = serde_json::to_string(input).unwrap_or_else(|_| "\"\"".into());
    let tail = match (response, error) {
        (Some(raw), _) => format!("\"response\":{}", pretty::compact(raw.trim())),
        (None, msg) => format!(
            "\"error\":{{\"message\":{}}}",
            serde_json::to_string(msg.unwrap_or("")).unwrap_or_else(|_| "\"\"".into())
        ),
    };
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(
        stdout,
        "{{\"input\":{input},\"exit\":{},{tail}}}",
        exit.code()
    );
}

fn sign(ctx: &Ctx, args: SignArgs) -> Result<Exit, Failure> {
    let timestamp = match (args.timestamp, args.no_timestamp) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    };
    let client = ctx.client()?;
    // Decide the output path first, so an existing file fails before the
    // upload rather than after.
    let fallback = || {
        let stem = args
            .path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        let ext = args
            .path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        args.path.with_file_name(format!("{stem}_signed{ext}"))
    };
    if let Some(out) = &args.output {
        refuse_existing(out, args.force)?;
    }
    let (bytes, suggested) = client.sign_file(
        &args.path,
        &args.creator,
        args.made_with.api_value(),
        args.model.as_deref(),
        args.license.as_deref(),
        timestamp,
        args.remove_location,
    )?;
    // The server names the copy from the format it detected, which can
    // correct a wrong extension; keep it, in the original's directory.
    let output = args.output.clone().unwrap_or_else(|| {
        suggested
            .filter(|n| !n.contains(['/', '\\']) && !n.starts_with('.'))
            .map(|n| args.path.with_file_name(n))
            .unwrap_or_else(fallback)
    });
    refuse_existing(&output, args.force)?;
    write_atomically(&output, &bytes)?;

    match ctx.global.format {
        Format::Json | Format::Ndjson => {
            let doc = serde_json::json!({
                "input": args.path.display().to_string(),
                "output": output.display().to_string(),
                "bytes": bytes.len(),
            });
            println!("{doc}");
        }
        Format::Text => println!(
            "{} -> {} ({} bytes, Content Credentials naming {})",
            args.path.display(),
            output.display(),
            bytes.len(),
            args.creator
        ),
    }
    Ok(Exit::Success)
}

fn refuse_existing(path: &std::path::Path, force: bool) -> Result<(), Failure> {
    if path.exists() && !force {
        return Err(Failure::new(
            Exit::File,
            format!(
                "{} already exists; use --force to replace it",
                path.display()
            ),
        ));
    }
    Ok(())
}

/// Write beside the target and rename, so a failure never leaves half a
/// file under the final name.
fn write_atomically(path: &std::path::Path, bytes: &[u8]) -> Result<(), Failure> {
    let tmp = path.with_file_name(format!(
        ".{}.jura-partial",
        path.file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default()
    ));
    let fail = |e: std::io::Error| Failure::new(Exit::File, format!("{}: {e}", path.display()));
    std::fs::write(&tmp, bytes).map_err(fail)?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        fail(e)
    })
}

/// Poll `GET /api/v1/ready` (no key needed) until the engine is ready.
/// A server that never answers is 2; one that answers but whose engine is
/// not ready in time is 7; an engine that has failed or is absent will not
/// become ready by waiting, so that is 7 at once.
fn wait_ready(client: &Client, limit: Duration) -> Result<(), Failure> {
    let deadline = Instant::now() + limit;
    let mut answered = false;
    loop {
        match client.get_open("/api/v1/ready") {
            Ok(resp) => {
                answered = true;
                match resp.json.pointer("/data/sidecar").and_then(Value::as_str) {
                    Some("ready") => return Ok(()),
                    Some(state @ ("failed" | "absent")) => {
                        let detail = resp
                            .json
                            .pointer("/data/detail")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        return Err(Failure::new(
                            Exit::Timeout,
                            format!("the analysis engine is {state} and will not become ready by waiting. {detail}"),
                        ));
                    }
                    _ => {}
                }
            }
            // A server from before v1.2.0 has no /ready; fall back to
            // /health, which is slower but says whether the sidecar answers.
            Err(f) if f.message.contains("HTTP 404") => {
                answered = true;
                if let Ok(h) = client.get_open("/api/v1/health") {
                    if h.json.get("sidecarAvailable").and_then(Value::as_bool) == Some(true) {
                        return Ok(());
                    }
                }
            }
            Err(f) if f.exit == Exit::Unreachable || f.exit == Exit::Timeout => {}
            Err(f) => return Err(f),
        }
        if Instant::now() >= deadline {
            return Err(if answered {
                Failure::new(
                    Exit::Timeout,
                    format!(
                        "--wait-ready: the analysis engine was not ready after {} s",
                        limit.as_secs()
                    ),
                )
            } else {
                Failure::new(
                    Exit::Unreachable,
                    format!(
                        "--wait-ready: nothing answered at {} in {} s",
                        client.base(),
                        limit.as_secs()
                    ),
                )
            });
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn version(ctx: &Ctx) -> Result<Exit, Failure> {
    let cli_version = env!("CARGO_PKG_VERSION");
    let client = ctx.client()?;
    let health = client.get_open("/api/v1/health");
    let ready = client.get_open("/api/v1/ready").ok();
    let engine = health.as_ref().ok().and_then(|h| {
        h.json
            .get("version")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let api = ready.as_ref().and_then(|r| {
        r.json
            .get("apiVersion")
            .and_then(Value::as_str)
            .map(str::to_string)
    });

    match ctx.global.format {
        Format::Json | Format::Ndjson => {
            let doc = serde_json::json!({
                "cli": cli_version,
                "server": client.base(),
                "engineVersion": engine,
                "apiVersion": api,
            });
            let out = if ctx.global.compact {
                doc.to_string()
            } else {
                serde_json::to_string_pretty(&doc).unwrap_or_default()
            };
            println!("{out}");
        }
        Format::Text => {
            println!("jura      {cli_version}");
            println!("server    {}", client.base());
            if let Some(e) = &engine {
                println!("engine    {e}");
            }
            if let Some(a) = &api {
                println!("api       {a}");
            }
        }
    }
    health.map(|_| Exit::Success)
}

fn auth(ctx: &Ctx, cmd: AuthCommand) -> Result<Exit, Failure> {
    match cmd {
        AuthCommand::SetKey { key } => {
            let key = if key == "-" {
                if std::io::stdin().is_terminal() {
                    eprintln!("Paste the key, then press Enter:");
                }
                // One line: the prompt says press Enter, and reading to the
                // end of input left a person waiting for a Ctrl+D they were
                // never told about. A piped key works the same way.
                let mut s = String::new();
                std::io::stdin()
                    .read_line(&mut s)
                    .map_err(|e| Failure::new(Exit::Usage, format!("could not read stdin: {e}")))?;
                s.trim().to_string()
            } else {
                key.trim().to_string()
            };
            config::check_key_shape(&key)?;
            config::keyring_set(&key)?;
            println!("Stored {} in the OS keyring.", config::mask(&key));
            println!("Run `jura auth status` to check the server accepts it.");
            Ok(Exit::Success)
        }
        AuthCommand::Setup {
            name,
            force,
            print_key,
            db,
        } => {
            let opts = setup::Options {
                name,
                force,
                print_key,
                db,
            };
            let world = setup::System {
                api_url: ctx.api_url(),
                overridden: ctx.key_overridden(),
            };
            setup::run(
                &opts,
                &world,
                &mut std::io::stdout().lock(),
                &mut std::io::stderr().lock(),
            )
        }
        AuthCommand::ShowKey { reveal } => {
            let (key, source) = ctx.key().ok_or_else(no_key)?;
            let shown = if reveal {
                key.clone()
            } else {
                config::mask(&key)
            };
            println!("{shown}  (from {})", source.describe());
            Ok(Exit::Success)
        }
        AuthCommand::Status => {
            let (key, source) = ctx.key().ok_or_else(no_key)?;
            config::check_key_shape(&key)?;
            let client = ctx.client()?;
            client.get("/api/v1/stats")?;
            println!(
                "{} from {} is accepted by {}",
                config::mask(&key),
                source.describe(),
                client.base()
            );
            Ok(Exit::Success)
        }
        AuthCommand::ClearKey => {
            if config::keyring_clear()? {
                println!("Removed the key from the OS keyring.");
            } else {
                println!("There was no key in the OS keyring.");
            }
            Ok(Exit::Success)
        }
    }
}

fn no_key() -> Failure {
    Failure::new(Exit::Auth, config::NO_KEY_HELP)
}
