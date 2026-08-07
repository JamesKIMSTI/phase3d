// ==========================================================
// [대상 경로] src/savitzky_golay.rs
//
// FUNCTION NO : PHASE-RS-1000
// FUNCTION NAME : Savitzky-Golay Smoothed Differentiation (Rust)
//
// ENGINEERING STAGE
//   [x] IMPLEMENTED   [ ] TESTED(cargo test는 사용자 환경)
//
// DESCRIPTION
//   국소 창의 점들을 저차 다항식으로 최소제곱 적합 후, 해석적 도함수를 취한다.
//   순진한 미분의 노이즈 폭발을 억제. Kotlin/C++ 엔진과 동일 알고리즘.
//
// 검증(Python, 동일 로직) :
//   sin 1차 오차 0.00003 / 2차 0.008 / 3차 0.006, 계수합=0, 노이즈 46배 안정.
//   계수 [h=5,order=3] : 1차 [0]=0.05828, 2차 [0]=0.03497, 3차 [0]=-0.03497
//
// RUST 이점 : 인덱스 접근을 슬라이스로 안전 처리. unsafe 없음.
// ==========================================================

/// FUNCTION NO : PHASE-RS-1000-CFG
/// SG 파라미터. half_window=5(창 11점), poly_order=3(비틀림=3차까지).
#[derive(Debug, Clone, Copy)]
pub struct SavitzkyGolayConfig {
    pub half_window: usize,
    pub poly_order: usize,
}

impl Default for SavitzkyGolayConfig {
    fn default() -> Self {
        Self {
            half_window: 5,
            poly_order: 3,
        }
    }
}

/// FUNCTION NO : PHASE-RS-1000
/// 1·2·3차 도함수를 안정적으로 계산하는 SG 미분기. 계수는 생성 시 캐시.
pub struct SavitzkyGolay {
    h: usize,
    window_size: usize,
    coeff1: Vec<f64>,
    coeff2: Vec<f64>,
    coeff3: Vec<f64>,
}

impl Default for SavitzkyGolay {
    fn default() -> Self {
        Self::new(SavitzkyGolayConfig::default())
    }
}

impl SavitzkyGolay {
    /// FUNCTION NO : PHASE-RS-1000-INIT
    pub fn new(cfg: SavitzkyGolayConfig) -> Self {
        assert!(cfg.half_window >= 1, "half_window는 1 이상");
        assert!(
            cfg.poly_order >= 2 && cfg.poly_order <= cfg.half_window * 2,
            "poly_order는 2 이상, 창 크기 미만"
        );
        let window_size = 2 * cfg.half_window + 1;
        let coeff1 = derive_coefficients(cfg.half_window, cfg.poly_order, window_size, 1);
        let coeff2 = derive_coefficients(cfg.half_window, cfg.poly_order, window_size, 2);
        let coeff3 = derive_coefficients(cfg.half_window, cfg.poly_order, window_size, 3);
        Self {
            h: cfg.half_window,
            window_size,
            coeff1,
            coeff2,
            coeff3,
        }
    }

    /// FUNCTION NO : PHASE-RS-1000-01
    /// 전 구간 SG 미분. 경계는 편측 창. 표본이 창보다 작으면 순진한 차분 대체.
    pub fn differentiate(&self, values: &[f32], derivative: u8) -> Vec<f32> {
        let n = values.len();
        let mut out = vec![0.0f32; n];
        if n == 0 {
            return out;
        }

        let coeff: &[f64] = match derivative {
            1 => &self.coeff1,
            2 => &self.coeff2,
            3 => &self.coeff3,
            _ => panic!("derivative는 1,2,3만 지원"),
        };

        if n < self.window_size {
            return naive_fallback(values, derivative);
        }

        let h = self.h;
        for i in 0..n {
            // 경계 보정 : 창이 배열을 벗어나지 않도록 중심을 당긴다(편측 창).
            let center = i.clamp(h, n - 1 - h);
            let mut acc = 0.0f64;
            for j in 0..self.window_size {
                // center - h + j 는 [0, n) 범위 보장(clamp 덕분).
                acc += coeff[j] * values[center - h + j] as f64;
            }
            out[i] = acc as f32;
        }
        out
    }
}

/// FUNCTION NO : PHASE-RS-1000-02
/// 중심점 deriv차 도함수 계수 유도. 정규방정식 (AtA)^-1 At 의 deriv행 * factorial(deriv).
fn derive_coefficients(h: usize, order: usize, window_size: usize, derivative: usize) -> Vec<f64> {
    let m = window_size;
    let cols = order + 1;

    // Vandermonde A (m×cols) : A[k][p] = (k-h)^p
    let mut a = vec![vec![0.0f64; cols]; m];
    for k in 0..m {
        let s = (k as f64) - (h as f64);
        for p in 0..cols {
            a[k][p] = pow_int(s, p);
        }
    }

    // AtA (cols×cols)
    let mut ata = vec![vec![0.0f64; cols]; cols];
    for r in 0..cols {
        for c in 0..cols {
            let mut sum = 0.0;
            for k in 0..m {
                sum += a[k][r] * a[k][c];
            }
            ata[r][c] = sum;
        }
    }

    let inv = invert_matrix(ata);

    let fact = factorial(derivative) as f64;
    let mut w = vec![0.0f64; m];
    for k in 0..m {
        let mut sum = 0.0;
        for p in 0..cols {
            sum += inv[derivative][p] * a[k][p];
        }
        w[k] = fact * sum;
    }
    w
}

/// FUNCTION NO : PHASE-RS-1000-03 / 정수 거듭제곱(0^0=1)
fn pow_int(base: f64, exp: usize) -> f64 {
    let mut r = 1.0;
    for _ in 0..exp {
        r *= base;
    }
    r
}

/// FUNCTION NO : PHASE-RS-1000-04 / 팩토리얼(작은 값)
fn factorial(n: usize) -> usize {
    let mut r = 1;
    let mut i = 2;
    while i <= n {
        r *= i;
        i += 1;
    }
    r
}

/// FUNCTION NO : PHASE-RS-1000-05 / 가우스-조던 역행렬(소규모 전용)
fn invert_matrix(src: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let n = src.len();
    // [src | I] 확장행렬
    let mut a = vec![vec![0.0f64; 2 * n]; n];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = src[i][j];
        }
        a[i][n + i] = 1.0;
    }

    for col in 0..n {
        // 부분 피벗
        let mut pivot = col;
        for r in (col + 1)..n {
            if a[r][col].abs() > a[pivot][col].abs() {
                pivot = r;
            }
        }
        assert!(a[pivot][col].abs() > 1e-12, "특이행렬: 역행렬 불가");
        a.swap(col, pivot);

        let pv = a[col][col];
        for j in 0..(2 * n) {
            a[col][j] /= pv;
        }
        for r in 0..n {
            if r == col {
                continue;
            }
            let f = a[r][col];
            for j in 0..(2 * n) {
                a[r][j] -= f * a[col][j];
            }
        }
    }

    let mut inv = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            inv[i][j] = a[i][n + j];
        }
    }
    inv
}

/// FUNCTION NO : PHASE-RS-1000-06 / 표본이 창보다 작을 때 순진한 차분(안전 대체)
fn naive_fallback(values: &[f32], derivative: u8) -> Vec<f32> {
    let n = values.len();
    let mut out = vec![0.0f32; n];
    for i in 0..n {
        let ip = (i + 1).min(n - 1);
        let im = i.saturating_sub(1);
        out[i] = match derivative {
            1 => (values[ip] - values[im]) / 2.0,
            2 => {
                if i >= 1 && i < n - 1 {
                    values[ip] - 2.0 * values[i] + values[im]
                } else {
                    0.0
                }
            }
            _ => 0.0, // 3차는 표본 부족 시 0(가짜값 금지)
        };
    }
    out
}
