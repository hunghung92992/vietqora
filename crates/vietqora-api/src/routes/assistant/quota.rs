//! Hạn mức ngày nguyên tử theo phòng xét nghiệm (`public.ai_usage_daily`).
//!
//! Dùng `INSERT ... ON CONFLICT (tenant_id, usage_date) DO UPDATE ... WHERE request_count < $2`
//! theo ngày nghiệp vụ `Asia/Ho_Chi_Minh` để triệt tiêu race condition khi nhiều request bắn đồng thời.

use chrono::NaiveDate;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

/// Ghi log `sqlx::Error` (không lộ bí mật) và quy đổi sang `ApiError::database_unavailable()`.
pub(super) fn db_unavailable(op: &'static str, err: sqlx::Error) -> ApiError {
    tracing::warn!(op, error = %err, "Lỗi truy vấn PostgreSQL trong MOD-AI");
    ApiError::database_unavailable()
}

/// Đọc số lượt đã sử dụng trong ngày hôm nay (`Asia/Ho_Chi_Minh`) của Lab hiện tại.
pub async fn get_daily_used(tx: &mut TenantTx<'_>) -> Result<i32, ApiError> {
    let tenant_id = tx.tenant_id();
    let row = sqlx::query(
        r#"
        SELECT request_count
        FROM public.ai_usage_daily
        WHERE tenant_id = $1
          AND usage_date = (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
        "#,
    )
    .bind(tenant_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_daily_used", e))?;

    match row {
        Some(r) => r
            .try_get::<i32, _>("request_count")
            .map_err(|_| ApiError::internal()),
        None => Ok(0),
    }
}

/// Cấp phát nguyên tử 1 lượt hỏi AI trong ngày. Trả `(request_count, usage_date)` hoặc `429 RATE_LIMITED`.
pub async fn reserve_daily_quota(
    tx: &mut TenantTx<'_>,
    limit: i32,
) -> Result<(i32, NaiveDate), ApiError> {
    if limit <= 0 {
        return Err(ApiError::rate_limited(
            "Phòng xét nghiệm đã đạt hạn mức câu hỏi Trợ lý AI trong ngày. Vui lòng thử lại vào ngày mai.",
        ));
    }

    let tenant_id = tx.tenant_id();
    let row = sqlx::query(
        r#"
        INSERT INTO public.ai_usage_daily (tenant_id, usage_date, request_count, tokens_total)
        VALUES ($1, (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date, 1, 0)
        ON CONFLICT (tenant_id, usage_date) DO UPDATE
          SET request_count = ai_usage_daily.request_count + 1
          WHERE ai_usage_daily.request_count < $2
        RETURNING request_count, usage_date
        "#,
    )
    .bind(tenant_id)
    .bind(limit)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("reserve_daily_quota", e))?;

    match row {
        Some(r) => {
            let count: i32 = r
                .try_get("request_count")
                .map_err(|_| ApiError::internal())?;
            let usage_date: NaiveDate =
                r.try_get("usage_date").map_err(|_| ApiError::internal())?;
            Ok((count, usage_date))
        }
        None => Err(ApiError::rate_limited(
            "Phòng xét nghiệm đã đạt hạn mức câu hỏi Trợ lý AI trong ngày. Vui lòng thử lại vào ngày mai.",
        )),
    }
}

/// Cộng dồn tổng số token tiêu thụ vào đúng `usage_date` đã cấp quota (tránh lệch qua nửa đêm).
pub async fn add_tokens_usage(
    tx: &mut TenantTx<'_>,
    usage_date: NaiveDate,
    tokens_delta: i64,
) -> Result<(), ApiError> {
    if tokens_delta <= 0 {
        return Ok(());
    }
    let tenant_id = tx.tenant_id();
    sqlx::query(
        r#"
        UPDATE public.ai_usage_daily
        SET tokens_total = tokens_total + $3
        WHERE tenant_id = $1
          AND usage_date = $2
        "#,
    )
    .bind(tenant_id)
    .bind(usage_date)
    .bind(tokens_delta)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("add_tokens_usage", e))?;

    Ok(())
}
