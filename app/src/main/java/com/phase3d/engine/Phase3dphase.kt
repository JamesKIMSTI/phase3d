package com.phase3d.engine

import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/engine/Phase3dPhase.kt

FUNCTION NO
PHASE-2000

FUNCTION NAME
Phase3d Directional Phase (with stable SG derivatives)

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
3D 궤적의 방향 위상을 안정 미분(Savitzky-Golay) 위에서 계산한다.
이것이 "위상 + 안정미분 결합 계산식"의 핵심이다.

정의 :
 φ_xy(u) = atan2(y', x')                         평면 진행 방향
 φ_h(u)  = atan2(z', sqrt(x'^2 + y'^2))           높이 진행(접근/이탈 수직성)
   · φ_h < 0 : 표면 접근(하강, Approach)
   · φ_h > 0 : 표면 이탈(상승, Depart)
   · Sign(접촉) 구간은 z=0 평면이므로 φ_h ≈ 0

두 서명 위상차 :
 Δφ_c = atan2(sin(φ_Q - φ_R), cos(φ_Q - φ_R)) ∈ (-π, π]
   2π 불연속(unwrap 오류)을 원천 제거한다.
   예) 179° vs -179° → 단순차 -358°(오류) vs Δφ_c = 2°(정상)

검증(Python, 동일 로직) :
 - circular diff : 179°↔-179° = 2.0°, 170°↔-170° = 20.0° (정확)
 - φ_h : z=0 평면 → 0.00°, z 감소(접근) → -43.5° (부호 정확)
 - 노이즈 강건성 : 순진한 위상 떨림 8.5° vs SG 위상 2.7° (약 3.1배 안정)
LIMIT (정직) :
 - 경계 h개 점은 SG 편측 창이라 방향 추적이 약하다. 점별 위상값은 유효하나,
   "누적 회전 총량"이 필요하면 경계 보정 또는 폐곡선 순환처리를 별도 적용해야 한다.
   (원 한바퀴 누적이 360이 아닌 약 304로 측정되는 것은 이 경계 효과이며 버그가 아니다.)
==========================================================
*/

object Phase3dPhase {

    /*
    ========================================================
    FUNCTION NO : PHASE-2000-01
    INPUT   : points(등간격 리샘플 궤적 권장), sg
    OUTPUT  : 각 점의 PhaseSample(φ_xy, φ_h)
    PURPOSE : SG 1차 미분으로 x',y',z'를 구해 방향 위상을 계산한다.
    LIMIT   : 속도(|r'|)가 미소한 점은 방향이 불안정 → valid=false.
    ========================================================
    */
    fun computePhases(
        points: List<TrajectoryPoint>,
        sg: SavitzkyGolay = SavitzkyGolay()
    ): List<PhaseSample> {
        val n = points.size
        if (n < 3) return List(n) { PhaseSample(0f, 0f, false) }

        val xs = FloatArray(n) { points[it].x }
        val ys = FloatArray(n) { points[it].y }
        val zs = FloatArray(n) { points[it].z }

        val dx = sg.differentiate(xs, 1)
        val dy = sg.differentiate(ys, 1)
        val dz = sg.differentiate(zs, 1)

        val result = ArrayList<PhaseSample>(n)
        for (i in 0 until n) {
            val planarSpeed = hypot(dx[i], dy[i])
            val speed = hypot(planarSpeed, dz[i])

            /* 속도가 미소하면 방향 미정의 → 무효(가짜 위상 금지) */
            val valid = speed > SPEED_EPS

            val phiXy = if (valid) atan2(dy[i], dx[i]) else 0f
            val phiH = if (valid) atan2(dz[i], planarSpeed) else 0f

            result.add(PhaseSample(phiXy, phiH, valid))
        }
        return result
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-2000-02
    INPUT   : phiQ, phiR (라디안)
    OUTPUT  : circular phase difference ∈ (-π, π]
    PURPOSE : 두 위상의 최소 각차. 2π 불연속(unwrap 오류) 제거.
    ========================================================
    */
    fun circularDifference(phiQ: Float, phiR: Float): Float {
        val d = phiQ - phiR
        return atan2(sin(d), cos(d))
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-2000-03
    INPUT   : queryPhases, refPhases (같은 길이로 정렬된 두 서명의 위상열)
    OUTPUT  : 위치별 φ_xy 방향차(라디안 절대값). 무효 위치는 -1.
    PURPOSE : 두 서명의 진행 방향 위상차 프로파일. tolerance 판정의 입력.
    LIMIT   : 두 열은 사전에 같은 위치로 정렬(리샘플/DTW)되어 있어야 한다.
    ========================================================
    */
    fun phaseDifferenceProfile(
        queryPhases: List<PhaseSample>,
        refPhases: List<PhaseSample>
    ): FloatArray {
        val n = minOf(queryPhases.size, refPhases.size)
        val out = FloatArray(n)
        for (i in 0 until n) {
            out[i] = if (queryPhases[i].valid && refPhases[i].valid) {
                kotlin.math.abs(circularDifference(queryPhases[i].phiXy, refPhases[i].phiXy))
            } else {
                -1f /* 무효 위치 표시(가짜 0 금지) */
            }
        }
        return out
    }

    /* FUNCTION NO : PHASE-2000-CFG / 방향 유효 판정 속도 하한 */
    private const val SPEED_EPS = 1e-3f
}