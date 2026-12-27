use axum::extract::{Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;

use crate::domain::analytics::AnalyticsRange;
use crate::presentation::dto::analytics_sync_dto::{
    AnalyticsOverviewQuery, AnalyticsOverviewResponse, FeedbackSubmissionDto,
    SubmitFeedbackRequest, SyncPullQuery, SyncPullResponse, SyncPushRequest, SyncPushResponse,
    TutorialChapterDto,
};
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{AppState, AuthenticatedUser};
use crate::service::support_service::SubmitFeedbackInput;

/// `GET /api/v1/analytics/overview?range=4w|8w|12w|6m|1y&today=YYYY-MM-DD`
pub async fn get_analytics_overview(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Query(query): Query<AnalyticsOverviewQuery>,
) -> Result<Json<AnalyticsOverviewResponse>, ApiError> {
    let range = AnalyticsRange::parse(&query.range)?;
    let overview = state
        .analytics_service
        .get_overview(user.user_id, range, query.today)
        .await?;
    Ok(Json(overview.into()))
}

/// `GET /api/v1/export/excel`
pub async fn export_excel(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<impl IntoResponse, ApiError> {
    let bytes = state
        .export_service
        .export_user_workbook(user.user_id)
        .await?;

    let today_str = state.clock.now_utc().format("%Y-%m-%d");
    let filename = format!("attachment; filename=\"daynook-export-{today_str}.xlsx\"");

    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
    );
    if let Ok(disp) = HeaderValue::from_str(&filename) {
        headers.insert(CONTENT_DISPOSITION, disp);
    }

    Ok((StatusCode::OK, headers, bytes))
}

/// `POST /api/v1/sync/push`
pub async fn sync_push(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(body): Json<SyncPushRequest>,
) -> Result<Json<SyncPushResponse>, ApiError> {
    let ops = body.operations.into_iter().map(Into::into).collect();
    let result = state
        .sync_service
        .push_operations(user.user_id, ops)
        .await?;
    Ok(Json(result.into()))
}

/// `GET /api/v1/sync/pull?since_seq=0`
pub async fn sync_pull(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Query(query): Query<SyncPullQuery>,
) -> Result<Json<SyncPullResponse>, ApiError> {
    let result = state
        .sync_service
        .pull_changes(user.user_id, query.since_seq)
        .await?;
    Ok(Json(result.into()))
}

/// `GET /api/v1/support/tutorials`
pub async fn list_support_tutorials(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
) -> Json<Vec<TutorialChapterDto>> {
    Json(state.support_service.list_tutorial_chapters())
}

/// `POST /api/v1/support/feedback`
pub async fn submit_support_feedback(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(body): Json<SubmitFeedbackRequest>,
) -> Result<(StatusCode, Json<FeedbackSubmissionDto>), ApiError> {
    let saved = state
        .support_service
        .submit_feedback(
            user.user_id,
            SubmitFeedbackInput {
                category: body.category,
                subject: body.subject,
                message: body.message,
                client_context: body.client_context,
            },
        )
        .await?;

    Ok((StatusCode::CREATED, Json(saved.into())))
}
