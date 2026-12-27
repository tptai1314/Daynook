use std::sync::Arc;

use chrono::NaiveDate;
use uuid::Uuid;

use crate::domain::analytics::{
    analytics_period_windows, compute_period_delta, compute_period_metrics,
    compute_weekday_breakdown, AnalyticsOverview, AnalyticsRange,
};
use crate::domain::error::DomainError;
use crate::service::ports::AnalyticsRepository;

pub struct AnalyticsService {
    analytics_repo: Arc<dyn AnalyticsRepository>,
}

impl AnalyticsService {
    pub fn new(analytics_repo: Arc<dyn AnalyticsRepository>) -> Self {
        Self { analytics_repo }
    }

    /// Aggregates Tasks, Fair-calculated Habits, and Focus Sessions across 5 timeframes
    /// (`4w`, `8w`, `12w`, `6m`, `1y`), comparing current vs previous period and breaking down
    /// Mon–Sun normalized 0–100 composite productivity scores.
    pub async fn get_overview(
        &self,
        user_id: Uuid,
        range: AnalyticsRange,
        today: NaiveDate,
    ) -> Result<AnalyticsOverview, DomainError> {
        let (current_window, previous_window) = analytics_period_windows(range, today);

        let dataset = self
            .analytics_repo
            .fetch_analytics_dataset(user_id, previous_window.start, current_window.end)
            .await?;

        let current_period = compute_period_metrics(current_window, &dataset);
        let previous_period = compute_period_metrics(previous_window, &dataset);
        let delta_pct = compute_period_delta(&current_period, &previous_period);
        let (weekday_performance, best_weekday) =
            compute_weekday_breakdown(current_window, &dataset);

        Ok(AnalyticsOverview {
            range,
            current_period,
            previous_period,
            delta_pct,
            weekday_performance,
            best_weekday,
        })
    }
}
