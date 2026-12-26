//! 拉取和推送表单的远程分支候选。推送时直接用目标分支输入框筛选，允许填写新分支名。

use super::{App, BranchRow, GitAnchor, SCATTERED, rate};
use crate::app::Font;
use crate::app::git::branch::split_upstream;
use crate::app::git::form::{Direction, FormKind};
use winc_layout::DialogPart;

impl App {
    /// 单仓库推送可以编辑目标分支。
    pub(in crate::app) fn is_push_dialog(&self) -> bool {
        matches!(self.overlays.form_dialog.as_ref().map(|d| &d.kind),
            Some(FormKind::Transfer(f)) if !f.is_multi_push() && matches!(f.direction, Direction::Push(_)))
    }

    /// 推送候选与表单共用输入框，不另设搜索框。
    pub(crate) fn picking_push_branch(&self) -> bool {
        self.picker_chooses_form_base() && self.is_push_dialog()
    }

    /// 保留表单输入焦点，候选列表只接收导航和确认。
    pub(in crate::app) fn suggest_push_branches(&mut self) {
        let Some(dialog) = &self.overlays.form_dialog else {
            return;
        };
        if dialog.focus != DialogPart::Branch || !self.is_push_dialog() {
            return;
        }
        if self.picker_chooses_form_base() {
            self.overlays.picker.input.set_text(dialog.name.text());
            self.picker_refresh();
            self.relayout();
        } else {
            let query = dialog.name.text().to_owned();
            self.show_git_picker(GitAnchor::FormBase, None, &query);
        }
    }

    /// 长名称可向输入框两侧延伸，但不超出窗口。
    pub(super) fn push_branch_width(&self, field: f32, most: f32) -> f32 {
        let mut width = field.min(most);
        if let Some(rows) = self.overlays.picker.branch_rows()
            && let Some(renderer) = &self.frame.renderer
        {
            let font = Font::ui(self.fonts.ui);
            for row in rows {
                if let BranchRow::Branch { label, .. } = row {
                    // 列表左右留白和分支图标。
                    width = width.max(renderer.font_system().measure(font, label) + 48.0);
                    if width >= most {
                        return most;
                    }
                }
            }
        }
        width
    }

    /// 表单选择器正在选择传输分支时，返回表单当前指定的远程。
    pub(super) fn transfer_branch_remote(&self) -> Option<&str> {
        let dialog = self.overlays.form_dialog.as_ref()?;
        let FormKind::Transfer(form) = &dialog.kind else {
            return None;
        };
        self.picker_chooses_form_base()
            .then_some(dialog.base.as_deref().unwrap_or(&form.remote))
    }

    pub(super) fn transfer_branch_rows(&self, remote: &str, query: &[char]) -> Vec<BranchRow> {
        let mut rows = Vec::new();
        let mut contiguous = false;
        for (index, branch) in self
            .git
            .branches
            .iter()
            .enumerate()
            .filter(|(_, b)| b.remote)
        {
            let Some((owner, name)) = split_upstream(&branch.name, &self.git.remotes) else {
                continue;
            };
            if owner != remote {
                continue;
            }
            if !query.is_empty() {
                let Some(score) = rate(query, name) else {
                    continue;
                };
                // 与分支树相同，有连续命中时只保留连续命中的分支。
                if score < SCATTERED && !contiguous {
                    rows.clear();
                    contiguous = true;
                } else if score >= SCATTERED && contiguous {
                    continue;
                }
            }
            rows.push(BranchRow::Branch {
                index,
                depth: 0,
                label: name.to_owned(),
            });
        }

        rows
    }
}
