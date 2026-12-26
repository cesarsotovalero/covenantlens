use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::{Args, Parser, Subcommand};
use covenantlens::compare::{self, Bond, Reader, Record, Status};
use covenantlens::covenants::{self, Company};
use covenantlens::definitions::Definitions;
use covenantlens::document::Document;
use covenantlens::model;
use covenantlens::server::{self, Model};
use covenantlens::terms::{Date, NONE, TERMS};
use serde_json::{Value, json};

/// Reads the terms of a bond, turns its covenants into formulas, and runs them on the reported numbers.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[command(flatten)]
    server: Server,
}

#[derive(Args, Clone)]
struct Server {
    /// Address of a server with the OpenAI-style interface, up to and including `/v1`. Ollama is at
    /// http://localhost:11434/v1. Without it, only the rules read.
    #[arg(long, env = "COVENANTLENS_MODEL_URL", global = true)]
    model_url: Option<String>,
    /// The model that reads.
    #[arg(long, env = "COVENANTLENS_MODEL", default_value = "gemma4:e4b-it-qat", global = true)]
    model: String,
    /// Key for a server that asks for one.
    #[arg(long, env = "COVENANTLENS_MODEL_KEY", hide_env_values = true, global = true)]
    model_key: Option<String>,
}

#[derive(Subcommand)]
enum Command {
    /// Read the terms of a bond from a PDF file.
    Read {
        file: PathBuf,
        /// Write JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Read the bonds in `bonds/` again, and keep what was found in `readings/`.
    Record {
        /// Names of bonds. All of them if there is none.
        bonds: Vec<String>,
        /// The folder with the PDF files.
        #[arg(long, default_value = "data/bonds")]
        files: PathBuf,
    },
    /// Compare `readings/` with the right answers in `bonds/`.
    Check,
    /// Write everything that the web page shows into one JSON file.
    Library { file: PathBuf },
    /// Run the covenants of a bond on the numbers of a company, such as `figures/meko.toml`.
    Run { figures: PathBuf },
    /// Serve the web page, and pass its questions on to the model server.
    Serve {
        #[arg(long, env = "COVENANTLENS_LISTEN", default_value = "127.0.0.1:8080")]
        listen: std::net::SocketAddr,
        /// Folder with the built web page.
        #[arg(long, env = "COVENANTLENS_WEB", default_value = "web/dist")]
        web: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Read { file, json } => {
            let document =
                Document::read(&std::fs::read(&file).with_context(|| file.display().to_string())?)?;
            let record = read(&document, &cli.server).await?;
            if json { println!("{}", serde_json::to_string_pretty(&record)?) } else { print(&record) }
        }
        Command::Record { bonds, files } => {
            for (name, bond) in
                all_bonds()?.into_iter().filter(|(name, _)| bonds.is_empty() || bonds.contains(name))
            {
                let file = files.join(format!("{name}.pdf"));
                let data = std::fs::read(&file)
                    .with_context(|| format!("{} is missing, get it from {}", file.display(), bond.url))?;
                ensure!(
                    sha256(&data) == bond.sha256,
                    "{} is another version of the document",
                    file.display()
                );
                let path = Path::new("readings").join(format!("{name}.json"));
                let document = Document::read(&data)?;
                let mut record = read(&document, &cli.server).await?;
                record.person = bond.person(&document).with_context(|| name.clone())?;
                // Without a model, its earlier answers stay.
                if cli.server.model_url.is_none()
                    && let Ok(old) = std::fs::read(&path)
                {
                    let old: Record = serde_json::from_slice(&old)?;
                    record = Record {
                        model_name: old.model_name,
                        model: old.model,
                        dropped: old.dropped,
                        ..record
                    };
                }
                std::fs::create_dir_all("readings")?;
                std::fs::write(&path, serde_json::to_string_pretty(&record)? + "\n")?;
                eprintln!("{name}");
            }
        }
        Command::Check => check()?,
        Command::Library { file } => {
            std::fs::create_dir_all(file.parent().context("no such folder")?)?;
            std::fs::write(&file, library()?.to_string())?;
        }
        Command::Run { figures } => run(&figures)?,
        Command::Serve { listen, web } => {
            ensure!(web.join("index.html").exists(), "no web page in {}, build it first", web.display());
            let Server { model_url: url, model_key: key, .. } = cli.server;
            let router = server::router(Model { client: client()?, url, key }, &web);
            let listener = tokio::net::TcpListener::bind(listen).await?;
            println!("open http://{}", listener.local_addr()?);
            let stop = async {
                let _ = tokio::signal::ctrl_c().await;
            };
            axum::serve(listener, router).with_graceful_shutdown(stop).await?;
        }
    }
    Ok(())
}

async fn read(document: &Document, server: &Server) -> Result<Record> {
    let mut record = Record::read(document, &Definitions::read(document), false);
    let Some(url) = &server.model_url else { return Ok(record) };
    let client = client()?;
    let mut issued = None;
    for form in model::forms(document) {
        let reply = ask(&client, url, server, form.system, &form.user).await?;
        let answers = model::read(document, &form, &reply, issued);
        if answers.dropped.len() == form.keys.len() {
            eprintln!("no answer about {} in: {reply}", form.name);
        }
        issued = answers.readings.get("issue_date").and_then(|reading| Date::read(&reading.value)).or(issued);
        record.model.extend(compare::found(document, &answers.readings, false));
        record.dropped.extend(answers.dropped.into_iter().map(|(key, why)| (key.to_owned(), why)));
    }
    record.model_name = Some(server.model.clone());
    Ok(record)
}

fn client() -> Result<reqwest::Client> {
    // A small model on a slow computer needs minutes for one form.
    Ok(reqwest::Client::builder().timeout(std::time::Duration::from_secs(900)).build()?)
}

async fn ask(
    client: &reqwest::Client,
    url: &str,
    server: &Server,
    system: &str,
    user: &str,
) -> Result<String> {
    let url = format!("{}/chat/completions", url.trim_end_matches('/'));
    let body = json!({
        "model": server.model,
        "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
        "temperature": 0,
        // A model that goes on for longer than this repeats itself.
        "max_tokens": 1200,
    });
    let mut request = client.post(&url).json(&body);
    if let Some(key) = &server.model_key {
        request = request.bearer_auth(key);
    }
    let answer = request.send().await.with_context(|| format!("no model server at {url}"))?;
    let (status, text) = (answer.status(), answer.text().await?);
    ensure!(status.is_success(), "{url} answered {status}: {}", text.chars().take(300).collect::<String>());
    let answer: Value =
        serde_json::from_str(&text).with_context(|| format!("{url} gave an answer of an unknown form"))?;
    Ok(answer["choices"][0]["message"]["content"].as_str().context("the model gave no answer")?.to_owned())
}

fn sha256(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn all_bonds() -> Result<BTreeMap<String, Bond>> {
    let mut bonds = BTreeMap::new();
    for entry in std::fs::read_dir("bonds").context("no folder `bonds` here, run this in the repository")? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "toml") {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let bond = toml::from_str(&std::fs::read_to_string(&path)?)
                .with_context(|| path.display().to_string())?;
            bonds.insert(name, bond);
        }
    }
    Ok(bonds)
}

fn print(record: &Record) {
    let show = |reader: &Reader, key: &str| match reader.get(key) {
        Some(found) => {
            format!("{}{}", found.value, found.page.map_or(String::new(), |page| format!(" (p. {page})")))
        }
        None => "?".into(),
    };
    for term in &TERMS {
        let rules = show(&record.rules, term.key);
        if record.model.is_empty() {
            println!("{:46} {rules}", term.name);
        } else {
            let mark = match compare::status(record.rules.get(term.key), record.model.get(term.key)) {
                Status::Agree => " ",
                Status::Differ => "!",
            };
            println!("{mark} {:46} {rules:40} {}", term.name, show(&record.model, term.key));
        }
    }
}

fn check() -> Result<()> {
    let bonds = all_bonds()?;
    let mut records = BTreeMap::new();
    for name in bonds.keys() {
        if let Ok(text) = std::fs::read(format!("readings/{name}.json")) {
            records
                .insert(name.clone(), serde_json::from_slice::<Record>(&text).with_context(|| name.clone())?);
        }
    }
    for kept_aside in [false, true] {
        let (all, each) = compare::score(
            records
                .iter()
                .map(|(name, record)| (&bonds[name], record))
                .filter(|(bond, _)| bond.kept_aside == kept_aside),
        );
        println!("\n## {}\n", if kept_aside { "Bonds kept aside" } else { "Bonds used to write the rules" });
        println!("| Term | Rules right | Model right | Agree | Agree and right |\n|---|--:|--:|--:|--:|");
        let line = |name: &str, s: &compare::Score| {
            println!("| {name} | {} | {} | {} | {} |", s.rules_right, s.model_right, s.agree, s.agree_right)
        };
        for term in &TERMS {
            if let Some(score) = each.get(term.key) {
                line(term.name, score);
            }
        }
        line(&format!("**All {}**", all.terms), &all);
    }
    println!("\n## Wrong readings\n");
    for (name, record) in &records {
        for term in &TERMS {
            let right = &bonds[name].terms[term.key];
            let value =
                |reader: &Reader| reader.get(term.key).map_or("?".to_owned(), |found| found.value.clone());
            let (rules, model) = (value(&record.rules), value(&record.model));
            if !compare::same(&rules, right) || !record.model.is_empty() && !compare::same(&model, right) {
                println!("- {name}, {}: right `{right}`, rules `{rules}`, model `{model}`", term.key);
            }
        }
    }
    Ok(())
}

fn run(path: &Path) -> Result<()> {
    let company: Company =
        toml::from_str(&std::fs::read_to_string(path)?).with_context(|| path.display().to_string())?;
    let bond = all_bonds()?.remove(&company.bond).with_context(|| format!("no bond {}", company.bond))?;
    let record: Record = serde_json::from_slice(&std::fs::read(format!("readings/{}.json", company.bond))?)?;
    let earnings = record.earnings.context("the bond has no EBITDA")?.corrected(&bond.terms);
    let net_debt = record.net_debt.context("the bond has no net debt")?.corrected(&bond.terms);
    let (earnings, net_debt) = (company.decide(&earnings), company.decide(&net_debt));
    println!("{} under {}", company.name, company.bond);
    for period in &company.periods {
        for way in covenants::run(&earnings, &net_debt, &bond.terms, &period.figures, &period.day)? {
            let number = |n: Option<f64>| n.map_or("?".to_owned(), |n| format!("{n:.2}"));
            print!(
                "{}  EBITDA {:.0}, net debt {:.0}, {}x (the company says {}x)",
                period.day,
                way.earnings.total,
                way.net_debt.total,
                number(way.leverage),
                number(period.reported)
            );
            for outcome in way.outcomes {
                let result = match outcome.headroom {
                    Some(headroom) => format!(
                        "{}, {}",
                        number(headroom.ratio),
                        if headroom.met { "met" } else { "not met" }
                    ),
                    None => "a number is missing".to_owned(),
                };
                print!("; {} {}: {result}", outcome.key, outcome.level);
            }
            println!();
        }
    }
    Ok(())
}

/// The bonds with their right answers, the words for each, what both readers found, and the numbers of the companies.
fn library() -> Result<Value> {
    let mut bonds = Vec::new();
    let mut scores = [compare::Score::default(); 2];
    for (id, bond) in all_bonds()? {
        let record: Record = serde_json::from_slice(&std::fs::read(format!("readings/{id}.json"))?)?;
        let mut words = BTreeMap::new();
        for (key, right) in &bond.terms {
            scores[usize::from(bond.kept_aside)].add(right, &record, key);
            let mut found = [&record.rules, &record.model, &record.person]
                .into_iter()
                .filter_map(|reader| reader.get(key));
            if let Some(found) =
                found.find(|found| compare::same(&found.value, right) && found.page.is_some())
            {
                words.insert(key.clone(), json!({ "page": found.page, "quote": found.quote }));
            } else {
                ensure!(right == NONE, "{id}: no words for {key}. Add them under [words] and run `record`");
            }
        }
        let values = |reader: &Reader| -> BTreeMap<String, String> {
            reader.iter().map(|(key, found)| (key.clone(), found.value.clone())).collect()
        };
        bonds.push(json!({
            "id": id,
            "name": bond.name,
            "url": bond.url,
            "kept_aside": bond.kept_aside,
            "terms": bond.terms,
            "words": words,
            "rules": values(&record.rules),
            "model": values(&record.model),
            "earnings": record.earnings.map(|formula| formula.corrected(&bond.terms)),
            "net_debt": record.net_debt.map(|formula| formula.corrected(&bond.terms)),
        }));
    }
    let mut companies = Vec::new();
    for entry in std::fs::read_dir("figures")? {
        let path = entry?.path();
        let company: Company =
            toml::from_str(&std::fs::read_to_string(&path)?).with_context(|| path.display().to_string())?;
        companies.push(company);
    }
    companies.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(json!({ "terms": TERMS, "bonds": bonds, "companies": companies, "scores": scores }))
}
