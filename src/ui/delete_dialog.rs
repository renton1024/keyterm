use cpui::Ui;

use crate::model::Host;

use super::{Action, DELETE_DIALOG};

/// 删除确认对话框；确认后返回 `Action::ConfirmDelete`。
pub fn show(ui: &mut Ui<'_>, target: Option<&Host>) -> Action {
    let Some(host) = target else {
        return Action::None;
    };
    if ui
        .alert_dialog(DELETE_DIALOG, tr!("删除这台主机？"))
        .description(tf!(
            "「{}」({}) 将从配置中移除，此操作不可撤销。",
            host.name,
            host.host
        ))
        .cancel(tr!("取消"))
        .confirm(tr!("删除"))
        .danger()
        .confirmed()
    {
        return Action::ConfirmDelete(host.id.clone());
    }
    Action::None
}
