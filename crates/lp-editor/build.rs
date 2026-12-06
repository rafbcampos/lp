use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

struct Table {
    name: &'static str,
    entries: Vec<(String, PathBuf)>,
}

fn files(dir: &Path, extension: &str) -> Result<Vec<(String, PathBuf)>, Box<dyn Error>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let matches = path.extension().is_some_and(|found| found == extension);
        if let (true, Some(stem)) = (matches, path.file_stem().and_then(|stem| stem.to_str())) {
            found.push((stem.to_owned(), path.clone()));
        }
    }
    found.sort();
    Ok(found)
}

fn pascal(snake: &str) -> String {
    snake
        .split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        })
        .collect()
}

fn texts<'a>(file: &'a toml::Table, name: &str) -> Result<Vec<(&'a str, &'a str)>, Box<dyn Error>> {
    let table = file
        .get(name)
        .and_then(toml::Value::as_table)
        .ok_or_else(|| format!("content/actions.toml has no [{name}] table"))?;
    let mut found = Vec::new();
    for (key, value) in table {
        let text = value.as_str().map(str::trim).filter(|text| !text.is_empty());
        let text = text.ok_or_else(|| format!("content/actions.toml: {name}.{key} has no text"))?;
        found.push((key.as_str(), text));
    }
    Ok(found)
}

fn lookup(out: &mut String, method: &str, answers: &[(&str, &str)]) -> std::fmt::Result {
    writeln!(out, "    #[must_use]")?;
    if answers.len() > 90 {
        writeln!(
            out,
            "    #[expect(clippy::too_many_lines, reason = \"one generated arm per entry\")]"
        )?;
    }
    writeln!(out, "    pub const fn {method}(self) -> &'static str {{")?;
    writeln!(out, "        match self {{")?;
    for (key, answer) in answers {
        writeln!(out, "            Self::{} => {answer:?},", pascal(key))?;
    }
    writeln!(out, "        }}")?;
    writeln!(out, "    }}")
}

fn described(out: &mut String, owner: &str, entries: &[(&str, &str)]) -> std::fmt::Result {
    let names: Vec<(&str, &str)> = entries.iter().map(|(key, _)| (*key, *key)).collect();
    writeln!(out, "impl {owner} {{")?;
    writeln!(out, "    pub const ALL: &[Self] = &[")?;
    for (key, _) in entries {
        writeln!(out, "        Self::{},", pascal(key))?;
    }
    writeln!(out, "    ];")?;
    lookup(out, "name", &names)?;
    lookup(out, "description", entries)?;
    writeln!(out, "}}")
}

fn actions(content: &Path) -> Result<String, Box<dyn Error>> {
    let file: toml::Table = fs::read_to_string(content.join("actions.toml"))?.parse()?;
    let mut out = String::new();
    described(&mut out, "crate::protocol::ActionKind", &texts(&file, "actions")?)?;
    described(&mut out, "crate::agent::Tool", &texts(&file, "tools")?)?;
    for (key, text) in texts(&file, "link")? {
        writeln!(out, "pub(crate) const LINK_{}: &str = {text:?};", key.to_uppercase())?;
    }
    Ok(out)
}

const CLIPPY_FUNCTION_LINES: usize = 100;
const FUNCTION_FRAME_LINES: usize = 3;

struct Words<'a> {
    owner: &'a str,
    named: &'a str,
    texts: &'a str,
    worded: &'a str,
    files: &'a [&'a str],
}

struct Technique {
    key: String,
    name: String,
    plain: String,
}

fn field(path: &Path, technique: &str, entry: &toml::Value, name: &str) -> Result<String, String> {
    entry
        .get(name)
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("{}: {technique} has no {name}", path.display()))
}

fn technique_words(content: &Path, words: &Words) -> Result<String, Box<dyn Error>> {
    let mut named = Vec::new();
    let mut reasons = Vec::new();
    for file in words.files {
        let path = content.join("techniques").join(file);
        let table: toml::Table = fs::read_to_string(&path)?.parse()?;
        for (technique, entry) in &table {
            let name = field(&path, technique, entry, "name")?;
            let plain = field(&path, technique, entry, "plain")?;
            named.push(Technique { key: technique.clone(), name, plain });
            let texts = entry.get("reasons").and_then(toml::Value::as_table);
            let texts =
                texts.ok_or_else(|| format!("{}: {technique} has no reasons", path.display()))?;
            for (key, text) in texts {
                let text = text.as_str().map(str::trim).filter(|text| !text.is_empty());
                let text = text.ok_or_else(|| format!("{}: {key} has no text", path.display()))?;
                reasons.push((key.clone(), text.to_owned()));
            }
        }
    }
    let (owner, texts) = (words.owner, words.texts);
    let mut out = String::new();
    writeln!(out, "pub(crate) const fn {}(technique: {owner}) -> TechniqueWords {{", words.named)?;
    writeln!(out, "    match technique {{")?;
    for Technique { key, name, plain } in &named {
        let variant = pascal(key);
        writeln!(
            out,
            "        {owner}::{variant} => TechniqueWords {{ name: {name:?}, plain: {plain:?} }},"
        )?;
    }
    writeln!(out, "    }}\n}}")?;
    if reasons.len() + FUNCTION_FRAME_LINES > CLIPPY_FUNCTION_LINES {
        writeln!(
            out,
            "#[expect(clippy::too_many_lines, reason = \"one arm per text in content\")]"
        )?;
    }
    writeln!(out, "pub(crate) const fn {}(text: {texts}) -> &'static str {{", words.worded)?;
    writeln!(out, "    match text {{")?;
    for (key, text) in &reasons {
        writeln!(out, "        {texts}::{} => {text:?},", pascal(key))?;
    }
    writeln!(out, "    }}\n}}")?;
    Ok(out)
}

fn main() -> Result<(), Box<dyn Error>> {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("../..").canonicalize()?;
    let content = root.join("content");
    let modules = root.join("modules");
    let kits = root.join("kits");
    println!("cargo::rerun-if-changed={}", kits.display());
    println!("cargo::rerun-if-changed={}", content.display());
    println!("cargo::rerun-if-changed={}", modules.display());

    let mut presets = Vec::new();
    let mut help = files(&content.join("help"), "toml")?;
    for entry in fs::read_dir(&modules)? {
        let dir = entry?.path();
        let Some(module) = dir.file_name().and_then(|name| name.to_str()) else { continue };
        for (stem, path) in files(&dir.join("presets"), "json")? {
            presets.push((format!("{module}/{stem}"), path));
        }
        let help_file = dir.join("help.toml");
        if help_file.is_file() {
            help.push((module.to_owned(), help_file));
        }
    }
    presets.sort();
    help.sort();
    let mut kit_files = Vec::new();
    for entry in fs::read_dir(&kits)? {
        let dir = entry?.path();
        let file = dir.join("kit.toml");
        if let (true, Some(kit)) = (file.is_file(), dir.file_name().and_then(|name| name.to_str()))
        {
            kit_files.push((kit.to_owned(), file));
        }
    }
    kit_files.sort();

    let tables = [
        Table { name: "PRESETS", entries: presets },
        Table { name: "HELP", entries: help },
        Table { name: "PATTERNS", entries: files(&content.join("patterns"), "toml")? },
        Table { name: "KITS", entries: kit_files },
    ];
    let mut out = String::new();
    for table in tables {
        writeln!(out, "static {}: &[(&str, &str)] = &[", table.name)?;
        for (key, path) in table.entries {
            writeln!(out, "    ({key:?}, include_str!({:?})),", path.display().to_string())?;
        }
        writeln!(out, "];")?;
    }
    let single = [
        ("SCALES", "scales.toml"),
        ("DEFAULTS", "defaults.json"),
        ("LOOPS", "loops.toml"),
        ("STEPS", "steps.toml"),
        ("CONTROLS", "controls.toml"),
        ("PURPOSES", "purposes.toml"),
        ("TRACKS", "tracks.toml"),
        ("CHORDS", "chords.toml"),
        ("OFFERS", "offers.toml"),
        ("SAMPLES", "samples.toml"),
        ("KIT_WORDS", "kits.toml"),
        ("SCREENS", "screens.toml"),
        ("THEORY", "theory/text.toml"),
    ];
    let licences = kits.join("LICENSES.toml").display().to_string();
    writeln!(out, "static KIT_LICENCES: &str = include_str!({licences:?});")?;
    for (name, file) in single {
        let path = content.join(file).display().to_string();
        writeln!(out, "static {name}: &str = include_str!({path:?});")?;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    fs::write(out_dir.join("factory.rs"), out)?;
    fs::write(out_dir.join("actions.rs"), actions(&content)?)?;
    let theory = Words {
        owner: "lp_theory::offer::Technique",
        named: "technique_words",
        texts: "lp_theory::offer::OfferText",
        worded: "offer_text",
        files: &["harmony.toml", "bass.toml", "melody.toml", "scales.toml"],
    };
    let drums = Words {
        owner: "crate::fills::DrumIdea",
        named: "drum_words",
        texts: "crate::fills::DrumText",
        worded: "drum_text",
        files: &["drums.toml"],
    };
    let mut words = technique_words(&content, &theory)?;
    words.push_str(&technique_words(&content, &drums)?);
    fs::write(out_dir.join("techniques.rs"), words)?;
    Ok(())
}
