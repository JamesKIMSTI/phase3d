package com.phase3d.signature

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/signature/SignatureData.kt

FUNCTION NO
SIG-0001

FUNCTION NAME
Signature Data Model (다중 stroke)

ENGINEERING STAGE
☑ IMPLEMENTED
☐ TESTED

DESCRIPTION
Phase 3D Signature 의 서명 데이터 모델. 여러 획(stroke)을 순서대로 보존한다.
서명은 pen down~up 이 여러 번 반복되는 다중 stroke 구조이므로,
획 하나가 아니라 획들의 리스트를 담아야 한다.

[설계 — 참고: 사용자 Compose SignatureSample/PenStroke/StylusPoint]
  · 사용자 구조를 참고하되, 본 프로젝트(View 기반)에 맞게 재구성.
  · 다중 stroke 순서 유지 -> ghost reconnect line(획 간 가짜 연결) 방지.
  · 원시 실측값만 보존(x,y,pressure,timestamp,azimuth,tilt).
    MeasuredH(z) 계산은 Rust(measured_h.rs)에서 수행(B 방식). 여기선 계산 안 함.
==========================================================
*/

/*
========================================================
FUNCTION NO : SIG-0001-A
DESCRIPTION : S-Pen 원시 입력 한 점. 실측값만.
  · timestamp : 원시 밀리초(시간 위상). 소수 변환은 계산 후 보안 단계.
  · azimuth, tilt : 펜 자세(라디안). tilt 는 Rust MeasuredH 계산 입력.
========================================================
*/
data class StylusPoint(
    val x: Float,
    val y: Float,
    val pressure: Float,
    val timestamp: Long,
    val azimuth: Float,
    val tilt: Float
) {
    /* FUNCTION NO : SIG-0001-A1 / 압력 0~1 보정 */
    fun normalizedPressure(): Float = pressure.coerceIn(0f, 1f)
}

/*
========================================================
FUNCTION NO : SIG-0001-B
DESCRIPTION : pen down~up 1개 stroke. strokeId 로 순서 보존.
========================================================
*/
data class PenStroke(
    val strokeId: Int,
    val points: List<StylusPoint>
) {
    /* FUNCTION NO : SIG-0001-B1 / stroke 내 점 개수 */
    fun pointCount(): Int = points.size

    /* FUNCTION NO : SIG-0001-B2 / stroke 시작 시각 */
    val startTime: Long? get() = points.firstOrNull()?.timestamp

    /* FUNCTION NO : SIG-0001-B3 / stroke 종료 시각 */
    val endTime: Long? get() = points.lastOrNull()?.timestamp
}

/*
========================================================
FUNCTION NO : SIG-0001-C
DESCRIPTION : 전체 서명 1회. 여러 stroke 를 순서대로 보존.
========================================================
*/
data class SignatureData(
    val strokes: List<PenStroke>,
    val createdAt: Long
) {
    /* FUNCTION NO : SIG-0001-C1 / 모든 stroke 점을 입력 순서로 평탄화 */
    fun flattenedPoints(): List<StylusPoint> =
        strokes.flatMap { it.points }

    /* FUNCTION NO : SIG-0001-C2 / 전체 점 개수 */
    fun totalPointCount(): Int =
        strokes.sumOf { it.points.size }

    /* FUNCTION NO : SIG-0001-C3 / 획 개수 */
    fun strokeCount(): Int = strokes.size

    /* FUNCTION NO : SIG-0001-C4 / 그릴 수 있는 획 존재 여부 */
    fun hasContent(): Boolean =
        strokes.any { it.points.isNotEmpty() }
}
