//! Làm tròn hiển thị `ROUND_HALF_UP` (chỉ dùng ở tầng trình bày).

/// Làm tròn half-up theo trị tuyệt đối (đối xứng quanh 0) tới `decimals` chữ số.
///
/// Bù sai số biểu diễn nhị phân: ví dụ `4.475` lưu thành `4.47499999…`,
/// nhân `100` cho `447.49999999999994`; hệ số hiệu chỉnh vài ULP đưa giá trị
/// về đúng `447.5` để kết quả là `4.48` như đặc tả CALC-006.
pub fn round_half_up(x: f64, decimals: u32) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let factor = 10f64.powi(decimals as i32);
    let scaled = x.abs() * factor;
    let corrected = scaled * (1.0 + 4.0 * f64::EPSILON);
    let rounded = (corrected + 0.5).floor() / factor;
    rounded.copysign(x)
}

#[cfg(test)]
mod tests {
    use super::round_half_up;

    #[test]
    fn does_not_round_up_clear_below_half() {
        assert_eq!(round_half_up(1.2849, 2), 1.28);
        assert_eq!(round_half_up(0.0, 2), 0.0);
        assert!(round_half_up(f64::NAN, 2).is_nan());
    }
}
