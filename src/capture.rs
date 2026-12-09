//! 画面の取得と frame 時間の計測 (`ALICE_BROWSER_CAPTURE=<png の path>` の時だけ動く)
//!
//! 指定した URL・描画 mode・配色・stats の表示で起動し、page の読み込みが終わってから
//! `ALICE_BROWSER_CAPTURE_FRAMES` frame (既定 120) 描いた所で画面を PNG に保存して終了する
//! 計測した frame 時間 (平均 / p95 / p99 / 最大) を `[alice-browser capture]` の行で log に出す
//!
//! | 変数 | 値 |
//! |---|---|
//! | `ALICE_BROWSER_CAPTURE` | 保存する PNG の path (未設定なら何もしない) |
//! | `ALICE_BROWSER_URL` | 開く URL (未設定なら空の画面) |
//! | `ALICE_BROWSER_MODE` | `flat` / `sdf` / `3d` / `oz` (既定 `flat`) |
//! | `ALICE_BROWSER_DARK` | `1` で暗い配色 |
//! | `ALICE_BROWSER_STATS` | `0` で stats の panel を隠す (既定は表示) |
//! | `ALICE_BROWSER_CAPTURE_FRAMES` | 読み込み後に描く frame 数 |
//!
//! 読み込みが 60 秒で終わらない時、または PNG を書けない時は exit 2 で終わる

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use alice_browser::render::RenderMode;
use eframe::egui;

use crate::app::BrowserApp;

const TIMEOUT_SECS: u64 = 60;

pub struct Capture {
    out: PathBuf,
    url: Option<String>,
    mode: RenderMode,
    dark: bool,
    stats: bool,
    settle_frames: u32,
    started: Instant,
    applied: bool,
    settled: u32,
    last: Option<Instant>,
    frame_ms: Vec<f64>,
    requested: bool,
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

impl Capture {
    /// 環境変数から読む `ALICE_BROWSER_CAPTURE` が無ければ `None`
    pub fn from_env() -> Option<Self> {
        let out = PathBuf::from(std::env::var_os("ALICE_BROWSER_CAPTURE")?);
        let mode = match std::env::var("ALICE_BROWSER_MODE").as_deref() {
            Ok("sdf") => RenderMode::Sdf2D,
            Ok("3d") => RenderMode::Spatial3D,
            Ok("oz") => RenderMode::OzMode,
            Ok("flat") | Err(_) => RenderMode::Flat,
            Ok(other) => {
                log::error!("[alice-browser capture] unknown ALICE_BROWSER_MODE {other:?}");
                std::process::exit(2);
            }
        };
        let settle_frames = std::env::var("ALICE_BROWSER_CAPTURE_FRAMES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(120);
        Some(Self {
            out,
            url: std::env::var("ALICE_BROWSER_URL")
                .ok()
                .filter(|u| !u.is_empty()),
            mode,
            dark: std::env::var("ALICE_BROWSER_DARK").as_deref() == Ok("1"),
            stats: std::env::var("ALICE_BROWSER_STATS").as_deref() != Ok("0"),
            settle_frames,
            started: Instant::now(),
            applied: false,
            settled: 0,
            last: None,
            frame_ms: Vec::new(),
            requested: false,
            shot: Arc::new(Mutex::new(None)),
        })
    }

    /// 1 frame の描画の前に呼ぶ (最初の frame で設定を入れ、URL を開く)
    pub fn before_frame(&mut self, app: &mut BrowserApp, ctx: &egui::Context) {
        if self.applied {
            return;
        }
        self.applied = true;
        app.render_mode = self.mode;
        app.dark_mode = self.dark;
        app.show_stats = self.stats;
        if let Some(url) = &self.url {
            app.url_input = url.clone();
            app.navigate(ctx);
        }
    }

    /// 1 frame の描画の後に呼ぶ (frame 時間を数え、揃ったら画面を要求し、届いたら保存して閉じる)
    pub fn after_frame(&mut self, app: &BrowserApp, ctx: &egui::Context) {
        ctx.request_repaint();
        if self.started.elapsed().as_secs() > TIMEOUT_SECS {
            log::error!(
                "[alice-browser capture] timeout after {TIMEOUT_SECS} s (loading={} page={} error={:?})",
                app.loading,
                app.page.is_some(),
                app.error
            );
            std::process::exit(2);
        }
        let ready =
            !app.loading && (self.url.is_none() || app.page.is_some() || app.error.is_some());
        if !ready {
            self.last = None;
            return;
        }
        let now = Instant::now();
        if let Some(prev) = self.last {
            self.frame_ms
                .push(now.duration_since(prev).as_secs_f64() * 1000.0);
        }
        self.last = Some(now);
        self.settled += 1;

        if !self.requested && self.settled >= self.settle_frames {
            self.requested = true;
            let slot = Arc::clone(&self.shot);
            let wake = ctx.clone();
            ctx.request_screenshot(move |image| {
                // the slot holds only the last image, so a poisoned lock (a panic elsewhere while it was held)
                // leaves nothing half-written: take the guard back instead of panicking
                *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(image);
                wake.request_repaint();
            });
        }
        let shot = self
            .shot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(image) = shot {
            self.save(&image, app);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn save(&self, image: &egui::ColorImage, app: &BrowserApp) {
        let [w, h] = image.resolution();
        let rgba: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_array()).collect();
        if let Err(e) = image::save_buffer(
            &self.out,
            &rgba,
            w as u32,
            h as u32,
            image::ColorType::Rgba8,
        ) {
            log::error!(
                "[alice-browser capture] cannot write {}: {e}",
                self.out.display()
            );
            std::process::exit(2);
        }
        let mut ms = self.frame_ms.clone();
        ms.sort_by(f64::total_cmp);
        let pick = |q: f64| {
            ms.get(((ms.len() as f64 - 1.0) * q).round() as usize)
                .copied()
                .unwrap_or(0.0)
        };
        let mean = if ms.is_empty() {
            0.0
        } else {
            ms.iter().sum::<f64>() / ms.len() as f64
        };
        let colours = image
            .pixels()
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len();
        log::info!(
            "[alice-browser capture] saved {} {w}x{h} colours {colours} mode {:?} dark {} stats {} url {:?} error {:?} frames {} mean {mean:.2} ms p95 {:.2} p99 {:.2} max {:.2}",
            self.out.display(),
            self.mode,
            self.dark,
            self.stats,
            self.url,
            app.error,
            ms.len(),
            pick(0.95),
            pick(0.99),
            ms.last().copied().unwrap_or(0.0),
        );
    }
}
