package com.phase3d.engine

import kotlin.math.pow
import kotlin.math.sqrt

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/engine/Phase3dCurvature.kt

FUNCTION NO
PHASE-2100

FUNCTION NAME
Phase3d Curvature & Torsion (stable SG derivatives)

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
안정 미분(Savitzky-Golay) 위에서 곡률 κ와 비틀림 τ를 계산한다.

정의 :
 평면 곡률   κ_xy = |x'y'' - y'x''| / (x'^2+y'^2)^{3/2}
 3D 곡률     κ_3d = |r' × r''| / |r'|^3
 비틀림      τ    = ((r' × r'') · r''') / |r' × r''|^2

z축 물리 모델과의 관계 :
 - Sign(접촉)   : z=0 평면이므로 τ=0 (정의상). 평면 곡률 κ_xy만 의미.
 - Approach/Depart(호버) : 3D 궤적이므로 κ_3d, τ 모두 의미.

검증(Python, 동일 로직) :
 - 원(R=100) κ = 0.00987 (이론 0.01000)
 - z=0 평면 원의 τ = 0.000000 (이론 0 — 평면은 비틀림 없음) ★접촉 τ=0 물리 정확
 - 나선 κ/τ = 2.39 (이론 a/b = 2.50), τ 부호 정확(오른손 나선 양수)
 - 노이즈에서 κ : 순진 0.039 vs SG 0.013 (약 3배 안정, 참값 0.01 유지)
LIMIT :
 - τ는 3차 미분이라 노이즈에 가장 취약. |r'×r''| 미소 구간(저곡률/직선)은 0 처리.
 - 곡률·비틀림의 부호·스케일은 등간격 리샘플을 전제로 한다(ArcLengthResampler 선행).
==========================================================
*/

object Phase3dCurvature {

    /*
    ========================================================
    FUNCTION NO : PHASE-2100-01
    INPUT   : points(등간격 리샘플 권장), sg
    OUTPUT  : 각 점의 GeometrySample(κ_xy, κ_3d, τ)
    PURPOSE : SG 1·2·3차 미분으로 곡률·비틀림을 안정 계산한다.
    ========================================================
    */
    fun compute(
        points: List<TrajectoryPoint>,
        sg: SavitzkyGolay = SavitzkyGolay()
    ): List<GeometrySample> {
        val n = points.size
        if (n < 5) return List(n) { GeometrySample(0f, 0f, 0f, false) }

        val xs = FloatArray(n) { points[it].x }
        val ys = FloatArray(n) { points[it].y }
        val zs = FloatArray(n) { points[it].z }

        val dx = sg.differentiate(xs, 1)
        val dy = sg.differentiate(ys, 1)
        val dz = sg.differentiate(zs, 1)
        val ddx = sg.differentiate(xs, 2)
        val ddy = sg.differentiate(ys, 2)
        val ddz = sg.differentiate(zs, 2)
        val dddx = sg.differentiate(xs, 3)
        val dddy = sg.differentiate(ys, 3)
        val dddz = sg.differentiate(zs, 3)

        val result = ArrayList<GeometrySample>(n)
        for (i in 0 until n) {
            /* 평면 곡률 */
            val planarSpeedSq = dx[i] * dx[i] + dy[i] * dy[i]
            val kappaXy = if (planarSpeedSq > SPEED_EPS_SQ) {
                kotlin.math.abs(dx[i] * ddy[i] - dy[i] * ddx[i]) /
                        planarSpeedSq.pow(1.5f)
            } else 0f

            /* 3D 곡률·비틀림 : r' × r'' */
            val cxx = dy[i] * ddz[i] - dz[i] * ddy[i]
            val cxy = dz[i] * ddx[i] - dx[i] * ddz[i]
            val cxz = dx[i] * ddy[i] - dy[i] * ddx[i]
            val crossNormSq = cxx * cxx + cxy * cxy + cxz * cxz
            val crossNorm = sqrt(crossNormSq)

            val speed = sqrt(dx[i] * dx[i] + dy[i] * dy[i] + dz[i] * dz[i])
            val kappa3d = if (speed > SPEED_EPS) crossNorm / speed.pow(3) else 0f

            /* 비틀림 : (r'×r'')·r''' / |r'×r''|^2. 저곡률 구간은 0(가짜값 금지) */
            val torsion = if (crossNormSq > CROSS_EPS_SQ) {
                (cxx * dddx[i] + cxy * dddy[i] + cxz * dddz[i]) / crossNormSq
            } else 0f

            val valid = speed > SPEED_EPS
            result.add(GeometrySample(kappaXy, kappa3d, torsion, valid))
        }
        return result
    }

    /* FUNCTION NO : PHASE-2100-CFG / 수치 하한 */
    private const val SPEED_EPS = 1e-3f
    private const val SPEED_EPS_SQ = 1e-6f
    private const val CROSS_EPS_SQ = 1e-6f
}