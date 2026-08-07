#ifndef PHASE3D_CURVATURE_H
#define PHASE3D_CURVATURE_H
// FUNCTION NO : PHASE-CPP-2100 / 곡률·비틀림 (SG 미분 결합)
#include "Phase3dTypes.h"
#include "SavitzkyGolay.h"
#include <vector>
namespace phase3d {
class Phase3dCurvature {
public:
    static std::vector<GeometrySample> compute(const std::vector<TrajectoryPoint>& pts, const SavitzkyGolay& sg);
};
}
#endif
