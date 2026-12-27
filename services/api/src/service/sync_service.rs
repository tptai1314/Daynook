use std::sync::Arc;

use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::sync::{
    validate_entity_type, SyncOperationInput, SyncPullResult, SyncPushResult, MAX_SYNC_PUSH_OPS,
};
use crate::service::ports::SyncRepository;

const DEFAULT_PULL_LIMIT: i64 = 500;

pub struct SyncService {
    sync_repo: Arc<dyn SyncRepository>,
    clock: Arc<dyn Clock>,
}

impl SyncService {
    pub fn new(sync_repo: Arc<dyn SyncRepository>) -> Self {
        Self::with_clock(sync_repo, Arc::new(SystemClock))
    }

    pub fn with_clock(sync_repo: Arc<dyn SyncRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { sync_repo, clock }
    }

    /// Applies a batch of offline/multi-device operations idempotently by `op_id`
    /// using field-level merge semantics so concurrent changes on distinct fields never clobber.
    pub async fn push_operations(
        &self,
        user_id: Uuid,
        operations: Vec<SyncOperationInput>,
    ) -> Result<SyncPushResult, DomainError> {
        if operations.len() > MAX_SYNC_PUSH_OPS {
            return Err(DomainError::single_field(
                "operations",
                format!("Mỗi lần đồng bộ chỉ được gửi tối đa {MAX_SYNC_PUSH_OPS} thao tác."),
            ));
        }

        let now = self.clock.now_utc();
        let mut applied_op_ids = Vec::with_capacity(operations.len());
        let mut merged_entities = Vec::new();

        for mut op in operations {
            let canonical_type = validate_entity_type(&op.entity_type)?;
            op.entity_type = canonical_type.to_string();

            // Idempotency replay guard: if this op_id was already processed, acknowledge without duplicating
            if self.sync_repo.has_processed_op(user_id, op.op_id).await? {
                applied_op_ids.push(op.op_id);
                continue;
            }

            if let Some(merged) = self
                .sync_repo
                .apply_field_level_operation(user_id, &op, now)
                .await?
            {
                merged_entities.push(merged);
            }
            applied_op_ids.push(op.op_id);
        }

        let latest_seq = self.sync_repo.get_latest_sync_seq(user_id).await?;

        Ok(SyncPushResult {
            latest_seq,
            applied_op_ids,
            merged_entities,
        })
    }

    /// Pulls all incremental entity deltas with `sync_seq > since_seq` for multi-device convergence.
    pub async fn pull_changes(
        &self,
        user_id: Uuid,
        since_seq: i64,
    ) -> Result<SyncPullResult, DomainError> {
        if since_seq < 0 {
            return Err(DomainError::single_field(
                "since_seq",
                "Con trỏ đồng bộ since_seq không được âm.",
            ));
        }
        self.sync_repo
            .pull_changes_since(user_id, since_seq, DEFAULT_PULL_LIMIT)
            .await
    }
}
