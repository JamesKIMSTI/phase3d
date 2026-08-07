#ifndef PHASE3D_SAVITZKY_GOLAY_H
#define PHASE3D_SAVITZKY_GOLAY_H

// ==========================================================
// FUNCTION NO : PHASE-CPP-1000
// Savitzky-Golay 안정 미분 (C++17). Kotlin PHASE-1000과 동일 알고리즘.
// 계수를 생성 시 정규방정식으로 유도해 캐시. 외부 라이브러리 0.
// 검증 목표 : Kotlin과 동일 값(원 κ=0.00996, 나선 τ=0.007062 등).
// ==========================================================

#include <vector>
#include <stdexcept>

namespace phase3d {

struct SavitzkyGolayConfig {
    int halfWindow = 5;
    int polyOrder  = 3;
};

class SavitzkyGolay {
public:
    explicit SavitzkyGolay(const SavitzkyGolayConfig& cfg = SavitzkyGolayConfig());

    // 1|2|3차 도함수(간격 1 기준). 경계는 편측 창.
    std::vector<float> differentiate(const std::vector<float>& values, int derivative) const;

private:
    int h_;
    int windowSize_;
    int order_ = 3;
    std::vector<double> coeff1_, coeff2_, coeff3_;

    std::vector<double> deriveCoefficients(int derivative) const;
    static std::vector<std::vector<double>> invertMatrix(std::vector<std::vector<double>> src);
    static double powInt(double base, int exp);
    static int factorial(int n);
    std::vector<float> naiveFallback(const std::vector<float>& v, int derivative) const;
};

} // namespace phase3d
#endif
