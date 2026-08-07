// ==========================================================
// FUNCTION NO : PHASE-CPP-1000 (구현)
// ==========================================================
#include "SavitzkyGolay.h"
#include <cmath>

namespace phase3d {

SavitzkyGolay::SavitzkyGolay(const SavitzkyGolayConfig& cfg)
    : h_(cfg.halfWindow), windowSize_(2 * cfg.halfWindow + 1) {
    if (cfg.halfWindow < 1) throw std::invalid_argument("halfWindow>=1");
    if (cfg.polyOrder < 2 || cfg.polyOrder > cfg.halfWindow * 2)
        throw std::invalid_argument("polyOrder range");
    order_ = cfg.polyOrder;
    coeff1_ = deriveCoefficients(1);
    coeff2_ = deriveCoefficients(2);
    coeff3_ = deriveCoefficients(3);
}

// PHASE-CPP-1000-01
std::vector<float> SavitzkyGolay::differentiate(const std::vector<float>& values, int derivative) const {
    const int n = static_cast<int>(values.size());
    std::vector<float> out(n, 0.f);
    if (n == 0) return out;

    const std::vector<double>* coeff = nullptr;
    if (derivative == 1) coeff = &coeff1_;
    else if (derivative == 2) coeff = &coeff2_;
    else if (derivative == 3) coeff = &coeff3_;
    else throw std::invalid_argument("derivative 1..3");

    if (n < windowSize_) return naiveFallback(values, derivative);

    for (int i = 0; i < n; ++i) {
        int center = i;
        if (center < h_) center = h_;
        if (center > n - 1 - h_) center = n - 1 - h_;
        double acc = 0.0;
        for (int j = 0; j < windowSize_; ++j)
            acc += (*coeff)[j] * values[center - h_ + j];
        out[i] = static_cast<float>(acc);
    }
    return out;
}

// PHASE-CPP-1000-02 / 중심점 deriv차 도함수 계수 유도
std::vector<double> SavitzkyGolay::deriveCoefficients(int derivative) const {
    const int m = windowSize_;
    const int cols = order_ + 1;

    // Vandermonde A (m×cols)
    std::vector<std::vector<double>> A(m, std::vector<double>(cols));
    for (int k = 0; k < m; ++k) {
        double s = static_cast<double>(k - h_);
        for (int p = 0; p < cols; ++p) A[k][p] = powInt(s, p);
    }

    // AtA (cols×cols)
    std::vector<std::vector<double>> AtA(cols, std::vector<double>(cols, 0.0));
    for (int r = 0; r < cols; ++r)
        for (int c = 0; c < cols; ++c) {
            double sum = 0.0;
            for (int k = 0; k < m; ++k) sum += A[k][r] * A[k][c];
            AtA[r][c] = sum;
        }

    auto inv = invertMatrix(AtA);

    double fact = static_cast<double>(factorial(derivative));
    std::vector<double> w(m, 0.0);
    for (int k = 0; k < m; ++k) {
        double sum = 0.0;
        for (int p = 0; p < cols; ++p) sum += inv[derivative][p] * A[k][p];
        w[k] = fact * sum;
    }
    return w;
}

// PHASE-CPP-1000-03 / 정수 거듭제곱
double SavitzkyGolay::powInt(double base, int exp) {
    double r = 1.0;
    for (int i = 0; i < exp; ++i) r *= base;
    return r;
}

// PHASE-CPP-1000-04 / 팩토리얼
int SavitzkyGolay::factorial(int n) {
    int r = 1;
    for (int i = 2; i <= n; ++i) r *= i;
    return r;
}

// PHASE-CPP-1000-05 / 가우스-조던 역행렬
std::vector<std::vector<double>> SavitzkyGolay::invertMatrix(std::vector<std::vector<double>> src) {
    const int n = static_cast<int>(src.size());
    std::vector<std::vector<double>> a(n, std::vector<double>(2 * n, 0.0));
    for (int i = 0; i < n; ++i) {
        for (int j = 0; j < n; ++j) a[i][j] = src[i][j];
        a[i][n + i] = 1.0;
    }
    for (int col = 0; col < n; ++col) {
        int pivot = col;
        for (int r = col + 1; r < n; ++r)
            if (std::fabs(a[r][col]) > std::fabs(a[pivot][col])) pivot = r;
        if (std::fabs(a[pivot][col]) < 1e-12) throw std::runtime_error("singular");
        std::swap(a[col], a[pivot]);
        double pv = a[col][col];
        for (int j = 0; j < 2 * n; ++j) a[col][j] /= pv;
        for (int r = 0; r < n; ++r) {
            if (r == col) continue;
            double f = a[r][col];
            for (int j = 0; j < 2 * n; ++j) a[r][j] -= f * a[col][j];
        }
    }
    std::vector<std::vector<double>> inv(n, std::vector<double>(n));
    for (int i = 0; i < n; ++i)
        for (int j = 0; j < n; ++j) inv[i][j] = a[i][n + j];
    return inv;
}

// PHASE-CPP-1000-06 / 순진한 차분 대체
std::vector<float> SavitzkyGolay::naiveFallback(const std::vector<float>& v, int derivative) const {
    const int n = static_cast<int>(v.size());
    std::vector<float> out(n, 0.f);
    for (int i = 0; i < n; ++i) {
        int ip = (i + 1 < n) ? i + 1 : n - 1;
        int im = (i - 1 >= 0) ? i - 1 : 0;
        if (derivative == 1) out[i] = (v[ip] - v[im]) / 2.f;
        else if (derivative == 2) out[i] = (i >= 1 && i < n - 1) ? v[ip] - 2 * v[i] + v[im] : 0.f;
        else out[i] = 0.f;
    }
    return out;
}

} // namespace phase3d
