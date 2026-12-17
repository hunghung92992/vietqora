//! Bộ trợ giúp dựng ma trận mẫu & kiểm sai số cho `validation_group_a_vectors`.
#![allow(dead_code)]

use vietqora_calc_engine::validation::ep17::LowSampleSeries;

pub const EPS: f64 = 1e-6;

pub fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: thuc te = {actual}, ky vong = {expected}, lech = {} > {tol}",
        (actual - expected).abs()
    );
}

/// Ma trận 5x5 cân bằng chuẩn `TV-009`: mean ngày `[5.48, 5.52, 5.50, 5.49, 5.51]`, `SS2 = 0.0800`.
pub fn tv_009_matrix() -> Vec<Vec<f64>> {
    let offsets = [-0.08, -0.04, 0.0, 0.04, 0.08];
    let day_means = [5.48, 5.52, 5.50, 5.49, 5.51];
    day_means
        .iter()
        .map(|&m| offsets.iter().map(|&d| m + d).collect())
        .collect()
}

/// Tập 120 giá trị chuẩn `TV-016` có đủ 8 bậc biên cố định theo đặc tả `CALC-016`.
pub fn tv_016_values_120() -> Vec<f64> {
    let mut vals = vec![4.75; 120];
    vals[0] = 3.70;
    vals[1] = 3.80;
    vals[2] = 3.90;
    vals[3] = 4.00;
    vals[4] = 4.05;
    vals[5] = 4.10;
    vals[6] = 4.15;
    vals[113] = 5.40;
    vals[114] = 5.43;
    vals[115] = 5.46;
    vals[116] = 5.50;
    vals[117] = 5.60;
    vals[118] = 5.70;
    vals[119] = 5.80;
    vals.reverse();
    vals
}

/// 60 mẫu trắng (`mean = 0.020, sd = 0.015`) và 4 mẫu thấp (`L = 60, f = 56, SD_L = 0.025`) cho `TV-017b`.
pub fn tv_017b_datasets() -> (Vec<f64>, Vec<LowSampleSeries>) {
    let d_blank = 0.015 * (59.0_f64 / 60.0).sqrt();
    let mut blank_60 = Vec::with_capacity(60);
    for _ in 0..30 {
        blank_60.push(0.020 - d_blank);
        blank_60.push(0.020 + d_blank);
    }
    let low_samples = (1..=4)
        .map(|idx| {
            let m = 0.080 + 0.005 * (idx as f64);
            let mut v = Vec::with_capacity(15);
            v.push(m);
            for _ in 0..7 {
                v.push(m - 0.025);
                v.push(m + 0.025);
            }
            LowSampleSeries {
                sample_id: format!("L{idx}"),
                values: v,
            }
        })
        .collect();
    (blank_60, low_samples)
}

/// 40 giá trị chính xác (`mean = 0.520, sd = 0.030`) cho `TV-018`.
pub fn tv_018_values_40() -> Vec<f64> {
    let d = 0.030 * (39.0_f64 / 40.0).sqrt();
    let mut vals = Vec::with_capacity(40);
    for _ in 0..20 {
        vals.push(0.520 - d);
        vals.push(0.520 + d);
    }
    vals
}
