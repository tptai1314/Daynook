use std::collections::HashMap;
use std::sync::Arc;

use rust_xlsxwriter::{Format, Workbook};
use uuid::Uuid;

use crate::domain::analytics::ExportWorkbookSnapshot;
use crate::domain::error::DomainError;
use crate::service::ports::AnalyticsRepository;

pub struct ExportService {
    analytics_repo: Arc<dyn AnalyticsRepository>,
}

impl ExportService {
    pub fn new(analytics_repo: Arc<dyn AnalyticsRepository>) -> Self {
        Self { analytics_repo }
    }

    /// Fetches all user data across all modules and compiles a 6-sheet Excel (`.xlsx`) workbook.
    pub async fn export_user_workbook(&self, user_id: Uuid) -> Result<Vec<u8>, DomainError> {
        let snapshot = self.analytics_repo.fetch_export_snapshot(user_id).await?;
        build_excel_bytes(&snapshot)
    }
}

/// Pure deterministic builder generating a 6-sheet `.xlsx` binary from an `ExportWorkbookSnapshot`.
pub fn build_excel_bytes(snapshot: &ExportWorkbookSnapshot) -> Result<Vec<u8>, DomainError> {
    let mut workbook = Workbook::new();
    let header_fmt = Format::new().set_bold();

    // Sheet 1: Công việc & Việc con
    {
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Cong viec")
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi tạo sheet Công việc: {e}")))?;
        let headers = [
            "Ngày",
            "Tiêu đề đầu việc",
            "Mức ưu tiên",
            "Giờ hẹn",
            "Hoàn thành",
            "Việc con đã xong",
            "Tổng việc con",
            "Chi tiết việc con",
        ];
        write_headers(sheet, &headers, &header_fmt)?;

        for (idx, task) in snapshot.tasks.iter().enumerate() {
            let r = (idx + 1) as u32;
            let done_sub = task.subtasks.iter().filter(|s| s.is_completed).count();
            let sub_summary = task
                .subtasks
                .iter()
                .map(|s| {
                    if s.is_completed {
                        format!("[x] {}", s.title)
                    } else {
                        format!("[ ] {}", s.title)
                    }
                })
                .collect::<Vec<_>>()
                .join("; ");

            write_row_strings(
                sheet,
                r,
                &[
                    task.scheduled_date.to_string(),
                    task.title.clone(),
                    task.priority.as_str().to_string(),
                    task.due_time
                        .map(|t| t.format("%H:%M").to_string())
                        .unwrap_or_default(),
                    if task.is_completed { "Có" } else { "Chưa" }.to_string(),
                    done_sub.to_string(),
                    task.subtasks.len().to_string(),
                    sub_summary,
                ],
            )?;
        }
    }

    // Sheet 2: Mục tiêu & Các bước
    {
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Muc tieu")
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi tạo sheet Mục tiêu: {e}")))?;
        let area_names: HashMap<Uuid, &str> = snapshot
            .life_areas
            .iter()
            .map(|a| (a.id, a.name.as_str()))
            .collect();

        let headers = [
            "Lĩnh vực",
            "Mục tiêu",
            "Trạng thái",
            "Ngày bắt đầu",
            "Hạn hoàn thành",
            "Số bước hoàn thành",
            "Tổng số bước",
            "Danh sách bước",
        ];
        write_headers(sheet, &headers, &header_fmt)?;

        for (idx, goal) in snapshot.goals.iter().enumerate() {
            let r = (idx + 1) as u32;
            let area = area_names
                .get(&goal.life_area_id)
                .copied()
                .unwrap_or("Khác");
            let done_steps = goal.steps.iter().filter(|s| s.is_completed).count();
            let step_list = goal
                .steps
                .iter()
                .map(|s| {
                    if s.is_completed {
                        format!("[x] {}", s.title)
                    } else {
                        format!("[ ] {}", s.title)
                    }
                })
                .collect::<Vec<_>>()
                .join("; ");

            write_row_strings(
                sheet,
                r,
                &[
                    area.to_string(),
                    goal.title.clone(),
                    goal.status.as_str().to_string(),
                    goal.start_date.to_string(),
                    goal.due_date.to_string(),
                    done_steps.to_string(),
                    goal.steps.len().to_string(),
                    step_list,
                ],
            )?;
        }
    }

    // Sheet 3: Thói quen & Nhật ký
    {
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Thoi quen")
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi tạo sheet Thói quen: {e}")))?;
        let habit_names: HashMap<Uuid, &str> = snapshot
            .habits
            .iter()
            .map(|h| (h.id, h.name.as_str()))
            .collect();

        let headers = [
            "Ngày ghi nhận",
            "Thói quen",
            "Đánh dấu Tick",
            "Giá trị định lượng",
        ];
        write_headers(sheet, &headers, &header_fmt)?;

        for (idx, log) in snapshot.habit_logs.iter().enumerate() {
            let r = (idx + 1) as u32;
            let name = habit_names.get(&log.habit_id).copied().unwrap_or("Thói quen");
            write_row_strings(
                sheet,
                r,
                &[
                    log.log_date.to_string(),
                    name.to_string(),
                    match log.is_checked {
                        Some(true) => "Đã tích".to_string(),
                        Some(false) => "Chưa tích".to_string(),
                        None => String::new(),
                    },
                    log.numeric_value.map(|v| v.to_string()).unwrap_or_default(),
                ],
            )?;
        }
    }

    // Sheet 4: Kế hoạch tuần
    {
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Ke hoach tuan")
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi tạo sheet Kế hoạch tuần: {e}")))?;
        let headers = ["Loại ghi chú", "Ngày / Tuần bắt đầu", "Nội dung"];
        write_headers(sheet, &headers, &header_fmt)?;

        let mut row_idx = 1_u32;
        for plan in &snapshot.weekly_plans {
            write_row_strings(
                sheet,
                row_idx,
                &[
                    "Ghi chú tuần".to_string(),
                    plan.week_start_date.to_string(),
                    plan.weekly_note.clone(),
                ],
            )?;
            row_idx += 1;
        }
        for note in &snapshot.weekly_day_notes {
            write_row_strings(
                sheet,
                row_idx,
                &[
                    "Ghi chú ngày".to_string(),
                    note.note_date.to_string(),
                    note.content.clone(),
                ],
            )?;
            row_idx += 1;
        }
    }

    // Sheet 5: Kế hoạch năm
    {
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Ke hoach nam")
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi tạo sheet Kế hoạch năm: {e}")))?;
        let headers = [
            "Năm / Tháng",
            "Loại mục",
            "Tiêu đề / Từ khóa",
            "Ưu tiên / Tầm nhìn",
            "Trạng thái",
        ];
        write_headers(sheet, &headers, &header_fmt)?;

        let mut row_idx = 1_u32;
        for yp in &snapshot.yearly_plans {
            write_row_strings(
                sheet,
                row_idx,
                &[
                    yp.year.to_string(),
                    "Tổng quan năm".to_string(),
                    yp.keyword_of_year.clone(),
                    yp.vision.clone(),
                    String::new(),
                ],
            )?;
            row_idx += 1;
        }
        for item in &snapshot.yearly_month_items {
            write_row_strings(
                sheet,
                row_idx,
                &[
                    format!("Tháng {}", item.month),
                    "Kế hoạch tháng".to_string(),
                    item.title.clone(),
                    item.priority.as_str().to_string(),
                    if item.is_completed { "Hoàn thành" } else { "Đang làm" }.to_string(),
                ],
            )?;
            row_idx += 1;
        }
    }

    // Sheet 6: Tập trung sâu
    {
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Tap trung sau")
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi tạo sheet Tập trung sâu: {e}")))?;
        let headers = [
            "Ngày",
            "Bắt đầu (UTC)",
            "Kết thúc (UTC)",
            "Dự kiến (phút)",
            "Thực tế (phút)",
            "Trạng thái",
        ];
        write_headers(sheet, &headers, &header_fmt)?;

        for (idx, session) in snapshot.focus_sessions.iter().enumerate() {
            let r = (idx + 1) as u32;
            write_row_strings(
                sheet,
                r,
                &[
                    session.focus_date.to_string(),
                    session.started_at.format("%Y-%m-%d %H:%M").to_string(),
                    session.ended_at.format("%Y-%m-%d %H:%M").to_string(),
                    (session.planned_seconds / 60).to_string(),
                    (session.actual_seconds / 60).to_string(),
                    session.status.as_str().to_string(),
                ],
            )?;
        }
    }

    workbook
        .save_to_buffer()
        .map_err(|e| DomainError::Infrastructure(format!("Không thể xuất tệp Excel: {e}")))
}

fn write_headers(
    sheet: &mut rust_xlsxwriter::Worksheet,
    headers: &[&str],
    fmt: &Format,
) -> Result<(), DomainError> {
    for (col, title) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(0, col as u16, *title, fmt)
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi ghi tiêu đề Excel: {e}")))?;
    }
    Ok(())
}

fn write_row_strings(
    sheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    values: &[String],
) -> Result<(), DomainError> {
    for (col, val) in values.iter().enumerate() {
        sheet
            .write_string(row, col as u16, val)
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi ghi dòng Excel: {e}")))?;
    }
    Ok(())
}
