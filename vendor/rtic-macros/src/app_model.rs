//! TEMPORARY debug dump of `App` and `Analysis` at the hook point.
//!
//! This module exists to answer one question before any schema is designed:
//! what is *actually* available in RTIC's own compile-time representation at
//! the moment codegen is about to consume it?
//!
//! It is deliberately written as a manual, exhaustive walk rather than a
//! `{:#?}`, because:
//!
//! - the outer `crate::analyze::Analysis` and the inner
//!   `crate::syntax::analyze::Analysis` do not derive `Debug`, and adding
//!   derives to them would stop the fork being strictly additive;
//! - walking every field by hand is what forces us to notice the fields we'd
//!   otherwise skim past.
//!
//! A raw `{:#?}` of `App` is also written, to a second file, purely as a
//! cross-check that the manual walk isn't missing anything.

use std::{env, fmt::Write as _, fs, path::PathBuf};

use quote::ToTokens;

use crate::{
    analyze::Analysis,
    syntax::ast::{Access, App, TaskLocal},
};

/// Render a `syn` node back to a single-line string.
fn tokens(node: &impl ToTokens) -> String {
    node.to_token_stream().to_string()
}

fn access(a: &Access) -> &'static str {
    match a {
        Access::Exclusive => "Exclusive `[x]`",
        Access::Shared => "Shared `[&x]`",
    }
}

/// The backend features this proc macro was compiled with.
///
/// Read via `cfg!` at the emit site, so it reports the features of the *actual*
/// `rtic-macros` build that produced the model, not something re-derived later.
fn backend_features() -> Vec<&'static str> {
    let mut v = Vec::new();
    if cfg!(feature = "cortex-m-source-masking") {
        v.push("cortex-m-source-masking");
    }
    if cfg!(feature = "cortex-m-basepri") {
        v.push("cortex-m-basepri");
    }
    if cfg!(feature = "riscv-esp32c3") {
        v.push("riscv-esp32c3");
    }
    if cfg!(feature = "riscv-esp32c6") {
        v.push("riscv-esp32c6");
    }
    if cfg!(feature = "riscv-clint") {
        v.push("riscv-clint");
    }
    if cfg!(feature = "riscv-mecall") {
        v.push("riscv-mecall");
    }
    if cfg!(feature = "test-template") {
        v.push("test-template");
    }
    v
}

pub fn emit(app: &App, analysis: &Analysis) {
    let mut s = String::new();
    let o = &mut s;

    let _ = writeln!(o, "================ APP ================");
    let _ = writeln!(o, "name (module ident) : {}", app.name);
    let _ = writeln!(o, "backend features    : {:?}", backend_features());

    let _ = writeln!(o, "\n-- app.args --");
    let _ = writeln!(o, "device      : {}", tokens(&app.args.device));
    let _ = writeln!(o, "core        : {}", app.args.core);
    let _ = writeln!(o, "peripherals : {}", app.args.peripherals);
    let _ = writeln!(o, "dispatchers : (declaration order)");
    for (name, d) in &app.args.dispatchers {
        let _ = writeln!(
            o,
            "    {name}  attrs={:?}",
            d.attrs.iter().map(tokens).collect::<Vec<_>>()
        );
    }
    let _ = writeln!(o, "backend args: {:?}", app.args.backend.is_some());

    let _ = writeln!(
        o,
        "\napp.attribute_metas : {:?}",
        app.attribute_metas.iter().map(tokens).collect::<Vec<_>>()
    );

    let _ = writeln!(o, "\n-- app.init --");
    let init = &app.init;
    let _ = writeln!(o, "name              : {}", init.name);
    let _ = writeln!(o, "context pat       : {}", tokens(&init.context));
    let _ = writeln!(o, "is_extern         : {}", init.is_extern);
    let _ = writeln!(o, "user_shared_struct: {}", init.user_shared_struct);
    let _ = writeln!(o, "user_local_struct : {}", init.user_local_struct);
    let _ = writeln!(o, "n stmts           : {}", init.stmts.len());
    let _ = writeln!(
        o,
        "attrs             : {:?}",
        init.attrs.iter().map(tokens).collect::<Vec<_>>()
    );
    let _ = writeln!(o, "args.local_resources:");
    for (name, tl) in &init.args.local_resources {
        let _ = writeln!(o, "    {name} = {}", task_local(tl));
    }

    let _ = writeln!(o, "\n-- app.idle --");
    match &app.idle {
        None => {
            let _ = writeln!(o, "(none)");
        }
        Some(idle) => {
            let _ = writeln!(o, "name       : {}", idle.name);
            let _ = writeln!(o, "context pat: {}", tokens(&idle.context));
            let _ = writeln!(o, "is_extern  : {}", idle.is_extern);
            let _ = writeln!(o, "n stmts    : {}", idle.stmts.len());
            let _ = writeln!(
                o,
                "attrs      : {:?}",
                idle.attrs.iter().map(tokens).collect::<Vec<_>>()
            );
            let _ = writeln!(o, "args.shared_resources:");
            for (name, a) in &idle.args.shared_resources {
                let _ = writeln!(o, "    {name} = {}", access(a));
            }
            let _ = writeln!(o, "args.local_resources:");
            for (name, tl) in &idle.args.local_resources {
                let _ = writeln!(o, "    {name} = {}", task_local(tl));
            }
        }
    }

    let _ = writeln!(
        o,
        "\n-- app.shared_resources (vis: `{}`) --",
        tokens(&app.shared_resources_vis)
    );
    for (name, r) in &app.shared_resources {
        let _ = writeln!(o, "  {name}");
        let _ = writeln!(o, "    ty        : {}", tokens(&r.ty));
        let _ = writeln!(o, "    lock_free : {}", r.properties.lock_free);
        let _ = writeln!(o, "    vis       : `{}`", tokens(&r.vis));
        let _ = writeln!(
            o,
            "    cfgs      : {:?}",
            r.cfgs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(
            o,
            "    docs      : {:?}",
            r.docs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(
            o,
            "    attrs     : {:?}",
            r.attrs.iter().map(tokens).collect::<Vec<_>>()
        );
    }

    let _ = writeln!(
        o,
        "\n-- app.local_resources (vis: `{}`) --",
        tokens(&app.local_resources_vis)
    );
    for (name, r) in &app.local_resources {
        let _ = writeln!(o, "  {name}");
        let _ = writeln!(o, "    ty   : {}", tokens(&r.ty));
        let _ = writeln!(o, "    vis  : `{}`", tokens(&r.vis));
        let _ = writeln!(
            o,
            "    cfgs : {:?}",
            r.cfgs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(
            o,
            "    attrs: {:?}",
            r.attrs.iter().map(tokens).collect::<Vec<_>>()
        );
    }

    let _ = writeln!(o, "\n-- app.hardware_tasks --");
    for (name, t) in &app.hardware_tasks {
        let _ = writeln!(o, "  {name}");
        let _ = writeln!(o, "    binds      : {}", t.args.binds);
        let _ = writeln!(o, "    priority   : {}", t.args.priority);
        let _ = writeln!(o, "    is_extern  : {}", t.is_extern);
        let _ = writeln!(o, "    context pat: {}", tokens(&t.context));
        let _ = writeln!(o, "    n stmts    : {}", t.stmts.len());
        let _ = writeln!(
            o,
            "    cfgs       : {:?}",
            t.cfgs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(
            o,
            "    attrs      : {:?}",
            t.attrs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(o, "    shared_resources:");
        for (r, a) in &t.args.shared_resources {
            let _ = writeln!(o, "        {r} = {}", access(a));
        }
        let _ = writeln!(o, "    local_resources:");
        for (r, tl) in &t.args.local_resources {
            let _ = writeln!(o, "        {r} = {}", task_local(tl));
        }
    }

    let _ = writeln!(o, "\n-- app.software_tasks --");
    for (name, t) in &app.software_tasks {
        let _ = writeln!(o, "  {name}");
        let _ = writeln!(o, "    priority   : {}", t.args.priority);
        let _ = writeln!(o, "    local_task : {}", t.args.local_task);
        let _ = writeln!(o, "    is_extern  : {}", t.is_extern);
        let _ = writeln!(o, "    is_bottom  : {}", t.is_bottom);
        let _ = writeln!(o, "    context pat: {}", tokens(&t.context));
        let _ = writeln!(
            o,
            "    inputs     : {:?}",
            t.inputs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(o, "    n stmts    : {}", t.stmts.len());
        let _ = writeln!(
            o,
            "    cfgs       : {:?}",
            t.cfgs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(
            o,
            "    attrs      : {:?}",
            t.attrs.iter().map(tokens).collect::<Vec<_>>()
        );
        let _ = writeln!(o, "    shared_resources:");
        for (r, a) in &t.args.shared_resources {
            let _ = writeln!(o, "        {r} = {}", access(a));
        }
        let _ = writeln!(o, "    local_resources:");
        for (r, tl) in &t.args.local_resources {
            let _ = writeln!(o, "        {r} = {}", task_local(tl));
        }
    }

    let _ = writeln!(o, "\n-- app.declared_local_resources() --");
    for (task, name, local) in app.declared_local_resources() {
        let _ = writeln!(
            o,
            "  task={task} name={name} ty={} expr={} cfgs={:?} attrs={:?}",
            tokens(&local.ty),
            tokens(&local.expr),
            local.cfgs.iter().map(tokens).collect::<Vec<_>>(),
            local.attrs.iter().map(tokens).collect::<Vec<_>>()
        );
    }

    let _ = writeln!(o, "\n-- app.shared_resource_accesses() --");
    for (prio, name, a) in app.shared_resource_accesses() {
        let _ = writeln!(o, "  prio={prio:?} name={name} access={}", access(&a));
    }

    let _ = writeln!(o, "\n-- app.user_imports / user_code --");
    let _ = writeln!(
        o,
        "user_imports: {:?}",
        app.user_imports.iter().map(tokens).collect::<Vec<_>>()
    );
    let _ = writeln!(o, "user_code   : {} items", app.user_code.len());

    let _ = writeln!(o, "\n============== ANALYSIS ==============");
    let _ = writeln!(o, "-- outer (crate::analyze::Analysis) --");
    let _ = writeln!(o, "interrupts (dispatcher assignment, priority -> interrupt):");
    for (prio, (ident, dispatcher)) in &analysis.interrupts {
        let _ = writeln!(
            o,
            "  prio {prio} -> {ident}  attrs={:?}",
            dispatcher.attrs.iter().map(tokens).collect::<Vec<_>>()
        );
    }
    let _ = writeln!(o, "max_async_prio: {:?}", analysis.max_async_prio);

    let _ = writeln!(o, "\n-- inner (crate::syntax::analyze::Analysis) --");
    let _ = writeln!(o, "channels (dispatch priority -> spawnable tasks):");
    for (prio, channel) in &analysis.channels {
        let _ = writeln!(
            o,
            "  prio {prio} -> {:?}",
            channel.tasks.iter().map(|t| t.to_string()).collect::<Vec<_>>()
        );
    }
    let _ = writeln!(
        o,
        "used shared_resources: {:?}",
        analysis
            .shared_resources
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
    );
    let _ = writeln!(
        o,
        "used local_resources : {:?}",
        analysis
            .local_resources
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
    );
    let _ = writeln!(o, "ownerships:");
    for (name, ownership) in &analysis.ownerships {
        let _ = writeln!(o, "  {name} = {ownership:?}");
    }
    let _ = writeln!(
        o,
        "send_types: {:?}",
        analysis.send_types.iter().map(tokens).collect::<Vec<_>>()
    );
    let _ = writeln!(
        o,
        "sync_types: {:?}",
        analysis.sync_types.iter().map(tokens).collect::<Vec<_>>()
    );

    let dir = out_dir().join("rtic-app-model-debug");
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join(format!("{}.dump.txt", app.name)), s);
    let _ = fs::write(
        dir.join(format!("{}.app.debug.txt", app.name)),
        format!("{app:#?}\n"),
    );
}

fn task_local(tl: &TaskLocal) -> String {
    match tl {
        TaskLocal::External => "External (from `#[local]` struct)".to_string(),
        TaskLocal::Declared(l) => format!(
            "Declared(ty={}, expr={}, cfgs={:?}, attrs={:?})",
            tokens(&l.ty),
            tokens(&l.expr),
            l.cfgs.iter().map(tokens).collect::<Vec<_>>(),
            l.attrs.iter().map(tokens).collect::<Vec<_>>()
        ),
    }
}

/// Resolve the directory to write into, mirroring the `rtic-expansion.rs`
/// placement logic already in `lib.rs`.
///
/// Duplicated rather than factored out of `lib.rs` on purpose: the fork stays
/// strictly additive, and a few lines of duplication is cheaper to rebase than
/// a refactor of an existing function.
fn out_dir() -> PathBuf {
    let target = PathBuf::from("target");
    if target.exists() {
        return target;
    }

    let out_str = env::var("OUT_DIR").unwrap_or_default();
    let out_dir = PathBuf::from(&out_str);
    for path in out_dir.ancestors() {
        if let Some(dir) = path.components().next_back() {
            let dir = dir.as_os_str().to_string_lossy();
            if dir.starts_with("thumbv") || dir.starts_with("riscv") {
                return path.parent().unwrap_or(path).to_path_buf();
            }
        }
    }
    out_dir
}
