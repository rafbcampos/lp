use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::Error;

const SHIPPED: [&str; 2] = ["lp-web-core", "lp-web-engine"];
const TARGET: &str = "wasm32-unknown-unknown";
const NOTICE_FILES: [&str; 5] = ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"];
const PREFERRED: &str = "MIT";
const ALTERNATIVES: [&str; 5] = ["APACHE", "ZLIB", "CC0", "UNLICENSE", "COPYING"];
const PORT_CREDIT_FILE: &str = "credit.toml";
const ENGINE_DIR: &str = "crates/lp-engine";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Acknowledgement {
    pub name: String,
    pub licence: String,
    pub authors: Vec<String>,
    pub notice: String,
}

#[derive(Deserialize)]
struct Port {
    name: String,
    licence: String,
    authors: Vec<String>,
    notice: String,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    license: Option<String>,
    authors: Vec<String>,
    manifest_path: PathBuf,
    source: Option<String>,
}

#[derive(Deserialize)]
struct NodeProject {
    dependencies: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct NodePackage {
    license: String,
    author: Option<NodeAuthor>,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum NodeAuthor {
    Name(String),
    Person { name: String },
}

impl NodeAuthor {
    fn name(self) -> String {
        match self {
            Self::Name(name) | Self::Person { name } => name,
        }
    }
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cargo(args: &[&str]) -> Result<String, Error> {
    let output = Command::new("cargo").args(args).current_dir(repository()).output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn notice(dir: &Path) -> Result<String, Error> {
    let mut names: Vec<String> = fs::read_dir(dir)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| {
            let name = name.to_uppercase();
            NOTICE_FILES.iter().any(|start| name.starts_with(start))
        })
        .collect();
    names.sort();
    let says = |name: &str, word: &str| name.to_uppercase().contains(word);
    if names.iter().any(|name| says(name, PREFERRED)) {
        names.retain(|name| !ALTERNATIVES.iter().any(|word| says(name, word)));
    }
    let mut texts = Vec::new();
    for name in names {
        let text = fs::read_to_string(dir.join(name))?.replace("\r\n", "\n");
        texts.push(text.trim().to_owned());
    }
    Ok(texts.join("\n\n"))
}

pub fn crates() -> Result<Vec<Acknowledgement>, Error> {
    let mut tree = vec!["tree", "--locked", "--target", TARGET, "--edges", "normal,no-proc-macro"];
    tree.extend(["--prefix", "none", "--format", "{p}"]);
    for package in SHIPPED {
        tree.extend(["--package", package]);
    }
    let listing = cargo(&tree)?;
    let shipped: Vec<(&str, &str)> = listing
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, words.next()?.strip_prefix('v')?))
        })
        .collect();
    let metadata = cargo(&["metadata", "--locked", "--format-version", "1"])?;
    let Metadata { packages } = serde_json::from_str(&metadata)?;
    let mut found = Vec::new();
    for package in packages {
        let used = shipped.contains(&(package.name.as_str(), package.version.as_str()));
        if !used || package.source.is_none() {
            continue;
        }
        let dir = package.manifest_path.parent().ok_or("a manifest without a directory")?;
        found.push(Acknowledgement {
            licence: package.license.ok_or_else(|| format!("{} has no licence", package.id))?,
            notice: notice(dir)?,
            name: package.name,
            authors: package.authors,
        });
    }
    Ok(found)
}

fn node_packages() -> Result<Vec<Acknowledgement>, Error> {
    let web = repository().join("web");
    let project: NodeProject =
        serde_json::from_str(&fs::read_to_string(web.join("package.json"))?)?;
    let beside = web.join("node_modules");
    let mut waiting: Vec<(String, PathBuf)> =
        project.dependencies.into_keys().map(|name| (name, beside.clone())).collect();
    let mut found: BTreeMap<String, Acknowledgement> = BTreeMap::new();
    while let Some((name, beside)) = waiting.pop() {
        if found.contains_key(&name) {
            continue;
        }
        let dir = fs::canonicalize(beside.join(&name))?;
        let package: NodePackage =
            serde_json::from_str(&fs::read_to_string(dir.join("package.json"))?)?;
        let depth = Path::new(&name).components().count();
        let siblings = dir.ancestors().nth(depth).ok_or("a package outside node_modules")?;
        waiting.extend(package.dependencies.into_keys().map(|name| (name, siblings.to_path_buf())));
        let acknowledgement = Acknowledgement {
            name: name.clone(),
            licence: package.license,
            authors: package.author.map(NodeAuthor::name).into_iter().collect(),
            notice: notice(&dir)?,
        };
        found.insert(name, acknowledgement);
    }
    Ok(found.into_values().collect())
}

pub fn ports() -> Result<Vec<Acknowledgement>, Error> {
    let mut found = Vec::new();
    let mut places = vec![repository().join(ENGINE_DIR)];
    for entry in fs::read_dir(repository().join("modules"))? {
        places.push(entry?.path());
    }
    for place in places {
        let credit = place.join(PORT_CREDIT_FILE);
        if credit.is_file() {
            let port: Port = toml::from_str(&fs::read_to_string(&credit)?)?;
            found.push(Acknowledgement {
                name: port.name,
                licence: port.licence,
                authors: port.authors,
                notice: port.notice.trim().to_owned(),
            });
        }
    }
    found.sort();
    Ok(found)
}

pub fn all() -> Result<Vec<Acknowledgement>, Error> {
    let mut all = crates()?;
    all.extend(ports()?);
    all.extend(node_packages()?);
    all.sort();
    Ok(all)
}
