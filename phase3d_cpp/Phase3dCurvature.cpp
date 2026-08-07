#include "Phase3dCurvature.h"
#include <cmath>
namespace phase3d {
static const float SPEED_EPS=1e-3f, SPEED_EPS_SQ=1e-6f, CROSS_EPS_SQ=1e-6f;
// PHASE-CPP-2100-01
std::vector<GeometrySample> Phase3dCurvature::compute(const std::vector<TrajectoryPoint>& pts, const SavitzkyGolay& sg){
    int n=(int)pts.size();
    std::vector<GeometrySample> res;
    if(n<5){ res.resize(n); return res; }
    std::vector<float> xs(n),ys(n),zs(n);
    for(int i=0;i<n;++i){ xs[i]=pts[i].x; ys[i]=pts[i].y; zs[i]=pts[i].z; }
    auto dx=sg.differentiate(xs,1),dy=sg.differentiate(ys,1),dz=sg.differentiate(zs,1);
    auto ddx=sg.differentiate(xs,2),ddy=sg.differentiate(ys,2),ddz=sg.differentiate(zs,2);
    auto dddx=sg.differentiate(xs,3),dddy=sg.differentiate(ys,3),dddz=sg.differentiate(zs,3);
    res.reserve(n);
    for(int i=0;i<n;++i){
        float pss=dx[i]*dx[i]+dy[i]*dy[i];
        float kxy = pss>SPEED_EPS_SQ ? std::fabs(dx[i]*ddy[i]-dy[i]*ddx[i])/std::pow(pss,1.5f) : 0.f;
        float cxx=dy[i]*ddz[i]-dz[i]*ddy[i];
        float cxy=dz[i]*ddx[i]-dx[i]*ddz[i];
        float cxz=dx[i]*ddy[i]-dy[i]*ddx[i];
        float cns=cxx*cxx+cxy*cxy+cxz*cxz;
        float cn=std::sqrt(cns);
        float speed=std::sqrt(dx[i]*dx[i]+dy[i]*dy[i]+dz[i]*dz[i]);
        float k3d = speed>SPEED_EPS ? cn/std::pow(speed,3) : 0.f;
        float tau = cns>CROSS_EPS_SQ ? (cxx*dddx[i]+cxy*dddy[i]+cxz*dddz[i])/cns : 0.f;
        GeometrySample g; g.curvatureXy=kxy; g.curvature3d=k3d; g.torsion=tau; g.valid=speed>SPEED_EPS;
        res.push_back(g);
    }
    return res;
}
}
