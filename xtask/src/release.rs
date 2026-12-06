//! `cargo xtask release X.Y.Z [--dry-run] [--no-checks]`: prepare a release
//! commit and tag (docs/dev/releasing.md).
//!
//! 1. Checks that the working tree is clean and on `main`, that the
//!    changelog's `[Unreleased]` section is grouped by area, with no
//!    agent's heading left in it, and that no message waits for the
//!    translation pass (`locales/untranslated.txt` holds no id). A listening check is optional: when the
//!    release guide's listening line is missing, old, or for another
//!    version, the release says so as a note and goes on.
//! 2. Sets `version` in `[workspace.package]` and runs `cargo update -w`.
//! 3. Turns `## [Unreleased]` in `CHANGELOG.md` into
//!    `## [X.Y.Z] - YYYY-MM-DD`, dated from this machine's clock in local
//!    time, keeps an empty `[Unreleased]` above it, and adds the link.
//! 4. Updates the version examples in the release guide, the install guide,
//!    and the workflows.
//! 5. Runs every check `scripts/dev-check` runs in a full run (on Windows
//!    `dev-check.ps1`, elsewhere `dev-check.sh`), unless `--no-checks`. The
//!    script is the one list of steps, so the release checks what a batch
//!    is checked with.
//! 6. Commits and makes the annotated tag `vX.Y.Z`. Nothing is pushed.
//!
//! `--dry-run` changes nothing: it prints what the release would do and the
//! date it would use, reports a dirty tree or another branch without
//! stopping, and lists the check steps (the script's own `--dry-run`).
//!
//! `cargo xtask release X.Y.Z --listened` records an optional listening
//! check instead: it writes today's date, from the machine, and the
//! version on the "Last listening check" line of the release guide, and
//! does nothing else.
//!
//! `cargo xtask release X.Y.Z --sizes`, once the release's packages are
//! published, records their sizes: it reads them with
//! `gh release view vX.Y.Z --json assets` (or from the package files in a
//! folder, with `--sizes-from DIR`), rewrites the size file
//! (`xtask/package-sizes.toml`, see `sizes.rs`) and clears its notes, adds
//! a "Package sizes" list to the version's `CHANGELOG.md` section, and
//! writes that section to `target/release-notes-X.Y.Z.md` for
//! `gh release edit`. It pushes and uploads nothing.
//!
//! The date is never typed in or guessed: it comes from the machine
//! (`date` or PowerShell's `Get-Date`), and the weekday is computed from it.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, bail};

/// Files whose version examples follow the release, relative to the root.
const EXAMPLE_FILES: [&str; 6] = [
    "README.md",
    // The crate map shows each crate's version (tools/gen_site_data.py).
    "docs/site/architecture.html",
    "docs/dev/releasing.md",
    "docs/install.md",
    ".github/workflows/scripts.yml",
    ".github/workflows/release.yml",
];

/// The mark a line in [`EXAMPLE_FILES`] carries when it records history,
/// such as "the sizes recorded for 0.1.0-beta.1 are the first", so the
/// release leaves its version as it is. An HTML comment, which Markdown
/// does not show.
const HISTORY_MARK: &str = "<!-- history -->";

/// The repository, for the changelog link.
const REPO_URL: &str = "https://github.com/leavesofgrass/textweaver";

/// The messages in English only until the translation pass, relative to
/// the root: one id per line, `#` starting a comment.
const UNTRANSLATED: &str = "crates/textweaver-lexicon/locales/untranslated.txt";

/// The release guide, which holds the listening checklist.
const GUIDE: &str = "docs/dev/releasing.md";
/// The line in the release guide that records the last listening check.
const LISTENED: &str = "**Last listening check:**";
/// How old a listening check may be, in days, for a release.
const LISTENED_MAX_DAYS: i64 = 14;

/// Parsed arguments.
#[derive(Debug, PartialEq, Eq)]
struct Args {
    version: String,
    dry_run: bool,
    checks: bool,
    listened: bool,
    sizes: Option<SizesFrom>,
}

/// Where `--sizes` reads the packages' sizes.
#[derive(Debug, PartialEq, Eq)]
enum SizesFrom {
    /// The published GitHub release (`gh release view`).
    Release,
    /// Package files in a folder (`--sizes-from DIR`).
    Dir(std::path::PathBuf),
}

const USAGE: &str = "usage: cargo xtask release X.Y.Z[-PRE] [--dry-run] [--no-checks] | X.Y.Z[-PRE] --listened | X.Y.Z[-PRE] --sizes | X.Y.Z[-PRE] --sizes-from DIR";

fn parse(args: &[String]) -> anyhow::Result<Args> {
    let mut version = None;
    let mut dry_run = false;
    let mut checks = true;
    let mut listened = false;
    let mut sizes = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dry-run" => dry_run = true,
            "--no-checks" => checks = false,
            "--listened" => listened = true,
            "--sizes" => sizes = Some(SizesFrom::Release),
            "--sizes-from" => {
                let dir = it.next().context("--sizes-from needs a folder")?;
                sizes = Some(SizesFrom::Dir(dir.into()));
            }
            s if s.starts_with('-') => bail!("unknown option {s} ({USAGE})"),
            s if version.is_none() => version = Some(s.trim_start_matches('v').to_owned()),
            s => bail!("unexpected argument {s} ({USAGE})"),
        }
    }
    let version = version.context(USAGE)?;
    if !valid_version(&version) {
        bail!("{version} is not a version like 0.2.0 or 0.2.0-alpha.1");
    }
    if listened && (dry_run || !checks || sizes.is_some()) {
        bail!("--listened only records the listening check; run it on its own ({USAGE})");
    }
    if sizes.is_some() && (dry_run || !checks) {
        bail!("--sizes only records the package sizes; run it on its own ({USAGE})");
    }
    Ok(Args {
        version,
        dry_run,
        checks,
        listened,
        sizes,
    })
}

/// `X.Y.Z` or `X.Y.Z-PRE`, where PRE is dot-separated ASCII letters, digits,
/// and hyphens.
fn valid_version(v: &str) -> bool {
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let nums: Vec<&str> = core.split('.').collect();
    let core_ok = nums.len() == 3
        && nums.iter().all(|n| {
            !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && (n.len() == 1 || !n.starts_with('0'))
        });
    let pre_ok = pre.is_none_or(|p| {
        p.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    });
    core_ok && pre_ok
}

/// `cargo xtask release`.
pub fn run() -> anyhow::Result<()> {
    let args = parse(&std::env::args().skip(2).collect::<Vec<_>>())?;
    let root = crate::eci::root();
    let old = env!("CARGO_PKG_VERSION");
    let date = local_date()?;
    let (y, m, d) = parse_date(&date).with_context(|| format!("the machine's date {date:?}"))?;
    let spoken = spoken_date(y, m, d);
    let tag = format!("v{}", args.version);

    if args.listened {
        let path = root.join(GUIDE);
        let text = fs::read_to_string(&path).with_context(|| format!("reading {GUIDE}"))?;
        let text = record_listening(&text, &args.version, &date, &spoken)?;
        fs::write(&path, text).with_context(|| format!("writing {GUIDE}"))?;
        println!(
            "Recorded: listening check for {} on {spoken}, in {GUIDE}. Commit it, then run cargo xtask release {}.",
            args.version, args.version
        );
        return Ok(());
    }
    if let Some(from) = &args.sizes {
        return record_sizes(&root, &args.version, from);
    }

    println!(
        "release {} (from {old}), dated {date} ({spoken})",
        args.version
    );

    // 1. Clean tree on main.
    let mut problems = Vec::new();
    let status = git_output(&root, &["status", "--porcelain"])?;
    if !status.trim().is_empty() {
        problems.push(format!(
            "the working tree has changes:\n{}",
            status.trim_end()
        ));
    }
    let branch = git_output(&root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch.trim() != "main" {
        problems.push(format!("on branch {}, not main", branch.trim()));
    }
    if git_output(&root, &["tag", "--list", &tag])?.trim() == tag {
        problems.push(format!("the tag {tag} exists already"));
    }
    if args.version == old {
        problems.push(format!("the workspace is already at {old}"));
    }
    let guide = fs::read_to_string(root.join(GUIDE)).with_context(|| format!("reading {GUIDE}"))?;
    // A listening check is optional (the owner's decision, Wednesday,
    // September 30, 2026): an old or missing one is noted, never a stop.
    if let Err(e) = check_listening(&guide, &args.version, (y, m, d)) {
        println!("Note, not a stop: {e}");
    }
    let changelog_path = root.join("CHANGELOG.md");
    let changelog = fs::read_to_string(&changelog_path)?;
    // An empty or already-dated section is a problem like the others, so a
    // dry run reports it and goes on.
    let dated = date_changelog(&changelog, &args.version, &date);
    if let Err(e) = &dated {
        problems.push(e.to_string());
    }
    let headings = agent_headings(&changelog);
    if !headings.is_empty() {
        problems.push(format!(
            "the [Unreleased] section of CHANGELOG.md still has agents' headings; group their lines by area first: {}",
            headings.join("; ")
        ));
    }
    // English first, then a translation pass before each release (the
    // owner's decision, Thursday, November 12, 2026).
    match fs::read_to_string(root.join(UNTRANSLATED)) {
        Ok(list) => problems.extend(untranslated_problem(&list)),
        Err(e) => problems.push(format!("could not read {UNTRANSLATED}: {e}")),
    }
    // Settings shown before their code reads them (beta 7): each builder
    // takes its line off RESERVED_SETTINGS; none may ship.
    match fs::read_to_string(root.join(STORE_SETTINGS)) {
        Ok(text) => problems.extend(unwired_problem(&text)),
        Err(e) => problems.push(format!("could not read {STORE_SETTINGS}: {e}")),
    }
    let twice = duplicate_headings(&changelog);
    if !twice.is_empty() {
        problems.push(format!(
            "CHANGELOG.md has headings twice; merge each pair first: {}",
            twice.join("; ")
        ));
    }
    if !problems.is_empty() {
        if args.dry_run {
            for p in &problems {
                println!("would stop: {p}");
            }
        } else {
            bail!("cannot release: {}", problems.join("; "));
        }
    }

    // 2 to 4: the new file contents.
    let cargo_toml = root.join("Cargo.toml");
    let manifest = fs::read_to_string(&cargo_toml)?;
    let manifest = set_workspace_version(&manifest, &args.version)?;
    let mut writes = vec![(cargo_toml.clone(), manifest)];
    // Only a dry run gets here with an undatable changelog (reported above).
    if let Ok(changelog) = dated {
        writes.push((changelog_path.clone(), changelog));
    }
    for rel in EXAMPLE_FILES {
        let path = root.join(rel);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let new = rewrite_examples(&text, old, &args.version);
        if new != text {
            writes.push((path, new));
        }
    }

    // Every other mention of the old version, so a file that should follow
    // the release is seen before it, not after (the README's and the crate
    // map's versions went stale that way). History lines stay as they are.
    let grep = git_output(&root, &["grep", "-n", "-I", "-F", old]).unwrap_or_default();
    let left = left_behind(&grep);
    if !left.is_empty() {
        println!(
            "left as they are, still naming {old} (history, or a file to add to EXAMPLE_FILES in xtask/src/release.rs):"
        );
        for l in &left {
            println!("  {l}");
        }
    }

    if args.dry_run {
        for (path, _) in &writes {
            println!("would update {}", rel(&root, path));
        }
        println!("would run: cargo update -w");
        if args.checks {
            let (program, script) = checks();
            println!(
                "would run: {program} {}, with these steps:",
                script.join(" ")
            );
            let mut dry = script.clone();
            dry.push("--dry-run");
            run_checks(&root, program, &dry)?;
        }
        println!("would commit \"Release {}\" and tag {tag}", args.version);
        println!(
            "after the packages are published: cargo xtask release {} --sizes",
            args.version
        );
        return Ok(());
    }

    for (path, text) in &writes {
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
        println!("updated {}", rel(&root, path));
    }
    cargo(&root, &["update", "-w"])?;

    // 5. Checks.
    if args.checks {
        let (program, script) = checks();
        run_checks(&root, program, &script)?;
    }

    // 6. Commit and tag.
    git(&root, &["add", "Cargo.toml", "Cargo.lock", "CHANGELOG.md"])?;
    for (path, _) in &writes {
        git(&root, &["add", &rel(&root, path)])?;
    }
    git(
        &root,
        &["commit", "-m", &format!("Release {}", args.version)],
    )?;
    git(
        &root,
        &[
            "tag",
            "-a",
            &tag,
            "-m",
            &format!("textweaver {}", args.version),
        ],
    )?;
    println!("committed and tagged {tag}. Push with:");
    println!("  git push origin main");
    println!("  git push origin {tag}");
    println!(
        "Once the packages are on the release, record their sizes: cargo xtask release {} --sizes",
        args.version
    );
    Ok(())
}

/// `--sizes` and `--sizes-from DIR`: records the packages' sizes for
/// `version` in the size file (clearing its notes) and in the release
/// notes, the `CHANGELOG.md` section for the version, and writes that
/// section to a file for `gh release edit`. Nothing is pushed or uploaded.
fn record_sizes(root: &Path, version: &str, from: &SizesFrom) -> anyhow::Result<()> {
    use crate::sizes;

    let found = match from {
        SizesFrom::Release => {
            let tag = format!("v{version}");
            let out = Command::new("gh")
                .args(["release", "view", &tag, "--json", "assets"])
                .current_dir(root)
                .output()
                .context("running gh (GitHub's command line tool)")?;
            if !out.status.success() {
                bail!(
                    "gh release view {tag} failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            sizes::from_release_json(&String::from_utf8_lossy(&out.stdout), version)?
        }
        SizesFrom::Dir(dir) => sizes::from_dir(dir, version)?,
    };
    if found.is_empty() {
        bail!("no packages named textweaver-{version}-* were found");
    }
    if let Ok(old) = sizes::read(root) {
        for (name, note) in &old.notes {
            println!("Note cleared: {name}: {note}");
        }
    }
    let recorded = sizes::Recorded {
        version: version.to_owned(),
        sizes: found,
        notes: Default::default(),
    };
    fs::write(root.join(sizes::FILE), sizes::render(&recorded))
        .with_context(|| format!("writing {}", sizes::FILE))?;

    let path = root.join("CHANGELOG.md");
    let changelog = fs::read_to_string(&path).context("reading CHANGELOG.md")?;
    let section = sizes::notes_section(version, &recorded.sizes);
    let changelog = add_sizes_section(&changelog, version, &section)?;
    fs::write(&path, &changelog).context("writing CHANGELOG.md")?;

    let notes = crate::eci::target_dir(root).join(format!("release-notes-{version}.md"));
    if let Some(dir) = notes.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(
        &notes,
        changelog_section(&changelog, version).unwrap_or_default(),
    )
    .with_context(|| format!("writing {}", notes.display()))?;

    println!(
        "Recorded: {} package sizes for {version} in {} and CHANGELOG.md. Commit both.",
        recorded.sizes.len(),
        sizes::FILE
    );
    print!("{section}");
    println!("To show them on the release page:");
    println!(
        "  gh release edit v{version} --notes-file {}",
        notes.display()
    );
    Ok(())
}

/// The body of the `## [version]` section of the changelog, without its
/// heading.
fn changelog_section(changelog: &str, version: &str) -> Option<String> {
    let heading = format!("## [{version}]");
    let mut lines = changelog.lines().skip_while(|l| !l.starts_with(&heading));
    lines.next()?;
    let body: Vec<&str> = lines.take_while(|l| !l.starts_with("## ")).collect();
    Some(format!("{}\n", body.join("\n").trim()))
}

/// Puts `section` (a `### Package sizes` subsection) at the end of the
/// `## [version]` section of the changelog, replacing one already there.
fn add_sizes_section(changelog: &str, version: &str, section: &str) -> anyhow::Result<String> {
    let heading = format!("## [{version}]");
    let lines: Vec<&str> = changelog.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with(&heading))
        .with_context(|| format!("CHANGELOG.md has no {heading} section"))?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("## "))
        .map_or(lines.len(), |i| start + 1 + i);
    let first_line = section.lines().next().unwrap_or_default();
    // An earlier sizes subsection runs to the next subsection or the end.
    let mut body: Vec<&str> = Vec::new();
    let mut skipping = false;
    for l in &lines[start + 1..end] {
        if *l == first_line {
            skipping = true;
            continue;
        }
        if skipping && l.starts_with("### ") {
            skipping = false;
        }
        if !skipping {
            body.push(l);
        }
    }
    while body.last().is_some_and(|l| l.trim().is_empty()) {
        body.pop();
    }
    let mut out: Vec<String> = lines[..=start].iter().map(|l| (*l).to_owned()).collect();
    out.extend(body.iter().map(|l| (*l).to_owned()));
    out.push(String::new());
    out.extend(section.trim_end().lines().map(str::to_owned));
    if end < lines.len() {
        out.push(String::new());
        out.extend(lines[end..].iter().map(|l| (*l).to_owned()));
    }
    let mut text = out.join("\n");
    text.push('\n');
    Ok(text)
}

/// `text` with `old` turned into `new`, except on lines that record
/// history: those carrying [`HISTORY_MARK`], and the "Last listening
/// check" line, which only `--listened` writes.
fn rewrite_examples(text: &str, old: &str, new: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            if line.contains(HISTORY_MARK) || line.trim_start().starts_with(LISTENED) {
                line.to_string()
            } else {
                line.replace(old, new)
            }
        })
        .collect()
}

/// Files the release rewrites or that record history by design, never
/// listed as left behind.
const HANDLED: [&str; 4] = [
    "CHANGELOG.md",
    "Cargo.toml",
    "Cargo.lock",
    // The last release's package sizes, rewritten by `--sizes`.
    crate::sizes::FILE,
];

/// The `git grep -n` lines (`path:line:text`) in files the release does
/// not update, as `path, line N: text`.
fn left_behind(grep: &str) -> Vec<String> {
    grep.lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, ':');
            let (path, line, text) = (parts.next()?, parts.next()?, parts.next()?);
            if EXAMPLE_FILES.contains(&path) || HANDLED.contains(&path) {
                return None;
            }
            let text: String = text.trim().chars().take(100).collect();
            Some(format!("{path}, line {line}: {text}"))
        })
        .collect()
}

/// The checks: `scripts/dev-check` in a full run, as a program and its
/// arguments. The script is the one list of steps, shared with the batch
/// check, so a release is checked as a batch is.
fn checks() -> (&'static str, Vec<&'static str>) {
    if cfg!(windows) {
        (
            "powershell",
            vec![
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                "scripts/dev-check.ps1",
            ],
        )
    } else {
        ("bash", vec!["scripts/dev-check.sh"])
    }
}

/// Runs the check script. After the version bump its `cargo xtask` steps
/// rebuild xtask, and on Windows the running xtask (this program) cannot
/// be overwritten, so the script builds into a target folder of its own.
fn run_checks(root: &Path, program: &str, args: &[&str]) -> anyhow::Result<()> {
    println!("{program} {}", args.join(" "));
    let status = Command::new(program)
        .current_dir(root)
        .args(args)
        .env(
            "CARGO_TARGET_DIR",
            crate::eci::target_dir(root).join("release-check"),
        )
        .status()
        .with_context(|| format!("running {program}"))?;
    if !status.success() {
        bail!("the checks failed ({status}); the summary above names the steps");
    }
    Ok(())
}

/// `path` relative to `root`, with forward slashes.
fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Sets `version = "..."` in `[workspace.package]`.
fn set_workspace_version(manifest: &str, version: &str) -> anyhow::Result<String> {
    let mut out = String::with_capacity(manifest.len());
    let mut section = "";
    let mut done = false;
    for line in manifest.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            section = if trimmed == "[workspace.package]" {
                "package"
            } else {
                ""
            };
        }
        if section == "package" && !done && trimmed.starts_with("version") {
            let eol = if line.ends_with("\r\n") {
                "\r\n"
            } else if line.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            out.push_str(&format!("version = \"{version}\"{eol}"));
            done = true;
        } else {
            out.push_str(line);
        }
    }
    if !done {
        bail!("no version in [workspace.package] in Cargo.toml");
    }
    Ok(out)
}

/// Dates the `[Unreleased]` section as `[version] - date`, keeps an empty
/// `[Unreleased]` heading above it, and adds the release link.
fn date_changelog(text: &str, version: &str, date: &str) -> anyhow::Result<String> {
    const HEADING: &str = "## [Unreleased]";
    if text.contains(&format!("## [{version}]")) {
        bail!("CHANGELOG.md already has a section for {version}");
    }
    let at = text
        .find(HEADING)
        .context("CHANGELOG.md has no \"## [Unreleased]\" heading")?;
    let rest = &text[at + HEADING.len()..];
    let body_end = rest.find("\n## ").unwrap_or(rest.len());
    if rest[..body_end].trim().is_empty() {
        bail!("the [Unreleased] section of CHANGELOG.md is empty");
    }
    let mut out = String::with_capacity(text.len() + 128);
    out.push_str(&text[..at]);
    out.push_str(&format!("{HEADING}\n\n## [{version}] - {date}"));
    out.push_str(rest);
    // The link, above the other release links (or at the end).
    let link = format!("[{version}]: {REPO_URL}/releases/tag/v{version}\n");
    match first_link_line(&out) {
        Some(pos) => out.insert_str(pos, &link),
        None => {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
            out.push_str(&link);
        }
    }
    Ok(out)
}

/// Checks the "Last listening check" line of the release guide: it must
/// hold a date no later than `today` and at most [`LISTENED_MAX_DAYS`] old,
/// and name `version`. The error says what to do, meaning first.
fn check_listening(guide: &str, version: &str, today: (i64, u32, u32)) -> Result<(), String> {
    let how = format!(
        "listen through the checklist in {GUIDE}, then run cargo xtask release {version} --listened"
    );
    let Some(rest) = guide
        .lines()
        .find_map(|l| l.trim_start().strip_prefix(LISTENED))
    else {
        return Err(format!(
            "listening check missing: {GUIDE} has no \"{LISTENED}\" line"
        ));
    };
    let rest = rest.trim();
    let Some((y, m, d)) = rest.get(..10).and_then(parse_date) else {
        return Err(format!("listening check not dated: {how}"));
    };
    let age = days_from_civil(today.0, today.1, today.2) - days_from_civil(y, m, d);
    if age < 0 {
        return Err(format!(
            "listening check dated in the future ({}): {how}",
            &rest[..10]
        ));
    }
    if age > LISTENED_MAX_DAYS {
        return Err(format!(
            "listening check is {age} days old, more than {LISTENED_MAX_DAYS}: {how}"
        ));
    }
    let listened_for = rest
        .rsplit_once(" for ")
        .map(|(_, v)| v.trim().trim_end_matches('.').trim_start_matches('v'));
    if listened_for != Some(version) {
        return Err(format!(
            "listening check was for {}, not {version}: {how}",
            listened_for.unwrap_or("no version")
        ));
    }
    Ok(())
}

/// Rewrites the "Last listening check" line with `date` (and its spoken
/// form) and `version`.
fn record_listening(
    guide: &str,
    version: &str,
    date: &str,
    spoken: &str,
) -> anyhow::Result<String> {
    let mut out = String::with_capacity(guide.len() + 64);
    let mut done = false;
    for line in guide.split_inclusive('\n') {
        if !done && line.trim_start().starts_with(LISTENED) {
            let eol = if line.ends_with("\r\n") {
                "\r\n"
            } else if line.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            out.push_str(&format!(
                "{LISTENED} {date} ({spoken}), for {version}.{eol}"
            ));
            done = true;
        } else {
            out.push_str(line);
        }
    }
    if !done {
        bail!("{GUIDE} has no \"{LISTENED}\" line to record the listening check on");
    }
    Ok(out)
}

/// Headings in the `[Unreleased]` section that name an agent rather than
/// an area: `### W4c2: documents`, `### Agent ...`, `### ... (Wave 4, Agent
/// W4h)`, `### The Cloud Agent ...`. Agents write under their own heading;
/// before a release their lines are grouped by area.
fn agent_headings(changelog: &str) -> Vec<String> {
    let Some(at) = changelog.find("## [Unreleased]") else {
        return Vec::new();
    };
    let rest = &changelog[at + "## [Unreleased]".len()..];
    let body = &rest[..rest.find("\n## ").unwrap_or(rest.len())];
    body.lines()
        .filter_map(|l| l.strip_prefix("### "))
        .filter(|h| {
            let b = h.as_bytes();
            let wave_agent = b.len() > 1 && b[0] == b'W' && b[1].is_ascii_digit();
            wave_agent || h.contains("Agent")
        })
        .map(str::to_owned)
        .collect()
}

/// The stop for messages not translated yet: `None` when the untranslated
/// list holds no id (comments and blank lines aside).
fn untranslated_problem(list: &str) -> Option<String> {
    let n = list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .count();
    match n {
        0 => None,
        1 => Some(format!(
            "1 message is not translated yet ({UNTRANSLATED}). Run the translation pass first."
        )),
        n => Some(format!(
            "{n} messages are not translated yet ({UNTRANSLATED}). Run the translation pass first."
        )),
    }
}

/// The store's settings, whose RESERVED_SETTINGS marks the settings not
/// wired yet.
const STORE_SETTINGS: &str = "crates/textweaver-store/src/settings.rs";

/// The stop for settings shown but not wired yet: `None` when no reason in
/// the store's settings says "not wired yet".
fn unwired_problem(settings: &str) -> Option<String> {
    match settings.matches("\"not wired yet").count() {
        0 => None,
        1 => Some(format!(
            "1 setting is not wired yet (RESERVED_SETTINGS in {STORE_SETTINGS}). Wire it, or take it out, first."
        )),
        n => Some(format!(
            "{n} settings are not wired yet (RESERVED_SETTINGS in {STORE_SETTINGS}). Wire them, or take them out, first."
        )),
    }
}

/// Headings that appear twice: a version's `## [x.y.z]` anywhere in the
/// changelog, or an area's `### ...` within one version's section (two
/// agents each starting "### Fixed" under `[Unreleased]`). Compared
/// without case or surrounding spaces; each is named once.
fn duplicate_headings(changelog: &str) -> Vec<String> {
    let mut versions: Vec<String> = Vec::new();
    let mut areas: Vec<String> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    let note = |h: &str, out: &mut Vec<String>| {
        if !out.iter().any(|o| o == h) {
            out.push(h.to_owned());
        }
    };
    for line in changelog.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            let key = h.trim().to_lowercase();
            if versions.contains(&key) {
                note(line.trim(), &mut out);
            } else {
                versions.push(key);
            }
            areas.clear();
        } else if let Some(h) = line.strip_prefix("### ") {
            let key = h.trim().to_lowercase();
            if areas.contains(&key) {
                note(line.trim(), &mut out);
            } else {
                areas.push(key);
            }
        }
    }
    out
}

/// The byte offset of the first `[x.y.z]: http...` link definition line.
fn first_link_line(text: &str) -> Option<usize> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with('[') && line.contains("]: http") {
            return Some(offset);
        }
        offset += line.len();
    }
    None
}

/// Today's date on this machine, in local time, as `YYYY-MM-DD`.
fn local_date() -> anyhow::Result<String> {
    let out = if cfg!(windows) {
        Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Date -Format yyyy-MM-dd"])
            .output()
    } else {
        Command::new("date").arg("+%Y-%m-%d").output()
    }
    .context("reading the date from the machine")?;
    if !out.status.success() {
        bail!("reading the date from the machine failed");
    }
    let date = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    parse_date(&date).with_context(|| format!("the machine gave the date {date:?}"))?;
    Ok(date)
}

/// Splits `YYYY-MM-DD` into year, month, and day, checking the day exists.
fn parse_date(s: &str) -> Option<(i64, u32, u32)> {
    let mut parts = s.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let (y, m, d): (i64, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    ((1..=12).contains(&m) && d >= 1 && d <= days[(m - 1) as usize]).then_some((y, m, d))
}

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The weekday, computed (1970-01-01 was a Thursday).
fn weekday(y: i64, m: u32, d: u32) -> &'static str {
    const NAMES: [&str; 7] = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ];
    NAMES[days_from_civil(y, m, d).rem_euclid(7) as usize]
}

/// "Saturday, September 26, 2026".
fn spoken_date(y: i64, m: u32, d: u32) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    format!(
        "{}, {} {d}, {y}",
        weekday(y, m, d),
        MONTHS[(m - 1) as usize]
    )
}

fn git_output(root: &Path, args: &[&str]) -> anyhow::Result<String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .context("running git")?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn git(root: &Path, args: &[&str]) -> anyhow::Result<()> {
    let status = Command::new("git")
        .current_dir(root)
        .args(args)
        .status()
        .context("running git")?;
    if !status.success() {
        bail!("git {} failed ({status})", args.join(" "));
    }
    Ok(())
}

fn cargo(root: &Path, args: &[&str]) -> anyhow::Result<()> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    println!("cargo {}", args.join(" "));
    let mut cmd = Command::new(cargo);
    cmd.current_dir(root).args(args);
    let status = cmd.status().context("running cargo")?;
    if !status.success() {
        bail!("cargo {} failed ({status})", args.join(" "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untranslated_messages_stop_the_release() {
        assert_eq!(untranslated_problem("# The list.\n#\n\n"), None);
        assert_eq!(
            untranslated_problem("# The list.\nabout-title\n"),
            Some(format!(
                "1 message is not translated yet ({UNTRANSLATED}). Run the translation pass first."
            ))
        );
        let p = untranslated_problem("# The list.\nabout-title\n\nhelp-key\n").unwrap();
        assert!(p.starts_with("2 messages are not translated yet"), "{p}");
    }

    #[test]
    fn settings_not_wired_yet_stop_the_release() {
        assert_eq!(unwired_problem("pub const RESERVED_SETTINGS = &[];"), None);
        let one = "(\"cw.a\", \"not wired yet, beta 7 task 1.2: a\"),";
        assert!(
            unwired_problem(one)
                .unwrap()
                .starts_with("1 setting is not wired yet")
        );
        let real = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(STORE_SETTINGS),
        );
        assert!(real.is_ok(), "the store's settings read");
    }

    #[test]
    fn the_real_untranslated_list_reads() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert!(fs::read_to_string(root.join(UNTRANSLATED)).is_ok());
    }

    #[test]
    fn headings_twice_are_refused_per_version_section() {
        let changelog = "# Changelog\n\n## [Unreleased]\n\n### Fixed\n\n- a\n\n### Added\n\n- b\n\n### fixed \n\n- c\n\n## [0.1.0] - 2026-01-01\n\n### Fixed\n\n- d\n\n## [0.1.0] - 2026-01-01\n";
        assert_eq!(
            duplicate_headings(changelog),
            ["### fixed", "## [0.1.0] - 2026-01-01"]
        );
        let clean = "## [Unreleased]\n\n### Fixed\n\n## [0.1.0]\n\n### Fixed\n";
        assert!(duplicate_headings(clean).is_empty());
    }

    #[test]
    fn mentions_the_release_does_not_update_are_listed() {
        let grep = "README.md:5:The newest release is 0.1.0.\n\
                    CHANGELOG.md:9:## [0.1.0]\n\
                    docs/settings.md:369:`x` was removed in 0.1.0: see: this\n\
                    docs/site/architecture.html:3:v0.1.0\n";
        assert_eq!(
            left_behind(grep),
            ["docs/settings.md, line 369: `x` was removed in 0.1.0: see: this"]
        );
        assert!(left_behind("").is_empty());
    }

    #[test]
    fn history_lines_keep_their_version() {
        let text = "   cargo xtask release 0.1.0-beta.1 --dry-run\r\n\
                    **Last listening check:** 2026-09-29 (Tuesday, September 29, 2026), for 0.1.0-beta.1.\n\
                    The sizes recorded for 0.1.0-beta.1 are the first for the single packages. <!-- history -->\n\
                    gh attestation verify textweaver-0.1.0-beta.1-windows-x86_64.zip";
        assert_eq!(
            rewrite_examples(text, "0.1.0-beta.1", "0.1.0-beta.2"),
            "   cargo xtask release 0.1.0-beta.2 --dry-run\r\n\
             **Last listening check:** 2026-09-29 (Tuesday, September 29, 2026), for 0.1.0-beta.1.\n\
             The sizes recorded for 0.1.0-beta.1 are the first for the single packages. <!-- history -->\n\
             gh attestation verify textweaver-0.1.0-beta.2-windows-x86_64.zip"
        );
    }

    #[test]
    fn the_real_history_lines_are_marked() {
        // Both lines the beta 2 release rewrote by mistake.
        let guide = fs::read_to_string(crate::eci::root().join(GUIDE)).unwrap();
        let sizes = guide
            .lines()
            .find(|l| l.contains("The sizes recorded for"))
            .unwrap();
        assert!(sizes.contains(HISTORY_MARK), "{sizes}");
        let out = rewrite_examples(&guide, "0.1.0-alpha.9", "9.9.9");
        assert!(out.contains("for 0.1.0-alpha.9."));
    }

    #[test]
    fn arguments() {
        let a = parse(&["v0.2.0".into(), "--dry-run".into()]).unwrap();
        assert_eq!(
            a,
            Args {
                version: "0.2.0".into(),
                dry_run: true,
                checks: true,
                listened: false,
                sizes: None,
            }
        );
        assert_eq!(
            parse(&["0.2.0".into(), "--sizes".into()]).unwrap().sizes,
            Some(SizesFrom::Release)
        );
        assert_eq!(
            parse(&["0.2.0".into(), "--sizes-from".into(), "dl".into()])
                .unwrap()
                .sizes,
            Some(SizesFrom::Dir("dl".into()))
        );
        assert!(parse(&["0.2.0".into(), "--sizes-from".into()]).is_err());
        assert!(parse(&["0.2.0".into(), "--sizes".into(), "--dry-run".into()]).is_err());
        assert!(parse(&["0.2.0".into(), "--sizes".into(), "--listened".into()]).is_err());
        assert!(
            parse(&["0.2.0".into(), "--listened".into()])
                .unwrap()
                .listened
        );
        assert!(parse(&["0.2.0".into(), "--listened".into(), "--dry-run".into()]).is_err());
        assert!(
            !parse(&["0.2.0".into(), "--no-checks".into()])
                .unwrap()
                .checks
        );
        assert!(parse(&[]).is_err());
        assert!(parse(&["0.2".into()]).is_err());
        assert!(parse(&["0.2.0".into(), "0.3.0".into()]).is_err());
        assert!(parse(&["0.2.0".into(), "--push".into()]).is_err());
    }

    /// The sizes go at the end of the release's own section, once.
    #[test]
    fn package_sizes_join_the_release_notes() {
        let log = "# Changelog\n\n## [Unreleased]\n\n## [1.0.0] - 2026-10-01\n\n### Speech\n\n- Faster.\n\n## [0.9.0] - 2026-09-01\n\n- Old.\n";
        let section = "### Package sizes\n\n- `textweaver-1.0.0-windows-x86_64.zip`: 1.0 MB (1,048,576 bytes)\n";
        let once = add_sizes_section(log, "1.0.0", section).unwrap();
        assert_eq!(
            once,
            "# Changelog\n\n## [Unreleased]\n\n## [1.0.0] - 2026-10-01\n\n### Speech\n\n- Faster.\n\n### Package sizes\n\n- `textweaver-1.0.0-windows-x86_64.zip`: 1.0 MB (1,048,576 bytes)\n\n## [0.9.0] - 2026-09-01\n\n- Old.\n"
        );
        // Again, with new numbers: replaced, not added.
        let section2 = section.replace("1.0 MB (1,048,576", "2.0 MB (2,097,152");
        let twice = add_sizes_section(&once, "1.0.0", &section2).unwrap();
        assert_eq!(twice.matches("### Package sizes").count(), 1, "{twice}");
        assert!(
            twice.contains("2,097,152") && !twice.contains("1,048,576"),
            "{twice}"
        );
        // The last section of the file.
        let last = add_sizes_section(log, "0.9.0", section).unwrap();
        assert!(last.ends_with("- Old.\n\n### Package sizes\n\n- `textweaver-1.0.0-windows-x86_64.zip`: 1.0 MB (1,048,576 bytes)\n"), "{last}");
        assert!(add_sizes_section(log, "2.0.0", section).is_err());
        let notes = changelog_section(&once, "1.0.0").unwrap();
        assert!(notes.starts_with("### Speech"), "{notes}");
        assert!(notes.trim_end().ends_with("bytes)"), "{notes}");
    }

    #[test]
    fn versions() {
        for ok in ["0.1.0", "1.20.3", "0.1.0-alpha.4", "2.0.0-rc.1"] {
            assert!(valid_version(ok), "{ok}");
        }
        for bad in [
            "0.1",
            "01.1.0",
            "0.1.0-",
            "0.1.0-alpha..1",
            "a.b.c",
            "0.1.0 ",
        ] {
            assert!(!valid_version(bad), "{bad}");
        }
    }

    #[test]
    fn weekdays_are_computed() {
        // The dates the global date rule was written about.
        assert_eq!(spoken_date(2026, 9, 24), "Thursday, September 24, 2026");
        assert_eq!(spoken_date(2026, 9, 26), "Saturday, September 26, 2026");
        assert_eq!(weekday(1970, 1, 1), "Thursday");
        assert_eq!(weekday(2000, 2, 29), "Tuesday");
        assert_eq!(weekday(2024, 12, 31), "Tuesday");
    }

    #[test]
    fn dates_are_checked() {
        assert_eq!(parse_date("2026-09-26"), Some((2026, 9, 26)));
        assert_eq!(parse_date("2028-02-29"), Some((2028, 2, 29)));
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_date("2026-9-26"), None);
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date("26/09/2026"), None);
    }

    #[test]
    fn the_machine_date_parses() {
        let d = local_date().unwrap();
        assert!(parse_date(&d).is_some(), "{d}");
    }

    #[test]
    fn workspace_version_is_set() {
        let m = "[package]\nversion = \"9.9.9\"\n\n[workspace.package]\nversion = \"0.1.0-alpha.3\"\nedition = \"2024\"\n\n[x]\nversion = \"1\"\n";
        let out = set_workspace_version(m, "0.2.0").unwrap();
        assert_eq!(
            out,
            "[package]\nversion = \"9.9.9\"\n\n[workspace.package]\nversion = \"0.2.0\"\nedition = \"2024\"\n\n[x]\nversion = \"1\"\n"
        );
        assert!(set_workspace_version("[workspace]\n", "0.2.0").is_err());
    }

    #[test]
    fn changelog_is_dated() {
        let text = "# Changelog\n\nIntro.\n\n## [Unreleased]\n\n### Added\n\n- Things.\n\n## [0.1.0] - 2026-09-25\n\n- Old.\n\n[0.1.0]: https://example/releases/tag/v0.1.0\n";
        let out = date_changelog(text, "0.2.0", "2026-09-26").unwrap();
        assert_eq!(
            out,
            format!(
                "# Changelog\n\nIntro.\n\n## [Unreleased]\n\n## [0.2.0] - 2026-09-26\n\n### Added\n\n- Things.\n\n## [0.1.0] - 2026-09-25\n\n- Old.\n\n[0.2.0]: {REPO_URL}/releases/tag/v0.2.0\n[0.1.0]: https://example/releases/tag/v0.1.0\n"
            )
        );
        // Empty, missing, and repeated sections are refused.
        assert!(date_changelog("## [Unreleased]\n\n## [0.1.0]\n", "0.2.0", "2026-09-26").is_err());
        assert!(date_changelog("# Changelog\n", "0.2.0", "2026-09-26").is_err());
        assert!(date_changelog(text, "0.1.0", "2026-09-26").is_err());
    }

    #[test]
    fn the_listening_check_is_dated_recent_and_for_this_version() {
        let today = (2026, 9, 28);
        let line = |rest: &str| format!("# Guide\n\n{LISTENED} {rest}\n\nMore.\n");
        let ok = line("2026-09-27 (Sunday, September 27, 2026), for 0.1.0-alpha.4.");
        assert_eq!(check_listening(&ok, "0.1.0-alpha.4", today), Ok(()));
        // Not dated, missing, from the future, too old, another version.
        let e = check_listening(&line("not yet recorded."), "0.1.0-alpha.4", today).unwrap_err();
        assert!(e.starts_with("listening check not dated"), "{e}");
        assert!(e.contains("--listened"), "{e}");
        let e = check_listening("# Guide\n", "0.1.0-alpha.4", today).unwrap_err();
        assert!(e.starts_with("listening check missing"), "{e}");
        let e = check_listening(
            &line("2026-09-29, for 0.1.0-alpha.4."),
            "0.1.0-alpha.4",
            today,
        )
        .unwrap_err();
        assert!(e.contains("future"), "{e}");
        let e = check_listening(
            &line("2026-09-13, for 0.1.0-alpha.4."),
            "0.1.0-alpha.4",
            today,
        )
        .unwrap_err();
        assert!(e.starts_with("listening check is 15 days old"), "{e}");
        assert_eq!(
            check_listening(
                &line("2026-09-14, for 0.1.0-alpha.4."),
                "0.1.0-alpha.4",
                today
            ),
            Ok(())
        );
        let e = check_listening(
            &line("2026-09-27, for 0.1.0-alpha.3."),
            "0.1.0-alpha.4",
            today,
        )
        .unwrap_err();
        assert!(
            e.starts_with("listening check was for 0.1.0-alpha.3"),
            "{e}"
        );
    }

    #[test]
    fn recording_the_listening_check_writes_the_machine_date() {
        let guide = format!("# Guide\r\n\r\n{LISTENED} not yet recorded.\r\n\r\nMore.\r\n");
        let out = record_listening(
            &guide,
            "0.1.0-alpha.4",
            "2026-09-28",
            "Monday, September 28, 2026",
        )
        .unwrap();
        assert_eq!(
            out,
            format!(
                "# Guide\r\n\r\n{LISTENED} 2026-09-28 (Monday, September 28, 2026), for 0.1.0-alpha.4.\r\n\r\nMore.\r\n"
            )
        );
        assert_eq!(
            check_listening(&out, "0.1.0-alpha.4", (2026, 9, 28)),
            Ok(())
        );
        assert!(record_listening("# Guide\n", "0.1.0-alpha.4", "2026-09-28", "x").is_err());
    }

    #[test]
    fn the_real_guide_has_the_listening_line() {
        let guide = fs::read_to_string(crate::eci::root().join(GUIDE)).unwrap();
        let e = check_listening(&guide, "99.0.0", (2026, 9, 28)).unwrap_err();
        assert!(!e.starts_with("listening check missing"), "{e}");
    }

    #[test]
    fn agents_headings_are_found_in_unreleased_only() {
        let text = "# Changelog\n\n## [Unreleased]\n\n### Reading and speech\n\n- A.\n\n### W4a3: GUI edit mode\n\n- B.\n\n### Terminal polish (Wave 4, Agent W4h)\n\n### The Cloud Agent (pull request 1)\n\n### Windows\n\n## [0.1.0] - 2026-09-25\n\n### W3a: old\n";
        assert_eq!(
            agent_headings(text),
            [
                "W4a3: GUI edit mode",
                "Terminal polish (Wave 4, Agent W4h)",
                "The Cloud Agent (pull request 1)"
            ]
        );
        assert!(agent_headings("## [Unreleased]\n\n### Added\n").is_empty());
    }

    #[test]
    fn the_real_changelog_can_be_dated() {
        let text = fs::read_to_string(crate::eci::root().join("CHANGELOG.md")).unwrap();
        // Right after a release, `[Unreleased]` is empty on purpose, and
        // `cargo xtask release` runs this very test in its checks; dating
        // an empty section is refused, as it should be.
        let out = match date_changelog(&text, "99.0.0", "2026-09-26") {
            Ok(out) => out,
            Err(e) if e.to_string().contains("is empty") => return,
            Err(e) => panic!("{e}"),
        };
        assert!(out.contains("## [Unreleased]\n\n## [99.0.0] - 2026-09-26\n"));
        assert!(out.contains("[99.0.0]: "));
    }
}
