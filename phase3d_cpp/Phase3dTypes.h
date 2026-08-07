#ifndef PHASE3D_TYPES_H
#define PHASE3D_TYPES_H

// ==========================================================
// FUNCTION NO : PHASE-CPP-0001
// Phase3d 공통 타입 (C++17 포팅). Kotlin engine과 1:1 대응.
//
// 용어 : Approach(시작호버) / Sign(접촉) / Depart(완료호버)
// z축  : 호버 z=MeasuredH, 접촉 z=0. 압력은 z가 아닌 넓이 채널(엔진 z 미사용).
// ==========================================================

#include <cstdint>

namespace phase3d {

// FUNCTION NO : PHASE-CPP-0001-A / 3구간
enum class Segment { Approach, Sign, Depart };

// FUNCTION NO : PHASE-CPP-0001-B / 궤적 점(z=높이 단일 채널)
struct TrajectoryPoint {
    float x = 0.f;
    float y = 0.f;
    float z = 0.f;              // 높이
    long  timestampMs = 0;
    Segment segment = Segment::Approach;
    float pressure = 0.f;       // 넓이 채널(참고). 위상/곡률 z에 미사용
};

// FUNCTION NO : PHASE-CPP-0001-C / 위상 결과
struct PhaseSample {
    float phiXy = 0.f;
    float phiH  = 0.f;
    bool  valid = false;
};

// FUNCTION NO : PHASE-CPP-0001-D / 기하 결과
struct GeometrySample {
    float curvatureXy = 0.f;
    float curvature3d = 0.f;
    float torsion     = 0.f;
    bool  valid       = false;
};

} // namespace phase3d
#endif
