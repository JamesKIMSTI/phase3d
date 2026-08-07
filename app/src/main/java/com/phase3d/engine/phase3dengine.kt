package com.phase3d.engine

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/engine/Phase3dEngine.kt

FUNCTION NO
PHASE-3000

FUNCTION NAME
Phase3d Pipeline Engine

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
위상+안정미분 계산식의 통합 진입점.
파이프라인 : 등간격 리샘플 → SG 미분 기반 위상 → SG 미분 기반 곡률·비틀림.

이 엔진은 "계산 코어"이며 파라미터(가중치·임계값)나 장치 변환(h_cal, F_d)을 포함하지 않는다.
그 부분은 데이터 학습·장치 사양 확정 후 별도로 결합한다(silnoonp3d 계획서 Rev 2.1 참조).

용어(확정) : Approach(시작호버) / Sign(접촉) / Depart(완료호버).
z축(확정)  : 호버 z=MeasuredH, 접촉 z=0. 압력은 z가 아닌 넓이 채널.
==========================================================
*/

/*
========================================================
FUNCTION NO : PHASE-3000-CFG
기능 설명 : 엔진 설정.
 - resampleCount : 등간격 리샘플 표본 수(다중해상도 시 64→128→256).
 - sgConfig      : SG 미분 창·차수.
========================================================
*/
data class Phase3dConfig(
    val resampleCount: Int = 128,
    val sgConfig: SavitzkyGolayConfig = SavitzkyGolayConfig()
)

/*
========================================================
FUNCTION NO : PHASE-3000-RESULT
기능 설명 :
엔진 처리 결과. 리샘플된 궤적과 위치별 위상·기하 특징을 함께 담는다.
개인차 분석·tolerance 계산의 입력이 된다.
========================================================
*/
data class Phase3dResult(
    val resampled: List<TrajectoryPoint>,
    val phases: List<PhaseSample>,
    val geometry: List<GeometrySample>
) {
    /* FUNCTION NO : PHASE-3000-R01 / 유효 표본 수(품질 지표) */
    val validCount: Int
        get() = phases.count { it.valid }
}

/*
========================================================
FUNCTION NO : PHASE-3000
기능 설명 : 통합 엔진.
========================================================
*/
class Phase3dEngine(private val config: Phase3dConfig = Phase3dConfig()) {

    private val sg = SavitzkyGolay(config.sgConfig)

    /*
    ========================================================
    FUNCTION NO : PHASE-3000-01
    INPUT   : rawPoints (원 궤적, x/y/z=높이/t)
    OUTPUT  : Phase3dResult (리샘플 + 위상 + 곡률·비틀림)
    PURPOSE : 전체 파이프라인 1회 실행.
    LIMIT   : 점이 부족하면(<5) 빈 특징을 반환(가짜 계산 금지).
    ========================================================
    */
    fun process(rawPoints: List<TrajectoryPoint>): Phase3dResult {
        if (rawPoints.size < 5) {
            return Phase3dResult(rawPoints, emptyList(), emptyList())
        }

        /* ① 등간격 리샘플 (SG 미분의 전제) */
        val resampled = ArcLengthResampler.resample(rawPoints, config.resampleCount)

        /* ② 위상 (SG 1차 미분) */
        val phases = Phase3dPhase.computePhases(resampled, sg)

        /* ③ 곡률·비틀림 (SG 1·2·3차 미분) */
        val geometry = Phase3dCurvature.compute(resampled, sg)

        return Phase3dResult(resampled, phases, geometry)
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-3000-02
    INPUT   : queryRaw, refRaw (두 서명의 원 궤적)
    OUTPUT  : 위치별 φ_xy 방향차 프로파일(라디안 절대값, 무효는 -1)
    PURPOSE : 두 서명을 각각 처리 후 위상차를 계산한다(비교의 기초).
    LIMIT   : 두 서명을 같은 표본 수로 리샘플해 정렬을 근사한다.
              정밀 정렬(DTW/SRVF γ)은 상위 매칭 계층(ZETM)에서 수행한다.
    ========================================================
    */
    fun comparePhase(
        queryRaw: List<TrajectoryPoint>,
        refRaw: List<TrajectoryPoint>
    ): FloatArray {
        val q = process(queryRaw)
        val r = process(refRaw)
        return Phase3dPhase.phaseDifferenceProfile(q.phases, r.phases)
    }
}