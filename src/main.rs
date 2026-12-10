//! BCF — BIOS Creator and Fixer.
//! An open-source, free firmware toolkit: open an image, understand it, extract
//! regions, compare, repair (ME cleanup and password clearing) and learn.
//! Cross-platform (Windows, macOS, Linux) via eframe/egui.
//!
//! Everything is read-only toward hardware. The app reads files you choose and
//! writes new files you name; it never talks to a chip or a running machine.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// All parsers and pure helpers live in the `bcf` library crate
// (src/lib.rs); this binary is the GUI/CLI shell on top of it. The
// `use` aliases below keep the historical `crate::<module>::` paths
// working unchanged in this file.
use bcf::{
    chips, cse, devices, edit, firmware, i18n, knowledge, online, orom, pfat, protect, repair,
    report, session, smbios, toolkit, ui_kit, updater, vss,
};

type Lang = i18n::Language;

use std::path::{Path, PathBuf};

use eframe::egui;
use firmware::FirmwareImage;
use ui_kit::{Appearance, Icon, Toast, ToastKind, BAD, GOOD, MUTED, WARN};

fn main() -> eframe::Result<()> {
    // CLI mode (Sprint N1): any argument switches to the command line,
    // parsed and executed before any GUI initialisation. No arguments
    // opens the GUI exactly as before.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        std::process::exit(bcf::cli::main_from_args(&args));
    }
    // Restore the window size saved last run (Sprint O5), if sane.
    let saved_workspace = ui_kit::load_workspace();
    let (win_w, win_h) = if saved_workspace.window_w >= 860.0 && saved_workspace.window_h >= 580.0 {
        (saved_workspace.window_w, saved_workspace.window_h)
    } else {
        (1180.0, 780.0)
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([win_w, win_h])
            .with_min_inner_size([860.0, 580.0])
            .with_title("BCF — BIOS Creator and Fixer"),
        ..Default::default()
    };
    eframe::run_native(
        "BCF — BIOS Creator and Fixer",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

fn install_theme(ctx: &egui::Context, a: Appearance) {
    // Register the vendored Arabic-capable font (OFL, assets/fonts/) as a
    // fallback face so Arabic UI text renders shaped, never as tofu boxes.
    {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "noto_naskh".to_string(),
            std::sync::Arc::new(egui::FontData::from_owned(
                include_bytes!("../assets/fonts/NotoNaskhArabic-Regular.ttf").to_vec(),
            )),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("noto_naskh".to_string());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("noto_naskh".to_string());
        ctx.set_fonts(fonts);
    }
    // Custom accent (Appearance.accent_rgb) applies app-wide via ui_kit.
    ui_kit::set_accent_override(a.accent_color());
    let mut style = (*ctx.style()).clone();
    let mut v = if a.effective_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    if a.effective_dark() {
        v.panel_fill = egui::Color32::from_rgb(0x12, 0x15, 0x1B);
        v.window_fill = egui::Color32::from_rgb(0x1A, 0x1E, 0x26);
        v.extreme_bg_color = egui::Color32::from_rgb(0x0D, 0x10, 0x15);
        v.faint_bg_color = egui::Color32::from_rgb(0x19, 0x1D, 0x24);
        v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(0x1A, 0x1E, 0x26);
        v.widgets.inactive.bg_fill = egui::Color32::from_rgb(0x24, 0x2A, 0x35);
        v.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(0x20, 0x25, 0x2E);
        v.widgets.hovered.bg_fill = ui_kit::accent_dim();
        v.widgets.active.bg_fill = ui_kit::accent();
        v.code_bg_color = egui::Color32::from_rgb(0x0F, 0x12, 0x17);
    } else {
        v.panel_fill = egui::Color32::from_rgb(0xF1, 0xF4, 0xF9);
        v.window_fill = egui::Color32::from_rgb(0xFF, 0xFF, 0xFF);
        v.extreme_bg_color = egui::Color32::from_rgb(0xE6, 0xEB, 0xF3);
        v.faint_bg_color = egui::Color32::from_rgb(0xE9, 0xEE, 0xF6);
        v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(0xFF, 0xFF, 0xFF);
        v.widgets.inactive.bg_fill = egui::Color32::from_rgb(0xE3, 0xE9, 0xF2);
        v.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(0xEC, 0xF0, 0xF6);
        v.widgets.hovered.bg_fill = egui::Color32::from_rgb(0xD4, 0xE5, 0xFA);
        v.widgets.active.bg_fill = ui_kit::accent();
        v.code_bg_color = egui::Color32::from_rgb(0xE9, 0xEE, 0xF6);
        v.selection.bg_fill = egui::Color32::from_rgb(0xC9, 0xDF, 0xFB);
    }
    v.selection.bg_fill = ui_kit::accent_dim();
    v.hyperlink_color = ui_kit::accent();
    v.widgets.noninteractive.corner_radius = 8.into();
    v.widgets.inactive.corner_radius = 8.into();
    v.widgets.hovered.corner_radius = 8.into();
    v.widgets.active.corner_radius = 8.into();
    v.widgets.open.corner_radius = 8.into();
    v.window_corner_radius = 12.into();
    style.visuals = v;
    if a.density == ui_kit::DENSITY_COMPACT {
        style.spacing.item_spacing = egui::vec2(6.0, 5.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
        style.spacing.interact_size.y = 22.0;
    } else {
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(11.0, 6.0);
        style.spacing.interact_size.y = 26.0;
    }
    style.animation_time = if a.motion { 0.18 } else { 0.0 };
    ctx.set_style(style);
    ctx.set_zoom_factor(a.scale);
}

// ---------------------------------------------------------------------------
// App state
// ---------------------------------------------------------------------------

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Home,
    Open,
    Overview,
    Regions,
    Volumes,
    Strings,
    Hex,
    Compare,
    Fix,
    Create,
    Stock,
    Downloads,
    Tools,
    Devices,
    Learn,
    About,
}

impl Tab {
    const ALL: [Tab; 16] = [
        Tab::Home,
        Tab::Open,
        Tab::Overview,
        Tab::Regions,
        Tab::Volumes,
        Tab::Strings,
        Tab::Hex,
        Tab::Compare,
        Tab::Fix,
        Tab::Create,
        Tab::Stock,
        Tab::Downloads,
        Tab::Tools,
        Tab::Devices,
        Tab::Learn,
        Tab::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Home => "Home",
            Tab::Open => "Open",
            Tab::Overview => "Overview",
            Tab::Regions => "Regions",
            Tab::Volumes => "Volumes",
            Tab::Strings => "Strings",
            Tab::Hex => "Hex view",
            Tab::Compare => "Compare",
            Tab::Fix => "Fix",
            Tab::Create => "Create",
            Tab::Stock => "Stock builder",
            Tab::Downloads => "Downloads",
            Tab::Tools => "Tools",
            Tab::Devices => "Devices",
            Tab::Learn => "Learn",
            Tab::About => "About",
        }
    }

    fn from_label(label: &str) -> Option<Tab> {
        Tab::ALL.iter().copied().find(|t| t.label() == label)
    }

    fn icon(self) -> Icon {
        match self {
            Tab::Home => Icon::Home,
            Tab::Open => Icon::Open,
            Tab::Overview => Icon::Eye,
            Tab::Regions => Icon::Grid,
            Tab::Volumes => Icon::Bars,
            Tab::Strings => Icon::Text,
            Tab::Hex => Icon::Hex,
            Tab::Compare => Icon::Compare,
            Tab::Fix => Icon::Shield,
            Tab::Create => Icon::Plus,
            Tab::Stock => Icon::Box,
            Tab::Downloads => Icon::Download,
            Tab::Tools => Icon::Gear,
            Tab::Devices => Icon::Chip,
            Tab::Learn => Icon::Book,
            Tab::About => Icon::Info,
        }
    }

    fn needs_image(self) -> bool {
        matches!(
            self,
            Tab::Overview
                | Tab::Regions
                | Tab::Volumes
                | Tab::Strings
                | Tab::Hex
                | Tab::Compare
                | Tab::Fix
                | Tab::Create
                | Tab::Tools
        )
    }

    fn keywords(self) -> &'static str {
        match self {
            Tab::Home => "start welcome",
            Tab::Open => "file image dump bin rom fd cap browse",
            Tab::Overview => "summary report checksum hash identity",
            Tab::Regions => "descriptor map extract region",
            Tab::Volumes => "uefi firmware volume files guid",
            Tab::Strings => "text serial version vendor search",
            Tab::Hex => "hex bytes view offset dump overlay edit byte",
            Tab::Compare => "diff backup second file check",
            Tab::Fix => "repair me engine password nvram clear",
            Tab::Create => "edit mac replace pad resize blank split checksum capsule",
            Tab::Stock => "vendor update exe cab cap zip extract",
            Tab::Downloads => {
                "download vendor page hp dell lenovo samsung apple catalog microsoft online"
            }
            Tab::Tools => "ec msdm key identity nvram me txr donor orom option rom companion",
            Tab::Devices => "machine family chip flash jedec voltage bios maker",
            Tab::Learn => "guide article glossary help",
            Tab::About => "licence version settings shortcuts updates upgrade",
        }
    }
}

/// What a file-picker choice is for.
#[derive(PartialEq, Eq, Clone, Copy)]
enum PickFor {
    Image,
    Compare,
    Stock,
    Donor,
    ImportRegion,
    SaveOutput,
    TransplantSource,
    VssImport,
    VssSidecar,
    DownloadDest,
    SessionSave,
    SessionLoad,
    BatchDir,
    BatchCsvSave,
    DiagnosticsSave,
    CompareThird,
}

impl PickFor {
    /// Save-style picks type a file name; open-style picks return on click.
    fn is_save(self) -> bool {
        matches!(
            self,
            PickFor::SaveOutput
                | PickFor::DownloadDest
                | PickFor::SessionSave
                | PickFor::BatchCsvSave
                | PickFor::DiagnosticsSave
        )
    }
}

/// A command that can be run from the quick-jump palette.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cmd {
    Go(Tab),
    OpenImage,
    OpenStock,
    Settings,
    CheckUpdates,
    ToggleTheme,
    ToggleMotion,
    SaveReport,
    CompareFile,
    SaveSession,
    LoadSession,
    Undo,
    Redo,
}

#[derive(Default)]
struct Palette {
    open: bool,
    query: String,
    selected: usize,
    focus_pending: bool,
}

/// A small built-in file browser, so the app is usable without typing paths.
struct Picker {
    open: bool,
    dir: PathBuf,
    for_: PickFor,
    name: String,
    filter: String,
}

impl Default for Picker {
    fn default() -> Self {
        Self {
            open: false,
            dir: std::env::current_dir().unwrap_or_default(),
            for_: PickFor::Image,
            name: String::new(),
            filter: String::new(),
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum DeviceView {
    Machines,
    Chips,
    Layouts,
    BiosMakers,
}

struct App {
    tab: Tab,
    image: Option<FirmwareImage>,
    compare_image: Option<FirmwareImage>,
    diff: Option<firmware::DiffResult>,
    path_input: String,
    compare_input: String,
    save_input: String,
    string_filter: String,
    device_query: String,
    device_vendor: String,
    learn_query: String,
    learn_category: String,
    me_mode: repair::MeMode,
    mac_input: String,
    find_input: String,
    replace_input: String,
    pad_input: String,
    import_index: u8,
    import_input: String,
    blank_input: String,
    last_repair: Option<repair::Outcome>,
    password_hits: Vec<repair::PasswordHit>,

    // File picker.
    picker: Picker,

    // Device and chip reference.
    device_view: DeviceView,
    chip_query: String,
    chip_vendor: String,

    // Stock builder.
    stock_input: String,
    stock_source: Option<(String, Vec<u8>)>,
    stock_blobs: Vec<toolkit::Blob>,
    stock_selected: usize,
    stock_save: String,
    cab_files: Vec<(String, Vec<u8>)>,

    // Tools.
    donor_input: String,
    donor_region: u8,
    me_info: Option<toolkit::MeInfo>,
    ec_splits: Vec<toolkit::EcSplit>,
    ec_hints: Vec<(usize, String)>,
    ec_v2: Vec<toolkit::EcCandidate>,
    nvram: Vec<toolkit::NvarEntry>,
    nvram_wipe: bool,
    msdm: Option<toolkit::Msdm>,
    identity: Vec<toolkit::Identity>,
    vss_name_input: String,
    vss_entries: Vec<vss::VssEntry>,
    smbios_info: Option<smbios::SmbiosInfo>,
    ack_protected: bool,
    hex_offset_input: String,
    hex_selected: Option<usize>,
    hex_edit_offset_input: String,
    hex_value_input: String,
    hex_staged: Vec<edit::ByteEdit>,
    hex_applied: Vec<edit::ByteEdit>,
    hex_confirm_open: bool,
    hex_confirm_ack: bool,
    transplant_input: String,
    transplant_source_data: Vec<u8>,
    transplant_source_fields: Vec<smbios::IdentityField>,
    transplant_target_fields: Vec<smbios::IdentityField>,
    transplant_selected: Vec<String>,
    transplant_ec_selected: Vec<String>,
    transplant_ec_hits: Vec<(String, Vec<usize>)>,
    transplant_ack: bool,
    transplant_rows: Vec<toolkit::TransplantRow>,
    vss_stores: Vec<vss::VssStore>,
    vss_import_input: String,
    vss_sidecar_input: String,
    stock_guard_scripts: Vec<pfat::GuardScript>,
    combine_a_input: String,
    combine_b_input: String,

    status: Vec<String>,

    // Interactive experience.
    appearance: Appearance,
    applied_appearance: Option<Appearance>,
    accent_hex_input: String,
    accent_hex_error: bool,
    // Built-in reference data merged with the person's own optional files
    // (devices.json / chips.json / knowledge/*.md in the config folder).
    all_devices: Vec<devices::Device>,
    all_chips: Vec<chips::Chip>,
    user_articles: Vec<knowledge::Article>,
    user_data_errors: Vec<String>,
    user_device_count: usize,
    user_chip_count: usize,
    user_article_count: usize,

    // Update manager (see updater.rs). All network/disk work runs on a
    // background thread; results arrive here through the channel and are
    // applied in update() via toasts, the banner and the activity log.
    update_settings: updater::UpdateSettings,
    update_tx: Option<std::sync::mpsc::Sender<updater::UpdateEvent>>,
    update_rx: Option<std::sync::mpsc::Receiver<updater::UpdateEvent>>,
    update_checking: bool,
    update_installing: bool,
    available_update: Option<updater::ReleaseInfo>,
    pending_restart_path: Option<PathBuf>,
    pending_restart_at: f64,

    // Online features (see online.rs). Master toggle defaults OFF: while
    // off, no sockets, no watcher thread activity, and the update check
    // above is gated off as well.
    online_settings: online::OnlineSettings,
    online_tx: Option<std::sync::mpsc::Sender<online::DownloadEvent>>,
    online_rx: Option<std::sync::mpsc::Receiver<online::DownloadEvent>>,
    online_downloading: bool,
    online_progress: u64,
    download_url_input: String,
    download_dest_input: String,
    download_result: Option<(PathBuf, String)>,
    hp_input: String,
    dell_input: String,
    catalog_input: String,
    watch_known: Vec<PathBuf>,
    watch_last_check: f64,
    watch_pending: Option<PathBuf>,

    // Derived from the open image / config (rebuilt on open and on edit).
    cse_db: Vec<cse::CseDbEntry>,
    cse_db_path: Option<PathBuf>,
    cse_manifest_full: Option<cse::CseManifest>,
    companions: Vec<toolkit::CompanionComponent>,
    oroms: Vec<orom::OromInfo>,
    protection_findings: Vec<protect::ProtectionFinding>,
    vendor_rows: Vec<(String, String)>,
    msdm_key_input: String,

    settings_open: bool,
    palette: Palette,
    tip_index: usize,
    selected_region: Option<u8>,
    hovered_region: Option<u8>,
    selected_block: Option<usize>,
    hovered_block: Option<usize>,
    jedec_input: String,
    status_open: bool,
    toasts: Vec<Toast>,
    toast_seq: u64,
    now: f64,
    tab_switch_at: f64,
    shown_tab: Option<Tab>,
    recent: Vec<PathBuf>,
    chip_only_match: bool,
    device_only_match: bool,

    // Workspace session, undo stack and batch tools (Sprint N).
    notes: String,
    edit_stack: session::EditStack,
    compare_third_image: Option<FirmwareImage>,
    compare_third_input: String,
    batch_dir_input: String,
    batch_out_input: String,
    batch_kind_input: String,
    batch_rows: Vec<session::BatchRow>,
    batch_summary: String,
    batch_running: bool,
    batch_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    batch_rx: Option<std::sync::mpsc::Receiver<(Vec<session::BatchRow>, String)>>,
    report_kind: ReportKindChoice,
    workspace_state: ui_kit::WorkspaceState,
    workspace_saved: ui_kit::WorkspaceState,
    last_workspace_save: f64,
}

/// Which report flavour the save buttons produce (Sprint O2 picker).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum ReportKindChoice {
    #[default]
    Markdown,
    Html,
}

impl Default for App {
    fn default() -> Self {
        Self {
            tab: Tab::Home,
            image: None,
            compare_image: None,
            diff: None,
            path_input: String::new(),
            compare_input: String::new(),
            save_input: String::new(),
            string_filter: String::new(),
            device_query: String::new(),
            device_vendor: String::new(),
            learn_query: String::new(),
            learn_category: String::new(),
            me_mode: repair::MeMode::Disable,
            mac_input: String::new(),
            find_input: String::new(),
            replace_input: String::new(),
            pad_input: String::new(),
            import_index: 1,
            import_input: String::new(),
            blank_input: String::from("16"),
            last_repair: None,
            password_hits: Vec::new(),
            picker: Picker::default(),
            device_view: DeviceView::Machines,
            chip_query: String::new(),
            chip_vendor: String::new(),
            stock_input: String::new(),
            stock_source: None,
            stock_blobs: Vec::new(),
            stock_selected: 0,
            stock_save: String::new(),
            cab_files: Vec::new(),
            donor_input: String::new(),
            donor_region: 2,
            me_info: None,
            ec_splits: Vec::new(),
            ec_hints: Vec::new(),
            ec_v2: Vec::new(),
            nvram: Vec::new(),
            nvram_wipe: true,
            msdm: None,
            identity: Vec::new(),
            vss_name_input: String::new(),
            vss_entries: Vec::new(),
            smbios_info: None,
            ack_protected: false,
            hex_offset_input: String::from("0"),
            hex_selected: None,
            hex_edit_offset_input: String::from("0"),
            hex_value_input: String::from("FF"),
            hex_staged: Vec::new(),
            hex_applied: Vec::new(),
            hex_confirm_open: false,
            hex_confirm_ack: false,
            transplant_input: String::new(),
            transplant_source_data: Vec::new(),
            transplant_source_fields: Vec::new(),
            transplant_target_fields: Vec::new(),
            transplant_selected: Vec::new(),
            transplant_ec_selected: Vec::new(),
            transplant_ec_hits: Vec::new(),
            transplant_ack: false,
            transplant_rows: Vec::new(),
            vss_stores: Vec::new(),
            vss_import_input: String::new(),
            vss_sidecar_input: String::new(),
            stock_guard_scripts: Vec::new(),
            combine_a_input: String::new(),
            combine_b_input: String::new(),
            status: vec!["Welcome to BCF. Drag a firmware file or a vendor update onto the window, or use Home to pick a job.".to_string()],
            appearance: Appearance::default(),
            applied_appearance: None,
            accent_hex_input: String::new(),
            accent_hex_error: false,
            all_devices: devices::DEVICES.to_vec(),
            all_chips: chips::CHIPS.to_vec(),
            user_articles: Vec::new(),
            user_data_errors: Vec::new(),
            user_device_count: 0,
            user_chip_count: 0,
            user_article_count: 0,
            update_settings: updater::UpdateSettings::default(),
            update_tx: None,
            update_rx: None,
            update_checking: false,
            update_installing: false,
            available_update: None,
            pending_restart_path: None,
            pending_restart_at: 0.0,
            online_settings: online::OnlineSettings::default(),
            online_tx: None,
            online_rx: None,
            online_downloading: false,
            online_progress: 0,
            download_url_input: String::new(),
            download_dest_input: String::new(),
            download_result: None,
            hp_input: String::new(),
            dell_input: String::new(),
            catalog_input: String::new(),
            watch_known: Vec::new(),
            watch_last_check: 0.0,
            watch_pending: None,
            cse_db: Vec::new(),
            cse_db_path: None,
            cse_manifest_full: None,
            companions: Vec::new(),
            oroms: Vec::new(),
            protection_findings: Vec::new(),
            vendor_rows: Vec::new(),
            msdm_key_input: String::new(),
            settings_open: false,
            palette: Palette::default(),
            tip_index: 0,
            selected_region: None,
            hovered_region: None,
            selected_block: None,
            hovered_block: None,
            jedec_input: String::new(),
            status_open: false,
            toasts: Vec::new(),
            toast_seq: 0,
            now: 0.0,
            tab_switch_at: 0.0,
            shown_tab: None,
            recent: Vec::new(),
            chip_only_match: false,
            device_only_match: false,
            notes: String::new(),
            edit_stack: session::EditStack::new(),
            compare_third_image: None,
            compare_third_input: String::new(),
            batch_dir_input: String::new(),
            batch_out_input: String::new(),
            batch_kind_input: "BIOS".to_string(),
            batch_rows: Vec::new(),
            batch_summary: String::new(),
            batch_running: false,
            batch_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            batch_rx: None,
            report_kind: ReportKindChoice::Markdown,
            workspace_state: ui_kit::WorkspaceState::default(),
            workspace_saved: ui_kit::WorkspaceState::default(),
            last_workspace_save: 0.0,
        }
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let appearance = ui_kit::load_appearance();
        install_theme(&cc.egui_ctx, appearance);
        let update_settings = updater::load_update_settings();
        let online_settings = online::load_online_settings();
        let (cse_db, cse_db_path) = cse::load_external_db();
        // Sprint H gate: the update check runs only when BOTH the master
        // Online toggle (default OFF) and the update check's own toggle
        // allow it. With the master toggle off the app makes zero network
        // calls — structurally, not just visually.
        let due = online_settings.enabled()
            && updater::should_auto_check(&update_settings, updater::unix_now());
        let workspace_state = ui_kit::load_workspace();
        let initial_tab = Tab::from_label(&workspace_state.last_tab).unwrap_or(Tab::Home);
        // Your-own reference data (config folder): merged over the built-ins.
        let (user_devices_raw, mut user_data_errors) = devices::load_user_from_config();
        let (user_chips_raw, chip_errors) = chips::load_user_from_config();
        user_data_errors.extend(chip_errors);
        let (user_articles, article_errors) = match ui_kit::config_dir() {
            Some(dir) => knowledge::load_user_articles(&dir.join("knowledge")),
            None => (Vec::new(), Vec::new()),
        };
        user_data_errors.extend(article_errors);
        let user_device_count = user_devices_raw.len();
        let user_chip_count = user_chips_raw.len();
        let user_article_count = user_articles.len();
        let all_devices = devices::merge_user_devices(devices::DEVICES, &user_devices_raw);
        let all_chips = chips::merge_user_chips(chips::CHIPS, &user_chips_raw);
        let mut app = App {
            appearance,
            applied_appearance: Some(appearance),
            update_settings,
            online_settings,
            cse_db,
            cse_db_path,
            all_devices,
            all_chips,
            user_articles,
            user_data_errors,
            user_device_count,
            user_chip_count,
            user_article_count,
            tab: initial_tab,
            recent: workspace_state.recent_files.clone(),
            workspace_saved: workspace_state.clone(),
            workspace_state,
            ..Self::default()
        };
        // Notify-only startup check, at most once per 24h, on a background
        // thread so the window opens instantly even when offline.
        if due {
            app.start_update_check(&cc.egui_ctx, false);
        }
        app
    }

    /// Activity-log entry with no toast popup (automatic check results).
    fn log_only(&mut self, msg: impl Into<String>) {
        self.status.push(msg.into());
        if self.status.len() > 200 {
            self.status.remove(0);
        }
    }

    fn ensure_update_channel(&mut self) {
        if self.update_tx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            self.update_tx = Some(tx);
            self.update_rx = Some(rx);
        }
    }

    /// Start a release check on a background thread. `manual` checks ignore
    /// the 24h throttle; automatic ones are gated by `should_auto_check`
    /// before this is called at startup.
    fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        // Master online gate (Sprint H): with Online features off, no
        // network thread is ever spawned — manual checks say so plainly.
        if !self.online_settings.enabled() {
            if manual {
                self.toast(
                    "Online features are off — enable them in Settings (Ctrl+,) to check for updates.",
                );
            }
            return;
        }
        if self.update_checking {
            if manual {
                self.toast("Already checking for updates…");
            }
            return;
        }
        self.ensure_update_channel();
        let Some(tx) = self.update_tx.clone() else {
            return;
        };
        self.update_checking = true;
        let egui_ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = updater::fetch_latest_release();
            let _ = tx.send(updater::UpdateEvent::CheckComplete { manual, outcome });
            egui_ctx.request_repaint();
        });
    }

    /// With auto-update on, download + verify + swap on a background thread.
    /// Platforms/installs that cannot be replaced safely stay notify-only.
    fn maybe_start_auto_install(&mut self, ctx: &egui::Context, release: &updater::ReleaseInfo) {
        if self.update_installing
            || !self.update_settings.auto_update
            || !self.online_settings.enabled()
        {
            return;
        }
        let decision =
            updater::auto_install_decision(std::env::consts::OS, updater::appimage_present(), true);
        match decision {
            updater::AutoInstallDecision::Start => {
                self.ensure_update_channel();
                let Some(tx) = self.update_tx.clone() else {
                    return;
                };
                self.update_installing = true;
                let tag = release.tag.clone();
                let release = release.clone();
                let egui_ctx = ctx.clone();
                std::thread::spawn(move || {
                    let outcome = updater::download_and_install(&release);
                    let _ = tx.send(updater::UpdateEvent::InstallComplete { tag, outcome });
                    egui_ctx.request_repaint();
                });
            }
            updater::AutoInstallDecision::NotifyOnly => {
                self.log_only(format!(
                    "Update found; automatic install is not available here, so nothing was downloaded. {}",
                    updater::auto_update_platform_note()
                ));
            }
            updater::AutoInstallDecision::Disabled => {}
        }
    }

    /// Apply everything the background threads have reported. Runs every
    /// frame but only touches the channel; the GUI never waits on network
    /// or disk replacement here.
    fn poll_update_events(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(rx) = &self.update_rx {
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            match event {
                updater::UpdateEvent::CheckComplete { manual, outcome } => {
                    self.update_checking = false;
                    match outcome {
                        Ok(release) => {
                            self.update_settings.last_checked = updater::unix_now();
                            updater::save_update_settings(&self.update_settings);
                            let current = env!("CARGO_PKG_VERSION");
                            if updater::is_newer_than(&release.tag, current) {
                                if updater::should_show_banner(
                                    &self.update_settings,
                                    &release,
                                    manual,
                                ) {
                                    self.available_update = Some(release.clone());
                                    self.notify(
                                        ToastKind::Good,
                                        format!(
                                            "BCF {} is available.",
                                            updater::display_version(&release.tag)
                                        ),
                                    );
                                    self.maybe_start_auto_install(ctx, &release);
                                } else {
                                    self.log_only(format!(
                                        "BCF {} is available (you chose Later for this version).",
                                        updater::display_version(&release.tag)
                                    ));
                                }
                            } else {
                                self.available_update = None;
                                if manual {
                                    self.notify(
                                        ToastKind::Good,
                                        format!("BCF is up to date (v{current})."),
                                    );
                                } else {
                                    self.log_only("Update check done: BCF is up to date.");
                                }
                            }
                        }
                        Err(reason) => {
                            if manual {
                                self.notify(
                                    ToastKind::Bad,
                                    format!("Update check failed: {reason}"),
                                );
                            } else {
                                // Automatic checks fail silently into the log.
                                self.log_only(format!("Update check failed: {reason}"));
                            }
                        }
                    }
                }
                updater::UpdateEvent::InstallComplete { tag, outcome } => {
                    self.update_installing = false;
                    match outcome {
                        Ok(path) => {
                            self.notify(
                                ToastKind::Good,
                                format!(
                                    "BCF updated to {} — restarting.",
                                    updater::display_version(&tag)
                                ),
                            );
                            self.pending_restart_path = Some(path);
                            self.pending_restart_at = self.now + 0.9;
                            ctx.request_repaint_after(std::time::Duration::from_millis(950));
                        }
                        Err(reason) => {
                            self.notify(ToastKind::Bad, format!("Update install failed: {reason}"));
                        }
                    }
                }
            }
        }
    }

    /// Recompute detection caches (protection findings, vendor rows) for
    /// the currently open image. Called on open and after an edit replaces
    /// the image bytes.
    fn refresh_derived(&mut self) {
        match &self.image {
            Some(img) => {
                self.protection_findings = protect::detect(img);
                self.vendor_rows = protect::vendor_info_rows(img);
            }
            None => {
                self.protection_findings.clear();
                self.vendor_rows.clear();
            }
        }
    }

    fn ensure_online_channel(&mut self) {
        if self.online_tx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            self.online_tx = Some(tx);
            self.online_rx = Some(rx);
        }
    }

    /// Start a gated download on a background thread. When online features
    /// are off this only explains (and touches nothing).
    fn start_download(&mut self, ctx: &egui::Context) {
        if self.online_downloading {
            self.toast("A download is already running…");
            return;
        }
        if !self.online_settings.can_download() {
            self.toast(
                "Downloads are off — enable Online features in Settings (Ctrl+,) first. No network call was made.",
            );
            return;
        }
        let url = self.download_url_input.trim().to_string();
        let dest = PathBuf::from(self.download_dest_input.trim());
        if url.is_empty() || dest.as_os_str().is_empty() {
            self.toast("Paste a download link and choose where to save it first.");
            return;
        }
        self.ensure_online_channel();
        let Some(tx) = self.online_tx.clone() else {
            return;
        };
        let settings = self.online_settings.clone();
        self.online_downloading = true;
        self.online_progress = 0;
        self.download_result = None;
        let egui_ctx = ctx.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let outcome = online::download_file(&settings, &url, &dest, &move |n| {
                let _ = progress_tx.send(online::DownloadEvent::Progress { read: n });
            });
            let _ = tx.send(online::DownloadEvent::Done {
                dest: dest.clone(),
                outcome,
            });
            egui_ctx.request_repaint();
        });
    }

    fn poll_download_events(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(rx) = &self.online_rx {
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
        }
        if events.is_empty() {
            return;
        }
        for event in events {
            match event {
                online::DownloadEvent::Progress { read } => {
                    self.online_progress = read;
                }
                online::DownloadEvent::Done { dest, outcome } => {
                    self.online_downloading = false;
                    match outcome {
                        Ok(sha) => {
                            self.download_result = Some((dest.clone(), sha.clone()));
                            self.notify(
                                ToastKind::Good,
                                format!("Downloaded {} — SHA-256 {sha}", dest.display()),
                            );
                        }
                        Err(reason) => {
                            self.notify(ToastKind::Bad, format!("Download failed: {reason}"));
                        }
                    }
                }
            }
        }
        ctx.request_repaint();
    }

    /// FileMon-style watcher (opt-in): poll the chosen folder every ~1.5 s
    /// using only `std::fs`. Never executes or auto-imports anything; a new
    /// firmware-like file becomes a toast plus an action card on the
    /// Downloads tab.
    fn poll_watcher(&mut self) {
        if !self.online_settings.can_watch() {
            return;
        }
        if self.now - self.watch_last_check < 1.5 {
            return;
        }
        self.watch_last_check = self.now;
        let dir = self.online_settings.watch_dir();
        let current = online::scan_watch_folder(&dir);
        if self.watch_known.is_empty() {
            // First poll after enabling: baseline only, no toasts for
            // files that were already there.
            self.watch_known = current;
            return;
        }
        let fresh = online::new_watch_files(&self.watch_known, &current);
        self.watch_known = current;
        if let Some(first) = fresh.first() {
            if self.watch_pending.as_ref() != Some(first) {
                self.watch_pending = Some(first.clone());
                self.toast(format!(
                    "New firmware-like file appeared: {} — open it from the Downloads tab.",
                    first
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| first.display().to_string())
                ));
            }
        }
    }

    /// After a successful swap the toast gets a short moment on screen,
    /// then the new build is spawned and this process exits.
    fn check_pending_restart(&mut self) {
        let Some(path) = self.pending_restart_path.clone() else {
            return;
        };
        if self.now < self.pending_restart_at {
            return;
        }
        match std::process::Command::new(&path)
            .args(std::env::args_os().skip(1))
            .spawn()
        {
            Ok(_) => std::process::exit(0),
            Err(e) => {
                self.pending_restart_path = None;
                self.notify(
                    ToastKind::Bad,
                    format!("BCF was updated but could not restart: {e}"),
                );
            }
        }
    }

    fn notify(&mut self, kind: ToastKind, msg: impl Into<String>) {
        let msg = msg.into();
        self.toast_seq += 1;
        self.toasts.push(Toast {
            id: self.toast_seq,
            text: msg.clone(),
            kind,
            at: self.now,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        self.status.push(msg);
        if self.status.len() > 200 {
            self.status.remove(0);
        }
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.notify(ToastKind::Info, msg);
    }

    fn copied(&mut self, what: &str, text: String, ctx: &egui::Context) {
        ctx.copy_text(text);
        self.notify(ToastKind::Good, format!("Copied {what}."));
    }

    fn log(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        let kind = if msg.starts_with("Could not") || msg.contains("cannot be") {
            ToastKind::Bad
        } else if msg.starts_with("That is not")
            || msg.starts_with("Enter a")
            || msg.starts_with("The image has an odd")
        {
            ToastKind::Warn
        } else if msg.starts_with("Opened")
            || msg.starts_with("Saved")
            || msg.starts_with("Scanned")
            || msg.starts_with("Loaded")
        {
            ToastKind::Good
        } else {
            ToastKind::Info
        };
        self.notify(kind, msg);
    }

    fn open_bytes(&mut self, path: &Path, bytes: Vec<u8>) {
        let n = bytes.len();
        let img = firmware::analyze(path, bytes);
        let id = img.identity();
        self.save_input = suggested_output(path, "-edited");
        self.image = Some(img);
        self.last_repair = None;
        self.me_info = None;
        self.cse_manifest_full = None;
        self.companions.clear();
        self.oroms.clear();
        self.ec_splits.clear();
        self.ec_hints.clear();
        self.nvram.clear();
        self.msdm = None;
        self.identity.clear();
        self.ec_v2.clear();
        self.vss_entries.clear();
        self.smbios_info = None;
        self.ack_protected = false;
        self.hex_offset_input = "0".to_string();
        self.hex_selected = None;
        self.hex_edit_offset_input = "0".to_string();
        self.hex_staged.clear();
        self.hex_applied.clear();
        self.hex_confirm_open = false;
        self.hex_confirm_ack = false;
        self.transplant_source_data.clear();
        self.transplant_source_fields.clear();
        self.transplant_target_fields.clear();
        self.transplant_selected.clear();
        self.transplant_ec_selected.clear();
        self.transplant_ec_hits.clear();
        self.transplant_rows.clear();
        self.vss_stores.clear();
        self.password_hits.clear();
        self.selected_region = None;
        self.selected_block = None;
        self.compare_image = None;
        self.compare_third_image = None;
        self.compare_third_input.clear();
        self.edit_stack.clear();
        self.diff = None;
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(6);
        self.refresh_derived();
        self.tab = Tab::Overview;
        self.log(format!(
            "Opened {} ({}, {}).",
            path.display(),
            firmware::format_size(n),
            id
        ));
    }

    fn open_path(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => self.open_bytes(path, bytes),
            Err(e) => self.log(format!("Could not read {}: {e}", path.display())),
        }
    }

    fn looks_like_package(bytes: &[u8]) -> bool {
        bytes.starts_with(b"MZ")
            || bytes.starts_with(b"MSCF")
            || bytes.starts_with(b"PK\x03\x04")
            || bytes.starts_with(b"Rar!")
    }

    fn load_stock(&mut self, path: &Path, bytes: Vec<u8>) {
        let blobs = toolkit::find_blobs(&bytes);
        let first = blobs
            .iter()
            .position(|b| {
                b.kind.contains("descriptor")
                    || b.kind.contains("firmware volume")
                    || b.kind.contains("capsule")
            })
            .unwrap_or(0);
        self.stock_selected = first;
        self.stock_blobs = blobs;
        self.cab_files = toolkit::unpack_cabinet(&bytes)
            .map(|files| files.into_iter().map(|f| (f.name, f.data)).collect())
            .unwrap_or_default();
        self.stock_guard_scripts = pfat::guard_scripts(&bytes, &pfat::parse_all(&bytes, None));
        self.stock_input = path.display().to_string();
        self.stock_save = suggested_output(path, "-stock");
        let described = toolkit::describe_file(path, &bytes);
        self.stock_source = Some((path.display().to_string(), bytes));
        self.tab = Tab::Stock;
        self.log(format!(
            "Scanned {described}. Found {} candidate(s).",
            self.stock_blobs.len()
        ));
    }

    fn open_compare(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => self.open_compare_bytes(path, bytes),
            Err(e) => self.log(format!("Could not read {}: {e}", path.display())),
        }
    }

    fn open_compare_bytes(&mut self, path: &Path, bytes: Vec<u8>) {
        let img = firmware::analyze(path, bytes);
        if let Some(base) = &self.image {
            self.diff = Some(firmware::compare(&base.data, &img.data));
        }
        self.compare_image = Some(img);
        self.selected_block = None;
        self.hovered_block = None;
        self.log(format!("Loaded comparison file {}.", path.display()));
    }

    fn open_compare_third(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => self.open_compare_third_bytes(path, bytes),
            Err(e) => self.log(format!("Could not read {}: {e}", path.display())),
        }
    }

    fn open_compare_third_bytes(&mut self, path: &Path, bytes: Vec<u8>) {
        self.compare_third_image = Some(firmware::analyze(path, bytes));
        self.log(format!("Loaded third comparison file {}.", path.display()));
    }

    /// Load the source dump for a DMI transplant and pair its identity
    /// fields with the open image's. The source file is only read.
    fn load_transplant_source(&mut self, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.log(format!("Could not read {}: {e}", path.display()));
                return;
            }
        };
        let source_fields = smbios::parse(&bytes)
            .map(|info| smbios::identity_fields(&bytes, &info))
            .unwrap_or_default();
        let (target_fields, ec_hits) = match &self.image {
            Some(img) => {
                let fields = smbios::parse(&img.data)
                    .map(|info| smbios::identity_fields(&img.data, &info))
                    .unwrap_or_default();
                let hits = fields
                    .iter()
                    .map(|f| {
                        let end = (f.byte_offset + f.byte_len).min(img.data.len());
                        let raw = if f.byte_offset < end {
                            img.data[f.byte_offset..end].to_vec()
                        } else {
                            Vec::new()
                        };
                        (f.id.clone(), toolkit::ec_identity_hits(img, &raw))
                    })
                    .collect::<Vec<_>>();
                (fields, hits)
            }
            None => (Vec::new(), Vec::new()),
        };
        // Pre-select fields present in both dumps with equal lengths.
        let selected = target_fields
            .iter()
            .filter(|t| {
                source_fields
                    .iter()
                    .any(|s| s.id == t.id && s.byte_len == t.byte_len)
            })
            .map(|t| t.id.clone())
            .collect::<Vec<_>>();
        self.transplant_source_data = bytes;
        self.transplant_source_fields = source_fields;
        self.transplant_target_fields = target_fields;
        self.transplant_ec_hits = ec_hits;
        self.transplant_selected = selected;
        self.transplant_ec_selected.clear();
        self.transplant_rows.clear();
        self.tab = Tab::Tools;
        self.log(format!(
            "Loaded identity source {} ({} field(s); {} match this image at equal length).",
            path.display(),
            self.transplant_source_fields.len(),
            self.transplant_selected.len()
        ));
    }

    /// Apply hex byte edits to the in-memory copy (never the opened
    /// file), re-analyse it, and record the outcome like other edits so
    /// it can be saved as a new file and appears in the activity log.
    fn apply_hex_now(&mut self, edits: Vec<edit::ByteEdit>) {
        self.push_undo("Hex byte edits");
        let out = match &self.image {
            Some(img) => edit::apply_hex_bytes(img, &edits),
            None => return,
        };
        let summary = out.summary.clone();
        if out.changed {
            let path = self
                .image
                .as_ref()
                .map(|i| i.path.clone())
                .unwrap_or_default();
            self.image = Some(firmware::analyze(&path, out.data.clone()));
            // Derived caches describe the old bytes; drop them.
            self.me_info = None;
            self.ec_splits.clear();
            self.ec_hints.clear();
            self.ec_v2.clear();
            self.nvram.clear();
            self.vss_entries.clear();
            self.vss_stores.clear();
            self.smbios_info = None;
            self.identity.clear();
            self.transplant_target_fields.clear();
            self.transplant_rows.clear();
            self.cse_manifest_full = None;
            self.companions.clear();
            self.oroms.clear();
            self.refresh_derived();
        }
        self.last_repair = Some(out);
        self.log(summary);
    }

    fn save_bytes(&mut self, path: &Path, bytes: &[u8], what: &str) {
        match std::fs::write(path, bytes) {
            Ok(()) => self.log(format!(
                "Saved {what} to {} ({}).",
                path.display(),
                firmware::format_size(bytes.len())
            )),
            Err(e) => self.log(format!("Could not write {}: {e}", path.display())),
        }
    }

    /// Start the built-in file browser.
    fn open_picker(&mut self, for_: PickFor) {
        let base = match for_ {
            PickFor::Compare => Path::new(self.compare_input.trim())
                .parent()
                .map(|p| p.to_path_buf()),
            PickFor::Stock => Path::new(self.stock_input.trim())
                .parent()
                .map(|p| p.to_path_buf()),
            PickFor::DownloadDest => Path::new(self.download_dest_input.trim())
                .parent()
                .map(|p| p.to_path_buf()),
            _ => self
                .image
                .as_ref()
                .and_then(|img| img.path.parent().map(|p| p.to_path_buf())),
        }
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

        let name = if for_ == PickFor::SaveOutput {
            Path::new(self.save_input.trim())
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else if for_ == PickFor::DownloadDest {
            Path::new(self.download_dest_input.trim())
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else if for_ == PickFor::SessionSave {
            "bcf-session.json".to_string()
        } else if for_ == PickFor::BatchCsvSave {
            "bcf-batch.csv".to_string()
        } else if for_ == PickFor::DiagnosticsSave {
            "bcf-diagnostics.txt".to_string()
        } else {
            String::new()
        };

        self.picker = Picker {
            open: true,
            dir: base,
            for_,
            name,
            filter: String::new(),
        };
    }

    /// Apply the file chosen in the browser.
    fn apply_pick(&mut self, path: PathBuf) {
        match self.picker.for_ {
            PickFor::Image => self.open_path(&path),
            PickFor::Compare => {
                self.compare_input = path.display().to_string();
                self.open_compare(&path);
            }
            PickFor::Stock => {
                self.stock_input = path.display().to_string();
                match std::fs::read(&path) {
                    Ok(bytes) => self.load_stock(&path, bytes),
                    Err(e) => self.log(format!("Could not read {}: {e}", path.display())),
                }
            }
            PickFor::Donor => {
                self.donor_input = path.display().to_string();
                self.tab = Tab::Tools;
            }
            PickFor::ImportRegion => {
                self.import_input = path.display().to_string();
                self.tab = Tab::Create;
            }
            PickFor::SaveOutput => {
                self.save_input = path.display().to_string();
            }
            PickFor::TransplantSource => {
                self.transplant_input = path.display().to_string();
                self.load_transplant_source(&path);
            }
            PickFor::VssImport => {
                self.vss_import_input = path.display().to_string();
                self.tab = Tab::Tools;
            }
            PickFor::VssSidecar => {
                self.vss_sidecar_input = path.display().to_string();
                self.tab = Tab::Tools;
            }
            PickFor::DownloadDest => {
                self.download_dest_input = path.display().to_string();
                self.tab = Tab::Downloads;
            }
            PickFor::SessionSave => {
                let session = session::Session::capture(
                    self.image.as_ref(),
                    self.compare_image.as_ref(),
                    self.compare_third_image.as_ref(),
                    self.tab.label(),
                    &self.notes.clone(),
                );
                let text = session.to_json();
                match std::fs::write(&path, text) {
                    Ok(()) => self.log(format!(
                        "Saved workspace session to {} (file paths and hashes only — no firmware bytes).",
                        path.display()
                    )),
                    Err(e) => self.log(format!("Could not save the session: {e}")),
                }
            }
            PickFor::SessionLoad => match std::fs::read_to_string(&path) {
                Ok(text) => match session::Session::from_json(&text) {
                    Ok(loaded) => self.apply_session(loaded),
                    Err(e) => self.log(format!("Could not load that session: {e}")),
                },
                Err(e) => self.log(format!("Could not read {}: {e}", path.display())),
            },
            PickFor::BatchDir => {
                if let Some(parent) = path.parent() {
                    self.batch_dir_input = parent.display().to_string();
                }
                self.tab = Tab::Tools;
            }
            PickFor::BatchCsvSave => {
                let csv = session::batch_csv(&self.batch_rows);
                match std::fs::write(&path, csv) {
                    Ok(()) => self.log(format!(
                        "Saved batch table ({} rows) to {}.",
                        self.batch_rows.len(),
                        path.display()
                    )),
                    Err(e) => self.log(format!("Could not save the CSV: {e}")),
                }
            }
            PickFor::DiagnosticsSave => {
                let text = self.diagnostics_bundle();
                match std::fs::write(&path, text) {
                    Ok(()) => self.log(format!("Saved diagnostics bundle to {}.", path.display())),
                    Err(e) => self.log(format!("Could not save diagnostics: {e}")),
                }
            }
            PickFor::CompareThird => {
                self.compare_third_input = path.display().to_string();
                self.open_compare_third(&path);
            }
        }
    }

    /// Apply a loaded workspace session: open the referenced files,
    /// restore notes and the active tab, and warn about changed files.
    fn apply_session(&mut self, loaded: session::Session) {
        for warning in loaded.verify_files() {
            self.log(warning);
        }
        self.notes = loaded.notes.clone();
        if let Some(entry) = &loaded.image {
            if let Some(bytes) = session::Session::read_entry(entry) {
                self.open_bytes(Path::new(&entry.path), bytes);
            }
        }
        if let Some(entry) = &loaded.compare {
            if let Some(bytes) = session::Session::read_entry(entry) {
                self.open_compare_bytes(Path::new(&entry.path), bytes);
            }
        }
        if let Some(entry) = &loaded.compare_third {
            if let Some(bytes) = session::Session::read_entry(entry) {
                self.open_compare_third_bytes(Path::new(&entry.path), bytes);
            }
        }
        if let Some(tab) = Tab::ALL.iter().find(|t| t.label() == loaded.active_tab) {
            if !tab.needs_image() || self.image.is_some() {
                self.tab = *tab;
            }
        }
        self.edit_stack.clear();
        self.log(
            "Workspace session loaded. Files were re-checked against their saved hashes above."
                .to_string(),
        );
    }

    fn current_report_kind(&self) -> report::ReportKind {
        match self.report_kind {
            ReportKindChoice::Markdown => report::ReportKind::Markdown,
            ReportKindChoice::Html => report::ReportKind::Html,
        }
    }

    /// Small Markdown/HTML picker shown next to report save buttons.
    fn ui_report_kind_picker(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Format:");
            if ui
                .add(egui::Button::selectable(
                    self.report_kind == ReportKindChoice::Markdown,
                    "Markdown",
                ))
                .clicked()
            {
                self.report_kind = ReportKindChoice::Markdown;
            }
            if ui
                .add(egui::Button::selectable(
                    self.report_kind == ReportKindChoice::Html,
                    "HTML",
                ))
                .on_hover_text("Self-contained HTML page (print to PDF from your browser)")
                .clicked()
            {
                self.report_kind = ReportKindChoice::Html;
            }
        });
    }

    /// Snapshot the current image before a mutating operation (undo).
    fn push_undo(&mut self, label: &str) {
        if let Some(img) = &self.image {
            self.edit_stack
                .push(label.to_string(), img.path.clone(), img.data.clone());
        }
    }

    fn current_snapshot(&self, label: &str) -> Option<session::Snapshot> {
        self.image.as_ref().map(|img| session::Snapshot {
            label: label.to_string(),
            path: img.path.clone(),
            data: img.data.clone(),
        })
    }

    /// Restore an in-memory image state (shared by undo/redo), dropping
    /// derived caches that described the old bytes.
    fn restore_image_state(&mut self, snap: session::Snapshot) {
        self.image = Some(firmware::analyze(&snap.path, snap.data));
        self.me_info = None;
        self.ec_splits.clear();
        self.ec_hints.clear();
        self.ec_v2.clear();
        self.nvram.clear();
        self.vss_entries.clear();
        self.vss_stores.clear();
        self.smbios_info = None;
        self.identity.clear();
        self.transplant_target_fields.clear();
        self.transplant_rows.clear();
        self.cse_manifest_full = None;
        self.companions.clear();
        self.oroms.clear();
        self.hex_applied.clear();
        self.last_repair = None;
        self.refresh_derived();
    }

    fn do_undo(&mut self) {
        let Some(current) = self.current_snapshot("redo point") else {
            return;
        };
        match self.edit_stack.undo(current) {
            Some(prev) => {
                let label = prev.label.clone();
                self.restore_image_state(prev);
                self.toast(format!("Undid: {label}"));
                self.log(format!("Undo: restored the image from before '{label}'."));
            }
            None => self.toast("Nothing to undo yet."),
        }
    }

    fn do_redo(&mut self) {
        let Some(current) = self.current_snapshot("undo point") else {
            return;
        };
        match self.edit_stack.redo(current) {
            Some(next) => {
                let label = next.label.clone();
                self.restore_image_state(next);
                self.toast(format!("Redid: {label}"));
                self.log(format!("Redo: returned to '{label}'."));
            }
            None => self.toast("Nothing to redo."),
        }
    }

    /// Diagnostics bundle (Sprint O4): versions, settings snapshot,
    /// feature states and recent activity — never dump bytes, secrets,
    /// key material, or directory parts of file paths.
    fn diagnostics_bundle(&self) -> String {
        let mut s = String::new();
        s.push_str("BCF diagnostics bundle\n======================\n");
        s.push_str(&format!("BCF version: {}\n", env!("CARGO_PKG_VERSION")));
        s.push_str(&format!(
            "OS / arch: {} / {}\n",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
        s.push_str(&format!(
            "Theme: {} · motion: {} · scale: {:.2}\n",
            if self.appearance.dark {
                "dark"
            } else {
                "light"
            },
            if self.appearance.motion { "on" } else { "off" },
            self.appearance.scale
        ));
        s.push_str(&format!(
            "Updates: check_on_startup={} auto_update={} online_features={}\n",
            self.update_settings.check_on_startup,
            self.update_settings.auto_update,
            self.online_settings.enabled()
        ));
        s.push_str(&format!(
            "Checksum signing: {}\n",
            if updater::signing_configured() {
                "configured (minisign)"
            } else {
                "not configured (SHA-256 match only)"
            }
        ));
        s.push_str(&format!(
            "Image open: {}\n",
            self.image
                .as_ref()
                .map(|i| i.display_name())
                .unwrap_or_else(|| "-".to_string())
        ));
        s.push_str(&format!(
            "Undo depth: {} · redo depth: {}\n",
            self.edit_stack.depth().0,
            self.edit_stack.depth().1
        ));
        s.push_str("\n--- Appearance settings file ---\n");
        s.push_str(&ui_kit::format_appearance(&self.appearance));
        s.push_str("\n--- Update settings file ---\n");
        let mut update_snapshot = self.update_settings.clone();
        update_snapshot.dismissed = String::new();
        s.push_str(&updater::format_update_settings(&update_snapshot));
        s.push_str("\n--- Recent activity (last 200 lines, file names only) ---\n");
        let start = self.status.len().saturating_sub(200);
        for line in &self.status[start..] {
            // Basenames only: never leak a directory part of a path.
            let cleaned: Vec<String> = line
                .split_whitespace()
                .map(|word| {
                    let trimmed = word.trim_matches(|c| matches!(c, '(' | ')' | ',' | ':'));
                    if trimmed.contains('/') || trimmed.contains('\\') {
                        trimmed
                            .rsplit(['/', '\\'])
                            .find(|seg| !seg.is_empty())
                            .unwrap_or(trimmed)
                            .to_string()
                    } else {
                        word.to_string()
                    }
                })
                .collect();
            s.push_str(&cleaned.join(" "));
            s.push('\n');
        }
        s
    }

    /// Start a batch job on a background thread (analyze folder,
    /// compare-vs-reference, or region/blob extraction summary).
    fn start_batch(&mut self, kind: &'static str) {
        let dir = PathBuf::from(self.batch_dir_input.trim());
        if self.batch_dir_input.trim().is_empty() || !dir.is_dir() {
            self.toast("Choose a folder first (Browse… picks the folder of a file inside it).");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = self.batch_cancel.clone();
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        let reference: Option<Vec<u8>> = if kind == "compare" {
            self.image.as_ref().map(|i| i.data.clone())
        } else {
            None
        };
        let extract_region = self.batch_kind_input.trim().to_string();
        let out_dir = PathBuf::from(self.batch_out_input.trim());
        std::thread::spawn(move || {
            let (rows, summary) = match kind {
                "compare" => {
                    let rows = session::analyze_folder(&dir, reference.as_deref(), &cancel);
                    let total = rows.len();
                    let changed = rows
                        .iter()
                        .filter(|r| r.changed_vs_reference.unwrap_or(0) > 0)
                        .count();
                    (
                        rows,
                        format!("Compared {total} file(s) with the open image; {changed} differ."),
                    )
                }
                "extract" => {
                    let (written, skipped) =
                        session::batch_extract(&dir, &out_dir, &extract_region, &cancel);
                    let summary = format!(
                        "Extracted '{}' from {} file(s) into {} ({} skipped).",
                        extract_region,
                        written.len(),
                        out_dir.display(),
                        skipped.len()
                    );
                    (Vec::new(), summary)
                }
                _ => {
                    let rows = session::analyze_folder(&dir, None, &cancel);
                    let summary = format!("Analysed {} file(s).", rows.len());
                    (rows, summary)
                }
            };
            let _ = tx.send((rows, summary));
        });
        self.batch_rx = Some(rx);
        self.batch_running = true;
        self.batch_summary = "Working…".to_string();
    }

    fn poll_batch(&mut self) {
        let Some(rx) = &self.batch_rx else { return };
        if let Ok((rows, summary)) = rx.try_recv() {
            if !rows.is_empty() {
                self.batch_rows = rows;
            }
            self.batch_summary = summary;
            self.batch_running = false;
            self.batch_rx = None;
            self.log(self.batch_summary.clone());
        }
    }

    /// Draw the file browser window, if it is open.
    fn ui_picker(&mut self, ctx: &egui::Context) {
        if !self.picker.open {
            return;
        }
        let mut open = true;
        let mut chosen: Option<PathBuf> = None;
        let mut go: Option<PathBuf> = None;
        let mut close = false;
        let title = match self.picker.for_ {
            PickFor::Image => "Open a firmware file",
            PickFor::Compare => "Open the second file",
            PickFor::Stock => "Open an update package",
            PickFor::Donor => "Choose a donor file",
            PickFor::ImportRegion => "Choose a region or image to import",
            PickFor::SaveOutput => "Choose where to save",
            PickFor::TransplantSource => "Choose the source dump for identity copy",
            PickFor::VssImport => "Choose an exported settings store",
            PickFor::VssSidecar => "Choose the store sidecar text file",
            PickFor::DownloadDest => "Choose where the download is saved",
            PickFor::SessionSave => "Save the workspace session",
            PickFor::SessionLoad => "Load a workspace session",
            PickFor::BatchDir => "Pick any file inside the batch folder",
            PickFor::BatchCsvSave => "Save the batch table as CSV",
            PickFor::DiagnosticsSave => "Save the diagnostics bundle",
            PickFor::CompareThird => "Open the third comparison file",
        };

        let mut choose_with_enter = false;
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(660.0)
            .default_height(520.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let p = &mut self.picker;
                ui.horizontal(|ui| {
                    if ui
                        .button("Up one level")
                        .on_hover_text("Go to the parent folder")
                        .clicked()
                    {
                        if let Some(parent) = p.dir.parent() {
                            go = Some(parent.to_path_buf());
                        }
                    }
                    if ui.button("Home").clicked() {
                        if let Some(h) = home_dir() {
                            go = Some(h);
                        }
                    }
                    if ui.button("Desktop").clicked() {
                        if let Some(h) = home_dir() {
                            go = Some(h.join("Desktop"));
                        }
                    }
                    if ui.button("Downloads").clicked() {
                        if let Some(h) = home_dir() {
                            go = Some(h.join("Downloads"));
                        }
                    }
                });
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(format!("Looking in {}", p.dir.display()))
                        .size(11.0)
                        .color(ui_kit::accent()),
                );
                ui.horizontal(|ui| {
                    ui.label("Filter:");
                    ui.add(
                        egui::TextEdit::singleline(&mut p.filter)
                            .desired_width(260.0)
                            .hint_text("type part of a name to narrow the list"),
                    );
                    if !p.filter.is_empty() && ui.small_button("Clear").clicked() {
                        p.filter.clear();
                    }
                });
                ui.separator();

                let mut dirs: Vec<(String, PathBuf)> = Vec::new();
                let mut files: Vec<(String, PathBuf, usize)> = Vec::new();
                match std::fs::read_dir(&p.dir) {
                    Ok(entries) => {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            let name = entry.file_name().to_string_lossy().into_owned();
                            if name.starts_with('.') {
                                continue;
                            }
                            match entry.file_type() {
                                Ok(ft) if ft.is_dir() => dirs.push((name, path)),
                                Ok(ft) if ft.is_file() => {
                                    let len =
                                        entry.metadata().map(|m| m.len() as usize).unwrap_or(0);
                                    files.push((name, path, len));
                                }
                                _ => {}
                            }
                        }
                    }
                    Err(e) => {
                        ui.colored_label(BAD, format!("This folder cannot be read: {e}"));
                    }
                }
                let needle = p.filter.trim().to_lowercase();
                dirs.retain(|(n, _)| needle.is_empty() || n.to_lowercase().contains(&needle));
                files.retain(|(n, _, _)| needle.is_empty() || n.to_lowercase().contains(&needle));
                dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

                egui::ScrollArea::vertical()
                    .id_salt("picker_list")
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for (name, path) in &dirs {
                            if ui
                                .selectable_label(false, format!("▸ {name}/"))
                                .on_hover_text("Open this folder")
                                .clicked()
                            {
                                go = Some(path.clone());
                            }
                        }
                        for (name, path, len) in &files {
                            let label = format!("{name}   ({})", firmware::format_size(*len));
                            if ui
                                .selectable_label(p.name == *name, label)
                                .on_hover_text(path.display().to_string())
                                .clicked()
                            {
                                p.name = name.clone();
                                if !p.for_.is_save() {
                                    chosen = Some(path.clone());
                                }
                            }
                        }
                        if dirs.is_empty() && files.is_empty() {
                            ui.label(if needle.is_empty() {
                                "This folder is empty."
                            } else {
                                "No name in this folder matches the filter."
                            });
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("File name:");
                    let name_resp = ui.add(
                        egui::TextEdit::singleline(&mut p.name)
                            .desired_width(340.0)
                            .hint_text("type a file name"),
                    );
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if name_resp.lost_focus() && enter && !p.name.trim().is_empty() {
                        choose_with_enter = true;
                    }
                    let action = if p.for_.is_save() {
                        "Save here"
                    } else {
                        "Choose"
                    };
                    if ui.button(action).clicked() && !p.name.trim().is_empty() {
                        chosen = Some(p.dir.join(p.name.trim()));
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
                if choose_with_enter && !p.name.trim().is_empty() {
                    chosen = Some(p.dir.join(p.name.trim()));
                }
                if p.for_ == PickFor::SaveOutput || p.for_ == PickFor::DownloadDest {
                    ui.label(
                        egui::RichText::new(
                            "Pick a folder above, type the file name, then press Save here.",
                        )
                        .size(11.0)
                        .color(egui::Color32::GRAY),
                    );
                }
            });

        if let Some(path) = go {
            self.picker.dir = path;
        }
        if let Some(path) = chosen {
            self.apply_pick(path);
            self.picker.open = false;
            return;
        }
        if close || !open {
            self.picker.open = false;
        }
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn suggested_output(path: &Path, suffix: &str) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "firmware".into());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "bin".into());
    let parent = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    parent
        .join(format!("{stem}{suffix}.{ext}"))
        .to_string_lossy()
        .into_owned()
}

// ---------------------------------------------------------------------------
// Frame
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.now = ctx.input(|i| i.time);

        if self.applied_appearance != Some(self.appearance) {
            install_theme(ctx, self.appearance);
            ui_kit::save_appearance(&self.appearance);
            self.applied_appearance = Some(self.appearance);
        }

        // Persist light workspace state (last tab, recent files, window
        // size, key binds) at most once a second and only when changed.
        self.workspace_state.last_tab = self.tab.label().to_string();
        self.workspace_state.recent_files = self.recent.clone();
        if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
            self.workspace_state.window_w = rect.width();
            self.workspace_state.window_h = rect.height();
        }
        if self.workspace_state != self.workspace_saved && self.now - self.last_workspace_save > 1.0
        {
            ui_kit::save_workspace(&self.workspace_state);
            self.workspace_saved = self.workspace_state.clone();
            self.last_workspace_save = self.now;
        }

        self.poll_update_events(ctx);
        self.poll_download_events(ctx);
        self.poll_batch();
        if self.batch_running {
            ctx.request_repaint();
        }
        self.poll_watcher();
        self.check_pending_restart();

        self.handle_shortcuts(ctx);

        // Drag-and-drop anywhere on the window.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(path) = dropped.into_iter().next() {
            self.open_dropped(&path);
        }
        let hovering: Vec<String> = ctx.input(|i| {
            i.raw
                .hovered_files
                .iter()
                .filter_map(|f| {
                    f.path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .or_else(|| Some(f.mime.clone()))
                })
                .collect()
        });

        if self.shown_tab != Some(self.tab) {
            self.tab_switch_at = self.now;
            self.shown_tab = Some(self.tab);
        }

        self.ui_picker(ctx);
        self.ui_top_bar(ctx);
        self.ui_update_banner(ctx);
        self.ui_nav(ctx);
        self.ui_status_bar(ctx);
        self.ui_central(ctx);

        self.ui_settings(ctx);
        self.ui_palette(ctx);
        ui_kit::toasts_ui(ctx, &mut self.toasts, self.now, self.appearance.motion);
        if !hovering.is_empty() {
            ui_kit::drop_overlay(ctx, self.now, &hovering);
        }
    }
}

impl App {
    fn open_dropped(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) if Self::looks_like_package(&bytes) => self.load_stock(path, bytes),
            Ok(bytes) => self.open_bytes(path, bytes),
            Err(e) => self.log(format!("Could not read {}: {e}", path.display())),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // Undo/redo first: Shift+Ctrl+Z must win over plain Ctrl+Z.
        let (redo, undo) = ctx.input_mut(|i| {
            let redo = i.consume_key(
                egui::Modifiers {
                    command: true,
                    shift: true,
                    ..Default::default()
                },
                egui::Key::Z,
            );
            let undo = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z);
            (redo, undo)
        });
        if redo {
            self.do_redo();
            return;
        }
        if undo {
            self.do_undo();
            return;
        }
        let (palette, open, comma, esc, digits) = ctx.input_mut(|i| {
            let palette = i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)
                || i.consume_key(egui::Modifiers::COMMAND, egui::Key::P);
            let open = i.consume_key(egui::Modifiers::COMMAND, egui::Key::O);
            let comma = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma);
            let esc = i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            let keys = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ];
            let mut digits = [false; 9];
            for (idx, key) in keys.iter().enumerate() {
                digits[idx] = i.consume_key(egui::Modifiers::COMMAND, *key);
            }
            (palette, open, comma, esc, digits)
        });

        if palette {
            self.palette.open = !self.palette.open;
            self.palette.focus_pending = self.palette.open;
            self.palette.selected = 0;
        }
        if open {
            self.open_picker(PickFor::Image);
        }
        if comma {
            self.settings_open = true;
        }
        if esc {
            self.palette.open = false;
            self.settings_open = false;
            self.picker.open = false;
        }
        for (idx, pressed) in digits.iter().enumerate() {
            if *pressed {
                if let Some(tab) = Tab::ALL.get(idx) {
                    if !tab.needs_image() || self.image.is_some() {
                        self.tab = *tab;
                    } else {
                        self.tab = Tab::Open;
                        self.toast("Open a firmware image first.");
                    }
                }
            }
        }
    }

    fn lang(&self) -> Lang {
        i18n::Language::from_code(self.appearance.lang)
    }

    fn tab_text(&self, tab: Tab) -> &'static str {
        let idx = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(15);
        i18n::tab_label(self.lang(), idx)
    }

    fn ui_top_bar(&mut self, ctx: &egui::Context) {
        let panel = ctx.style().visuals.panel_fill;
        let open_info = self
            .image
            .as_ref()
            .map(|img| (img.display_name(), firmware::format_size(img.size())));
        egui::TopBottomPanel::top("brand")
            .frame(
                egui::Frame::new()
                    .fill(panel)
                    .inner_margin(egui::Margin::symmetric(12, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    logo_widget(ui, self.appearance.motion);
                    ui.add_space(3.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(i18n::t(self.lang(), "top.title"))
                                .size(17.0)
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(i18n::t(self.lang(), "top.subtitle"))
                                .size(10.5)
                                .color(ui_kit::MUTED),
                        );
                    });
                    ui.add_space(12.0);
                    egui::Frame::new()
                        .fill(ui_kit::accent().gamma_multiply(0.13))
                        .corner_radius(10)
                        .inner_margin(egui::Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(self.tab_text(self.tab))
                                    .size(11.0)
                                    .color(ui_kit::accent())
                                    .strong(),
                            );
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let undo_label = self
                            .edit_stack
                            .undo_label()
                            .map(|l| format!("Undo: {l}"))
                            .unwrap_or_else(|| "Undo".to_string());
                        let redo_label = self
                            .edit_stack
                            .redo_label()
                            .map(|l| format!("Redo: {l}"))
                            .unwrap_or_else(|| "Redo".to_string());
                        if ui
                            .add_enabled(
                                self.edit_stack.can_redo(),
                                egui::Button::new(i18n::t(self.lang(), "top.redo")),
                            )
                            .on_hover_text(format!("{redo_label} (Ctrl+Shift+Z)"))
                            .clicked()
                        {
                            self.do_redo();
                        }
                        if ui
                            .add_enabled(
                                self.edit_stack.can_undo(),
                                egui::Button::new(i18n::t(self.lang(), "top.undo")),
                            )
                            .on_hover_text(format!("{undo_label} (Ctrl+Z)"))
                            .clicked()
                        {
                            self.do_undo();
                        }
                        if ui
                            .add(egui::Button::new(i18n::t(self.lang(), "top.settings")))
                            .on_hover_text("Theme, text size and animations (Ctrl+,)")
                            .clicked()
                        {
                            self.settings_open = true;
                        }
                        let theme_label = if self.appearance.dark {
                            i18n::t(self.lang(), "top.light_mode")
                        } else {
                            i18n::t(self.lang(), "top.dark_mode")
                        };
                        if ui
                            .add(egui::Button::new(theme_label))
                            .on_hover_text("Switch the whole window between light and dark")
                            .clicked()
                        {
                            self.appearance.dark = !self.appearance.dark;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(i18n::t(self.lang(), "top.search"))
                                        .size(12.0),
                                )
                                .shortcut_text("Ctrl K"),
                            )
                            .on_hover_text("Find any screen or action without hunting menus")
                            .clicked()
                        {
                            self.palette.open = true;
                            self.palette.focus_pending = true;
                            self.palette.selected = 0;
                        }
                        if let Some((name, size)) = &open_info {
                            ui.label(
                                egui::RichText::new(format!("{name} · {size}"))
                                    .size(11.0)
                                    .color(ui_kit::MUTED),
                            );
                            ui.separator();
                        } else {
                            ui.label(
                                egui::RichText::new(i18n::t(self.lang(), "top.no_image"))
                                    .size(11.0)
                                    .color(ui_kit::MUTED),
                            );
                        }
                    });
                });
            });
    }

    /// Slim persistent banner under the top bar while a newer BCF waits.
    /// [View release] opens the release page in the system browser (egui's
    /// own open_url handles the platform launch; no extra process crates);
    /// [Later] dismisses exactly this version.
    fn ui_update_banner(&mut self, ctx: &egui::Context) {
        let Some(release) = self.available_update.clone() else {
            return;
        };
        let note = if self.update_settings.auto_update
            && updater::auto_install_decision(
                std::env::consts::OS,
                updater::appimage_present(),
                true,
            ) == updater::AutoInstallDecision::NotifyOnly
        {
            Some(updater::auto_update_platform_note())
        } else {
            None
        };
        let installing = self.update_installing;
        let mut view_release = false;
        let mut later = false;
        egui::TopBottomPanel::top("update_banner")
            .frame(
                egui::Frame::new()
                    .fill(ui_kit::accent().gamma_multiply(0.14))
                    .inner_margin(egui::Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "BCF {} is available",
                            updater::display_version(&release.tag)
                        ))
                        .strong(),
                    );
                    if installing {
                        ui.label("Downloading and installing the update…");
                    }
                    if ui.button("View release").clicked() {
                        view_release = true;
                    }
                    if ui.button("Later").clicked() {
                        later = true;
                    }
                    if let Some(note) = note {
                        ui.label(egui::RichText::new(note).size(10.5).color(MUTED));
                    }
                });
            });
        if view_release && !release.html_url.trim().is_empty() {
            ctx.open_url(egui::OpenUrl::new_tab(release.html_url.clone()));
        }
        if later {
            self.update_settings.dismissed = release.tag.clone();
            updater::save_update_settings(&self.update_settings);
            self.available_update = None;
            self.log_only(format!(
                "Update reminder dismissed for {}.",
                updater::display_version(&release.tag)
            ));
        }
    }

    fn ui_nav(&mut self, ctx: &egui::Context) {
        let panel = ctx.style().visuals.panel_fill;
        let (regions, volumes, stock) = {
            let regions = self
                .image
                .as_ref()
                .map(|i| i.regions.len().to_string())
                .filter(|s| s != "0");
            let volumes = self
                .image
                .as_ref()
                .map(|i| i.volumes.len().to_string())
                .filter(|s| s != "0");
            let stock = if self.stock_source.is_some() {
                Some(self.stock_blobs.len().to_string())
            } else {
                None
            };
            (regions, volumes, stock)
        };
        let groups: [(&str, &[Tab]); 4] = [
            ("Start", &[Tab::Home, Tab::Open]),
            (
                "Understand",
                &[
                    Tab::Overview,
                    Tab::Regions,
                    Tab::Volumes,
                    Tab::Strings,
                    Tab::Hex,
                ],
            ),
            (
                "Build & repair",
                &[
                    Tab::Compare,
                    Tab::Fix,
                    Tab::Create,
                    Tab::Stock,
                    Tab::Downloads,
                    Tab::Tools,
                ],
            ),
            ("Reference", &[Tab::Devices, Tab::Learn, Tab::About]),
        ];
        let collapsed = self.appearance.sidebar_collapsed;
        egui::SidePanel::left("nav")
            .exact_width(if collapsed { 58.0 } else { 176.0 })
            .frame(
                egui::Frame::new()
                    .fill(panel)
                    .inner_margin(egui::Margin::symmetric(8, 6)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                for (title, tabs) in groups {
                    let title_text = match title {
                        "Start" => i18n::t(self.lang(), "nav.start"),
                        "Understand" => i18n::t(self.lang(), "nav.understand"),
                        "Build & repair" => i18n::t(self.lang(), "nav.build"),
                        "Reference" => i18n::t(self.lang(), "nav.reference"),
                        other => other,
                    };
                    ui.add_space(6.0);
                    if !collapsed {
                        ui.label(
                            egui::RichText::new(title_text.to_uppercase())
                                .size(9.0)
                                .color(ui_kit::MUTED)
                                .strong(),
                        );
                    }
                    for tab in tabs {
                        let badge = match tab {
                            Tab::Regions => regions.clone(),
                            Tab::Volumes => volumes.clone(),
                            Tab::Stock => stock.clone(),
                            _ => None,
                        };
                        let enabled = !tab.needs_image() || self.image.is_some();
                        let resp = ui_kit::nav_item(
                            ui,
                            tab.icon(),
                            if collapsed { "" } else { self.tab_text(*tab) },
                            badge.as_deref(),
                            self.tab == *tab,
                            enabled,
                            self.appearance.motion,
                        );
                        if resp.clicked() {
                            self.tab = *tab;
                        }
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(6.0);
                    if !collapsed {
                        ui.label(
                            egui::RichText::new(format!(
                                "v{} · MIT licence",
                                env!("CARGO_PKG_VERSION")
                            ))
                            .size(9.5)
                            .color(ui_kit::MUTED),
                        );
                    }
                    if ui
                        .add(egui::Button::new(i18n::t(self.lang(), "nav.tip")).small())
                        .clicked()
                    {
                        self.tab = Tab::Home;
                        self.tip_index = self.tip_index.wrapping_add(1);
                    }
                });
            });
    }

    fn ui_status_bar(&mut self, ctx: &egui::Context) {
        let panel = ctx.style().visuals.panel_fill;
        let last = self.status.last().cloned().unwrap_or_default();
        let dot = self.toasts.last().map(|t| t.kind.color()).unwrap_or(GOOD);
        let open_info = self
            .image
            .as_ref()
            .map(|img| (img.display_name(), firmware::format_size(img.size())));
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(panel)
                    .inner_margin(egui::Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot);
                    ui.label(egui::RichText::new(&last).size(11.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if self.status_open {
                            "Hide log"
                        } else {
                            "Activity"
                        };
                        if ui
                            .add(egui::Button::new(label).small())
                            .on_hover_text("Show or hide the list of what happened")
                            .clicked()
                        {
                            self.status_open = !self.status_open;
                        }
                        if let Some((name, size)) = &open_info {
                            ui.label(
                                egui::RichText::new(format!("{name} · {size}"))
                                    .size(10.5)
                                    .color(ui_kit::MUTED),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Ctrl K opens quick search")
                                    .size(10.5)
                                    .color(ui_kit::MUTED),
                            );
                        }
                    });
                });
                if self.status_open {
                    ui.separator();
                    let lines = self.status.clone();
                    ui.horizontal(|ui| {
                        if ui.small_button("Copy log").clicked() {
                            ctx.copy_text(lines.join("\n"));
                            self.toast("Copied the activity log.");
                        }
                        if ui.small_button("Clear").clicked() {
                            self.status.clear();
                            self.status.push("Activity cleared.".to_string());
                        }
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("status_log")
                        .max_height(150.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &lines {
                                ui.label(egui::RichText::new(line).size(11.0));
                            }
                        });
                }
            });
    }

    fn ui_central(&mut self, ctx: &egui::Context) {
        let panel = ctx.style().visuals.panel_fill;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(panel)
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                let age = (self.now - self.tab_switch_at) as f32;
                let t = if self.appearance.motion {
                    (age / 0.16).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                ui.set_opacity(0.4 + 0.6 * t);
                ui.add_space((1.0 - t) * 6.0);
                match self.tab {
                    Tab::Home => self.ui_home(ui),
                    Tab::Open => self.ui_open(ui),
                    Tab::Overview => self.ui_overview(ui),
                    Tab::Regions => self.ui_regions(ui),
                    Tab::Volumes => self.ui_volumes(ui),
                    Tab::Strings => self.ui_strings(ui),
                    Tab::Hex => self.ui_hex(ui),
                    Tab::Compare => self.ui_compare(ui),
                    Tab::Fix => self.ui_fix(ui),
                    Tab::Create => self.ui_create(ui),
                    Tab::Stock => self.ui_stock(ui),
                    Tab::Downloads => self.ui_downloads(ui),
                    Tab::Tools => self.ui_tools(ui),
                    Tab::Devices => self.ui_devices(ui),
                    Tab::Learn => self.ui_learn(ui),
                    Tab::About => self.ui_about(ui),
                }
            });
        if self.appearance.motion && (self.now - self.tab_switch_at) < 0.2 {
            ctx.request_repaint();
        }
    }

    fn ui_settings(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        let update_before = self.update_settings.clone();
        let online_before = self.online_settings.clone();
        let mut want_update_check = false;
        egui::Window::new(i18n::t(self.lang(), "settings.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(i18n::t(self.lang(), "settings.language")).strong(),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::selectable(
                                self.appearance.lang == ui_kit::LANG_EN,
                                "English",
                            )
                            .min_size(egui::vec2(130.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.appearance.lang = ui_kit::LANG_EN;
                    }
                    if ui
                        .add(
                            egui::Button::selectable(
                                self.appearance.lang == ui_kit::LANG_AR,
                                "العربية",
                            )
                            .min_size(egui::vec2(130.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.appearance.lang = ui_kit::LANG_AR;
                    }
                });
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Theme").strong());
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::selectable(!self.appearance.dark, "Dark")
                                .min_size(egui::vec2(130.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.appearance.dark = true;
                    }
                    if ui
                        .add(
                            egui::Button::selectable(self.appearance.dark, "Light")
                                .min_size(egui::vec2(130.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.appearance.dark = false;
                    }
                });
                ui.add_space(10.0);
                let animations_label = i18n::t(self.lang(), "settings.animations");
                ui.checkbox(&mut self.appearance.motion, animations_label);
                ui.label(
                    egui::RichText::new(
                        "Turn this off if moving parts are distracting; the app stays just as capable.",
                    )
                    .size(10.5)
                    .color(ui_kit::MUTED),
                );
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(i18n::t(self.lang(), "settings.accent")).strong(),
                );
                ui.horizontal_wrapped(|ui| {
                    for (label, rgb) in [
                        (i18n::t(self.lang(), "settings.accent_default"), 0u32),
                        ("Blue", 0x2563EB),
                        ("Teal", 0x0F766E),
                        ("Violet", 0x7C3AED),
                        ("Amber", 0xB45309),
                        ("Green", 0x15803D),
                    ] {
                        if ui
                            .add(
                                egui::Button::selectable(
                                    self.appearance.accent_rgb == rgb,
                                    label,
                                )
                                .min_size(egui::vec2(0.0, 28.0)),
                            )
                            .clicked()
                        {
                            self.appearance.accent_rgb = rgb;
                            self.accent_hex_error = false;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(i18n::t(self.lang(), "settings.accent_custom"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.accent_hex_input)
                            .desired_width(110.0)
                            .hint_text("#RRGGBB"),
                    );
                    if ui.button(i18n::t(self.lang(), "settings.accent_apply")).clicked() {
                        match ui_kit::parse_accent_hex(&self.accent_hex_input) {
                            Some(rgb) => {
                                self.appearance.accent_rgb = rgb;
                                self.accent_hex_error = false;
                            }
                            None => self.accent_hex_error = true,
                        }
                    }
                });
                if self.accent_hex_error {
                    ui.label(
                        egui::RichText::new("That is not a #RRGGBB colour (for example #2563EB).")
                            .size(10.5)
                            .color(BAD),
                    );
                }
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(i18n::t(self.lang(), "settings.density")).strong(),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::selectable(
                                self.appearance.density == ui_kit::DENSITY_COMFORTABLE,
                                i18n::t(self.lang(), "settings.density_comfortable"),
                            )
                            .min_size(egui::vec2(0.0, 28.0)),
                        )
                        .clicked()
                    {
                        self.appearance.density = ui_kit::DENSITY_COMFORTABLE;
                    }
                    if ui
                        .add(
                            egui::Button::selectable(
                                self.appearance.density == ui_kit::DENSITY_COMPACT,
                                i18n::t(self.lang(), "settings.density_compact"),
                            )
                            .min_size(egui::vec2(0.0, 28.0)),
                        )
                        .clicked()
                    {
                        self.appearance.density = ui_kit::DENSITY_COMPACT;
                    }
                });
                let sidebar_label = i18n::t(self.lang(), "settings.sidebar");
                ui.checkbox(&mut self.appearance.sidebar_collapsed, sidebar_label);
                ui.add_space(10.0);
                ui.label(egui::RichText::new(i18n::t(self.lang(), "settings.text_size")).strong());
                ui.horizontal(|ui| {
                    for (label, value) in [
                        ("Small", 0.9_f32),
                        ("Normal", 1.0),
                        ("Large", 1.12),
                        ("Extra large", 1.25),
                    ] {
                        let selected = (self.appearance.scale - value).abs() < 0.01;
                        if ui
                            .add(egui::Button::selectable(selected, label).min_size(egui::vec2(0.0, 28.0)))
                            .clicked()
                        {
                            self.appearance.scale = value;
                        }
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.label(egui::RichText::new(i18n::t(self.lang(), "settings.updates")).strong());
                ui.checkbox(
                    &mut self.update_settings.check_on_startup,
                    "Check for updates on startup",
                );
                ui.label(
                    egui::RichText::new(
                        "Sends one request to the GitHub API on startup, but only when Online features (below) are also on. Nothing is downloaded automatically.",
                    )
                    .size(10.5)
                    .color(ui_kit::MUTED),
                );
                ui.checkbox(
                    &mut self.update_settings.auto_update,
                    "Download and install updates automatically (portable Windows exe and Linux AppImage only; other installs get a link)",
                );
                ui.label(
                    egui::RichText::new(updater::auto_update_platform_note())
                        .size(10.5)
                        .color(ui_kit::MUTED),
                );
                ui.label(
                    egui::RichText::new(updater::signing_status_note())
                        .size(10.5)
                        .color(ui_kit::MUTED),
                );
                if ui
                    .button("Save diagnostics bundle…")
                    .on_hover_text("Versions, settings and recent activity (file names only — no firmware bytes, keys or paths)")
                    .clicked()
                {
                    self.open_picker(PickFor::DiagnosticsSave);
                }
                ui.horizontal(|ui| {
                    let label = if self.update_checking {
                        "Checking for updates…"
                    } else {
                        "Check for updates"
                    };
                    if ui
                        .add_enabled(!self.update_checking, egui::Button::new(label))
                        .clicked()
                    {
                        want_update_check = true;
                    }
                    if self.update_installing {
                        ui.label(egui::RichText::new("Installing update…").size(11.0));
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.label(egui::RichText::new("Online features").strong());
                ui.checkbox(
                    &mut self.online_settings.master,
                    "Turn on Online features",
                );
                ui.label(
                    egui::RichText::new(
                        "Off by default. While off, BCF makes no network calls at all — no update check, no downloads, no folder watching. \
                         When on, BCF contacts only the hosts listed below, and only for pages/downloads you start.",
                    )
                    .size(10.5)
                    .color(ui_kit::MUTED),
                );
                let master_on = self.online_settings.master;
                ui.add_enabled_ui(master_on, |ui| {
                    ui.checkbox(
                        &mut self.online_settings.vendor_pages,
                        "Vendor support pages (Downloads tab)",
                    );
                    ui.checkbox(
                        &mut self.online_settings.downloads,
                        "File downloads to a folder I choose",
                    );
                    ui.checkbox(
                        &mut self.online_settings.catalog,
                        "Microsoft Update Catalog search page",
                    );
                    ui.checkbox(
                        &mut self.online_settings.file_watcher,
                        "Watch a folder for new firmware files (warn only — never runs or imports anything)",
                    );
                });
                ui.add_enabled_ui(master_on && self.online_settings.file_watcher, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Watch folder:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.online_settings.watch_folder)
                                .desired_width(210.0)
                                .hint_text("empty = temp folder"),
                        );
                    });
                });
                ui.label(
                    egui::RichText::new(online::HOSTS_DISCLOSURE)
                        .size(10.0)
                        .color(ui_kit::MUTED),
                );
                ui.label({
                    let text = match &self.cse_db_path {
                        Some(p) if !self.cse_db.is_empty() => format!(
                            "ME database: {} entr{} loaded from {}",
                            self.cse_db.len(),
                            if self.cse_db.len() == 1 { "y" } else { "ies" },
                            p.display()
                        ),
                        Some(p) => format!(
                            "ME database: no usable entries in {} (nothing loaded)",
                            p.display()
                        ),
                        None => "ME database: None loaded (no cse-db.json in the BCF settings folder)".to_string(),
                    };
                    egui::RichText::new(text).size(10.5).color(ui_kit::MUTED)
                });
                ui.label(
                    egui::RichText::new(i18n::t(self.lang(), "settings.user_data")).strong(),
                );
                {
                    let total_user =
                        self.user_device_count + self.user_chip_count + self.user_article_count;
                    if total_user == 0 && self.user_data_errors.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "None loaded. Drop devices.json, chips.json, cse-db.json or knowledge/*.md files into the BCF settings folder to add your own machines, chips and guides — yours win on a name clash.",
                            )
                            .size(10.5)
                            .color(ui_kit::MUTED),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(format!(
                                "Your files: {} machine(s), {} chip(s), {} guide(s) merged over the built-in library.",
                                self.user_device_count, self.user_chip_count, self.user_article_count
                            ))
                            .size(10.5)
                            .color(ui_kit::MUTED),
                        );
                        for e in self.user_data_errors.iter().take(5) {
                            ui.label(egui::RichText::new(e).size(10.5).color(BAD));
                        }
                    }
                }
                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Reset to defaults").clicked() {
                        self.appearance = Appearance::default();
                    }
                    ui.label(
                        egui::RichText::new("Saved on this computer only.")
                            .size(10.0)
                            .color(ui_kit::MUTED),
                    );
                });
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Nothing here touches a firmware file. Quick search is Ctrl+K.",
                    )
                    .size(10.5)
                    .color(ui_kit::MUTED),
                );
            });
        if !open {
            self.settings_open = false;
        }
        if self.update_settings != update_before {
            updater::save_update_settings(&self.update_settings);
        }
        if self.online_settings != online_before {
            online::save_online_settings(&self.online_settings);
            // Newly enabled watcher: take a baseline silently so files
            // that were already in the folder don't pop up as "new".
            if self.online_settings.can_watch()
                && (!online_before.can_watch()
                    || online_before.watch_dir() != self.online_settings.watch_dir())
            {
                self.watch_known = online::scan_watch_folder(&self.online_settings.watch_dir());
                self.watch_last_check = self.now;
            }
        }
        if want_update_check {
            self.start_update_check(ctx, true);
        }
    }

    fn commands(&self) -> Vec<(&'static str, &'static str, Cmd, String)> {
        let mut v: Vec<(&'static str, &'static str, Cmd, String)> = vec![
            (
                "Open a firmware file",
                "Ctrl O",
                Cmd::OpenImage,
                "open file image dump browse".into(),
            ),
            (
                "Scan a vendor update package",
                "",
                Cmd::OpenStock,
                "stock package exe cab cap extract".into(),
            ),
            (
                "Compare with a second file",
                "",
                Cmd::CompareFile,
                "diff backup compare second".into(),
            ),
            (
                "Save the image report",
                "",
                Cmd::SaveReport,
                "report save markdown".into(),
            ),
            (
                "Switch light or dark theme",
                "",
                Cmd::ToggleTheme,
                "theme dark light appearance".into(),
            ),
            (
                "Turn animations on or off",
                "",
                Cmd::ToggleMotion,
                "motion animation reduce".into(),
            ),
            (
                "Open settings",
                "Ctrl ,",
                Cmd::Settings,
                "settings theme size updates".into(),
            ),
            (
                "Check for updates",
                "",
                Cmd::CheckUpdates,
                "update upgrade new version github".into(),
            ),
            (
                "Save workspace session",
                "",
                Cmd::SaveSession,
                "session save workspace notes restore".into(),
            ),
            (
                "Load workspace session",
                "",
                Cmd::LoadSession,
                "session load workspace restore open".into(),
            ),
            (
                "Undo last edit",
                "Ctrl Z",
                Cmd::Undo,
                "undo revert edit back".into(),
            ),
            (
                "Redo last edit",
                "Ctrl Shift Z",
                Cmd::Redo,
                "redo repeat edit forward".into(),
            ),
        ];
        for tab in Tab::ALL {
            v.push((tab.label(), "", Cmd::Go(tab), tab.keywords().to_string()));
        }
        v
    }

    fn run_command(&mut self, cmd: Cmd, ctx: &egui::Context) {
        match cmd {
            Cmd::Go(tab) => {
                if tab.needs_image() && self.image.is_none() {
                    self.tab = Tab::Open;
                    self.toast("Open a firmware image first, then this screen is ready.");
                } else {
                    self.tab = tab;
                }
            }
            Cmd::OpenImage => self.open_picker(PickFor::Image),
            Cmd::OpenStock => {
                self.tab = Tab::Stock;
                self.open_picker(PickFor::Stock);
            }
            Cmd::CompareFile => {
                if self.image.is_some() {
                    self.tab = Tab::Compare;
                    self.open_picker(PickFor::Compare);
                } else {
                    self.tab = Tab::Open;
                    self.toast("Open a firmware image first.");
                }
            }
            Cmd::SaveReport => {
                let kind = self.current_report_kind();
                let text = self
                    .image
                    .as_ref()
                    .map(|img| report::image_report_kind(img, kind));
                if let Some(text) = text {
                    let p = report_path_for(&self.save_input, kind);
                    self.save_bytes(&p, text.as_bytes(), "report");
                } else {
                    self.toast("Open a firmware image first.");
                }
            }
            Cmd::Settings => self.settings_open = true,
            Cmd::SaveSession => self.open_picker(PickFor::SessionSave),
            Cmd::LoadSession => self.open_picker(PickFor::SessionLoad),
            Cmd::Undo => self.do_undo(),
            Cmd::Redo => self.do_redo(),
            Cmd::CheckUpdates => self.start_update_check(ctx, true),
            Cmd::ToggleTheme => self.appearance.dark = !self.appearance.dark,
            Cmd::ToggleMotion => self.appearance.motion = !self.appearance.motion,
        }
    }

    fn ui_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.open {
            return;
        }
        let cmds = self.commands();
        let needle = self.palette.query.trim().to_lowercase();
        let filtered: Vec<usize> = cmds
            .iter()
            .enumerate()
            .filter(|(_, (label, _, _, keys))| {
                needle.is_empty()
                    || label.to_lowercase().contains(&needle)
                    || keys.to_lowercase().contains(&needle)
            })
            .map(|(i, _)| i)
            .collect();

        let (down, up, enter) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::Enter),
            )
        });
        if !filtered.is_empty() {
            if down {
                self.palette.selected = (self.palette.selected + 1) % filtered.len();
            }
            if up {
                self.palette.selected =
                    (self.palette.selected + filtered.len() - 1) % filtered.len();
            }
            self.palette.selected = self.palette.selected.min(filtered.len() - 1);
        } else {
            self.palette.selected = 0;
        }

        let mut run: Option<Cmd> = None;
        let mut open = true;
        egui::Window::new("Search and jump")
            .open(&mut open)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size([540.0, 0.0])
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 92.0))
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::symmetric(14, 12)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Jump to")
                            .strong()
                            .color(ui_kit::accent()),
                    );
                    ui.label(
                        egui::RichText::new("Ctrl K")
                            .size(10.0)
                            .color(ui_kit::MUTED),
                    );
                });
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.palette.query)
                        .desired_width(f32::INFINITY)
                        .hint_text("Type a screen, action or topic…"),
                );
                if self.palette.focus_pending {
                    resp.request_focus();
                    self.palette.focus_pending = false;
                }
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("palette_list")
                    .max_height(330.0)
                    .show(ui, |ui| {
                        if filtered.is_empty() {
                            ui.label("Nothing matches. Try a shorter word.");
                        }
                        for (row, &ci) in filtered.iter().enumerate() {
                            let (label, hint, cmd, _) = &cmds[ci];
                            let selected = row == self.palette.selected;
                            let text = if hint.is_empty() {
                                (*label).to_string()
                            } else {
                                format!("{label}    ·    {hint}")
                            };
                            let w = ui.available_width();
                            let r = ui.add(
                                egui::Button::selectable(
                                    selected,
                                    egui::RichText::new(text).size(12.5),
                                )
                                .min_size(egui::vec2(w, 27.0)),
                            );
                            if r.hovered() {
                                self.palette.selected = row;
                            }
                            if r.clicked() {
                                run = Some(*cmd);
                            }
                        }
                    });
                ui.separator();
                ui.label(
                    egui::RichText::new("↑ ↓ move · Enter open · Esc close")
                        .size(10.0)
                        .color(ui_kit::MUTED),
                );
            });

        if let Some(cmd) = run {
            self.run_command(cmd, ctx);
            self.palette.open = false;
            self.palette.query.clear();
        } else if enter && !filtered.is_empty() {
            if let Some(&ci) = filtered.get(self.palette.selected) {
                self.run_command(cmds[ci].2, ctx);
            }
            self.palette.open = false;
            self.palette.query.clear();
        }
        if !open {
            self.palette.open = false;
        }
    }
}

fn logo_widget(ui: &mut egui::Ui, animations: bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(44.0, 34.0), egui::Sense::hover());
    let t = ui.ctx().animate_bool_with_time(
        egui::Id::new("brand_logo"),
        resp.hovered(),
        if animations { 0.2 } else { 0.0 },
    );
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(
            rect.expand(3.0 * t),
            9,
            ui_kit::accent().gamma_multiply(0.12 * t),
        );
    }
    p.rect_filled(rect, 7, ui_kit::accent_dim());
    p.rect_stroke(
        rect,
        7,
        egui::Stroke::new(1.2 + 0.8 * t, ui_kit::accent()),
        egui::StrokeKind::Inside,
    );
    let y = rect.top() + 6.0;
    p.line_segment(
        [
            egui::pos2(rect.left() + 7.0, y),
            egui::pos2(rect.right() - 7.0, y),
        ],
        egui::Stroke::new(1.0, ui_kit::accent().gamma_multiply(0.55)),
    );
    p.text(
        rect.center() + egui::vec2(0.0, 3.0),
        egui::Align2::CENTER_CENTER,
        "BCF",
        egui::FontId::proportional(15.0),
        egui::Color32::WHITE,
    );
}

// ---------------------------------------------------------------------------
// Tabs
// ---------------------------------------------------------------------------

impl App {
    fn ui_open(&mut self, ui: &mut egui::Ui) {
        ui.heading("Open a firmware image");
        ui.label(
            egui::RichText::new(
                "Drag a .bin / .rom / .fd / .cap file anywhere on the window, or click the box below.",
            )
            .color(MUTED),
        );
        ui.add_space(10.0);
        let motion = self.appearance.motion;
        let now = self.now;
        if ui_kit::drop_zone(ui, now, motion).clicked() {
            self.open_picker(PickFor::Image);
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.path_input)
                    .desired_width(520.0)
                    .hint_text("…or type a full path here"),
            );
            let open = ui.button("Open").clicked();
            if ui.button("Browse…").clicked() {
                self.open_picker(PickFor::Image);
            }
            if open && !self.path_input.trim().is_empty() {
                let p = PathBuf::from(self.path_input.trim());
                self.open_path(&p);
            }
        });

        let recent = self.recent.clone();
        if !recent.is_empty() {
            ui.add_space(14.0);
            ui.label(
                egui::RichText::new("Recent files")
                    .strong()
                    .color(ui_kit::accent()),
            );
            let mut open_recent: Option<PathBuf> = None;
            for path in &recent {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(format!("↻ {name}")).small())
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        open_recent = Some(path.clone());
                    }
                    ui.label(
                        egui::RichText::new(
                            path.parent()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                        )
                        .size(10.0)
                        .color(MUTED),
                    );
                });
            }
            if let Some(path) = open_recent {
                self.open_path(&path);
            }
        }

        ui.add_space(14.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new("What BCF does").strong().color(ui_kit::accent()));
            ui.label("• Detects the image type and maps Intel descriptor regions.");
            ui.label("• Parses UEFI firmware volumes and files, with checksums.");
            ui.label("• Extracts any region to its own file, and compares two images byte by byte.");
            ui.label("• Fixes: disable or erase the Management Engine, and clear a forgotten BIOS password.");
            ui.label("• A built-in guide and a searchable library of device families.");
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "The original file is never modified. Repairs are written to a new file you name.",
                )
                .italics()
                .color(WARN),
            );
        });
    }

    fn ui_overview(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            let (
                name,
                identity,
                size,
                platform,
                vendor,
                family,
                version,
                bios_vendor,
                me_version,
                microcode_count,
                microcode_latest,
                regions,
                volumes,
                files,
                sha,
                warnings,
                notes,
                cse_manifest,
                protections,
                vendor_rows,
                protection_findings,
            ) = {
                let img = self.image.as_ref().unwrap();
                (
                    img.display_name(),
                    img.identity(),
                    img.size(),
                    img.platform.label().to_string(),
                    img.vendor.clone(),
                    img.family.clone(),
                    img.version.clone(),
                    img.bios_vendor.clone(),
                    img.me_version.clone(),
                    img.microcodes.len(),
                    img.microcodes
                        .iter()
                        .map(|m| m.date_text())
                        .max()
                        .unwrap_or_default(),
                    img.regions
                        .iter()
                        .map(|r| (r.index, r.name.clone(), r.start, r.size()))
                        .collect::<Vec<_>>(),
                    img.volumes.len(),
                    img.file_count(),
                    img.checksums.sha256_hex(),
                    img.warnings.clone(),
                    img.notes.clone(),
                    img.cse_manifest.clone(),
                    img.protections.clone(),
                    self.vendor_rows.clone(),
                    self.protection_findings.clone(),
                )
            };

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(name).size(22.0).strong());
                ui.label(egui::RichText::new(identity).color(ui_kit::accent()));
            });
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                let tiles = vec![
                    (platform.clone(), "detected type".to_string()),
                    (firmware::format_size(size), "image size".to_string()),
                    (regions.len().to_string(), "regions".to_string()),
                    (volumes.to_string(), "volumes".to_string()),
                    (files.to_string(), "files".to_string()),
                ];
                for (value, label) in tiles {
                    egui::Frame::new()
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(9)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(value).strong().color(ui_kit::accent()));
                                ui.label(
                                    egui::RichText::new(label).size(9.5).color(MUTED),
                                );
                            });
                        });
                }
            });

            // Plain-language verdict (beginner first): what this file is,
            // whether editing looks safe, and where to go next.
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(ui_kit::accent().gamma_multiply(0.10))
                .corner_radius(9)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("In short")
                            .strong()
                            .color(ui_kit::accent()),
                    );
                    ui.label(format!("BCF reads this file as: {platform}."));
                    if !protections.is_empty() {
                        ui.label(
                            "It looks like a protected machine (signed firmware): edits may be rejected or automatically reverted. Keep a verified backup before changing anything.",
                        );
                    }
                    if warnings.is_empty() {
                        ui.label(
                            "Layout check: no problems found — every area inside fits the file.",
                        );
                    } else {
                        ui.label(format!(
                            "Layout check: {} thing(s) to look at below before you edit.",
                            warnings.len()
                        ));
                    }
                    ui.label(
                        "Next steps: look at Regions to see each area, then Compare your edited copy against the backup before flashing anything.",
                    );
                    ui.horizontal(|ui| {
                        if ui.small_button("Regions").clicked() {
                            self.tab = Tab::Regions;
                        }
                        if ui.small_button("Volumes").clicked() {
                            self.tab = Tab::Volumes;
                        }
                        if ui.small_button("Compare with backup").clicked() {
                            self.tab = Tab::Compare;
                        }
                        if ui.small_button("Learn the basics").clicked() {
                            self.tab = Tab::Learn;
                        }
                    });
                });

            if !protections.is_empty() {
                ui.add_space(10.0);
                egui::Frame::new()
                    .fill(BAD.gamma_multiply(0.16))
                    .corner_radius(9)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Protected platform — check before editing")
                                .strong()
                                .color(BAD),
                        );
                        for p in &protections {
                            ui.label(format!("• {p}"));
                        }
                        ui.label(
                            "This image appears to come from a protected platform (HP Sure Start / signed firmware): edits may be rejected or automatically reverted. Keep your verified backup.",
                        );
                    });
            }

            if !vendor_rows.is_empty() {
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Vendor BIOS info").strong().color(ui_kit::accent()));
                egui::Grid::new("vendor_info")
                    .num_columns(2)
                    .striped(true)
                    .spacing([14.0, 3.0])
                    .show(ui, |ui| {
                        for (k, v) in &vendor_rows {
                            ui.label(egui::RichText::new(k).strong());
                            ui.label(v);
                            ui.end_row();
                        }
                    });
            }

            if !protection_findings.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Locks & protections detected (detection only)")
                        .strong()
                        .color(ui_kit::accent()),
                );
                ui.label(
                    "BCF reports what it found and the legitimate owner route. It never reads secret values, generates codes, or removes locks/enrollment/persistence — detection and guidance is the ceiling here.",
                );
                for f in &protection_findings {
                    ui.add_space(4.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(egui::RichText::new(&f.title).strong().color(WARN));
                        ui.label(format!("Evidence: {}", f.evidence));
                        ui.label(&f.explanation);
                        ui.label(egui::RichText::new(&f.recovery).italics());
                    });
                }
            }

            if !regions.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Region map — hover to inspect, click to select")
                        .strong()
                        .color(ui_kit::accent()),
                );
                let clicked = ui_kit::region_bar(
                    ui,
                    size,
                    &regions,
                    self.selected_region,
                    &mut self.hovered_region,
                    self.appearance.motion,
                );
                if let Some(idx) = clicked {
                    self.selected_region = Some(idx);
                }
                let shown = self.hovered_region.or(self.selected_region);
                if let Some(idx) = shown {
                    if let Some((_, rname, start, rsize)) =
                        regions.iter().find(|(i, _, _, _)| *i == idx)
                    {
                        ui.horizontal_wrapped(|ui| {
                            let color = ui_kit::region_color(idx as usize);
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 5.0, color);
                            ui.label(egui::RichText::new(rname).strong());
                            ui.label(
                                egui::RichText::new(format!(
                                    "start 0x{start:08X} · {} · {:.1}%",
                                    firmware::format_size(*rsize),
                                    *rsize as f64 * 100.0 / size.max(1) as f64
                                ))
                                .size(11.0)
                                .color(MUTED),
                            );
                            if ui.small_button("Extract").clicked() {
                                self.selected_region = Some(idx);
                                self.tab = Tab::Regions;
                            }
                        });
                    }
                }
            }

            ui.add_space(10.0);
            egui::Grid::new("ov")
                .num_columns(2)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    kv(ui, "Size", &format!("{} ({size} bytes)", firmware::format_size(size)));
                    if let Some(b) = &bios_vendor {
                        kv(ui, "BIOS maker", b);
                    }
                    if let Some(v) = &vendor {
                        kv(ui, "Vendor hint", v);
                    }
                    if let Some(f) = &family {
                        kv(ui, "Family hint", f);
                    }
                    if let Some(v) = &version {
                        kv(ui, "Version hint", v);
                    }
                    if let Some(v) = &me_version {
                        kv(ui, "ME / TXE version", v);
                    }
                    if let Some(c) = &cse_manifest {
                        kv(ui, "CSME manifest", c);
                    }
                    if microcode_count > 0 {
                        kv(
                            ui,
                            "Microcode updates",
                            &format!("{microcode_count} (newest {microcode_latest})"),
                        );
                    }
                    kv(ui, "Regions", &regions.len().to_string());
                    kv(ui, "Volumes", &volumes.to_string());
                    kv(ui, "Files", &files.to_string());
                    kv(ui, "SHA-256", &sha);
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                if ui
                    .small_button("Copy SHA-256")
                    .on_hover_text("Put the full hash on the clipboard")
                    .clicked()
                {
                    self.copied("SHA-256", sha.clone(), ui.ctx());
                }
            });

            if !warnings.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Warnings").strong().color(BAD));
                for w in &warnings {
                    ui.label(format!("• {w}"));
                }
            }
            if !notes.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Notes").strong().color(ui_kit::accent()));
                for n in &notes {
                    ui.label(format!("• {n}"));
                }
            }

            let matches = devices::matching_size(size);
            if !matches.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Device families that use this chip size")
                        .strong()
                        .color(ui_kit::accent()),
                );
                ui.horizontal_wrapped(|ui| {
                    for d in matches.iter().take(8) {
                        egui::Frame::new()
                            .fill(ui.visuals().faint_bg_color)
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(9, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{} {}", d.vendor, d.family))
                                        .size(11.0)
                                        .strong(),
                                );
                                ui.label(
                                    egui::RichText::new(d.layout.label())
                                        .size(10.0)
                                        .color(MUTED),
                                );
                            });
                    }
                });
            }

            let chip_matches = chips::matching_size(size);
            if !chip_matches.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Flash chips that could hold this image")
                        .strong()
                        .color(ui_kit::accent()),
                );
                ui.horizontal_wrapped(|ui| {
                    for c in chip_matches.iter().take(6) {
                        egui::Frame::new()
                            .fill(ui.visuals().faint_bg_color)
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(9, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{} {}", c.vendor, c.part))
                                        .size(11.0)
                                        .strong(),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {} · {}",
                                        c.voltage, c.package, c.programmer
                                    ))
                                    .size(10.0)
                                    .color(MUTED),
                                );
                            });
                    }
                });
                ui.label(
                    egui::RichText::new(
                        "The same capacity can come from several makers. Check the marking on your chip.",
                    )
                    .italics()
                    .size(10.5)
                    .color(MUTED),
                );
            }

            ui.add_space(12.0);
            let mut do_save = false;
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.save_input)
                        .desired_width(520.0)
                        .hint_text("report path (.md)"),
                );
                self.ui_report_kind_picker(ui);
                if ui.button("Save report").clicked() {
                    do_save = true;
                }
                if ui
                    .button("Copy summary")
                    .on_hover_text("Copy the full report text to the clipboard")
                    .clicked()
                {
                    if let Some(img) = self.image.as_ref() {
                        let text = report::image_report(img);
                        self.copied("report", text, ui.ctx());
                    }
                }
            });
            if do_save {
                let kind = self.current_report_kind();
                let p = report_path_for(&self.save_input, kind);
                let text = report::image_report_kind(self.image.as_ref().unwrap(), kind);
                let bytes = text.into_bytes();
                self.save_bytes(&p, &bytes, "report");
            }
        });
    }

    fn ui_regions(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        let (size, regions, notes) = {
            let img = self.image.as_ref().unwrap();
            (
                img.size(),
                img.regions
                    .iter()
                    .map(|r| (r.index, r.name.clone(), r.start, r.size()))
                    .collect::<Vec<_>>(),
                img.notes.clone(),
            )
        };
        ui.heading("Regions");
        if regions.is_empty() {
            ui.label("No Intel flash descriptor was found, so there are no mapped regions. The whole file is treated as one BIOS area.");
            for n in &notes {
                ui.label(
                    egui::RichText::new(format!("• {n}"))
                        .size(11.0)
                        .color(MUTED),
                );
            }
            return;
        }
        ui.label(
            egui::RichText::new(
                "Each block below is a descriptor region. Hover the map to see sizes, click a block or row to select it.",
            )
            .size(12.0)
            .color(MUTED),
        );
        ui.add_space(6.0);

        let clicked = ui_kit::region_bar(
            ui,
            size,
            &regions,
            self.selected_region,
            &mut self.hovered_region,
            self.appearance.motion,
        );
        if let Some(idx) = clicked {
            self.selected_region = Some(idx);
        }
        let shown = self.selected_region;
        if let Some(idx) = shown {
            if let Some((_, rname, start, rsize)) = regions.iter().find(|(i, _, _, _)| *i == idx) {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(10)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let (dot, _) = ui
                                .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                dot.center(),
                                5.0,
                                ui_kit::region_color(idx as usize),
                            );
                            ui.label(egui::RichText::new(rname).strong().size(14.0));
                            ui.label(
                                egui::RichText::new(format!(
                                    "0x{start:08X} · {} · {:.1}% of the image",
                                    firmware::format_size(*rsize),
                                    *rsize as f64 * 100.0 / size.max(1) as f64
                                ))
                                .size(11.0)
                                .color(MUTED),
                            );
                        });
                    });
            }
        }

        ui.add_space(8.0);
        let mut extract: Option<usize> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("regions")
                .num_columns(5)
                .striped(true)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    for h in ["#", "Region", "Start", "Size", ""] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, r) in regions.iter().enumerate() {
                        let selected = self.selected_region == Some(r.0);
                        if ui.selectable_label(selected, r.0.to_string()).clicked() {
                            self.selected_region = Some(r.0);
                        }
                        if ui.selectable_label(selected, &r.1).clicked() {
                            self.selected_region = Some(r.0);
                        }
                        if ui
                            .selectable_label(selected, format!("0x{:08X}", r.2))
                            .clicked()
                        {
                            self.selected_region = Some(r.0);
                        }
                        ui.label(firmware::format_size(r.3));
                        if ui.button("Extract").clicked() {
                            extract = Some(i);
                        }
                        ui.end_row();
                    }
                });
        });
        if let Some(i) = extract {
            let payload = self.image.as_ref().and_then(|img| {
                let r = img.regions.get(i)?;
                Some((
                    img.path
                        .parent()
                        .unwrap_or(Path::new("."))
                        .join(r.file_name()),
                    firmware::extract_region(&img.data, r).to_vec(),
                    r.name.clone(),
                ))
            });
            if let Some((out, bytes, name)) = payload {
                self.save_bytes(&out, &bytes, &format!("{name} region"));
            }
        }
    }

    fn ui_volumes(&mut self, ui: &mut egui::Ui) {
        let Some(img) = &self.image else { return };
        ui.heading("UEFI firmware volumes");
        if img.volumes.is_empty() {
            ui.label("No UEFI firmware volumes were parsed. The image may be legacy, compressed with an unsupported format, or encrypted.");
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (vi, v) in img.volumes.iter().enumerate() {
                let title = format!(
                    "Volume {} · 0x{:08X} · {} · {} files · checksum {}{}",
                    vi + 1,
                    v.offset,
                    firmware::format_size(v.size),
                    v.files.len(),
                    if v.checksum_ok { "ok" } else { "bad" },
                    if v.compressed {
                        " · inside compressed data"
                    } else {
                        ""
                    }
                );
                egui::CollapsingHeader::new(title)
                    .id_salt(vi)
                    .show(ui, |ui| {
                        if v.compressed {
                            ui.label(
                                egui::RichText::new(
                                    "This volume was expanded from a compressed section. Its offsets are positions in the expanded data, not in the file on disk.",
                                )
                                .size(10.5)
                                .color(MUTED),
                            );
                        }
                        egui::Grid::new(("files", vi))
                            .num_columns(4)
                            .striped(true)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["Offset", "Type", "Size", "GUID / hint"] {
                                    ui.label(egui::RichText::new(h).strong());
                                }
                                ui.end_row();
                                for f in &v.files {
                                    ui.label(format!("0x{:08X}", f.offset));
                                    ui.label(f.type_name);
                                    ui.label(firmware::format_size(f.size));
                                    let name =
                                        f.name_hint.clone().unwrap_or_else(|| f.guid.clone());
                                    ui.label(name);
                                    ui.end_row();
                                }
                            });
                    });
            }
        });
    }

    fn ui_strings(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        let (all_strings, total) = {
            let img = self.image.as_ref().unwrap();
            (
                img.strings
                    .iter()
                    .map(|s| (s.offset, s.text.clone()))
                    .collect::<Vec<_>>(),
                img.strings.len(),
            )
        };
        ui.heading("Readable text");
        ui.label(
            egui::RichText::new(
                "Strings are extracted from the whole image. Filter them, then copy exactly what you need.",
            )
            .size(12.0)
            .color(MUTED),
        );
        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.add(
                egui::TextEdit::singleline(&mut self.string_filter)
                    .desired_width(320.0)
                    .hint_text("serial, version, vendor…"),
            );
            if !self.string_filter.is_empty() && ui.small_button("Clear").clicked() {
                self.string_filter.clear();
            }
        });
        let q = self.string_filter.trim().to_lowercase();
        let shown: Vec<(usize, String)> = all_strings
            .iter()
            .filter(|(_, text)| q.is_empty() || text.to_lowercase().contains(&q))
            .take(2000)
            .cloned()
            .collect();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{} of {total} strings shown{}",
                    shown.len(),
                    if shown.len() >= 2000 {
                        " (first 2000)"
                    } else {
                        ""
                    }
                ))
                .size(11.0)
                .color(MUTED),
            );
            if ui
                .small_button("Copy shown")
                .on_hover_text("Copy every visible string with its offset")
                .clicked()
            {
                let text = shown
                    .iter()
                    .map(|(off, s)| format!("0x{off:08X}  {s}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                self.copied("visible strings", text, ui.ctx());
            }
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("strings")
                .num_columns(3)
                .striped(true)
                .spacing([14.0, 2.0])
                .show(ui, |ui| {
                    for (off, text) in &shown {
                        ui.label(
                            egui::RichText::new(format!("0x{off:08X}"))
                                .monospace()
                                .size(11.0)
                                .color(MUTED),
                        );
                        ui.label(text);
                        if ui.small_button("Copy").clicked() {
                            self.copied("string", text.clone(), ui.ctx());
                        }
                        ui.end_row();
                    }
                    if shown.is_empty() {
                        ui.label("—");
                        ui.label("No matching text.");
                        ui.label("");
                        ui.end_row();
                    }
                });
        });
    }

    fn ui_compare(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        ui.heading("Compare two images");
        ui.label(
            egui::RichText::new(
                "Open a second file; BCF marks every block that differs on a map, then shows the bytes side by side.",
            )
            .size(12.0)
            .color(MUTED),
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.compare_input)
                    .desired_width(520.0)
                    .hint_text("/path/to/second.bin"),
            );
            if ui.button("Load").clicked() && !self.compare_input.trim().is_empty() {
                let p = PathBuf::from(self.compare_input.trim());
                self.open_compare(&p);
            }
            if ui.button("Browse…").clicked() {
                self.open_picker(PickFor::Compare);
            }
        });
        // Optional third image (Sprint O1): pairwise A–B / A–C / B–C counts.
        ui.horizontal(|ui| {
            ui.label("C (optional):");
            ui.add(
                egui::TextEdit::singleline(&mut self.compare_third_input)
                    .desired_width(460.0)
                    .hint_text("/path/to/third.bin"),
            );
            if ui.button("Load").clicked() && !self.compare_third_input.trim().is_empty() {
                let p = PathBuf::from(self.compare_third_input.trim());
                self.open_compare_third(&p);
            }
            if ui.button("Browse…").clicked() {
                self.open_picker(PickFor::CompareThird);
            }
            if self.compare_third_image.is_some() && ui.button("Clear C").clicked() {
                self.compare_third_image = None;
                self.compare_third_input.clear();
            }
        });
        if let (Some(a), Some(b), Some(c)) =
            (&self.image, &self.compare_image, &self.compare_third_image)
        {
            let tw = firmware::three_way(a, b, c);
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!(
                    "Three-way: A–B {} bytes differ · A–C {} · B–C {}",
                    tw.ab_changed, tw.ac_changed, tw.bc_changed
                ))
                .strong(),
            );
            if !tw.regions.is_empty() {
                egui::Grid::new("three_way_regions")
                    .num_columns(4)
                    .striped(true)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        for h in ["Region (from A)", "A–B", "A–C", "B–C"] {
                            ui.label(egui::RichText::new(h).strong());
                        }
                        ui.end_row();
                        for r in &tw.regions {
                            ui.label(&r.name);
                            ui.label(format!("{}", r.ab));
                            ui.label(format!("{}", r.ac));
                            ui.label(format!("{}", r.bc));
                            ui.end_row();
                        }
                    });
            }
            for line in &tw.lines {
                ui.label(egui::RichText::new(line).color(WARN));
            }
        }
        ui.add_space(8.0);
        let mut save_diff = false;
        let mut pick_block: Option<usize> = None;

        struct CompareInfo {
            header: String,
            changed: usize,
            total_blocks: usize,
            spans: Vec<ui_kit::DiffSpan>,
        }

        let info = match (&self.image, &self.compare_image, &self.diff) {
            (Some(a), Some(b), Some(diff)) => {
                let spans = diff
                    .blocks
                    .iter()
                    .map(|block| ui_kit::DiffSpan {
                        start: block.start,
                        len: block.len,
                        label: a
                            .region_at(block.start)
                            .map(|r| r.name.clone())
                            .unwrap_or_default(),
                    })
                    .collect::<Vec<_>>();
                Some(CompareInfo {
                    header: format!(
                        "A: {} ({})  vs  B: {} ({})",
                        a.display_name(),
                        firmware::format_size(a.size()),
                        b.display_name(),
                        firmware::format_size(b.size())
                    ),
                    changed: diff.changed,
                    total_blocks: diff.total_blocks,
                    spans,
                })
            }
            _ => None,
        };

        if let Some(info) = info {
            ui.label(egui::RichText::new(&info.header).strong());
            if info.changed == 0 {
                ui.label(
                    egui::RichText::new("The two files are identical.")
                        .color(GOOD)
                        .strong(),
                );
            } else {
                ui.label(
                    egui::RichText::new(format!(
                        "{} bytes differ across {} block(s) — click a mark to read the bytes.",
                        info.changed, info.total_blocks
                    ))
                    .color(WARN)
                    .strong(),
                );
                ui.add_space(6.0);
                let total = self.image.as_ref().map(|a| a.size()).unwrap_or(0);
                if let Some(idx) = ui_kit::diff_strip(
                    ui,
                    total,
                    &info.spans,
                    self.selected_block,
                    &mut self.hovered_block,
                    self.appearance.motion,
                ) {
                    pick_block = Some(idx);
                }
                let shown = self.hovered_block.or(self.selected_block);
                if let Some(idx) = shown {
                    if let Some(span) = info.spans.get(idx) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "\u{25B8} Block {} of {}",
                                    idx + 1,
                                    info.spans.len()
                                ))
                                .strong(),
                            );
                            ui.label(format!("0x{:08X}", span.start));
                            ui.label(format!("{} bytes", span.len));
                            if !span.label.is_empty() {
                                ui.label(egui::RichText::new(&span.label).color(ui_kit::accent()));
                            }
                        });
                        if let (Some(a), Some(b)) = (&self.image, &self.compare_image) {
                            let start = span.start.min(a.data.len()).min(b.data.len());
                            let len = span.len.min(64);
                            ui.add_space(2.0);
                            ui_kit::hex_compare(ui, &a.data, &b.data, start, len);
                        }
                    }
                } else {
                    ui.label(
                        egui::RichText::new(
                            "Pick a mark on the map, or a row in the table, to compare bytes.",
                        )
                        .size(10.5)
                        .color(MUTED),
                    );
                }

                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .id_salt("diff_table")
                    .max_height(300.0)
                    .show(ui, |ui| {
                        egui::Grid::new("diff")
                            .num_columns(3)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["Start", "Length", "Region"] {
                                    ui.label(egui::RichText::new(h).strong());
                                }
                                ui.end_row();
                                for (i, block) in info.spans.iter().enumerate() {
                                    let selected = self.selected_block == Some(i);
                                    if ui
                                        .selectable_label(
                                            selected,
                                            format!("0x{:08X}", block.start),
                                        )
                                        .clicked()
                                    {
                                        pick_block = Some(i);
                                    }
                                    ui.label(block.len.to_string());
                                    ui.label(if block.label.is_empty() {
                                        "-"
                                    } else {
                                        &block.label
                                    });
                                    ui.end_row();
                                }
                            });
                    });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                self.ui_report_kind_picker(ui);
                if ui.button("Save comparison report").clicked() {
                    save_diff = true;
                }
            });
        }
        if let Some(idx) = pick_block {
            self.selected_block = Some(idx);
        }
        if save_diff {
            let kind = self.current_report_kind();
            let ext = match kind {
                report::ReportKind::Markdown => "md",
                report::ReportKind::Html => "html",
            };
            let payload = match (&self.image, &self.compare_image, &self.diff) {
                (Some(a), Some(b), Some(diff)) => Some((
                    PathBuf::from(suggested_output(&a.path, "-compare")).with_extension(ext),
                    report::diff_report_kind(a, b, diff, kind),
                )),
                _ => None,
            };
            if let Some((p, text)) = payload {
                self.save_bytes(&p, text.as_bytes(), "comparison report");
            }
        }
    }

    fn ui_fix(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Fix");
            ui.label("Free, open versions of the repair jobs. Each one builds a NEW file; your original is untouched. Always keep a backup and compare before writing.");

            ui.add_space(10.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Management Engine cleanup").strong().color(ui_kit::accent()));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.me_mode, repair::MeMode::Disable, "Disable (HAP bit)");
                    ui.selectable_value(&mut self.me_mode, repair::MeMode::Erase, "Erase region");
                });
                ui.label(egui::RichText::new(self.me_mode.label()).italics().color(egui::Color32::GRAY));
                let (guidance, protected) = self
                    .image
                    .as_ref()
                    .map(|img| {
                        let version = img.me_version.clone().unwrap_or_default();
                        let protected = !img.protections.is_empty()
                            || img.warnings.iter().any(|w| w.contains("Protected platform"));
                        (
                            cse::service_guidance(
                                cse::major_of(&version),
                                &version,
                                protected,
                            ),
                            protected,
                        )
                    })
                    .unwrap_or_default();
                for line in &guidance {
                    ui.label(egui::RichText::new(line).size(11.0).color(WARN));
                }
                let gate = protected && self.me_mode == repair::MeMode::Erase && !self.ack_protected;
                if protected && self.me_mode == repair::MeMode::Erase {
                    ui.checkbox(&mut self.ack_protected, "I understand this protected platform may reject or revert a blanked ME region, and I have a verified backup");
                    if gate {
                        ui.label(
                            egui::RichText::new("ME erase is held until you tick the box above.")
                                .color(BAD)
                                .strong(),
                        );
                    }
                }
                if ui
                    .add_enabled(!gate, egui::Button::new("Build ME-cleaned image"))
                    .clicked()
                {
                    self.push_undo("ME/TXE cleanup");
                    let img = self.image.as_ref().unwrap();
                    let out = repair::clean_me(img, self.me_mode);
                    let msg = out.summary.clone();
                    self.last_repair = Some(out);
                    self.log(msg);
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Clear a forgotten BIOS password").strong().color(ui_kit::accent()));
                ui.horizontal(|ui| {
                    if ui.button("Scan for password areas").clicked() {
                        let hits = self
                            .image
                            .as_ref()
                            .map(repair::scan_passwords)
                            .unwrap_or_default();
                        self.log(format!("{} password marker(s) found.", hits.len()));
                        self.password_hits = hits;
                    }
                    if ui.button("Build password-cleared image").clicked() {
                        self.push_undo("Clear BIOS password/NVRAM");
                        let img = self.image.as_ref().unwrap();
                        let out = repair::clear_passwords(img);
                        let msg = out.summary.clone();
                        self.last_repair = Some(out);
                        self.log(msg);
                    }
                });
                if !self.password_hits.is_empty() {
                    ui.add_space(4.0);
                    ui.label(format!("{} marker(s) to review:", self.password_hits.len()));
                    for hit in self.password_hits.iter().take(40) {
                        ui.label(format!(
                            "  • 0x{:08X} — {} ({})",
                            hit.offset,
                            hit.marker,
                            if hit.utf16 { "wide text" } else { "plain text" }
                        ));
                    }
                    if self.password_hits.len() > 40 {
                        ui.label(format!("… and {} more.", self.password_hits.len() - 40));
                    }
                }
                ui.label(egui::RichText::new("Best-effort and vendor-dependent. Some machines keep the password in a separate chip this file does not contain.").italics().color(WARN));
            });

            self.ui_result(ui, "Last repair result", "repaired image");
        });
    }

    /// Shared result card: summary, byte changes, warnings and a save row.
    fn ui_result(&mut self, ui: &mut egui::Ui, heading: &str, what: &str) {
        let Some(out) = self.last_repair.as_ref() else {
            return;
        };
        ui.add_space(10.0);
        ui.separator();
        let changed = out.changed;
        {
            ui.label(
                egui::RichText::new(heading)
                    .strong()
                    .color(ui_kit::accent()),
            );
            ui.label(&out.summary);
            if !out.changes.is_empty() {
                ui.label(format!(
                    "{} byte(s) changed across {} edit(s):",
                    out.bytes_changed(),
                    out.changes.len()
                ));
                for c in out.changes.iter().take(60) {
                    ui.label(format!(
                        "  • 0x{:08X} (+{}) — {}",
                        c.offset, c.length, c.note
                    ));
                }
            }
            for w in &out.warnings {
                ui.label(egui::RichText::new(format!("⚠ {w}")).color(WARN));
            }
        }
        ui.add_space(6.0);
        let mut do_save = false;
        let mut do_pick = false;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.save_input)
                    .desired_width(500.0)
                    .hint_text("output path"),
            );
            if ui
                .add_enabled(changed, egui::Button::new(format!("Save {what}")))
                .clicked()
            {
                do_save = true;
            }
            if ui.button("Browse…").clicked() {
                do_pick = true;
            }
        });
        if do_pick {
            self.open_picker(PickFor::SaveOutput);
        }
        if do_save {
            let p = PathBuf::from(self.save_input.trim().to_string());
            let bytes = self
                .last_repair
                .as_ref()
                .map(|o| o.data.clone())
                .unwrap_or_default();
            self.save_bytes(&p, &bytes, what);
        }
        if !changed {
            ui.label(
                egui::RichText::new("Nothing changed, so there is nothing to save.")
                    .color(egui::Color32::GRAY),
            );
        }
    }

    // -----------------------------------------------------------------------
    // Home
    // -----------------------------------------------------------------------

    fn ui_home(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(i18n::t(self.lang(), "home.heading"))
                    .size(25.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(i18n::t(self.lang(), "home.sub"))
                .size(12.5)
                .color(MUTED),
            );
            ui.add_space(8.0);

            // Workspace session (Sprint N2): paths + hashes + notes only.
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new(i18n::t(self.lang(), "home.session")).strong().color(ui_kit::accent()));
                ui.label("Save which files are open (paths and SHA-256 hashes only — never firmware bytes), your notes, and the current screen, then restore it later in one click. Changed files are flagged on load.");
                ui.horizontal(|ui| {
                    if ui.button(i18n::t(self.lang(), "home.save_workspace")).clicked() {
                        self.open_picker(PickFor::SessionSave);
                    }
                    if ui.button(i18n::t(self.lang(), "home.load_workspace")).clicked() {
                        self.open_picker(PickFor::SessionLoad);
                    }
                    let undo = self.edit_stack.depth().0;
                    let redo = self.edit_stack.depth().1;
                    ui.label(
                        egui::RichText::new(format!("Undo steps available: {undo} · Redo: {redo}"))
                            .size(11.0)
                            .color(MUTED),
                    );
                });
                ui.add(
                    egui::TextEdit::multiline(&mut self.notes)
                        .desired_width(640.0)
                        .desired_rows(2)
                        .hint_text("Workspace notes (saved inside the session file)…"),
                );
            });
            ui.add_space(8.0);

            if let Some(img) = &self.image {
                let name = img.display_name();
                let id = img.identity();
                let size = firmware::format_size(img.size());
                egui::Frame::new()
                    .fill(ui_kit::accent().gamma_multiply(0.12))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Open now").strong().color(ui_kit::accent()));
                            ui.label(egui::RichText::new(format!("{name} · {id} · {size}")).size(12.0));
                            if ui.small_button("Overview").clicked() {
                                self.tab = Tab::Overview;
                            }
                            if ui.small_button("Regions").clicked() {
                                self.tab = Tab::Regions;
                            }
                        });
                    });
                ui.add_space(8.0);
            }

            let cards: [(Icon, &str, &str, Tab, Option<&str>); 8] = [
                (
                    Icon::Open,
                    "Open a firmware file",
                    "Drag a dump here, or browse for a .bin / .rom / .fd / .cap.",
                    Tab::Open,
                    Some("Ctrl O"),
                ),
                (
                    Icon::Box,
                    "Build stock firmware",
                    "Pull a raw image out of an OEM update EXE, capsule or cabinet.",
                    Tab::Stock,
                    None,
                ),
                (
                    Icon::Wrench,
                    "Repair the ME / TXE region",
                    "Disable, erase or replace the service-processor region.",
                    Tab::Fix,
                    None,
                ),
                (
                    Icon::Key,
                    "Clear a BIOS password or NVRAM",
                    "Build a copy with stored setup and password variables cleared.",
                    Tab::Fix,
                    None,
                ),
                (
                    Icon::Chip,
                    "Regions, EC and key tools",
                    "Replace a region, split EC from system BIOS, back up the Windows key.",
                    Tab::Tools,
                    None,
                ),
                (
                    Icon::Compare,
                    "Compare a backup",
                    "Check two reads, or a repair against the original, byte by byte.",
                    Tab::Compare,
                    None,
                ),
                (
                    Icon::Grid,
                    "Devices, chips and layouts",
                    "Search machine families, SPI chips, voltages and JEDEC IDs.",
                    Tab::Devices,
                    None,
                ),
                (
                    Icon::Book,
                    "Learn the basics",
                    "Short plain-language lessons and a glossary, all offline.",
                    Tab::Learn,
                    None,
                ),
            ];

            let has_image = self.image.is_some();
            let motion = self.appearance.motion;
            let gap = 10.0;
            let width = ((ui.available_width() - gap) / 2.0).clamp(260.0, 430.0);
            let mut go: Option<Tab> = None;
            let mut row: Vec<(Icon, &str, &str, Tab, Option<&str>)> = Vec::new();
            for card in cards {
                row.push(card);
                if row.len() == 2 {
                    ui.horizontal(|ui| {
                        for (icon, title, desc, target, shortcut) in row.drain(..) {
                            let enabled = !target.needs_image() || has_image;
                            if ui_kit::action_card(
                                ui, width, icon, title, desc, shortcut, enabled, motion,
                            ).clicked()
                            {
                                go = Some(target);
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
            }
            for (icon, title, desc, target, shortcut) in row {
                let enabled = !target.needs_image() || has_image;
                if ui_kit::action_card(ui, width, icon, title, desc, shortcut, enabled, motion)
                    .clicked()
                {
                    go = Some(target);
                }
            }
            if let Some(tab) = go {
                if tab.needs_image() && self.image.is_none() {
                    self.tab = Tab::Open;
                    self.toast("Open a firmware image first, then this screen is ready.");
                } else {
                    self.tab = tab;
                }
            }

            ui.add_space(10.0);
            const TIPS: [&str; 6] = [
                "Read the chip twice and compare both reads before you trust a backup.",
                "Ctrl+K jumps to any screen or action — no menu hunting.",
                "The region map is clickable: pick a region to see its start and size.",
                "Drag a vendor update file anywhere on the window to look inside it.",
                "Repairs always build a new file; the original stays exactly as it was.",
                "Press Ctrl+, for theme, text size and animation settings.",
            ];
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Tip").strong().color(WARN));
                    ui.label(TIPS[self.tip_index % TIPS.len()]);
                    if ui.small_button("Next").clicked() {
                        self.tip_index = self.tip_index.wrapping_add(1);
                    }
                });
            });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for (n, label) in [
                    (self.all_devices.len(), "machine families"),
                    (self.all_chips.len(), "flash chips"),
                    ((knowledge::ARTICLES.len() + self.user_article_count), "guide articles"),
                ] {
                    egui::Frame::new()
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(9, 5))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("{n} {label}"))
                                    .size(10.5)
                                    .color(MUTED),
                            );
                        });
                }
            });
        });
    }

    // -----------------------------------------------------------------------
    // Stock firmware builder
    // -----------------------------------------------------------------------

    fn ui_downloads(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Downloads");
            ui.label(
                "Optional online help: open the machine maker's support page, or download a file you link to. \
                 Everything here is OFF until you turn on Online features in Settings — while it is off, BCF makes no network calls at all.",
            );
            ui.add_space(8.0);

            if !self.online_settings.enabled() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Online features are disabled")
                            .strong()
                            .color(WARN),
                    );
                    ui.label(
                        "No network calls have been made. Turn on Online features in Settings (Ctrl+,) to use vendor pages and downloads. \
                         When enabled, BCF contacts only these hosts:",
                    );
                    for host in online::CONTACTED_HOSTS {
                        ui.label(format!("• {host}"));
                    }
                    if ui.button("Open Settings").clicked() {
                        self.settings_open = true;
                    }
                });
                return;
            }

            let mut open_url: Option<String> = None;

            // Watcher-found file action card.
            if let Some(path) = self.watch_pending.clone() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "New firmware-like file: {}",
                            path.display()
                        ))
                        .strong()
                        .color(ui_kit::accent()),
                    );
                    ui.label("The folder watcher (Settings → Online features) spotted this file. Nothing was executed or imported — choose what to do with it:");
                    ui.horizontal(|ui| {
                        if ui.button("Open in Inspector").clicked() {
                            self.open_dropped(&path);
                            self.watch_pending = None;
                        }
                        if ui.button("Open in Stock Builder").clicked() {
                            match std::fs::read(&path) {
                                Ok(bytes) => {
                                    self.load_stock(&path, bytes);
                                    self.watch_pending = None;
                                }
                                Err(e) => self.log(format!("Could not read {}: {e}", path.display())),
                            }
                        }
                        if ui.button("Dismiss").clicked() {
                            self.watch_pending = None;
                        }
                    });
                });
                ui.add_space(8.0);
            }

            // Vendor support pages (browser opens only).
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Vendor support pages").strong().color(ui_kit::accent()));
                ui.label("These open the maker's page in your browser. BCF adds nothing to the visit except the page address.");
                let pages_ok = self.online_settings.can_open_vendor_pages();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.hp_input)
                            .desired_width(180.0)
                            .hint_text("HP SoftPaq, e.g. sp53595"),
                    );
                    if ui
                        .add_enabled(pages_ok, egui::Button::new("HP SoftPaq download"))
                        .clicked()
                    {
                        match online::hp_softpaq_url(&self.hp_input) {
                            Some(u) => open_url = Some(u),
                            None => self.toast("Type a SoftPaq number like sp53595 first."),
                        }
                    }
                    if ui
                        .add_enabled(pages_ok, egui::Button::new("HP drivers"))
                        .clicked()
                    {
                        open_url = Some(online::HP_SUPPORT_URL.to_string());
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.dell_input)
                            .desired_width(180.0)
                            .hint_text("Dell driver ID, e.g. 7WNJX"),
                    );
                    if ui
                        .add_enabled(pages_ok, egui::Button::new("Dell driver page"))
                        .clicked()
                    {
                        match online::dell_driver_url(&self.dell_input) {
                            Some(u) => open_url = Some(u),
                            None => self.toast("Type a Dell driver ID like 7WNJX first."),
                        }
                    }
                    if ui
                        .add_enabled(pages_ok, egui::Button::new("Dell drivers"))
                        .clicked()
                    {
                        open_url = Some(online::DELL_SUPPORT_URL.to_string());
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(pages_ok, egui::Button::new("Lenovo PC Support"))
                        .clicked()
                    {
                        open_url = Some(online::LENOVO_SUPPORT_URL.to_string());
                    }
                    if ui
                        .add_enabled(pages_ok, egui::Button::new("Samsung downloads"))
                        .clicked()
                    {
                        open_url = Some(online::SAMSUNG_SUPPORT_URL.to_string());
                    }
                    if ui
                        .add_enabled(pages_ok, egui::Button::new("Apple downloads"))
                        .clicked()
                    {
                        open_url = Some(online::APPLE_SUPPORT_URL.to_string());
                    }
                });
                if !pages_ok {
                    ui.label(
                        egui::RichText::new("Vendor pages are turned off in Settings → Online features.")
                            .color(MUTED),
                    );
                }
            });

            ui.add_space(8.0);
            // Microsoft Update Catalog: search page in the browser (BCF does
            // not scrape the catalog service behind its web page).
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Microsoft Update Catalog")
                        .strong()
                        .color(ui_kit::accent()),
                );
                ui.label("BCF opens the catalog's public search page in your browser (the catalog's download service needs a browser session, and BCF won't scrape around it). Copy the download link from the catalog page into the box below.");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.catalog_input)
                            .desired_width(280.0)
                            .hint_text("search, e.g. Intel Management Engine 16.1"),
                    );
                    if ui
                        .add_enabled(
                            self.online_settings.can_use_catalog(),
                            egui::Button::new("Open catalog search"),
                        )
                        .clicked()
                    {
                        open_url = Some(online::microsoft_catalog_url(&self.catalog_input));
                    }
                });
            });

            ui.add_space(8.0);
            // Direct download manager.
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Download a file link")
                        .strong()
                        .color(ui_kit::accent()),
                );
                ui.label("Paste an https:// link (from a vendor page or the catalog), choose where to save it, then Download. BCF shows the SHA-256 afterwards so you can check it against the maker's published hash. The file is never run automatically.");
                ui.add(
                    egui::TextEdit::singleline(&mut self.download_url_input)
                        .desired_width(560.0)
                        .hint_text("https://… download link"),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.download_dest_input)
                            .desired_width(420.0)
                            .hint_text("where to save (new folder/file name)"),
                    );
                    if ui.button("Browse…").clicked() {
                        self.open_picker(PickFor::DownloadDest);
                    }
                });
                ui.horizontal(|ui| {
                    let label = if self.online_downloading {
                        format!(
                            "Downloading… {} so far",
                            firmware::format_size(self.online_progress as usize)
                        )
                    } else {
                        "Download".to_string()
                    };
                    let ctx = ui.ctx().clone();
                    if ui
                        .add_enabled(
                            !self.online_downloading && self.online_settings.can_download(),
                            egui::Button::new(label),
                        )
                        .clicked()
                    {
                        self.start_download(&ctx);
                    }
                    if !self.online_settings.can_download() {
                        ui.label(
                            egui::RichText::new("Downloads are turned off in Settings.")
                                .color(MUTED),
                        );
                    }
                });
                if let Some((dest, sha)) = self.download_result.clone() {
                    ui.add_space(4.0);
                    ui.label(format!("Saved: {}", dest.display()));
                    ui.label(
                        egui::RichText::new(format!("SHA-256: {sha}"))
                            .strong()
                            .color(GOOD),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Open in Stock Builder").clicked() {
                            match std::fs::read(&dest) {
                                Ok(bytes) => self.load_stock(&dest, bytes),
                                Err(e) => {
                                    self.log(format!("Could not read {}: {e}", dest.display()))
                                }
                            }
                        }
                        if ui.button("Open in Inspector").clicked() {
                            self.open_dropped(&dest);
                        }
                    });
                }
            });

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(online::HOSTS_DISCLOSURE)
                    .size(11.0)
                    .color(MUTED),
            );

            if let Some(url) = open_url {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        });
    }

    fn ui_stock(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Create stock firmware");
            ui.label(
                "Open a vendor update package (.exe, .cab, .cap, .bin) and BCF looks inside it for a raw firmware image or capsule. \
                 It never runs the executable.",
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.stock_input)
                        .desired_width(520.0)
                        .hint_text("path to an OEM update package"),
                );
                if ui.button("Scan package").clicked() && !self.stock_input.trim().is_empty() {
                    let p = PathBuf::from(self.stock_input.trim());
                    match std::fs::read(&p) {
                        Ok(bytes) => self.load_stock(&p, bytes),
                        Err(e) => self.log(format!("Could not read {}: {e}", p.display())),
                    }
                }
                if ui.button("Browse…").clicked() {
                    self.open_picker(PickFor::Stock);
                }
            });

            let meta = self.stock_source.as_ref().map(|(n, d)| (n.clone(), d.len()));
            if let Some((name, size)) = meta {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!("Package: {name} · {}", firmware::format_size(size)))
                        .strong(),
                );
                ui.label(
                    egui::RichText::new(
                        "Choose a candidate, then save it or open it in BCF. A raw dump is usually the largest candidate with a descriptor or firmware volume.",
                    )
                    .italics()
                    .color(egui::Color32::GRAY),
                );
                if !self.cab_files.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Files unpacked from the cabinet (MSZIP/stored)")
                                .strong()
                                .color(ui_kit::accent()),
                        );
                        ui.label(
                            "Decoded offline from the cabinet in this package. Nothing was executed. Save a file, then open it here to inspect it."
                                .to_string(),
                        );
                        let mut cab_save: Option<usize> = None;
                        for (i, (name, data)) in self.cab_files.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("{name} · {}", firmware::format_size(data.len())));
                                if ui.small_button("Save file").clicked() {
                                    cab_save = Some(i);
                                }
                            });
                        }
                        if let Some(i) = cab_save {
                            let (name, data) = self.cab_files[i].clone();
                            let safe: String = name
                                .chars()
                                .map(|c| if c == '/' || c == '\\' { '_' } else { c })
                                .collect();
                            let target = PathBuf::from(self.stock_save.trim())
                                .parent()
                                .map(|p| p.join(&safe))
                                .unwrap_or_else(|| PathBuf::from(safe));
                            self.save_bytes(&target.clone(), &data, "cabinet file");
                        }
                    });
                }

                ui.add_space(4.0);

                if !self.stock_guard_scripts.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Intel BIOS Guard script (read-only listing)")
                                .strong()
                                .color(ui_kit::accent()),
                        );
                        ui.label("Decoded from the PFAT script component(s) in this package. This view is read-only: BCF never edits or re-signs a BIOS Guard script, and parameter words are shown exactly as stored.");
                        for script in self.stock_guard_scripts.clone() {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(format!(
                                "{} · 0x{:08X} · {} · {}",
                                script.component_name,
                                script.offset,
                                firmware::format_size(script.len),
                                script.note
                            )).strong());
                            if script.decoded {
                                for op in script.ops.iter().take(200) {
                                    let params = op
                                        .params
                                        .iter()
                                        .map(|p| format!("0x{p:08X}"))
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    ui.label(format!(
                                        "  0x{:08X}: {} params=[{}]",
                                        op.offset,
                                        op.mnemonic(),
                                        params
                                    ));
                                }
                                if script.ops.len() > 200 {
                                    ui.label(format!("… and {} more command(s).", script.ops.len() - 200));
                                }
                            } else {
                                ui.label(
                                    egui::RichText::new("Script not decoded — showing the raw bytes instead:").color(WARN),
                                );
                                if let Some((_, data)) = &self.stock_source {
                                    let end = (script.offset + 512).min(data.len());
                                    if script.offset < end {
                                        ui_kit::hex_dump(ui, &data[script.offset..end], script.offset);
                                    }
                                }
                            }
                        }
                    });
                }

                if self.stock_blobs.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "No raw firmware was found. The package is probably compressed — unpack it with the vendor tool or a cabinet extractor, then scan the files inside.",
                        )
                        .color(WARN),
                    );
                } else {
                    let count = self.stock_blobs.len();
                    self.stock_selected = self.stock_selected.min(count - 1);
                    ui.label(
                        egui::RichText::new(format!(
                            "{count} candidate(s) found. Pick the one that looks like a full chip image:"
                        ))
                        .size(11.0)
                        .color(MUTED),
                    );
                    egui::ScrollArea::vertical()
                        .id_salt("stock_list")
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for (i, b) in self.stock_blobs.iter().enumerate() {
                                let selected = self.stock_selected == i;
                                let text = egui::RichText::new(format!(
                                    "{}   ·   0x{:08X}   ·   {}   —   {}",
                                    b.kind,
                                    b.offset,
                                    firmware::format_size(b.len),
                                    b.detail
                                ))
                                .size(11.5);
                                let width = ui.available_width().min(760.0);
                                if ui
                                    .add(
                                        egui::Button::selectable(selected, text)
                                            .min_size(egui::vec2(width, 30.0)),
                                    )
                                    .clicked()
                                {
                                    self.stock_selected = i;
                                }
                            }
                        });

                    if let Some(b) = self.stock_blobs.get(self.stock_selected) {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "Selected: {} at 0x{:08X} ({})",
                                b.kind,
                                b.offset,
                                firmware::format_size(b.len)
                            ))
                            .color(ui_kit::accent()),
                        );
                    }

                    ui.add_space(6.0);
                    let mut do_save = false;
                    let mut do_open = false;
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.stock_save)
                                .desired_width(420.0)
                                .hint_text("where to save the raw image"),
                        );
                        if ui.button("Save selected image").clicked() {
                            do_save = true;
                        }
                        if ui.button("Open selected in BCF").clicked() {
                            do_open = true;
                        }
                    });
                    let picked = self.stock_blobs.get(self.stock_selected).cloned();
                    if let Some(b) = picked {
                        if do_save {
                            let bytes = self
                                .stock_source
                                .as_ref()
                                .map(|(_, data)| toolkit::extract_blob(data, &b));
                            if let Some(bytes) = bytes {
                                let p = PathBuf::from(self.stock_save.trim());
                                self.save_bytes(&p, &bytes, "raw firmware image");
                            }
                        }
                        if do_open {
                            let bytes = self
                                .stock_source
                                .as_ref()
                                .map(|(_, data)| toolkit::extract_blob(data, &b));
                            if let Some(bytes) = bytes {
                                let name = format!("stock-0x{:08X}.bin", b.offset);
                                self.open_bytes(Path::new(&name), bytes);
                            }
                        }
                    }
                }
            } else {
                ui.add_space(10.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(egui::RichText::new("How to use it").strong().color(ui_kit::accent()));
                    ui.label("1. Download the update file from the machine maker's support page.");
                    ui.label("2. Drag the file onto the BCF window, or use Browse above.");
                    ui.label("3. Pick the raw image candidate, save it, then open it on the Overview screen.");
                    ui.label(
                        egui::RichText::new(
                            "Some packages are compressed or encrypted. If BCF finds nothing, unpack the package first; encrypted vendor payloads need the vendor's own extractor.",
                        )
                        .color(WARN),
                    );
                });
            }
        });
    }

    // -----------------------------------------------------------------------
    // Create / edit
    // -----------------------------------------------------------------------

    fn ui_create(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Create and edit a copy");
            ui.label(
                "These tools build a NEW image. They never write to the file you opened or to a chip.",
            );

            let regions: Vec<(u8, String, usize)> = self
                .image
                .as_ref()
                .map(|img| {
                    img.regions
                        .iter()
                        .map(|r| (r.index, r.name.clone(), r.size()))
                        .collect()
                })
                .unwrap_or_default();
            let capsule = self.image.as_ref().and_then(|img| img.capsule);
            let img_size = self.image.as_ref().map(|img| img.size()).unwrap_or(0);

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Network MAC address").strong().color(ui_kit::accent()));
                ui.label("Write a MAC into the GbE region. Use only an address assigned to the machine's owner.");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.mac_input)
                            .desired_width(220.0)
                            .hint_text("AA:BB:CC:DD:EE:FF"),
                    );
                    if ui.button("Set MAC address").clicked() {
                        if let Some(mac) = edit::parse_mac(&self.mac_input) {
                            let out = self.image.as_ref().map(|img| edit::set_mac(img, mac));
                            if let Some(out) = out {
                                let msg = out.summary.clone();
                                self.last_repair = Some(out);
                                self.log(msg);
                            }
                        } else {
                            self.log("That is not a MAC address. Use six pairs of hex digits.");
                        }
                    }
                });
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Replace text in place").strong().color(ui_kit::accent()));
                ui.label("For serials and short identity values. The replacement must be the same length or shorter; the image keeps its size.");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.find_input)
                            .desired_width(220.0)
                            .hint_text("text to find"),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.replace_input)
                            .desired_width(220.0)
                            .hint_text("new text"),
                    );
                    if ui.button("Replace text").clicked() {
                        self.push_undo("Text replace");
                        let out = self.image.as_ref().map(|img| {
                            edit::replace_text(img, &self.find_input, &self.replace_input)
                        });
                        if let Some(out) = out {
                            let msg = out.summary.clone();
                            self.last_repair = Some(out);
                            self.log(msg);
                        }
                    }
                });
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Import or replace a region").strong().color(ui_kit::accent()));
                ui.label("Put a raw region, or the matching region from another image, back into this one.");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Region")
                        .selected_text(
                            regions
                                .iter()
                                .find(|(i, _, _)| *i == self.import_index)
                                .map(|(_, n, _)| n.clone())
                                .unwrap_or_else(|| format!("Region {}", self.import_index)),
                        )
                        .show_ui(ui, |ui| {
                            for (i, name, size) in &regions {
                                ui.selectable_value(
                                    &mut self.import_index,
                                    *i,
                                    format!("{} — {}", name, firmware::format_size(*size)),
                                );
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.import_input)
                            .desired_width(340.0)
                            .hint_text("donor file: raw region or full image"),
                    );
                    if ui.button("Replace region").clicked() {
                        self.push_undo("Replace region");
                        let p = PathBuf::from(self.import_input.trim());
                        match std::fs::read(&p) {
                            Ok(bytes) => {
                                let index = self.import_index;
                                let out = self
                                    .image
                                    .as_ref()
                                    .map(|img| toolkit::replace_region(img, index, &bytes));
                                if let Some(out) = out {
                                    let msg = out.summary.clone();
                                    self.last_repair = Some(out);
                                    self.log(msg);
                                }
                            }
                            Err(e) => self.log(format!("Could not read {}: {e}", p.display())),
                        }
                    }
                    if ui.button("Browse…").clicked() {
                        self.open_picker(PickFor::ImportRegion);
                    }
                });
                if regions.is_empty() {
                    ui.label(egui::RichText::new("This image has no mapped regions; use the BIOS region tools in Tools.").color(WARN));
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Resize / pad to a chip size").strong().color(ui_kit::accent()));
                ui.label(format!("This image is {}. Growing pads with 0xFF; shrinking removes bytes from the end.", firmware::format_size(img_size)));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pad_input)
                            .desired_width(120.0)
                            .hint_text("size in MB"),
                    );
                    if ui.button("Resize").clicked() {
                        self.push_undo("Resize image");
                        if let Ok(mb) = self.pad_input.trim().parse::<usize>() {
                            let out = self.image.as_ref().map(|img| edit::pad_to(img, mb * 1024 * 1024));
                            if let Some(out) = out {
                                let msg = out.summary.clone();
                                self.last_repair = Some(out);
                                self.log(msg);
                            }
                        } else {
                            self.log("Enter a size in megabytes, for example 16.");
                        }
                    }
                    for mb in [1usize, 2, 4, 8, 16, 32] {
                        if ui.small_button(format!("{mb} MB")).clicked() {
                            self.push_undo("Resize image");
                            self.pad_input = mb.to_string();
                            let out = self.image.as_ref().map(|img| edit::pad_to(img, mb * 1024 * 1024));
                            if let Some(out) = out {
                                let msg = out.summary.clone();
                                self.last_repair = Some(out);
                                self.log(msg);
                            }
                        }
                    }
                });
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Checksums and capsule").strong().color(ui_kit::accent()));
                ui.horizontal(|ui| {
                    if ui.button("Rebuild firmware-volume checksums").clicked() {
                        let out = self.image.as_ref().map(edit::fix_fv_checksums);
                        if let Some(out) = out {
                            let msg = out.summary.clone();
                            self.last_repair = Some(out);
                            self.log(msg);
                        }
                    }
                    if capsule.is_some() && ui.button("Extract capsule payload").clicked() {
                        let payload = self.image.as_ref().and_then(edit::capsule_payload);
                        if let Some(payload) = payload {
                            let out = self
                                .image
                                .as_ref()
                                .map(|img| suggested_output(&img.path, "-payload"))
                                .unwrap_or_else(|| "capsule-payload.bin".to_string());
                            self.save_bytes(&PathBuf::from(out), &payload, "capsule payload");
                        }
                    }
                });
                match capsule {
                    Some((start, len)) => {
                        ui.label(format!("Capsule at 0x{start:08X}, {} bytes.", len));
                    }
                    None => {
                        ui.label("No UEFI capsule header was found.");
                    }
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("New blank image or split dump").strong().color(ui_kit::accent()));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.blank_input)
                            .desired_width(80.0)
                            .hint_text("MB"),
                    );
                    if ui.button("Create blank image").clicked() {
                        if let Ok(mb) = self.blank_input.trim().parse::<usize>() {
                            let bytes = edit::blank_image(mb * 1024 * 1024);
                            self.open_bytes(Path::new("blank.bin"), bytes);
                        } else {
                            self.log("Enter a size in megabytes for the blank image.");
                        }
                    }
                    if ui.button("Split current dump into two halves").clicked() {
                        let halves = self.image.as_ref().and_then(|img| {
                            edit::split_halves(&img.data).map(|(a, b)| {
                                (
                                    a,
                                    b,
                                    suggested_output(&img.path, "-half1"),
                                    suggested_output(&img.path, "-half2"),
                                )
                            })
                        });
                        if let Some((a, b, p1, p2)) = halves {
                            self.save_bytes(&PathBuf::from(p1), &a, "first half");
                            self.save_bytes(&PathBuf::from(p2), &b, "second half");
                        } else {
                            self.log("The image has an odd size, so it cannot be split into equal halves.");
                        }
                    }
                });
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Two-chip boards (region-aware)").strong().color(ui_kit::accent()));
                ui.label("Split at a descriptor-region boundary instead of equal halves, save one file per region, or join two chip files back together. Every output is a new file.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Split into two chips by region").clicked() {
                        let parts = self.image.as_ref().and_then(edit::split_dual_chip);
                        match parts {
                            Some((a, b, at)) => {
                                let (p1, p2) = self
                                    .image
                                    .as_ref()
                                    .map(|img| {
                                        (
                                            suggested_output(&img.path, "-chip1"),
                                            suggested_output(&img.path, "-chip2"),
                                        )
                                    })
                                    .unwrap_or_default();
                                self.log(format!("Splitting at region boundary 0x{at:08X}."));
                                self.save_bytes(&PathBuf::from(p1), &a, "first chip");
                                self.save_bytes(&PathBuf::from(p2), &b, "second chip");
                            }
                            None => self.log("This image has no mapped regions to split by region.".to_string()),
                        }
                    }
                    if ui.button("Split into per-region files").clicked() {
                        let parts = self.image.as_ref().map(edit::split_by_regions).unwrap_or_default();
                        if parts.is_empty() {
                            self.log("No mapped regions to split out.".to_string());
                        } else {
                            let parent = self
                                .image
                                .as_ref()
                                .and_then(|img| img.path.parent().map(|p| p.to_path_buf()))
                                .unwrap_or_else(|| PathBuf::from("."));
                            let count = parts.len();
                            for (name, data) in &parts {
                                self.save_bytes(&parent.join(name), data, "region file");
                            }
                            self.log(format!("Saved {count} region file(s)."));
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.combine_a_input).desired_width(240.0).hint_text("chip 1 file (starts with descriptor)"));
                    ui.add(egui::TextEdit::singleline(&mut self.combine_b_input).desired_width(240.0).hint_text("chip 2 file"));
                    if ui.button("Combine two chips").clicked() {
                        let pa = PathBuf::from(self.combine_a_input.trim().to_string());
                        let pb = PathBuf::from(self.combine_b_input.trim().to_string());
                        match (std::fs::read(&pa), std::fs::read(&pb)) {
                            (Ok(a), Ok(b)) => {
                                let out = edit::combine_two_chips(&a, &b);
                                let msg = out.summary.clone();
                                self.last_repair = Some(out);
                                self.log(msg);
                            }
                            (Err(e), _) => self.log(format!("Could not read {}: {e}", pa.display())),
                            (_, Err(e)) => self.log(format!("Could not read {}: {e}", pb.display())),
                        }
                    }
                });
            });

            self.ui_result(ui, "Last created image", "edited image");
        });
    }

    // -----------------------------------------------------------------------
    // Tools: ME, EC, NVRAM, keys, identity
    // -----------------------------------------------------------------------

    fn ui_tools(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Repair and extract tools");

            ui.add_space(6.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("ME / TXE region").strong().color(ui_kit::accent()));
                ui.label("Inspect the Intel Management Engine or TXE partition table, then replace the whole region with a donor from a matching machine.");
                if ui.button("Inspect ME / TXE region").clicked() {
                    self.me_info = self.image.as_ref().and_then(toolkit::analyze_me);
                    self.cse_manifest_full = self
                        .image
                        .as_ref()
                        .and_then(|img| cse::parse_file(&img.data));
                    let message = match &self.me_info {
                        Some(me) => {
                            let v = me
                                .version
                                .clone()
                                .unwrap_or_else(|| "unknown version".to_string());
                            format!("ME/TXE region at 0x{:08X}, version {v}.", me.start)
                        }
                        None => "No ME/TXE region or FPT header was found.".to_string(),
                    };
                    self.log(message);
                }
                if let Some(me) = &self.me_info {
                    ui.add_space(4.0);
                    ui.label(format!(
                        "Region 0x{:08X}–0x{:08X} · FPT at {} (header {} B) · {} partition(s)",
                        me.start,
                        me.end,
                        me.fpt_offset.map(|o| format!("0x{o:08X}")).unwrap_or_else(|| "not found".to_string()),
                        me.header_len,
                        me.entries.len()
                    ));
                    ui.label(format!(
                        "Version: {} · SKU: {} · header checksum: {}",
                        me.version.clone().unwrap_or_else(|| "unknown".to_string()),
                        me.sku.clone().unwrap_or_else(|| "unknown".to_string()),
                        match me.checksum_ok {
                            Some(true) => "ok",
                            Some(false) => "bad",
                            None => "not checked",
                        }
                    ));
                    if me.manifest_offset.is_some() || me.cse_generation.is_some() {
                        ui.label(
                            egui::RichText::new(format!(
                                "CSME manifest: {} · platform {} · built {} · SVN {} · at {}",
                                me.cse_generation.clone().unwrap_or_else(|| "unknown".to_string()),
                                me.cse_platform.clone().unwrap_or_else(|| "unknown".to_string()),
                                me.cse_date.clone().unwrap_or_else(|| "unknown".to_string()),
                                me.cse_svn.map(|v| v.to_string()).unwrap_or_else(|| "unknown".to_string()),
                                me.manifest_offset.map(|o| format!("0x{o:08X}")).unwrap_or_else(|| "unknown".to_string()),
                            ))
                            .color(ui_kit::accent()),
                        );
                    }
                    if let Some(manifest) = &self.cse_manifest_full {
                        ui.label(
                            egui::RichText::new(format!(
                                "Marketing name: {}",
                                manifest.marketing_label(&self.cse_db)
                            ))
                            .color(ui_kit::accent()),
                        );
                    }
                    if let Some(img) = &self.image {
                        let layouts = cse::layout_signatures(&img.data, 0);
                        for (off, what) in layouts.iter().take(4) {
                            ui.label(format!("Layout signature at 0x{off:08X}: {what}"));
                        }
                        let modules = cse::list_modules(&img.data, 0);
                        if !modules.is_empty() && modules.len() != me.entries.len() {
                            ui.label(format!(
                                "CSE module list (standalone parse): {} module(s) — FTPR/NISP/MFS-class partitions are listed in the table below.",
                                modules.len()
                            ));
                        }
                    }
                    if !me.entries.is_empty() {
                        let mut save_module: Option<usize> = None;
                        egui::Grid::new("fpt").num_columns(5).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                            for h in ["Name", "Owner", "Offset", "Size", ""] {
                                ui.label(egui::RichText::new(h).strong());
                            }
                            ui.end_row();
                            for (idx, e) in me.entries.iter().take(40).enumerate() {
                                ui.label(&e.name);
                                ui.label(&e.owner);
                                ui.label(format!("0x{:08X}", e.offset));
                                ui.label(firmware::format_size(e.len));
                                if ui.small_button("Save module").clicked() {
                                    save_module = Some(idx);
                                }
                                ui.end_row();
                            }
                        });
                        if let Some(idx) = save_module {
                            if let (Some(entry), Some(img)) =
                                (me.entries.get(idx), self.image.as_ref())
                            {
                                let entry = entry.clone();
                                let bytes = toolkit::extract_fpt_entry(img, &entry);
                                let safe: String = entry
                                    .name
                                    .chars()
                                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                                    .collect();
                                let out = suggested_output(
                                    &img.path,
                                    &format!("-module-{safe}"),
                                );
                                self.save_bytes(
                                    &PathBuf::from(out),
                                    &bytes,
                                    "CSE module (read-only extraction)",
                                );
                                self.log(
                                    "Module extracted as-is — BCF does not rebuild or re-sign CSE modules."
                                        .to_string(),
                                );
                            }
                        }
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button("List companion components (PMC / GSC / PCHC)")
                            .clicked()
                        {
                            self.companions = self
                                .image
                                .as_ref()
                                .map(toolkit::companion_components)
                                .unwrap_or_default();
                            self.log(format!(
                                "{} companion component(s) found.",
                                self.companions.len()
                            ));
                        }
                    });
                    for c in self.companions.clone() {
                        ui.label(format!(
                            "• {} — 0x{:08X} · {} · {}{}",
                            c.name,
                            c.offset,
                            firmware::format_size(c.len),
                            c.source,
                            c.version
                                .map(|v| format!(" · version {v}"))
                                .unwrap_or_default()
                        ));
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Region to replace")
                        .selected_text(match self.donor_region {
                            0 => "Descriptor",
                            1 => "BIOS",
                            2 => "ME / TXE",
                            3 => "GbE",
                            7 => "Embedded controller",
                            _ => "Other region",
                        })
                        .show_ui(ui, |ui| {
                            for (i, name) in [
                                (0u8, "Descriptor"),
                                (1, "BIOS"),
                                (2, "ME / TXE"),
                                (3, "GbE"),
                                (7, "Embedded controller"),
                            ] {
                                ui.selectable_value(&mut self.donor_region, i, name);
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.donor_input)
                            .desired_width(360.0)
                            .hint_text("donor image or raw region"),
                    );
                    if ui.button("Replace region").clicked() {
                        let p = PathBuf::from(self.donor_input.trim());
                        match std::fs::read(&p) {
                            Ok(bytes) => {
                                let index = self.donor_region;
                                let out = self
                                    .image
                                    .as_ref()
                                    .map(|img| toolkit::replace_region(img, index, &bytes));
                                if let Some(out) = out {
                                    let msg = out.summary.clone();
                                    self.last_repair = Some(out);
                                    self.log(msg);
                                }
                            }
                            Err(e) => self.log(format!("Could not read {}: {e}", p.display())),
                        }
                    }
                    if ui.button("Browse…").clicked() {
                        self.open_picker(PickFor::Donor);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Rebuild descriptor from donor file above").clicked() {
                        let p = PathBuf::from(self.donor_input.trim());
                        match std::fs::read(&p) {
                            Ok(bytes) => {
                                let out = self
                                    .image
                                    .as_ref()
                                    .map(|img| edit::rebuild_descriptor(img, &bytes));
                                if let Some(out) = out {
                                    let msg = out.summary.clone();
                                    self.last_repair = Some(out);
                                    self.log(msg);
                                }
                            }
                            Err(e) => self.log(format!("Could not read {}: {e}", p.display())),
                        }
                    }
                    ui.label("Copies the donor's flash descriptor into a new file — same-board backups only.");
                });
                ui.label(
                    egui::RichText::new(
                        "A clean ME region must match the chipset, SKU and version family. This is the same matching job a paid tool does from its private region library; BCF does not ship vendor data, so you supply the donor.",
                    )
                    .italics()
                    .color(WARN),
                );
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("PCI option ROMs").strong().color(ui_kit::accent()));
                ui.label("Scan the BIOS region for legacy PCI expansion ROMs (55 AA signature + PCIR header): vendor/device IDs, class code, size and checksum. Extraction saves the ROM bytes exactly as they appear.");
                if ui.button("Scan for option ROMs").clicked() {
                    self.oroms = self
                        .image
                        .as_ref()
                        .map(|img| {
                            let ranges: Vec<(usize, usize)> = img
                                .regions
                                .iter()
                                .filter(|r| r.index == 1)
                                .map(|r| (r.start, r.end))
                                .collect();
                            if ranges.is_empty() {
                                orom::scan(&img.data)
                            } else {
                                orom::scan_ranges(&img.data, &ranges)
                            }
                        })
                        .unwrap_or_default();
                    self.log(format!("{} option ROM(s) found.", self.oroms.len()));
                }
                let mut save_orom: Option<usize> = None;
                for (i, r) in self.oroms.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "0x{:08X} — vendor 0x{:04X} device 0x{:04X} · class {} · {} · checksum {}",
                            r.offset,
                            r.vendor_id,
                            r.device_id,
                            r.class_code,
                            firmware::format_size(r.total_len),
                            if r.checksum_ok { "ok" } else { "BAD" }
                        ));
                        if ui.small_button("Save ROM").clicked() {
                            save_orom = Some(i);
                        }
                    });
                }
                if let Some(i) = save_orom {
                    if let (Some(info), Some(img)) = (self.oroms.get(i), self.image.as_ref()) {
                        let info = info.clone();
                        let bytes = orom::extract(&img.data, &info);
                        let out = suggested_output(
                            &img.path,
                            &format!("-orom-{:04X}{:04X}", info.vendor_id, info.device_id),
                        );
                        self.save_bytes(&PathBuf::from(out), &bytes, "option ROM");
                    }
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("EC / system BIOS split").strong().color(ui_kit::accent()));
                ui.label("Find where a combined dump stops being embedded-controller firmware and starts being the system BIOS.");
                if ui.button("Find split points").clicked() {
                    let found = self
                        .image
                        .as_ref()
                        .map(|img| (toolkit::split_ec(img), toolkit::ec_hints(img)));
                    if let Some((splits, hints)) = found {
                        self.ec_splits = splits;
                        self.ec_hints = hints;
                        self.log(format!("{} split candidate(s), {} EC hint(s).", self.ec_splits.len(), self.ec_hints.len()));
                    }
                }
                let mut save_part: Option<(usize, bool)> = None;
                for (i, s) in self.ec_splits.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "Split at 0x{:08X}: EC {} · BIOS {} — {}",
                            s.bios_start,
                            firmware::format_size(s.ec_end - s.ec_start),
                            firmware::format_size(s.bios_end - s.bios_start),
                            s.method
                        ));
                        if ui.small_button("Save EC").clicked() {
                            save_part = Some((i, true));
                        }
                        if ui.small_button("Save BIOS").clicked() {
                            save_part = Some((i, false));
                        }
                    });
                }
                if let Some((i, is_ec)) = save_part {
                    if let Some(s) = self.ec_splits.get(i) {
                        let (a, b) = if is_ec {
                            (s.ec_start, s.ec_end)
                        } else {
                            (s.bios_start, s.bios_end)
                        };
                        let suffix = if is_ec { "-ec" } else { "-bios" };
                        let what = if is_ec { "EC image" } else { "BIOS image" };
                        let packed = self.image.as_ref().map(|img| {
                            (suggested_output(&img.path, suffix), img.data[a..b].to_vec())
                        });
                        if let Some((out, bytes)) = packed {
                            self.save_bytes(&PathBuf::from(out), &bytes, what);
                        }
                    }
                }
                if !self.ec_hints.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Controller hints").strong());
                    for (offset, hint) in self.ec_hints.iter().take(20) {
                        ui.label(format!("  • 0x{offset:08X} — {hint}"));
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Find EC firmware candidates (v2)").clicked() {
                        self.ec_v2 = self
                            .image
                            .as_ref()
                            .map(toolkit::ec_candidates_v2)
                            .unwrap_or_default();
                        self.log(format!("{} EC candidate(s) found.", self.ec_v2.len()));
                    }
                    ui.label("KB9542 / ITE IT82xx / IT85xx signatures inside the BIOS region, sized to the descriptor EC region when present.");
                });
                let mut save_ec: Option<usize> = None;
                for (i, c) in self.ec_v2.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "0x{:08X} — {} · {} · {}",
                            c.offset,
                            c.signature,
                            firmware::format_size(c.len),
                            if c.padded_to_region { "descriptor EC size (0xFF-padded)" } else { "to next boundary" }
                        ));
                        if ui.small_button("Save EC firmware").clicked() {
                            save_ec = Some(i);
                        }
                    });
                }
                if let Some(i) = save_ec {
                    let packed = self.image.as_ref().and_then(|img| {
                        self.ec_v2
                            .get(i)
                            .map(|c| (suggested_output(&img.path, "-ecfw"), toolkit::ec_candidate_bytes(img, c)))
                    });
                    if let Some((out, bytes)) = packed {
                        self.save_bytes(&PathBuf::from(out), &bytes, "EC firmware (0xFF-padded to region size)");
                    }
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("NVRAM / BIOS settings").strong().color(ui_kit::accent()));
                ui.label("Clearing the variable store resets setup settings and can remove a stored setup password. It does not change the main firmware code.");
                if ui.button("Find NVRAM variables").clicked() {
                    self.nvram = self
                        .image
                        .as_ref()
                        .map(toolkit::find_nvar)
                        .unwrap_or_default();
                    self.log(format!("{} NVRAM variable record(s) found.", self.nvram.len()));
                }
                if !self.nvram.is_empty() {
                    ui.label(format!("{} variable(s):", self.nvram.len()));
                    for e in self.nvram.iter().take(40) {
                        ui.label(format!(
                            "  • 0x{:08X} — {} ({} data, state 0x{:02X})",
                            e.offset,
                            e.name,
                            firmware::format_size(e.data_len),
                            e.state
                        ));
                    }
                    if self.nvram.len() > 40 {
                        ui.label(format!("… and {} more.", self.nvram.len() - 40));
                    }
                }
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.nvram_wipe, "Also erase the stored values");
                    if ui.button("Build NVRAM-cleared image").clicked() {
                        let wipe = self.nvram_wipe;
                        let out = self.image.as_ref().map(|img| toolkit::clear_nvram(img, wipe));
                        if let Some(out) = out {
                            let msg = out.summary.clone();
                            self.last_repair = Some(out);
                            self.log(msg);
                        }
                    }
                });
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("UEFI settings store (VSS)").strong().color(ui_kit::accent()));
                ui.label("Structured view of the Aptio VSS variable store: named variables with GUIDs. Clearing by name touches only that variable; the blind NVRAM clear above and the password heuristic in Fix remain as labelled fallbacks.");
                if ui.button("List VSS variables").clicked() {
                    self.vss_stores = self
                        .image
                        .as_ref()
                        .map(vss::parse_image)
                        .unwrap_or_default();
                    self.vss_entries = self
                        .vss_stores
                        .iter()
                        .flat_map(|s| s.entries.clone())
                        .collect();
                    self.log(format!(
                        "{} VSS variable(s) in {} store(s) found.",
                        self.vss_entries.len(),
                        self.vss_stores.len()
                    ));
                }
                if !self.vss_entries.is_empty() {
                    for e in self.vss_entries.iter().take(60) {
                        ui.label(format!(
                            "  • {} — {} · attributes 0x{:08X} · state 0x{:02X}{}",
                            e.name,
                            e.guid,
                            e.attrs,
                            e.state,
                            if e.authenticated { " · authenticated" } else { "" }
                        ));
                    }
                    if self.vss_entries.len() > 60 {
                        ui.label(format!("… and {} more.", self.vss_entries.len() - 60));
                    }
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.vss_name_input)
                            .desired_width(240.0)
                            .hint_text("variable name, e.g. Setup"),
                    );
                    if ui.button("Clear variable by name").clicked() {
                        self.push_undo("Clear VSS variable");
                        let name = self.vss_name_input.trim().to_string();
                        if name.is_empty() {
                            self.log("Enter a variable name first (List shows the names in this image).".to_string());
                        } else if let Some(img) = self.image.as_ref() {
                            let out = vss::clear_variable(img, &name);
                            let msg = out.summary.clone();
                            self.last_repair = Some(out);
                            self.log(msg);
                        }
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.label(egui::RichText::new("Back up / restore the whole settings store").strong().color(ui_kit::accent()));
                ui.label("Export saves the raw store bytes plus a small sidecar text file recording where the store lives. Restore writes an exported store back at the same store offset into a new copy — sizes must match exactly. This backs up your own settings; only do this on hardware you own.");
                let mut export_store_at: Option<usize> = None;
                for (i, store) in self.vss_stores.clone().iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "Store at 0x{:08X} · {} bytes · {} variable(s)",
                            store.offset,
                            store.size,
                            store.entries.len()
                        ));
                        if ui.small_button("Export store…").clicked() {
                            export_store_at = Some(i);
                        }
                    });
                }
                if self.vss_stores.is_empty() {
                    ui.label("List the variables above first to find the store(s) in this image.");
                }
                if let Some(i) = export_store_at {
                    if let (Some(store), Some(img)) = (self.vss_stores.get(i), self.image.as_ref()) {
                        let store = store.clone();
                        let (bytes, sidecar) = vss::export_store(&img.data, &store);
                        let bin_path = suggested_output(&img.path, "-vss-store");
                        let txt_path = PathBuf::from(&bin_path).with_extension("txt");
                        self.save_bytes(&PathBuf::from(&bin_path), &bytes, "settings store backup");
                        self.save_bytes(&txt_path, sidecar.as_bytes(), "settings store sidecar");
                    }
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.vss_import_input)
                            .desired_width(300.0)
                            .hint_text("exported store file (.bin)"),
                    );
                    if ui.small_button("Browse…").clicked() {
                        self.open_picker(PickFor::VssImport);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.vss_sidecar_input)
                            .desired_width(300.0)
                            .hint_text("matching sidecar (.txt, optional)"),
                    );
                    if ui.small_button("Browse…").clicked() {
                        self.open_picker(PickFor::VssSidecar);
                    }
                });
                if ui.button("Restore exported store into a copy").clicked() {
                    self.push_undo("Restore VSS store");
                    let p = PathBuf::from(self.vss_import_input.trim().to_string());
                    match std::fs::read(&p) {
                        Err(e) => self.log(format!("Could not read {}: {e}", p.display())),
                        Ok(bytes) => {
                            let expected = if self.vss_sidecar_input.trim().is_empty() {
                                None
                            } else {
                                std::fs::read_to_string(self.vss_sidecar_input.trim())
                                    .ok()
                                    .and_then(|t| vss::parse_sidecar(&t))
                                    .map(|(off, _size)| off)
                            };
                            let out = self
                                .image
                                .as_ref()
                                .map(|img| vss::import_store(img, &bytes, expected));
                            if let Some(out) = out {
                                let msg = out.summary.clone();
                                self.last_repair = Some(out);
                                self.log(msg);
                            }
                        }
                    }
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Windows OEM key backup").strong().color(ui_kit::accent()));
                ui.label("Find the ACPI MSDM table. Saving it keeps the machine's original OEM key before a chip is replaced.");
                if ui.button("Find MSDM key table").clicked() {
                    self.msdm = self.image.as_ref().and_then(toolkit::find_msdm);
                    if self.msdm.is_none() {
                        self.log("No MSDM table was found in this image.");
                    }
                }
                if let Some(m) = &self.msdm {
                    ui.label(format!(
                        "MSDM at 0x{:08X} · {} bytes · version {} · checksum {}",
                        m.offset,
                        m.length,
                        m.version,
                        if m.checksum_ok { "ok" } else { "bad" }
                    ));
                    if let Some(k) = &m.ascii_key {
                        ui.label(
                            egui::RichText::new(format!("Readable key: {k}"))
                                .strong()
                                .color(GOOD),
                        );
                    }
                    if !m.raw_key.is_empty() {
                        ui.label(format!("Raw key data: {}", toolkit::hex_groups(&m.raw_key)));
                        ui.label(
                            egui::RichText::new(
                                "The raw key is the vendor form of the OEM key. Save the table, not just the text, so it can be restored.",
                            )
                            .italics()
                            .color(egui::Color32::GRAY),
                        );
                    }
                    if ui.button("Save MSDM table").clicked() {
                        let to_save = self.image.as_ref().map(|img| {
                            (suggested_output(&img.path, "-msdm"), toolkit::msdm_bytes(img, m))
                        });
                        if let Some((out, bytes)) = to_save {
                            self.save_bytes(&PathBuf::from(out), &bytes, "MSDM key table");
                        }
                    }
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(
                        egui::RichText::new("Restore your own key")
                            .strong()
                            .color(ui_kit::accent()),
                    );
                    ui.label("Paste YOUR OWN Windows product key (AAAAA-BBBBB-CCCCC-DDDDD-EEEEE). BCF writes it only when this MSDM table already has a readable text slot, repairs the table checksum, and saves a NEW image for you to review in Compare. If the table stores the key only as raw binary data, BCF explains that and changes nothing.");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.msdm_key_input)
                                .desired_width(280.0)
                                .hint_text("your own key: XXXXX-XXXXX-XXXXX-XXXXX-XXXXX"),
                        );
                        if ui.button("Write my key into a copy").clicked() {
                            let key = self.msdm_key_input.trim().to_string();
                            if let Some(img) = self.image.as_ref() {
                                let out = toolkit::set_msdm_ascii_key(img, &key);
                                let changed = out.changed;
                                let msg = out.summary.clone();
                                self.last_repair = Some(out);
                                self.log(msg);
                                if changed {
                                    self.log(
                                        "Review the change in Compare, then save the new image from the save box."
                                            .to_string(),
                                    );
                                }
                            }
                        }
                    });
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Identity / DMI data").strong().color(ui_kit::accent()));
                ui.label("Find serial numbers, model names and UUIDs. To change one, use Create → Replace text with an equal-length value.");
                if ui.button("Find identity data").clicked() {
                    self.identity = self
                        .image
                        .as_ref()
                        .map(toolkit::find_identity)
                        .unwrap_or_default();
                    self.log(format!("{} identity field(s) found.", self.identity.len()));
                }
                if !self.identity.is_empty() {
                    egui::Grid::new("identity").num_columns(3).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                        for h in ["Label", "Value", "Offset"] {
                            ui.label(egui::RichText::new(h).strong());
                        }
                        ui.end_row();
                        for id in self.identity.iter().take(80) {
                            ui.label(&id.label);
                            ui.label(&id.value);
                            ui.label(format!("0x{:08X}", id.offset));
                            ui.end_row();
                        }
                    });
                    let first_value = self.identity.first().map(|i| i.value.clone());
                    if let Some(value) = first_value {
                        if ui.button(format!("Use \"{value}\" in Replace text")).clicked() {
                            self.find_input = value;
                            self.tab = Tab::Create;
                        }
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.label(egui::RichText::new("Structured SMBIOS tables").strong().color(ui_kit::accent()));
                ui.label("Parsed by structure type (0 BIOS, 1 System, 2 Board, 3 Chassis, 17 Memory…), instead of plain text search.");
                if ui.button("Parse SMBIOS tables").clicked() {
                    self.smbios_info = self.image.as_ref().and_then(|img| smbios::parse(&img.data));
                    match &self.smbios_info {
                        Some(info) => self.log(format!(
                            "Parsed {} SMBIOS structure(s) from 0x{:08X}{} ({} system, entry point {}).",
                            info.structures.len(),
                            info.table_offset,
                            info.version.as_ref().map(|v| format!(" ({v})")).unwrap_or_default(),
                            info.count_type(1),
                            info.entry_offset
                                .map(|o| format!("0x{o:08X}"))
                                .unwrap_or_else(|| "not found".to_string())
                        )),
                        None => self.log("No SMBIOS structure table was recognised in this image.".to_string()),
                    }
                }
                if let Some(info) = &self.smbios_info {
                    for line in info.summaries().iter().take(60) {
                        ui.label(format!("  • {line}"));
                    }
                    if info.structures.len() > 60 {
                        ui.label(format!("… and {} more.", info.structures.len() - 60));
                    }
                }
            });

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Copy identity from another dump (DMI transplant)").strong().color(ui_kit::accent()));
                ui.label("Copy identity fields (serial, UUID, product/SKU, asset tag…) from a source dump into a NEW copy of the open image. Only equal-length fields are copied in place; the source file is never modified. Use only on hardware you own or service — a transplanted identity that disagrees with the board's own markings can fail warranty or activation checks.");
                let protections: Vec<String> = self
                    .image
                    .as_ref()
                    .map(|img| img.protections.clone())
                    .unwrap_or_default();
                if !protections.is_empty() {
                    ui.label(
                        egui::RichText::new(format!(
                            "⚠ Protected platform ({}): the firmware's own protection may reject or revert identity changes.",
                            protections.join(", ")
                        ))
                        .color(WARN),
                    );
                    ui.checkbox(&mut self.transplant_ack, "I understand, and I have a verified backup of the original dump");
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.transplant_input)
                            .desired_width(360.0)
                            .hint_text("source dump to copy identity from"),
                    );
                    if ui.button("Browse…").clicked() {
                        self.open_picker(PickFor::TransplantSource);
                    }
                    if ui.button("Load source identity").clicked() {
                        let p = PathBuf::from(self.transplant_input.trim().to_string());
                        self.load_transplant_source(&p);
                    }
                });
                if self.transplant_source_data.is_empty() {
                    ui.label("Open this image first, then load a second dump of the same machine family as the source. Matching fields are pre-ticked.");
                } else {
                    // Snapshot the pairing so checkboxes can mutate state.
                    let target_fields = self.transplant_target_fields.clone();
                    let source_fields = self.transplant_source_fields.clone();
                    let ec_hits = self.transplant_ec_hits.clone();
                    let mut toggles: Vec<(String, bool)> = Vec::new();
                    let mut ec_toggles: Vec<(String, bool)> = Vec::new();
                    egui::Grid::new("transplant_pairing")
                        .num_columns(6)
                        .striped(true)
                        .spacing([10.0, 3.0])
                        .show(ui, |ui| {
                            for h in ["Copy", "Field", "Source value", "This image (before)", "Length", "Also copy into EC"] {
                                ui.label(egui::RichText::new(h).strong());
                            }
                            ui.end_row();
                            for t in &target_fields {
                                let src = source_fields.iter().find(|s| s.id == t.id);
                                let equal = src.map(|s| s.byte_len == t.byte_len).unwrap_or(false);
                                let mut on = self.transplant_selected.contains(&t.id) && equal;
                                ui.checkbox(&mut on, "");
                                toggles.push((t.id.clone(), on && equal));
                                ui.label(&t.label);
                                ui.label(src.map(|s| s.value.clone()).unwrap_or_else(|| "— not in source —".to_string()));
                                ui.label(&t.value);
                                ui.label(match src {
                                    None => "—".to_string(),
                                    Some(s) if s.byte_len == t.byte_len => "equal ✓".to_string(),
                                    Some(s) => format!("differ ({} vs {} B) — will skip", s.byte_len, t.byte_len),
                                });
                                let hits = ec_hits
                                    .iter()
                                    .find(|(id, _)| id == &t.id)
                                    .map(|(_, h)| h.clone())
                                    .unwrap_or_default();
                                if hits.is_empty() {
                                    ui.label("no EC copy found");
                                    ec_toggles.push((t.id.clone(), false));
                                } else {
                                    let mut ec_on = self.transplant_ec_selected.contains(&t.id);
                                    ui.checkbox(&mut ec_on, format!("at {}", hits.iter().map(|h| format!("0x{h:08X}")).collect::<Vec<_>>().join(", ")));
                                    ec_toggles.push((t.id.clone(), ec_on));
                                }
                                ui.end_row();
                            }
                        });
                    self.transplant_selected = toggles
                        .into_iter()
                        .filter(|(_, on)| *on)
                        .map(|(id, _)| id)
                        .collect();
                    self.transplant_ec_selected = ec_toggles
                        .into_iter()
                        .filter(|(_, on)| *on)
                        .map(|(id, _)| id)
                        .collect();
                    let can_copy = !self.transplant_selected.is_empty()
                        && (protections.is_empty() || self.transplant_ack);
                    let mut do_copy = false;
                    if ui
                        .add_enabled(can_copy, egui::Button::new("Copy selected identity into a new file"))
                        .clicked()
                    {
                        do_copy = true;
                    }
                    if do_copy {
                        self.push_undo("Copy identity fields (transplant)");
                        let picked = self.transplant_selected.clone();
                        let ec_picked = self.transplant_ec_selected.clone();
                        let source = self.transplant_source_data.clone();
                        if let Some(img) = self.image.as_ref() {
                            let (out, rows) = toolkit::transplant_dmi(&source, img, &picked, &ec_picked);
                            let msg = out.summary.clone();
                            self.transplant_rows = rows;
                            self.last_repair = Some(out);
                            self.log(msg);
                        }
                    }
                    if !self.transplant_rows.is_empty() {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Before / after:").strong());
                        egui::Grid::new("transplant_rows")
                            .num_columns(5)
                            .striped(true)
                            .spacing([10.0, 3.0])
                            .show(ui, |ui| {
                                for h in ["Field", "Source value", "Before (this image)", "After (new copy)", "Result"] {
                                    ui.label(egui::RichText::new(h).strong());
                                }
                                ui.end_row();
                                for r in &self.transplant_rows {
                                    ui.label(format!("{} ({})", r.label, r.field_id));
                                    ui.label(&r.source_value);
                                    ui.label(&r.target_before);
                                    ui.label(&r.target_after);
                                    if r.ec_copied > 0 {
                                        ui.label(format!("{} · EC spots copied: {}", r.status, r.ec_copied));
                                    } else {
                                        ui.label(&r.status);
                                    }
                                    ui.end_row();
                                }
                            });
                    }
                }
            });

            // Batch operations (Sprint N3): folder-wide analysis,
            // compare-every-file against the open image, and extracting
            // one region or blob kind from many files at once. Runs on a
            // background thread with progress in the summary line and a
            // Cancel button; every output is a new, collision-safe file.
            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Batch tools — work on a whole folder").strong().color(ui_kit::accent()));
                ui.label("Analyse every firmware-like file in a folder, compare each one against the image you have open, or extract the same region (or blob kind) from many files into one output folder.");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.batch_dir_input)
                            .desired_width(340.0)
                            .hint_text("folder with .bin/.rom/.fd/.cap files…"),
                    );
                    if ui.button("Browse…").clicked() {
                        self.open_picker(PickFor::BatchDir);
                    }
                });
                ui.horizontal(|ui| {
                    let running = self.batch_running;
                    if ui.add_enabled(!running, egui::Button::new("Analyse folder")).clicked() {
                        self.start_batch("analyze");
                    }
                    if ui
                        .add_enabled(!running && self.image.is_some(), egui::Button::new("Compare all vs open image"))
                        .on_hover_text("Uses the currently open image as the reference")
                        .clicked()
                    {
                        self.start_batch("compare");
                    }
                    if running {
                        ui.label("Working…");
                        if ui.button("Cancel").clicked() {
                            self.batch_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                });
                if !self.batch_summary.is_empty() {
                    ui.label(
                        egui::RichText::new(&self.batch_summary)
                            .size(12.0)
                            .color(if self.batch_running { WARN } else { MUTED }),
                    );
                }
                if !self.batch_rows.is_empty() {
                    let mut export_csv = false;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{} file(s) analysed", self.batch_rows.len()))
                                .strong(),
                        );
                        if ui.button("Export CSV…").clicked() {
                            export_csv = true;
                        }
                    });
                    let rows = &self.batch_rows;
                    egui::ScrollArea::vertical()
                        .id_salt("batch_table")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            egui::Grid::new("batch_rows")
                                .num_columns(5)
                                .striped(true)
                                .spacing([10.0, 3.0])
                                .show(ui, |ui| {
                                    for h in ["File", "Size", "Platform", "Regions / volumes", "Changed vs open"] {
                                        ui.label(egui::RichText::new(h).strong());
                                    }
                                    ui.end_row();
                                    for r in rows.iter().take(300) {
                                        ui.label(&r.name);
                                        ui.label(firmware::format_size(r.size));
                                        ui.label(&r.platform);
                                        ui.label(format!("{} / {}", r.regions, r.volumes));
                                        ui.label(
                                            r.changed_vs_reference
                                                .map(|n| format!("{n} bytes"))
                                                .unwrap_or_else(|| "—".to_string()),
                                        );
                                        ui.end_row();
                                    }
                                });
                        });
                    if export_csv {
                        self.open_picker(PickFor::BatchCsvSave);
                    }
                }
                ui.separator();
                ui.label(egui::RichText::new("Batch extract").strong());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.batch_kind_input)
                            .desired_width(180.0)
                            .hint_text("region name, e.g. BIOS"),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.batch_out_input)
                            .desired_width(300.0)
                            .hint_text("output folder…"),
                    );
                    if ui
                        .add_enabled(!self.batch_running, egui::Button::new("Extract from folder"))
                        .clicked()
                    {
                        if self.batch_out_input.trim().is_empty() {
                            self.toast("Choose an output folder for the extracted files first.");
                        } else {
                            self.start_batch("extract");
                        }
                    }
                });
                ui.label(
                    egui::RichText::new("Output files never overwrite: a second copy gets a -1, -2… suffix. Files without that region are listed as skipped in the summary.")
                        .size(11.0)
                        .color(MUTED),
                );
            });

            self.ui_result(ui, "Last tool result", "tool output");
        });
    }

    fn ui_hex(&mut self, ui: &mut egui::Ui) {
        if self.image.is_none() {
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Hex view — edit a copy byte by byte");
            ui.label("Browse the raw bytes with the region/volume/file overlay, click a byte, type its new hex value, stage it, then review and apply. Applying changes only the in-memory copy — the file you opened is never modified, and saving writes a new file.");
            let parse_off = |s: &str| -> usize {
                let t = s.trim();
                if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                    usize::from_str_radix(hex, 16).unwrap_or(0)
                } else {
                    t.parse::<usize>().unwrap_or(0)
                }
            };
            let total = self.image.as_ref().map(|i| i.size()).unwrap_or(0);
            let mut offset = parse_off(&self.hex_offset_input).min(total);
            ui.horizontal(|ui| {
                ui.label("Offset (dec or 0x…):");
                ui.add(
                    egui::TextEdit::singleline(&mut self.hex_offset_input)
                        .desired_width(160.0)
                        .hint_text("0x100000"),
                );
                if ui.button("Jump to top").clicked() {
                    offset = 0;
                }
                if ui.button("Previous page").clicked() {
                    offset = offset.saturating_sub(512);
                }
                if ui.button("Next page").clicked() {
                    offset = (offset + 512).min(total);
                }
                if ui.button("Go to BIOS region").clicked() {
                    if let Some(img) = self.image.as_ref() {
                        if let Some(r) = img.regions.iter().find(|r| r.index == 1) {
                            offset = r.start;
                        }
                    }
                }
            });
            self.hex_offset_input = format!("0x{offset:08X}");
            let (page, overlay) = self
                .image
                .as_ref()
                .map(|img| {
                    let end = (offset + 512).min(img.data.len());
                    let slice = if offset < end {
                        img.data[offset..end].to_vec()
                    } else {
                        Vec::new()
                    };
                    let mut notes: Vec<String> = Vec::new();
                    if let Some(r) = img.region_at(offset) {
                        notes.push(format!("This page starts in the {} region (0x{:08X}–0x{:08X}).", r.name, r.start, r.end));
                    }
                    if let Some(v) = img.volume_at(offset) {
                        notes.push(format!("Overlaps a firmware volume at 0x{:08X} ({}).", v.offset, firmware::format_size(v.size)));
                    }
                    if let Some(f) = img.file_at(offset) {
                        notes.push(format!("Overlaps FFS file {} ({}) at 0x{:08X}.", f.guid, f.type_name, f.offset));
                    }
                    (slice, notes)
                })
                .unwrap_or_default();
            for n in &overlay {
                ui.label(egui::RichText::new(n).color(ui_kit::accent()).size(11.5));
            }
            ui.add_space(4.0);
            let protections: Vec<String> = self
                .image
                .as_ref()
                .map(|img| img.protections.clone())
                .unwrap_or_default();
            if !protections.is_empty() {
                ui.label(
                    egui::RichText::new(format!(
                        "⚠ Protected platform ({}): the firmware's own protection may reject or revert byte edits. Keep your verified backup.",
                        protections.join(", ")
                    ))
                    .color(WARN),
                );
                ui.add_space(4.0);
            }
            let staged_offsets: Vec<usize> =
                self.hex_staged.iter().map(|e| e.offset).collect();
            if page.is_empty() {
                ui.label("Nothing to show at that offset (past the end of the file).");
            } else if let Some(clicked) =
                ui_kit::hex_editor(ui, &page, offset, self.hex_selected, &staged_offsets)
            {
                self.hex_selected = Some(clicked);
                self.hex_edit_offset_input = format!("0x{clicked:08X}");
            }
            if let Some(sel) = self.hex_selected {
                if let Some(img) = self.image.as_ref() {
                    if let Some(b) = img.data.get(sel) {
                        ui.label(
                            egui::RichText::new(format!(
                                "Selected byte at 0x{sel:08X} — currently {b:02X}."
                            ))
                            .color(ui_kit::accent()),
                        );
                    }
                }
            }

            ui.add_space(8.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new("Edit one byte").strong().color(ui_kit::accent()));
                ui.label("Click a byte above (or type its offset), enter the new value as hex (00–FF), then stage it. Nothing is applied until you review the list and confirm.");
                let mut stage_clicked = false;
                ui.horizontal(|ui| {
                    ui.label("Offset:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.hex_edit_offset_input)
                            .desired_width(130.0)
                            .hint_text("0x100000"),
                    );
                    ui.label("New value (hex):");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.hex_value_input)
                            .desired_width(80.0)
                            .hint_text("FF"),
                    );
                    if ui.button("Stage byte edit").clicked() {
                        stage_clicked = true;
                    }
                });
                if stage_clicked {
                    let off = parse_off(&self.hex_edit_offset_input);
                    match ui_kit::parse_hex_byte(&self.hex_value_input) {
                        None => self.log(format!(
                            "That is not a hex byte: \"{}\". Type one or two hex digits, like FF or 0A.",
                            self.hex_value_input.trim()
                        )),
                        Some(value) => {
                            let original = self.image.as_ref().and_then(|i| i.data.get(off).copied());
                            match original {
                                None => self.log(format!(
                                    "Offset 0x{off:08X} is past the end of the image."
                                )),
                                Some(original) if original == value => self.log(format!(
                                    "The byte at 0x{off:08X} is already {value:02X}; nothing staged."
                                )),
                                Some(original) => {
                                    if let Some(prev) =
                                        self.hex_staged.iter_mut().find(|e| e.offset == off)
                                    {
                                        prev.new_value = value;
                                    } else {
                                        self.hex_staged.push(edit::ByteEdit {
                                            offset: off,
                                            original,
                                            new_value: value,
                                        });
                                    }
                                    self.hex_selected = Some(off);
                                    self.log(format!(
                                        "Staged byte edit at 0x{off:08X}: {original:02X} → {value:02X} (not applied yet)."
                                    ));
                                }
                            }
                        }
                    }
                }
                if !self.hex_staged.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Staged edits (not applied yet):").strong());
                    let mut revert_at: Option<usize> = None;
                    for (i, e) in self.hex_staged.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "0x{:08X}: {:02X} → {:02X}",
                                e.offset, e.original, e.new_value
                            ));
                            if ui.small_button("Revert byte").clicked() {
                                revert_at = Some(i);
                            }
                        });
                    }
                    if let Some(i) = revert_at {
                        let gone = self.hex_staged.remove(i);
                        self.log(format!(
                            "Reverted staged edit at 0x{:08X}; the byte keeps its current value.",
                            gone.offset
                        ));
                    }
                    if ui.button(format!(
                        "Review and apply {} edit(s)…",
                        self.hex_staged.len()
                    ))
                    .clicked()
                    {
                        self.hex_confirm_open = true;
                        self.hex_confirm_ack = false;
                    }
                }
                if !self.hex_applied.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Last applied hex edits:").strong());
                    let mut revert_applied: Option<usize> = None;
                    for (i, e) in self.hex_applied.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "0x{:08X}: {:02X} → {:02X}",
                                e.offset, e.original, e.new_value
                            ));
                            if ui.small_button("Revert byte").clicked() {
                                revert_applied = Some(i);
                            }
                        });
                    }
                    if let Some(i) = revert_applied {
                        if let Some(e) = self.hex_applied.get(i).copied() {
                            self.hex_applied.remove(i);
                            self.apply_hex_now(vec![edit::ByteEdit {
                                offset: e.offset,
                                original: e.new_value,
                                new_value: e.original,
                            }]);
                            self.log(format!(
                                "Reverted the byte at 0x{:08X} back to {:02X} in the in-memory copy.",
                                e.offset, e.original
                            ));
                        }
                    }
                }
            });

            self.ui_result(ui, "Last hex edit", "edited image");

            // Confirmation dialog listing every changed offset.
            if self.hex_confirm_open {
                let mut open = true;
                let mut do_apply = false;
                let mut do_cancel = false;
                egui::Window::new("Confirm hex edits")
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                    .show(ui.ctx(), |ui| {
                        ui.label("These bytes will change in the in-memory copy. The file you opened is not modified; saving afterwards writes a new file.");
                        ui.add_space(4.0);
                        for e in &self.hex_staged {
                            ui.label(format!(
                                "0x{:08X}: {:02X} → {:02X}",
                                e.offset, e.original, e.new_value
                            ));
                        }
                        if !protections.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "⚠ Protected platform ({}): edits may be rejected or reverted by the firmware's own protection.",
                                    protections.join(", ")
                                ))
                                .color(WARN),
                            );
                            ui.checkbox(&mut self.hex_confirm_ack, "I understand, and I have a verified backup of the original dump");
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let enabled = protections.is_empty() || self.hex_confirm_ack;
                            if ui
                                .add_enabled(enabled, egui::Button::new("Apply to copy"))
                                .clicked()
                            {
                                do_apply = true;
                            }
                            if ui.button("Cancel").clicked() {
                                do_cancel = true;
                            }
                        });
                    });
                if do_cancel || !open {
                    self.hex_confirm_open = false;
                }
                if do_apply {
                    let edits = std::mem::take(&mut self.hex_staged);
                    self.hex_applied = edits
                        .iter()
                        .filter(|e| e.original != e.new_value)
                        .copied()
                        .collect();
                    self.hex_confirm_open = false;
                    self.apply_hex_now(edits);
                }
            }
        });
    }

    fn ui_devices(&mut self, ui: &mut egui::Ui) {
        ui.heading("Device and chip library");
        ui.label(
            egui::RichText::new(
                "Publicly documented firmware traits by machine family, plus the SPI flash chips that hold it — size, voltage, package, JEDEC ID and programmer needs.",
            )
            .size(12.0)
            .color(MUTED),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (view, label) in [
                (DeviceView::Machines, "Machines"),
                (DeviceView::Chips, "Flash chips"),
                (DeviceView::Layouts, "Configurations"),
                (DeviceView::BiosMakers, "BIOS makers"),
            ] {
                let selected = self.device_view == view;
                if ui_kit::filter_pill(ui, label, selected, self.appearance.motion) {
                    self.device_view = view;
                }
            }
        });
        ui.add_space(6.0);
        match self.device_view {
            DeviceView::Machines => self.ui_device_machines(ui),
            DeviceView::Chips => self.ui_device_chips(ui),
            DeviceView::Layouts => self.ui_device_layouts(ui),
            DeviceView::BiosMakers => self.ui_device_bios_makers(ui),
        }
    }

    fn ui_device_machines(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.device_query)
                    .desired_width(280.0)
                    .hint_text("search families, notes…"),
            );
            egui::ComboBox::from_label("Vendor")
                .selected_text(if self.device_vendor.is_empty() {
                    "All".to_string()
                } else {
                    self.device_vendor.clone()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.device_vendor, String::new(), "All");
                    for v in devices::vendors_present_in(&self.all_devices) {
                        ui.selectable_value(&mut self.device_vendor, v.to_string(), v);
                    }
                });
        });
        let has_image = self.image.is_some();
        if has_image {
            ui.horizontal(|ui| {
                if ui_kit::filter_pill(
                    ui,
                    "Only sizes that match the open image",
                    self.device_only_match,
                    self.appearance.motion,
                ) {
                    self.device_only_match = !self.device_only_match;
                }
                if self.device_only_match {
                    if let Some(img) = &self.image {
                        ui.label(
                            egui::RichText::new(format!(
                                "showing families that can use {}",
                                firmware::format_size(img.size())
                            ))
                            .size(10.5)
                            .color(ui_kit::accent()),
                        );
                    }
                }
            });
        }
        let vendor = if self.device_vendor.is_empty() {
            None
        } else {
            Some(self.device_vendor.as_str())
        };
        let mut results = devices::search_in(&self.all_devices, &self.device_query, vendor);
        if self.device_only_match {
            if let Some(img) = &self.image {
                let size = img.size();
                results.retain(|d| d.sizes_mb.iter().any(|m| *m as usize * 1024 * 1024 == size));
            }
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("{} families", results.len())).color(MUTED));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for d in results {
                egui::CollapsingHeader::new(format!("{} {} · {}", d.vendor, d.family, d.kind))
                    .id_salt((d.vendor, d.family))
                    .show(ui, |ui| {
                        let sizes = d
                            .sizes_mb
                            .iter()
                            .map(|m| format!("{m} MB"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        kv_line(ui, "Years", d.years);
                        kv_line(ui, "Layout", d.layout.label());
                        kv_line(ui, "Chip sizes", &sizes);
                        kv_line(ui, "Package", d.package);
                        kv_line(ui, "Voltage", d.voltage);
                        kv_line(ui, "Recovery", d.recovery);
                        kv_line(ui, "Notes", d.notes);
                    });
            }
        });
    }

    fn ui_device_chips(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.chip_query)
                    .desired_width(280.0)
                    .hint_text("part, JEDEC ID, voltage…"),
            );
            egui::ComboBox::from_label("Maker")
                .selected_text(if self.chip_vendor.is_empty() {
                    "All".to_string()
                } else {
                    self.chip_vendor.clone()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.chip_vendor, String::new(), "All");
                    for v in chips::vendors_present_in(&self.all_chips) {
                        ui.selectable_value(&mut self.chip_vendor, v.to_string(), v);
                    }
                });
        });

        let hint = self.image.as_ref().map(|img| {
            (
                firmware::format_size(img.size()),
                chips::matching_size(img.size())
                    .iter()
                    .map(|c| format!("{} {}", c.vendor, c.part))
                    .collect::<Vec<_>>(),
            )
        });
        if let Some((size, names)) = hint {
            if !names.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if ui_kit::filter_pill(
                        ui,
                        "Only chips that match the open image",
                        self.chip_only_match,
                        self.appearance.motion,
                    ) {
                        self.chip_only_match = !self.chip_only_match;
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "Open image is {size}; {} chip(s) could hold it: {}",
                            names.len(),
                            names.iter().take(8).cloned().collect::<Vec<_>>().join(", ")
                        ))
                        .size(10.5)
                        .color(ui_kit::accent()),
                    );
                });
            }
        }

        ui.add_space(6.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new("JEDEC ID lookup").strong().color(ui_kit::accent()));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.jedec_input)
                        .desired_width(190.0)
                        .hint_text("EF 40 18 or EF4018"),
                );
                if ui.button("Look up").clicked() {
                    match ui_kit::parse_jedec(&self.jedec_input) {
                        Some(id) => {
                            if let Some(chip) = chips::by_jedec(&id) {
                                self.chip_query = chip.part.to_string();
                                self.chip_only_match = false;
                                self.toast(format!(
                                    "{} {} — {} · {} · {}",
                                    chip.vendor, chip.part, chip.voltage, chip.package, chip.programmer
                                ));
                            } else {
                                self.toast(format!(
                                    "No chip in the library uses JEDEC {}.",
                                    ui_kit::format_jedec(&id)
                                ));
                            }
                        }
                        None => {
                            self.toast("Type the three JEDEC bytes, like EF 40 18.");
                        }
                    }
                }
            });
            ui.label(
                egui::RichText::new(
                    "Read the three ID bytes with a programmer, or find them printed beside the chip.",
                )
                .size(10.5)
                .color(MUTED),
            );
        });

        let vendor = if self.chip_vendor.is_empty() {
            None
        } else {
            Some(self.chip_vendor.as_str())
        };
        let mut results = chips::search_in(&self.all_chips, &self.chip_query, vendor);
        if self.chip_only_match {
            if let Some(img) = &self.image {
                let size = img.size();
                results.retain(|c| c.megabytes as usize * 1024 * 1024 == size);
            }
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("{} chips", results.len())).color(MUTED));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for c in results {
                egui::CollapsingHeader::new(format!(
                    "{} {} · {} MB · {}",
                    c.vendor, c.part, c.megabytes, c.voltage
                ))
                .id_salt(("chip", c.part))
                .show(ui, |ui| {
                    kv_line(ui, "JEDEC ID", c.jedec);
                    kv_line(ui, "Capacity", &format!("{} MB", c.megabytes));
                    kv_line(ui, "Voltage", c.voltage);
                    kv_line(ui, "Package", c.package);
                    kv_line(ui, "Erase block", &format!("{} KB", c.sector_kb));
                    kv_line(ui, "Page program", &format!("{} bytes", c.page_bytes));
                    kv_line(ui, "Programmer", c.programmer);
                    kv_line(ui, "Notes", c.notes);
                });
            }
        });
    }

    fn ui_device_layouts(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.device_query)
                .desired_width(300.0)
                .hint_text("filter configurations…"),
        );
        let q = self.device_query.trim().to_lowercase();
        let layouts = [
            (
                devices::Layout::IntelDescriptor,
                "A flash descriptor splits the chip into named regions: BIOS, ME/TXE, GbE, EC and others. Most Intel business machines use this.",
            ),
            (
                devices::Layout::AmdSingle,
                "One large BIOS region with a small embedded area. Simpler to rebuild, but often signed or verified at boot.",
            ),
            (
                devices::Layout::AppleEfi,
                "Apple EFI images carry their own container and checksums. Read them twice and keep an untouched copy.",
            ),
            (
                devices::Layout::Embedded,
                "Small single-volume firmware used in embedded boards and appliances; usually no region table.",
            ),
        ];
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (layout, blurb) in layouts {
                let label = layout.label();
                if !q.is_empty() && !label.to_lowercase().contains(&q) {
                    continue;
                }
                let families = self
                    .all_devices
                    .iter()
                    .filter(|d| d.layout == layout)
                    .collect::<Vec<_>>();
                egui::CollapsingHeader::new(format!("{label} · {} families", families.len()))
                    .id_salt(("layout", label))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(blurb).size(12.0));
                        ui.add_space(4.0);
                        for d in families.iter().take(80) {
                            ui.label(format!("• {} {} — {}", d.vendor, d.family, d.kind));
                        }
                        if families.len() > 80 {
                            ui.label(format!("… and {} more.", families.len() - 80));
                        }
                    });
            }
        });
    }

    fn ui_device_bios_makers(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.device_query)
                .desired_width(300.0)
                .hint_text("filter BIOS makers…"),
        );
        let results = devices::bios_makers(&self.device_query);
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("{} makers", results.len())).color(MUTED));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for m in results {
                egui::CollapsingHeader::new(format!("{} · {}", m.name, m.company))
                    .id_salt(("bios-maker", m.name))
                    .show(ui, |ui| {
                        kv_line(ui, "Years", m.era);
                        kv_line(ui, "Layout", m.layout);
                        kv_line(ui, "How to spot it", m.identify);
                        kv_line(ui, "Notes", m.notes);
                    });
            }
        });
    }

    fn ui_learn(&mut self, ui: &mut egui::Ui) {
        ui.heading("Learn");
        ui.label(
            egui::RichText::new(
                "Plain-language lessons and a glossary. Search, or pick a topic pill; everything is built in and works offline.",
            )
            .size(12.0)
            .color(MUTED),
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.learn_query)
                    .desired_width(300.0)
                    .hint_text("search the guide…"),
            );
            if !self.learn_query.is_empty() && ui.small_button("Clear").clicked() {
                self.learn_query.clear();
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let motion = self.appearance.motion;
            if ui_kit::filter_pill(ui, "All topics", self.learn_category.is_empty(), motion) {
                self.learn_category.clear();
            }
            for c in knowledge::CATEGORIES {
                let selected = self.learn_category == *c;
                if ui_kit::filter_pill(ui, c, selected, motion) {
                    if selected {
                        self.learn_category.clear();
                    } else {
                        self.learn_category = (*c).to_string();
                    }
                }
            }
        });

        let query = self.learn_query.clone();
        let category = self.learn_category.clone();
        let articles: Vec<&knowledge::Article> = if category.is_empty() {
            knowledge::search(&query)
        } else {
            knowledge::articles_in(&category)
                .filter(|a| knowledge::matches(a, &query))
                .collect()
        };
        let mut articles: Vec<(&str, &str, &'static str, &'static [&'static str])> = articles
            .iter()
            .map(|a| (a.category, a.title, a.summary, a.body))
            .collect();
        // Your own .md guides from <config>/knowledge/, same filters.
        for a in &self.user_articles {
            if (category.is_empty() || category == a.category) && knowledge::matches(a, &query) {
                articles.push((a.category, a.title, a.summary, a.body));
            }
        }

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(format!("{} article(s)", articles.len()))
                .size(11.0)
                .color(MUTED),
        );
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (category, title, summary, body) in &articles {
                egui::CollapsingHeader::new(format!("{category} — {title}"))
                    .id_salt(*title)
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(*summary).italics().color(ui_kit::accent()));
                        ui.add_space(2.0);
                        for p in *body {
                            ui.label(*p);
                            ui.add_space(2.0);
                        }
                    });
            }
            if articles.is_empty() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label("Nothing matches that search yet. Try a shorter word, or clear the topic pill.");
                    if ui.button("Show everything").clicked() {
                        self.learn_query.clear();
                        self.learn_category.clear();
                    }
                });
            }
            ui.add_space(10.0);
            let gloss_q = self.learn_query.trim().to_lowercase();
            egui::CollapsingHeader::new("Glossary").show(ui, |ui| {
                egui::Grid::new("gloss")
                    .num_columns(2)
                    .striped(true)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        let mut shown = 0;
                        for t in knowledge::GLOSSARY {
                            if !gloss_q.is_empty()
                                && !t.term.to_lowercase().contains(&gloss_q)
                                && !t.meaning.to_lowercase().contains(&gloss_q)
                            {
                                continue;
                            }
                            ui.label(egui::RichText::new(t.term).strong());
                            ui.label(t.meaning);
                            ui.end_row();
                            shown += 1;
                        }
                        if shown == 0 {
                            ui.label("—");
                            ui.label("No glossary term matches.");
                            ui.end_row();
                        }
                    });
            });
        });
    }

    fn ui_about(&mut self, ui: &mut egui::Ui) {
        ui.heading("About BCF");
        ui.label(format!(
            "BCF — BIOS Creator and Fixer, version {}. A free, open-source firmware toolkit for Windows, macOS and Linux.",
            env!("CARGO_PKG_VERSION")
        ));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for (n, label) in [
                (self.all_devices.len(), "machine families"),
                (devices::BIOS_MAKERS.len(), "BIOS makers"),
                (self.all_chips.len(), "SPI flash chips"),
                (
                    (knowledge::ARTICLES.len() + self.user_article_count),
                    "guide articles",
                ),
                (knowledge::GLOSSARY.len(), "glossary terms"),
            ] {
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(9)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(n.to_string())
                                    .strong()
                                    .color(ui_kit::accent()),
                            );
                            ui.label(egui::RichText::new(label).size(9.5).color(MUTED));
                        });
                    });
            }
        });
        ui.add_space(6.0);
        ui.label("BCF reads files you choose and writes new files you name. It never communicates with a chip or a running machine, so it cannot brick a device on its own.");
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Use it on hardware you own. Modern firmware protects itself (Boot Guard, Secure Boot); editing an image may stop it booting. Keep a backup of every chip before you write.").color(WARN));
        ui.add_space(8.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Keyboard shortcuts")
                    .strong()
                    .color(ui_kit::accent()),
            );
            egui::Grid::new("shortcuts")
                .num_columns(2)
                .spacing([22.0, 4.0])
                .show(ui, |ui| {
                    for (key, what) in [
                        ("Ctrl K / Ctrl P", "Search and jump to any screen or action"),
                        ("Ctrl O", "Open a firmware file"),
                        ("Ctrl ,", "Settings: theme, text size, animations"),
                        ("Ctrl 1 … 9", "Jump to the first nine screens"),
                        ("Esc", "Close the current dialog or panel"),
                    ] {
                        ui.label(egui::RichText::new(key).monospace().color(ui_kit::accent()));
                        ui.label(what);
                        ui.end_row();
                    }
                });
        });
        ui.add_space(8.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new("Licence and data").strong().color(ui_kit::accent()));
            ui.label("Released under the MIT licence: free to use, change and share, with the copyright notice kept.");
            ui.label(format!(
                "Includes {} machine families, {} BIOS makers, {} flash chips and {} guide articles. All of it is built into the program and works offline. The only network use is the update check below: turn it off in Settings and BCF makes no network calls at all.",
                self.all_devices.len(),
                devices::BIOS_MAKERS.len(),
                self.all_chips.len(),
                (knowledge::ARTICLES.len() + self.user_article_count)
            ));
            ui.label("No vendor firmware, keys, logos or private region libraries are bundled.");
        });
        ui.add_space(8.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(egui::RichText::new("Updates").strong().color(ui_kit::accent()));
            ui.label(format!(
                "You are using BCF v{}.",
                env!("CARGO_PKG_VERSION")
            ));
            ui.label(
                "If the startup check is on (Settings), BCF sends one request to the GitHub API to see whether a newer release exists. Nothing is downloaded automatically unless you turn that on in Settings.",
            );
            ui.label(egui::RichText::new(updater::auto_update_platform_note()).size(11.0));
            if let Some(release) = &self.available_update {
                ui.label(
                    egui::RichText::new(format!(
                        "BCF {} is available — see the banner at the top of the window.",
                        updater::display_version(&release.tag)
                    ))
                    .strong(),
                );
            }
            let label = if self.update_checking {
                "Checking for updates…"
            } else {
                "Check for updates"
            };
            if ui
                .add_enabled(!self.update_checking, egui::Button::new(label))
                .clicked()
            {
                let ctx = ui.ctx().clone();
                self.start_update_check(&ctx, true);
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Activity log").strong());
            if ui.small_button("Copy").clicked() {
                let text = self.status.join("\n");
                self.copied("activity log", text, ui.ctx());
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("about_log")
            .max_height(220.0)
            .show(ui, |ui| {
                for line in self.status.iter().rev().take(60) {
                    ui.label(egui::RichText::new(line).size(12.0));
                }
            });
    }
}

// ---------------------------------------------------------------------------
// Small UI helpers
// ---------------------------------------------------------------------------

fn kv(ui: &mut egui::Ui, k: &str, v: &str) {
    ui.label(egui::RichText::new(k).color(egui::Color32::GRAY));
    ui.label(v);
    ui.end_row();
}

fn kv_line(ui: &mut egui::Ui, k: &str, v: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("{k}: ")).strong());
        ui.label(v);
    });
}

/// Report output path with the extension matching the chosen kind.
fn report_path_for(input: &str, kind: report::ReportKind) -> PathBuf {
    let ext = match kind {
        report::ReportKind::Markdown => "md",
        report::ReportKind::Html => "html",
    };
    let t = input.trim();
    if t.is_empty() {
        return PathBuf::from(format!("bcf-report.{ext}"));
    }
    let mut p = PathBuf::from(t);
    if p.extension().is_none() {
        p.set_extension(ext);
    } else if p.extension().and_then(|e| e.to_str()) != Some(ext) {
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "bcf-report".into());
        let parent = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
        p = parent.join(format!("{stem}.{ext}"));
    }
    p
}
