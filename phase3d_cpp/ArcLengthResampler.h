#ifndef PHASE3D_RESAMPLER_H
#define PHASE3D_RESAMPLER_H
// FUNCTION NO : PHASE-CPP-1100 / 호길이 등간격 리샘플
#include "Phase3dTypes.h"
#include <vector>
namespace phase3d {
class ArcLengthResampler {
public:
    static std::vector<TrajectoryPoint> resample(const std::vector<TrajectoryPoint>& pts, int count);
    static float arcLength(const std::vector<TrajectoryPoint>& pts);
};
}
#endif
