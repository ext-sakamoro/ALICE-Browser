# Changelog

All notable changes to ALICE-Browser will be documented in this file.

## [Unreleased]

### Security
- `scripts/lock_audit.py` と試験、`.github/workflows/lock-audit.yml` を追加: 追跡している Cargo.lock を cargo audit で読み、脆弱性と unmaintained / unsound の通知で fail する (main / ci/ の push と週 1 回) 受け入れは `.cargo/audit.toml` に期限と理由を書いた行だけ: paste 1.0.15 (RUSTSEC-2024-0436、wgpu 経由) と zvariant 5.15.1 / zbus_names 4.3.5 / zvariant_derive 5.15.1 (RUSTSEC-2026-0370 / 0371 / 0372、Linux の画面読み上げ対応 accesskit_unix 経由、どれも最新版) を 2027-03-09 まで preflight も作り直す

### Changed
- 依存: alice-text の要求を 4 にし (Cargo.lock は 4.0.0)、`codec` を明示した alice-text 4 は library として global allocator を置かないので、program は `text` が有効にする `mimalloc` feature で自分の allocator を mimalloc にする (これまでと同じ allocator)
- egui / eframe を 0.29 から 0.38 へ、scraper を 0.20 から 0.29 へ、自前の wgpu を 23 から 24 へ (ALICE-SDF と同じ版、eframe 0.38 の描画は wgpu 30 を使う) toolchain の pin は egui 0.38 の rust-version (1.95) と parlance (1.96) に合わせて 1.92.0 から 1.98.1 へ API の追従: `App::update` → `App::ui`、`TopBottomPanel` / `SidePanel` → `Panel`、`Rounding` → `CornerRadius` (角の半径は整数 px に丸まる)、`rect_stroke` / `rect` の stroke は従来と同じ辺の中心 (`StrokeKind::Middle`)、3D の dolly は `raw_scroll_delta` が無くなったので `smooth_scroll_delta` (合計の移動量は同じで、1 回の操作が数 frame に分かれる)
- eframe の既定から `winit/default` を外し、winit を `wayland-csd-adwaita-notitle` で直接指定する Linux の Wayland では窓の飾りは残るが題名の文字が出なくなる その代わり ab_glyph / owned_ttf_parser / ttf-parser (RUSTSEC-2026-0192) と、egui 0.29 が引いていた quick-xml 0.30 / 0.36 などが lock から無くなり、cargo-deny の advisories は 0 件
- 画面の確認: 7 画面 (起動直後 / 2D 明 / 2D 暗 / stats 無し / SDF / 3D / OZ) を更新の前後で同じ page から撮った 文字の行間が egui 0.38 の layout で広がり、日本語と英字の高さが揃った 内容と panel の配置は同じ frame 時間は前後とも vsync (約 80 Hz) に張り付き平均 12.4〜13.2 ms で差は測れない
- clippy 1.98 の指摘 2 件を直す (`collapsible_match`、`drain_collect`)
- Cargo.lock: gpu-allocator 0.28.0 の windows を wgpu-hal 30 と同じ 0.62.2 に揃える (0.58.0 のままでは Windows の dx12 backend が compile できない)

### Added
- 試験: `text_bridge` (feature `text`) に 5 本 (本文だけの抽出、広告・tracker・script を除いた抽出、本文と全文の圧縮の往復、本文の無い page と壊れた入力の拒否) これまでこの module の試験は 0 本だった
- 画面の取得と frame 時間の計測: `ALICE_BROWSER_CAPTURE=<png>` で起動すると、`ALICE_BROWSER_URL` / `ALICE_BROWSER_MODE` (`flat` / `sdf` / `3d` / `oz`) / `ALICE_BROWSER_DARK` / `ALICE_BROWSER_STATS` の画面を読み込み後に描き、PNG に保存して終了する frame 時間の平均 / p95 / p99 / 最大を `[alice-browser capture]` の行で出す (`src/capture.rs`、変数が無ければ何もしない)

### Fixed
- capture: 撮影の画像を受ける lock が poison の時も panic せず値を取り戻す (`.expect` 2 か所を `PoisonError::into_inner` に、slot は最後の画像だけを持つので途中の状態は残らない)
- aarch64 (Apple Silicon 等) で page を開くと `simd::classify::classify_batch` が範囲外の slice で panic していた `SIMD_WIDTH` は NEON で 4 だが、classify は `F32x8` で 8 lane ずつ読むので、batch 数が data の 2 倍になっていた SoA の pad と batch 数を `F32x8` の lane 数 (新しい `simd::LANES` = 8) に揃えた `SIMD_WIDTH` は hardware の register 幅としてそのまま残す 試験 `test_classify_every_node_count_from_dom` は `dom_to_soa` から node 数 1〜40 で全 node の分類と集計を見る (修正前は aarch64 で red)

### Security
- serde / serde_core / serde_derive を 1.0.229 から 1.0.230 へ (1.0.229 が取り下げられた、Cargo.lock、他の依存は動かしていない)
- serde_json を 1.0.154 から 1.0.157 へ (RUSTSEC-2026-0649 / RUSTSEC-2026-0650、Cargo.lock 1 個、他の依存は動かしていない)

- web から取った画像は上限 (1 辺 16384 px、確保 256 MiB) の内でだけ decode する 上限は header の段で拒み、pixel を 1 つも decode しない 256 MiB は decoder の buffer と、変換後の RGBA (1 pixel 4 byte、元の色形式によらない) の両方に掛かる (従来の `image::load_from_memory` は既定の 512 MiB まで確保し、灰色の画像は RGBA への変換で 4 倍に膨らんだ)
- web から取る画像の本文は 64 MiB まで 宣言長がそれを超える応答と、送られてきた本文が超えた応答は decode しない (従来は本文を全部読んでいた)

### Changed
- 依存: alice-text の要求を `"3"` にした (3.0.0、payload は alice-serial の bincode1 で byte は同じ、多言語表の map は順序付き) この crate は 3.0.0 で build と試験が通る (`--all-features`、236 件)
- 依存: alice-text の要求を `">=2.0.0, <4"` に広げる (ALICE-Text 3.0.0 への移行の橋、解決は 2 のまま) Text 3.0.0 は保存する payload を alice-serial の bincode1 で書き (byte は同じ)、多言語表の map を順序付きにする この crate は 3.0.0 で build と試験が通る (`--all-features`、236 件)

- alice-ml / alice-sdf / alice-lol / alice-cache / alice-search / alice-analytics / alice-text / alice-cdn を git の branch main + version で引く CI は隣の checkout と空の stub crate をやめ、全 feature を実物に対して build・clippy・test する (stub のために 3 つの bridge の compile 失敗が見えていなかった)

### Fixed

- `search` feature: ALICE-Search の main に `FmIndex` が無く compile できなかった `AliceIndex` (`build(text, sample_step)` / `locate_all`) に合わせ、位置は昇順で返す
- `cdn` feature: ALICE-CDN の `VivaldiCoord::distance` が無くなっていた 予測 RTT (`predict_rtt`) を使い、試験は高さ 0 の点で RTT が距離 1 と一致するかを見る
- `ml-filter` feature: `SemanticFilter::new` / `BrowserEngine::new` が const fn のまま const でない `MlClassifier::new` を呼んでいた (両方を通常の fn にした)
- `view-sdf` 系: `SdfUiBatch` に `Default` を足した (clippy `new_without_default`)
- `telemetry` feature: ALICE-Analytics の main で compile できなかった (`alice_analytics::prelude` と crate root の `DDSketch` / `HyperLogLog` / `CountMinSketch` が無い) `alice_analytics::sketch` から引くように変更
- `telemetry::BrowserMetrics`: 名前の hash で枠を引く `MetricPipeline<128, 256>` (約 715 KB) をやめ、指標ごとの field (`DDSketch` / `HyperLogLog` / 計数) に変更 構築時に 2 MB の thread stack が溢れていた 枠を減らすと 2 つの指標が同じ枠に入って値が 0 になった (8 枠・32 枠で再現)
- `analytics_bridge::BrowserMetrics`: 現在の sketch の API (`DDSketch::new(alpha)`、`insert_hash`、`cardinality`) に合わせた 試験: 1..=100 ms の中央値 50.5 / P95 95.05 と、異なる 10,000 件の個数を許容誤差の中で比べる
- `simd`: x86_64 の AVX2 経路の `transmute` に型を明示した (Linux の clippy が `missing_transmute_annotations` で失敗していた)
- CI: `telemetry` feature を実物の ALICE-Analytics (main) で clippy と test する step を追加した (これまでは空の代用品で、どの job も build していなかった)

### Changed

- Licence: `MIT OR Apache-2.0` → `LicenseRef-Proprietary`

## [0.2.0] - 2026-02-23

### Added
- `dom` — HTML parsing, DOM tree construction, semantic node classification
- `engine` — Layout engine, content extraction, page scoring
- `net` — HTTP fetching with `reqwest` blocking client
- `render` — 3D rotunda text-particle stream, grabbed-info overlay, egui integration
- `branchless` — `BitMask64`, `ComparisonMask`, blend/select primitives (zero branch)
- `fast_math` — `fast_rcp`, `fast_inv_sqrt`, `fast_sqrt`, FMA, batch operations, division exorcism
- `simd` — SoA node features, SIMD batch classification, aligned vectors
- `mobile` — Touch gesture handling, mobile viewport, swipe navigation
- `search` — (feature `search`) ALICE-Search full-text integration
- `telemetry` — (feature `telemetry`) ALICE-Analytics bridge
- `text_bridge` — (feature `text`) ALICE-Text compression bridge
- `cache_bridge` — (feature `cache`) ALICE-Cache smart caching bridge
- `cdn_bridge` — (feature `cdn`) ALICE-CDN Vivaldi coordinate routing bridge
- `view_bridge` — (feature `view-sdf`) SDF-based resolution-independent UI bridge
- `sdf_bridge` — (feature `sdf-web`) Web SDF scene evaluation bridge
- `voice_bridge` — (feature `voice-web`) Browser voice activity detection bridge
- 134 unit tests
