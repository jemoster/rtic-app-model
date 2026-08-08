# Fork provenance

This directory is a fork of `rtic-macros` from the RTIC repository.

| | |
|---|---|
| Upstream | <https://github.com/rtic-rs/rtic> |
| Path | `rtic-macros/` |
| Version | `2.3.0` |
| Commit | `79d4a234b502c7c3da06f732ab698ae61cdf4fb2` |
| Commit date | 2026-08-07 |

The initial commit that introduced this directory is a **verbatim** copy of the
upstream subtree at that commit. Every subsequent commit touching this directory
is the fork delta, so `git log` on this path is the complete list of local
changes.

## The fork delta

The fork is intended to stay trivially rebasable. It is strictly additive:

1. **`src/app_model.rs`** — new module, the entire emit path. Nothing else
   depends on it.
2. **`src/lib.rs`** — two `#[cfg(feature = "app-model")]` items: a `mod`
   declaration and a single call at the hook point.
3. **`Cargo.toml`** — the `app-model` feature and its dependencies.
4. **`build.rs`** — one added `.filter()`. Upstream's `build.rs` treats every
   non-`default` cargo feature as a backend selection and errors out on more than
   one, so it has to be told that `app-model` is not a backend. This is the only
   edit to existing code, and it is an added line rather than a changed one.

The diff is additions only — no deletions, no modified lines. No existing type,
function, or codegen path is touched, and no derive is added to an existing type
(which is why `app_model.rs` formats `Analysis` by hand instead of relying on
`#[derive(Debug)]`). With the `app-model` feature off, the fork is behaviourally
identical to upstream.

### Why the hook point is where it is

`lib.rs::app()` runs the pipeline as:

```text
syntax::parse   -> (App, syntax::analyze::Analysis)
preprocess::app -> mutates App  (backend-specific; e.g. riscv-slic synthesises dispatchers)
check::app
analyze::app    -> Analysis  (wraps syntax Analysis, adds dispatcher assignment)
codegen::app    -> TokenStream
```

The emit call sits between `analyze::app` and `codegen::app`. That is the only
point where:

- `App` is final (`preprocess` has already applied backend mutations and the
  binding is rebound immutably),
- the outer `Analysis` exists (dispatcher assignment is only computed there), and
- codegen has not yet run.

Emitting here means the serialized model is a function of exactly the same values
`codegen::app` is about to consume. There is no second parse and no separate
traversal of the source, so the model cannot disagree with the generated binary.

## Rebasing

```sh
git remote add rtic-upstream https://github.com/rtic-rs/rtic.git
git fetch rtic-upstream
# inspect what changed upstream under rtic-macros/, then replay the delta
git log --oneline 79d4a234b502c7c3da06f732ab698ae61cdf4fb2..rtic-upstream/master -- rtic-macros
```

Conflicts are only possible if upstream changes the four lines around the hook
point in `lib.rs`, the feature list in `Cargo.toml`, or the shape of the `App` /
`Analysis` types that `app_model.rs` reads. The last of these is the real
maintenance surface, and it is a compile error rather than a silent
misinterpretation, which is the point.
