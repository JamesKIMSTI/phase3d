#include "Phase3dPhase.h"
#include <cmath>
namespace phase3d {
static const float SPEED_EPS=1e-3f;
// PHASE-CPP-2000-01
std::vector<PhaseSample> Phase3dPhase::computePhases(const std::vector<TrajectoryPoint>& pts, const SavitzkyGolay& sg){
    int n=(int)pts.size();
    std::vector<PhaseSample> res;
    if(n<3){ res.resize(n); return res; }
    std::vector<float> xs(n),ys(n),zs(n);
    for(int i=0;i<n;++i){ xs[i]=pts[i].x; ys[i]=pts[i].y; zs[i]=pts[i].z; }
    auto dx=sg.differentiate(xs,1), dy=sg.differentiate(ys,1), dz=sg.differentiate(zs,1);
    res.reserve(n);
    for(int i=0;i<n;++i){
        float planar=std::hypot(dx[i],dy[i]);
        float speed=std::hypot(planar,dz[i]);
        bool valid=speed>SPEED_EPS;
        PhaseSample s;
        s.phiXy = valid? std::atan2(dy[i],dx[i]) : 0.f;
        s.phiH  = valid? std::atan2(dz[i],planar) : 0.f;
        s.valid = valid;
        res.push_back(s);
    }
    return res;
}
// PHASE-CPP-2000-02
float Phase3dPhase::circularDifference(float phiQ, float phiR){
    float d=phiQ-phiR; return std::atan2(std::sin(d), std::cos(d));
}
}
