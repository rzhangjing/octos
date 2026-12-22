#![allow(clippy::disallowed_methods, reason = "tooling is exempt")]

use std::{
    collections::BTreeSet,
    process::{Command, ExitStatus},
};

use anyhow::{Context as _, Result};
use cargo_metadata::{Package, PackageId};
use clap::Parser;

use crate::workspace::load_workspace;

/// Keep each `cargo fmt` invocation comfortably below Windows' 32K command-line
/// limit while still batching workspace members instead of spawning one
/// process per crate.
const MEMBER_BATCH_WEIGHT_LIMIT: usize = 16_000;

#[derive(Parser)]
pub struct FmtArgs {
    /// Check formatting without modifying files.
    #[arg(long)]
    check: bool,
}

pub fn run_fmt(args: FmtArgs) -> Result<()> {
    let metadata = load_workspace()?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());

    let member_ids: BTreeSet<&PackageId> = metadata.workspace_members.iter().collect();
    let mut members = Vec::new();
    let mut path_dependencies = Vec::new();

    for package in &metadata.packages {
        if package.source.is_some() {
            continue;
        }

        if member_ids.contains(&package.id) {
            members.push(package);
        } else {
            path_dependencies.push(package);
        }
    }

    members.sort_by(|left, right| left.manifest_path.cmp(&right.manifest_path));
    path_dependencies.sort_by(|left, right| left.manifest_path.cmp(&right.manifest_path));

    for batch in member_batches(&members) {
        let mut command = Command::new(&cargo);
        command
            .current_dir(metadata.workspace_root.as_std_path())
            .arg("fmt");

        for package in &batch {
            command.arg("-p").arg(package.name.as_str());
        }

        append_check_argument(&mut command, args.check);

        let label = batch
            .iter()
            .map(|package| package.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        run_command(command, &label)?;
    }

    // Cargo's `--all` includes local path dependencies, including members of
    // nested workspaces such as topcoat, dameng, and the standalone gpui
    // crates. They are not selectable with `-p` from the root workspace, so
    // format each one through its own manifest.
    for package in path_dependencies {
        let mut command = Command::new(&cargo);
        command
            .current_dir(metadata.workspace_root.as_std_path())
            .arg("fmt")
            .arg("--manifest-path")
            .arg(package.manifest_path.as_std_path());

        append_check_argument(&mut command, args.check);
        run_command(command, package.name.as_str())?;
    }

    Ok(())
}

fn member_batches<'a>(packages: &[&'a Package]) -> Vec<Vec<&'a Package>> {
    let mut batches = Vec::new();
    let mut current = Vec::new();
    let mut current_weight = 0usize;

    for package in packages {
        let weight = package_weight(package);
        if !current.is_empty() && current_weight.saturating_add(weight) > MEMBER_BATCH_WEIGHT_LIMIT
        {
            batches.push(std::mem::take(&mut current));
            current_weight = 0;
        }

        current.push(*package);
        current_weight = current_weight.saturating_add(weight);
    }

    if !current.is_empty() {
        batches.push(current);
    }

    batches
}

fn package_weight(package: &Package) -> usize {
    package
        .targets
        .iter()
        .map(|target| target.src_path.as_str().len() + 1)
        .sum::<usize>()
        + package.name.as_str().len()
        + " -p ".len()
}

fn append_check_argument(command: &mut Command, check: bool) {
    if check {
        command.args(["--", "--check"]);
    }
}

fn run_command(mut command: Command, label: &str) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let arguments = command
        .get_args()
        .map(|argument| argument.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!("running: {program} {arguments}");

    let status = command
        .spawn()
        .with_context(|| format!("failed to spawn cargo fmt for {label}"))?
        .wait()
        .with_context(|| format!("failed to wait for cargo fmt for {label}"))?;

    if !status.success() {
        return Err(fmt_error(label, status, &program, &arguments));
    }

    Ok(())
}

fn fmt_error(label: &str, status: ExitStatus, program: &str, arguments: &str) -> anyhow::Error {
    anyhow::anyhow!("cargo fmt failed for {label}: {status}\n  {program} {arguments}")
}
