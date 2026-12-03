//! Deferred startup logging and a one-shot DLL cache sweep.
use crate::{
    config,
    main_reached::Report,
    native_library::{self, background_priority, wait_for_idle, IDLE_DELAY},
    plugin_scan, App,
};
use eframe::egui;
use std::{
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
    time::Instant,
};

#[derive(Default)]
pub(crate) struct Maintenance {
    log: Option<Report>,
    clean_cache: bool,
    attempted: bool,
    idle_since: Option<Instant>,
    activity: Option<Sender<bool>>,
    worker_idle: bool,
    worker: Option<JoinHandle<()>>,
}

impl Maintenance {
    pub(crate) fn new(log: Option<Report>, clean_cache: bool) -> Self {
        Self {
            log,
            clean_cache,
            attempted: false,
            idle_since: None,
            activity: None,
            worker_idle: false,
            worker: None,
        }
    }

    pub(crate) fn pause(&mut self) {
        if self.idle_since.take().is_some() {
            self.send_idle(false);
        }
    }

    pub(crate) fn stop(&mut self) {
        self.activity = None;
        self.attempted = true;
    }

    pub(crate) fn is_running(&self) -> bool {
        self.activity.is_some()
            && self
                .worker
                .as_ref()
                .is_some_and(|worker| !worker.is_finished())
    }

    fn pending(&self) -> bool {
        self.is_running() || (!self.attempted && (self.log.is_some() || self.clean_cache))
    }

    fn poll(&mut self, ctx: &egui::Context, busy: bool) {
        if busy {
            self.pause();
            return;
        }
        let since = self.idle_since.get_or_insert_with(Instant::now);
        if let Some(wait) = IDLE_DELAY.checked_sub(since.elapsed()) {
            ctx.request_repaint_after(wait);
            return;
        }
        if self.worker.is_some() {
            self.send_idle(true);
        } else {
            self.start();
        }
    }

    fn send_idle(&mut self, idle: bool) {
        if self.worker_idle == idle {
            return;
        }
        self.worker_idle = idle;
        if let Some(sender) = self.activity.as_ref() {
            if sender.send(idle).is_err() {
                self.activity = None;
            }
        }
    }

    fn start(&mut self) {
        self.attempted = true;
        let (activity, receiver) = mpsc::channel();
        let (send_report, report) = mpsc::channel();
        let clean_cache = std::mem::take(&mut self.clean_cache);
        let worker = thread::Builder::new()
            .name("idle-maintenance".into())
            .spawn(move || {
                let background = background_priority();
                if let Ok(Some(report)) = report.recv() {
                    write_log(report);
                }
                if !clean_cache {
                    return;
                }
                if let Err(error) = background {
                    eprintln!("Could not set native cache cleanup priority: {error}");
                    return;
                }
                let mut idle = true;
                if let Err(error) =
                    native_library::cleanup::run(|| wait_for_idle(&receiver, &mut idle))
                {
                    eprintln!("Could not scan native cache: {error}");
                }
            });
        match worker {
            Ok(worker) => {
                self.log = send_report
                    .send(self.log.take())
                    .err()
                    .and_then(|error| error.0);
                self.activity = Some(activity);
                self.worker_idle = true;
                self.worker = Some(worker);
            }
            Err(error) => eprintln!("Could not start idle maintenance: {error}"),
        }
    }
}

impl Drop for Maintenance {
    fn drop(&mut self) {
        self.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if let Some(report) = self.log.take() {
            write_log(report);
        }
    }
}

fn write_log(report: Report) {
    report.write(config::path().map(|path| path.with_file_name("startup.log")));
}

impl App {
    pub(crate) fn poll_idle_maintenance(&mut self, ctx: &egui::Context) {
        if !self.maintenance.pending() {
            return;
        }
        let busy = plugin_scan::has_input(ctx)
            || self.deferred_scan
            || self.catalog_startup.busy()
            || self.catalog_work_busy()
            || self.patch_catalog.loading()
            || self.effect_catalog.loading()
            || self.patch_catalog_rebuild.busy()
            || self
                .instances
                .iter()
                .filter_map(|instance| instance.voice.as_ref())
                .any(|voice| !voice.has_rendered());
        self.maintenance.poll(ctx, busy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn idle_worker_writes_the_original_measurement_and_cleans_the_cache() {
        if native_library::process::isolated() {
            return;
        }
        let root = native_library::cache_root().unwrap();
        let path = root.join("startup.log");
        let old = root.join("native/0000000000000000");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("uapmd_shim.dll"), b"old shim").unwrap();

        let reached_at = UNIX_EPOCH + Duration::from_millis(1_234);
        let report = Report::capture(Some(12.3), reached_at);
        let mut maintenance = Maintenance::new(Some(report), true);
        let ctx = egui::Context::default();
        maintenance.poll(&ctx, false);
        maintenance.poll(&ctx, true);
        assert!(maintenance.idle_since.is_none());
        assert!(maintenance.worker.is_none());
        assert!(!path.exists());
        assert!(old.exists());

        maintenance.idle_since = Some(Instant::now() - IDLE_DELAY);
        maintenance.poll(&ctx, false);
        maintenance.worker.take().unwrap().join().unwrap();
        assert!(!old.exists());
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            "[1.234 UTC unix] main到達: process作成から 12.3 ms\n"
        );
    }

    #[test]
    fn shutdown_cancels_sweep_even_with_an_idle_notification_queued() {
        let (activity, receiver) = mpsc::channel();
        let mut idle = false;
        activity.send(true).unwrap();
        drop(activity);
        assert!(!wait_for_idle(&receiver, &mut idle));
    }
}
