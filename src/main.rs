use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::{Args, Parser, Subcommand};
use covenantlens::compare::{self, Bond, Reader, Record, Status};
use covenantlens::definitions::Definitions;
use covenantlens::document::Document;
use covenantlens::terms::{Date, TERMS};
use covenantlens::{model, rules};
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
    #[arg(long, env = "COVENANTLENS_MODEL", default_value = "gemma4:e4b", global = true)]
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
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Read { file, json } => {
            let document = Document::read(&std::fs::read(&file).with_context(|| file.display().to_string())?)?;
            let record = read(&document, &cli.server).await?;
            if json { println!("{}", serde_json::to_string_pretty(&record)?) } else { print(&record) }
        }
        Command::Record { bonds, files } => {
            for (name, bond) in all_bonds()?.into_iter().filter(|(name, _)| bonds.is_empty() || bonds.contains(name)) {
                let file = files.join(format!("{name}.pdf"));
                let data = std::fs::read(&file).with_context(|| format!("{} is missing, get it from {}", file.display(), bond.url))?;
                ensure!(sha256(&data) == bond.sha256, "{} is another version of the document", file.display());
                let path = Path::new("readings").join(format!("{name}.json"));
                let document = Document::read(&data)?;
                let mut record = read(&document, &cli.server).await?;
                // Without a model, its earlier answers stay.
                if cli.server.model_url.is_none()
                    && let Ok(old) = std::fs::read(&path)
                {
                    let old: Record = serde_json::from_slice(&old)?;
                    record = Record { rules: record.rules, ..old };
                }
                std::fs::create_dir_all("readings")?;
                std::fs::write(&path, serde_json::to_string_pretty(&record)? + "\n")?;
                eprintln!("{name}");
            }
        }
        Command::Check => check()?,
    }
    Ok(())
}

async fn read(document: &Document, server: &Server) -> Result<Record> {
    let readings = rules::read(document, &Definitions::read(document));
    let mut record = Record { rules: compare::found(document, &readings, false), ..Record::default() };
    let Some(url) = &server.model_url else { return Ok(record) };
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(900)).build()?;
    let mut issued = None;
    for form in model::forms(document) {
        let reply = ask(&client, url, server, form.system, &form.user).await?;
        let answers = model::read(document, &form, &reply, issued);
        issued = answers.readings.get("issue_date").and_then(|reading| Date::read(&reading.value)).or(issued);
        record.model.extend(compare::found(document, &answers.readings, false));
        record.dropped.extend(answers.dropped.into_iter().map(|(key, why)| (key.to_owned(), why)));
    }
    record.model_name = Some(server.model.clone());
    Ok(record)
}

async fn ask(client: &reqwest::Client, url: &str, server: &Server, system: &str, user: &str) -> Result<String> {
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
    let answer: Value = serde_json::from_str(&text).with_context(|| format!("{url} gave an answer of an unknown form"))?;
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
            let bond = toml::from_str(&std::fs::read_to_string(&path)?).with_context(|| path.display().to_string())?;
            bonds.insert(name, bond);
        }
    }
    Ok(bonds)
}

fn print(record: &Record) {
    let show = |reader: &Reader, key: &str| match reader.get(key) {
        Some(found) => format!("{}{}", found.value, found.page.map_or(String::new(), |page| format!(" (p. {page})"))),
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
            records.insert(name.clone(), serde_json::from_slice::<Record>(&text).with_context(|| name.clone())?);
        }
    }
    for kept_aside in [false, true] {
        let (all, each) = compare::score(
            records.iter().map(|(name, record)| (&bonds[name], record)).filter(|(bond, _)| bond.kept_aside == kept_aside),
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
            let value = |reader: &Reader| reader.get(term.key).map_or("?".to_owned(), |found| found.value.clone());
            let (rules, model) = (value(&record.rules), value(&record.model));
            if rules != *right || !record.model.is_empty() && model != *right {
                println!("- {name}, {}: right `{right}`, rules `{rules}`, model `{model}`", term.key);
            }
        }
    }
    Ok(())
}
