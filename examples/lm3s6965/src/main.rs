//! A deliberately dense RTIC 2.x application.
//!
//! This is not meant to be a sensible program. It is meant to reach every corner
//! of the declarative surface that the app-model emit path claims to capture, so
//! that the emitted model can be checked against something with real variety in
//! it:
//!
//! - `init` with a declared task-local, and `peripherals = true`
//! - `idle` with both shared and local resource access
//! - hardware tasks bound to device interrupts *and* to a Cortex-M exception
//! - async software tasks at two priorities, one `local_task`, one divergent
//! - shared resources that land in every ownership class: `Owned`, `CoOwned`,
//!   `Contended`, plus a `#[lock_free]` one and a `&`-only (`Sync`) one
//! - resources declared but never accessed, which analysis reports as dead

#![no_main]
#![no_std]

use panic_semihosting as _;

#[rtic::app(device = lm3s6965, peripherals = true, dispatchers = [SSI0, QEI0])]
mod app {
    use core::sync::atomic::{AtomicU32, Ordering};
    use cortex_m_semihosting::{debug, hprintln};
    use lm3s6965::Interrupt;

    /// A resource type with a name distinctive enough to spot in the emitted model.
    pub struct Telemetry {
        pub frames: u32,
    }

    #[shared]
    struct Shared {
        /// Touched by `idle` (priority 0) and `sensor` (priority 3).
        /// Different priorities, so: `Contended { ceiling: 3 }`.
        contended: Telemetry,

        /// Touched by `radio` (priority 2) and `encode` (priority 2).
        /// Same priority, so: `CoOwned { priority: 2 }`.
        co_owned: u32,

        /// Touched only by `decode` (priority 1), so: `Owned { priority: 1 }`.
        owned: u64,

        /// `#[lock_free]`, and consistently accessed at priority 2 only.
        /// Analysis still classifies it as `CoOwned`; the `lock_free` flag itself
        /// lives on the declaration, not on the ownership.
        #[lock_free]
        lock_free_counter: u32,

        /// Only ever `&`-accessed, and from two different priorities, which is
        /// what puts its type into `sync_types`.
        by_ref: AtomicU32,

        /// Declared and initialised, but never named by any task. Analysis leaves
        /// it out of `shared_resources` and out of `ownerships`.
        dead: u16,
    }

    #[local]
    struct Local {
        /// Used by `idle` (priority 0).
        idle_scratch: u32,

        /// Used by `sensor` (priority 3).
        sensor_scratch: u8,

        /// Never used by anyone.
        dead_local: u32,
    }

    #[init(local = [boot_count: u32 = 0])]
    fn init(cx: init::Context) -> (Shared, Local) {
        *cx.local.boot_count += 1;
        hprintln!("init, boot #{}", cx.local.boot_count);

        // `peripherals = true`, so the device peripherals are handed over here.
        let _device: lm3s6965::Peripherals = cx.device;

        decode::spawn().ok();
        encode::spawn(7, true).ok();
        forever::spawn().ok();

        rtic::pend(Interrupt::GPIOA);

        (
            Shared {
                contended: Telemetry { frames: 0 },
                co_owned: 0,
                owned: 0,
                lock_free_counter: 0,
                by_ref: AtomicU32::new(0),
                dead: 0xdead,
            },
            Local {
                idle_scratch: 0,
                sensor_scratch: 0,
                dead_local: 0,
            },
        )
    }

    #[idle(shared = [contended], local = [idle_scratch, idle_ticks: u32 = 0])]
    fn idle(mut cx: idle::Context) -> ! {
        *cx.local.idle_ticks += 1;
        *cx.local.idle_scratch += 1;

        let frames = cx.shared.contended.lock(|t| t.frames);
        hprintln!("idle, frames {}", frames);

        debug::exit(debug::EXIT_SUCCESS);

        loop {
            cortex_m::asm::nop();
        }
    }

    /// Hardware task bound to a device interrupt, at the highest priority of the
    /// three hardware tasks.
    #[task(
        binds = GPIOA,
        priority = 3,
        shared = [contended, &by_ref],
        local = [sensor_scratch, hits: u32 = 0],
    )]
    fn sensor(mut cx: sensor::Context) {
        *cx.local.hits += 1;
        *cx.local.sensor_scratch = cx.local.sensor_scratch.wrapping_add(1);

        cx.shared.contended.lock(|t| t.frames += 1);
        cx.shared.by_ref.fetch_add(1, Ordering::Relaxed);

        rtic::pend(Interrupt::GPIOB);
    }

    #[task(binds = GPIOB, priority = 2, shared = [co_owned, lock_free_counter])]
    fn radio(mut cx: radio::Context) {
        *cx.shared.lock_free_counter += 1;
        cx.shared.co_owned.lock(|v| *v += 1);
        rtic::pend(Interrupt::GPIOC);
    }

    #[task(binds = GPIOC, priority = 2, shared = [lock_free_counter])]
    fn housekeeping(cx: housekeeping::Context) {
        *cx.shared.lock_free_counter += 1;
    }

    /// Hardware task bound to a Cortex-M *exception* rather than a device
    /// interrupt. `binds` does not distinguish the two; the backend does.
    #[task(binds = SVCall, priority = 4)]
    fn fault(_: fault::Context) {}

    /// Async software task, priority 1, exclusive on one resource and `&`-only on
    /// another.
    #[task(priority = 1, shared = [owned, &by_ref])]
    async fn decode(mut cx: decode::Context) {
        cx.shared.owned.lock(|v| *v += 1);
        let seen = cx.shared.by_ref.load(Ordering::Relaxed);
        hprintln!("decode, by_ref {}", seen);
    }

    /// Async software task, priority 2, with spawn arguments.
    #[task(priority = 2, shared = [co_owned])]
    async fn encode(mut cx: encode::Context, batch: u32, flush: bool) {
        cx.shared.co_owned.lock(|v| *v += batch);
        if flush {
            // A `local_task` is reachable only through the executor-local
            // spawner, never through `compact::spawn()`.
            cx.local_spawner.compact().ok();
        }
    }

    /// `local_task`: spawnable only from the same executor, so it does not need
    /// its inputs to be `Send`.
    #[task(priority = 2, local_task = true)]
    async fn compact(_: compact::Context) {}

    /// A task that never returns `Poll::Ready`, which the parser records as
    /// `is_bottom`.
    #[task(priority = 1)]
    async fn forever(_: forever::Context) -> ! {
        loop {
            core::future::pending::<()>().await;
        }
    }
}
