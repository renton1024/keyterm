//! 基于 gpui-kit `Select` 的成熟下拉选择器，用于设置页枚举项。

use gpui::{App, AppContext, Entity, SharedString, Window};
use gpui_kit::component::{
    IndexPath,
    searchable_list::{SearchableListDelegate, SearchableListItem},
    select::{Select, SelectEvent, SelectState},
};

/// 下拉选项：`(展示文案, 稳定值)`。
#[derive(Clone)]
pub struct ChoiceItem {
    pub label: String,
    pub value: String,
}

impl SearchableListItem for ChoiceItem {
    type Value = String;

    fn title(&self) -> SharedString {
        SharedString::new(self.label.clone())
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

#[derive(Clone)]
pub struct ChoiceDelegate {
    items: Vec<ChoiceItem>,
}

impl ChoiceDelegate {
    pub fn new(items: Vec<(&str, &str)>) -> Self {
        Self {
            items: items
                .into_iter()
                .map(|(label, value)| ChoiceItem {
                    label: label.to_string(),
                    value: value.to_string(),
                })
                .collect(),
        }
    }
}

impl SearchableListDelegate for ChoiceDelegate {
    type Item = ChoiceItem;

    fn items_count(&self, _section: usize) -> usize {
        self.items.len()
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        self.items.get(ix.row)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SearchableListItem<Value = V>,
        V: PartialEq,
    {
        self.items
            .iter()
            .position(|item| item.value() == value)
            .map(IndexPath::new)
    }
}

/// 设置页需要下拉选择的枚举项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceKind {
    Backend,
    Appearance,
    Language,
    ConnectionMode,
    HistorySource,
    TextScale,
    UiFont,
    MonoFont,
    Terminal,
}

impl ChoiceKind {
    pub const ALL: [Self; 9] = [
        Self::Backend,
        Self::Appearance,
        Self::Language,
        Self::ConnectionMode,
        Self::HistorySource,
        Self::TextScale,
        Self::UiFont,
        Self::MonoFont,
        Self::Terminal,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Backend => 0,
            Self::Appearance => 1,
            Self::Language => 2,
            Self::ConnectionMode => 3,
            Self::HistorySource => 4,
            Self::TextScale => 5,
            Self::UiFont => 6,
            Self::MonoFont => 7,
            Self::Terminal => 8,
        }
    }

    pub fn options(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Self::Backend => vec![
                (crate::tr!("GPUI（独立原生控件，默认）"), "gpui"),
                (crate::tr!("CPUI（即时模式 CPU 绘制）"), "cpui"),
            ],
            Self::Appearance => vec![
                (crate::tr!("跟随系统"), "system"),
                (crate::tr!("浅色"), "light"),
                (crate::tr!("深色"), "dark"),
            ],
            Self::Language => vec![
                (crate::i18n::Language::System.label(), "system"),
                (crate::i18n::Language::ZhCn.label(), "zh_cn"),
                (crate::i18n::Language::ZhTw.label(), "zh_tw"),
                (crate::i18n::Language::En.label(), "en"),
                (crate::i18n::Language::Ja.label(), "ja"),
                (crate::i18n::Language::Ko.label(), "ko"),
            ],
            Self::ConnectionMode => vec![
                (crate::tr!("内置客户端"), "embedded"),
                (crate::tr!("系统终端 + ssh 命令"), "system"),
            ],
            Self::HistorySource => vec![
                (crate::tr!("本机 + 远端主机"), "both"),
                (crate::tr!("仅本机历史文件"), "local"),
                (crate::tr!("仅远端主机历史"), "remote"),
            ],
            Self::TextScale => vec![
                (crate::tr!("系统文字大小"), "system"),
                (crate::tr!("紧凑（90%）"), "compact"),
                (crate::tr!("标准（100%）"), "normal"),
                (crate::tr!("大号（115%）"), "large"),
                (crate::tr!("特大（130%）"), "xlarge"),
            ],
            Self::UiFont => vec![
                (crate::tr!("系统默认"), "system"),
                ("PingFang SC", "pingfang"),
                ("SF Pro Text", "sfpro"),
                ("Helvetica Neue", "helvetica"),
                ("Arial", "arial"),
            ],
            Self::MonoFont => vec![
                (crate::tr!("系统默认"), "system"),
                ("Menlo", "menlo"),
                ("SF Mono", "sfmono"),
                ("Monaco", "monaco"),
                ("JetBrains Mono", "jetbrains"),
                ("Fira Code", "firacode"),
                ("Consolas", "consolas"),
                ("DejaVu Sans Mono", "dejavu"),
            ],
            Self::Terminal => vec![
                (crate::tr!("自动选择"), "auto"),
                ("iTerm2", "iterm2"),
                ("Terminal.app", "terminal_app"),
                ("Windows Terminal", "windows_terminal"),
                ("PowerShell", "powershell"),
                ("cmd.exe", "cmd"),
                ("GNOME Terminal", "gnome"),
                ("Konsole", "konsole"),
                ("xterm", "xterm"),
            ],
        }
    }

    pub fn current_value(self, settings: &crate::config::Settings) -> &'static str {
        match self {
            Self::Backend => match settings.render_backend {
                crate::config::RenderBackend::Gpui => "gpui",
                crate::config::RenderBackend::Cpui => "cpui",
            },
            Self::Appearance => match settings.appearance {
                crate::config::AppearanceMode::System => "system",
                crate::config::AppearanceMode::Light => "light",
                crate::config::AppearanceMode::Dark => "dark",
            },
            Self::Language => match settings.language {
                crate::i18n::Language::System => "system",
                crate::i18n::Language::ZhCn => "zh_cn",
                crate::i18n::Language::ZhTw => "zh_tw",
                crate::i18n::Language::En => "en",
                crate::i18n::Language::Ja => "ja",
                crate::i18n::Language::Ko => "ko",
            },
            Self::ConnectionMode => match settings.connection_mode {
                crate::config::ConnectionMode::Embedded => "embedded",
                crate::config::ConnectionMode::SystemTerminal => "system",
            },
            Self::HistorySource => match settings.history_source {
                crate::embedded::history::HistorySource::Both => "both",
                crate::embedded::history::HistorySource::Local => "local",
                crate::embedded::history::HistorySource::Remote => "remote",
            },
            Self::TextScale => match settings.text_scale {
                crate::config::TextScaleMode::System => "system",
                crate::config::TextScaleMode::Compact => "compact",
                crate::config::TextScaleMode::Normal => "normal",
                crate::config::TextScaleMode::Large => "large",
                crate::config::TextScaleMode::ExtraLarge => "xlarge",
            },
            Self::UiFont => match settings.ui_font {
                crate::config::UiFont::System => "system",
                crate::config::UiFont::PingFang => "pingfang",
                crate::config::UiFont::SFPro => "sfpro",
                crate::config::UiFont::HelveticaNeue => "helvetica",
                crate::config::UiFont::Arial => "arial",
            },
            Self::MonoFont => match settings.mono_font {
                crate::config::MonoFont::System => "system",
                crate::config::MonoFont::Menlo => "menlo",
                crate::config::MonoFont::SFMono => "sfmono",
                crate::config::MonoFont::Monaco => "monaco",
                crate::config::MonoFont::JetBrainsMono => "jetbrains",
                crate::config::MonoFont::FiraCode => "firacode",
                crate::config::MonoFont::Consolas => "consolas",
                crate::config::MonoFont::DejaVuSansMono => "dejavu",
            },
            Self::Terminal => match settings.terminal {
                crate::config::TerminalChoice::Auto => "auto",
                crate::config::TerminalChoice::Iterm2 => "iterm2",
                crate::config::TerminalChoice::TerminalApp => "terminal_app",
                crate::config::TerminalChoice::WindowsTerminal => "windows_terminal",
                crate::config::TerminalChoice::Powershell => "powershell",
                crate::config::TerminalChoice::Cmd => "cmd",
                crate::config::TerminalChoice::GnomeTerminal => "gnome",
                crate::config::TerminalChoice::Konsole => "konsole",
                crate::config::TerminalChoice::Xterm => "xterm",
            },
        }
    }
}

pub type ChoiceState = Entity<SelectState<ChoiceDelegate>>;
pub type ChoiceSelect = Select<ChoiceDelegate>;

pub fn new_state(
    kind: ChoiceKind,
    current: &str,
    window: &mut Window,
    cx: &mut App,
) -> ChoiceState {
    let delegate = ChoiceDelegate::new(kind.options());
    let current = current.to_string();
    let selected = delegate
        .position(&current)
        .or_else(|| (delegate.items_count(0) > 0).then_some(IndexPath::new(0)));
    cx.new(|cx| SelectState::new(delegate, selected, window, cx))
}

pub fn select(state: &ChoiceState, label: &str) -> ChoiceSelect {
    Select::new(state)
        .accessibility_label(label.to_string())
        .menu_width(gpui::px(240.0))
}

/// 下拉选中事件携带的确认值。
pub type ChoiceConfirm = SelectEvent<ChoiceDelegate>;

impl super::RootView {
    pub fn apply_choice(&mut self, kind: ChoiceKind, value: &str, cx: &mut gpui::Context<Self>) {
        let settings = &mut self.model.settings;
        match kind {
            ChoiceKind::Backend => {
                let backend = if value == "cpui" {
                    crate::config::RenderBackend::Cpui
                } else {
                    crate::config::RenderBackend::Gpui
                };
                if settings.render_backend == backend {
                    return;
                }
                settings.render_backend = backend;
                self.model.save_settings();
                crate::config::RESTART_FOR_BACKEND
                    .store(true, std::sync::atomic::Ordering::Release);
                cx.quit();
                return;
            }
            ChoiceKind::Appearance => {
                settings.appearance = match value {
                    "light" => crate::config::AppearanceMode::Light,
                    "dark" => crate::config::AppearanceMode::Dark,
                    _ => crate::config::AppearanceMode::System,
                };
                super::apply_appearance(&settings.appearance, cx);
            }
            ChoiceKind::Language => {
                settings.language = match value {
                    "zh_cn" => crate::i18n::Language::ZhCn,
                    "zh_tw" => crate::i18n::Language::ZhTw,
                    "en" => crate::i18n::Language::En,
                    "ja" => crate::i18n::Language::Ja,
                    "ko" => crate::i18n::Language::Ko,
                    _ => crate::i18n::Language::System,
                };
                crate::i18n::set(settings.language);
                super::menu::install(cx);
            }
            ChoiceKind::ConnectionMode => {
                settings.connection_mode = if value == "system" {
                    crate::config::ConnectionMode::SystemTerminal
                } else {
                    crate::config::ConnectionMode::Embedded
                };
            }
            ChoiceKind::HistorySource => {
                settings.history_source = match value {
                    "local" => crate::embedded::history::HistorySource::Local,
                    "remote" => crate::embedded::history::HistorySource::Remote,
                    _ => crate::embedded::history::HistorySource::Both,
                };
            }
            ChoiceKind::TextScale => {
                settings.text_scale = match value {
                    "compact" => crate::config::TextScaleMode::Compact,
                    "normal" => crate::config::TextScaleMode::Normal,
                    "large" => crate::config::TextScaleMode::Large,
                    "xlarge" => crate::config::TextScaleMode::ExtraLarge,
                    _ => crate::config::TextScaleMode::System,
                };
            }
            ChoiceKind::UiFont => {
                settings.ui_font = match value {
                    "pingfang" => crate::config::UiFont::PingFang,
                    "sfpro" => crate::config::UiFont::SFPro,
                    "helvetica" => crate::config::UiFont::HelveticaNeue,
                    "arial" => crate::config::UiFont::Arial,
                    _ => crate::config::UiFont::System,
                };
                super::theme::apply_fonts(settings, cx);
            }
            ChoiceKind::MonoFont => {
                settings.mono_font = match value {
                    "menlo" => crate::config::MonoFont::Menlo,
                    "sfmono" => crate::config::MonoFont::SFMono,
                    "monaco" => crate::config::MonoFont::Monaco,
                    "jetbrains" => crate::config::MonoFont::JetBrainsMono,
                    "firacode" => crate::config::MonoFont::FiraCode,
                    "consolas" => crate::config::MonoFont::Consolas,
                    "dejavu" => crate::config::MonoFont::DejaVuSansMono,
                    _ => crate::config::MonoFont::System,
                };
                super::theme::apply_fonts(settings, cx);
            }
            ChoiceKind::Terminal => {
                settings.terminal = match value {
                    "iterm2" => crate::config::TerminalChoice::Iterm2,
                    "terminal_app" => crate::config::TerminalChoice::TerminalApp,
                    "windows_terminal" => crate::config::TerminalChoice::WindowsTerminal,
                    "powershell" => crate::config::TerminalChoice::Powershell,
                    "cmd" => crate::config::TerminalChoice::Cmd,
                    "gnome" => crate::config::TerminalChoice::GnomeTerminal,
                    "konsole" => crate::config::TerminalChoice::Konsole,
                    "xterm" => crate::config::TerminalChoice::Xterm,
                    _ => crate::config::TerminalChoice::Auto,
                };
            }
        }
        self.model.save_settings();
        cx.notify();
    }

    pub fn sync_choice_selects(&self, window: &mut Window, cx: &mut gpui::Context<Self>) {
        for (kind, state) in ChoiceKind::ALL.iter().zip(self.choice_selects.iter()) {
            let current = kind.current_value(&self.model.settings).to_string();
            let selected = state.read(cx).selected_value().cloned();
            if selected.as_deref() != Some(current.as_str()) {
                state.update(cx, |select, cx| {
                    select.set_selected_value(&current, window, cx)
                });
            }
        }
    }
}
