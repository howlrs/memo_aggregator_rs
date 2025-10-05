use anyhow::{Context, Result};
use regex::Regex;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::str;

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let exe_dir = executable_dir().context("failed to determine executable directory")?;
    let entries = fs::read_dir(&exe_dir)
        .with_context(|| format!("failed to read directory: {}", exe_dir.display()))?;

    let pattern = Regex::new(r"^memo-(\d{4}-\d{2}-\d{2})_.+\.txt$")
        .context("failed to compile filename regex")?;

    let mut grouped: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                eprintln!("エントリの読み込みに失敗しました: {err}");
                continue;
            }
        };

        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(err) => {
                eprintln!(
                    "ファイル種別を取得できませんでした ({}): {err}",
                    entry.path().display()
                );
                continue;
            }
        };

        if !file_type.is_file() {
            continue;
        }

        let file_name = entry.file_name();
        let file_name = match file_name.to_str() {
            Some(name) => name,
            None => {
                eprintln!(
                    "UTF-8として解釈できないファイル名をスキップします: {}",
                    entry.path().display()
                );
                continue;
            }
        };

        if let Some(caps) = pattern.captures(file_name) {
            let date_key = caps[1].to_string();
            grouped.entry(date_key).or_default().push(entry.path());
        }
    }

    if grouped.is_empty() {
        println!("対象のメモファイルは見つかりませんでした。");
        return Ok(());
    }

    for (date, mut files) in grouped {
        files.sort_by(|a, b| compare_paths_by_name(a, b));

        let mut combined = String::new();
        let mut appended_count = 0usize;

        for path in &files {
            match fs::read_to_string(path) {
                Ok(mut content) => {
                    if !content.ends_with('\n') {
                        content.push('\n');
                    }
                    if appended_count > 0 {
                        combined.push_str("\n---\n\n");
                    }
                    combined.push_str(&content);
                    appended_count += 1;
                }
                Err(err) => {
                    eprintln!("ファイルを読み込めませんでした ({}): {err}", path.display());
                }
            }
        }

        if appended_count == 0 {
            eprintln!(
                "出力をスキップします。読み込めたファイルがありませんでした: {}",
                date
            );
            continue;
        }

        let output_path = exe_dir.join(format!("{}.md", date));
        if let Err(err) = fs::write(&output_path, combined) {
            eprintln!(
                "ファイルを書き込めませんでした ({}): {err}",
                output_path.display()
            );
            continue;
        }

        let display_name = output_path
            .file_name()
            .and_then(OsStr::to_str)
            .map(str::to_owned)
            .unwrap_or_else(|| output_path.display().to_string());

        println!(
            "{} に {} 件のメモを出力しました。",
            display_name, appended_count
        );
    }

    Ok(())
}

fn executable_dir() -> Result<PathBuf> {
    let exe_path = std::env::current_exe().context("current executable path is unavailable")?;
    exe_path
        .parent()
        .map(Path::to_path_buf)
        .context("executable path has no parent directory")
}

fn compare_paths_by_name(a: &Path, b: &Path) -> std::cmp::Ordering {
    match (a.file_name(), b.file_name()) {
        (Some(name_a), Some(name_b)) => name_a.cmp(&name_b),
        _ => a.cmp(b),
    }
}
