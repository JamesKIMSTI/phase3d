package com.phase3d

import android.os.Bundle
import android.widget.Button
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import com.phase3d.engine.GeometrySample
import com.phase3d.engine.Phase3dEngine
import com.phase3d.engine.Phase3dSegment
import com.phase3d.engine.PhaseSample
import com.phase3d.engine.TrajectoryPoint
import com.phase3d.input.InputQualityGate
import com.phase3d.input.PenInputView

/*
==========================================================
[대상 경로] app/src/main/java/com/phase3d/MainActivity.kt
FUNCTION NO : PHASE-9000

FUNCTION NAME
Phase3d Live Input Activity

DESCRIPTION
S-Pen 실입력을 받아 phase3d 엔진으로 위상·곡률·비틀림을 계산해 표시한다.
흐름 : PenInputView(수집) → 세션완료 → 품질게이트 → Phase3dEngine → 결과 표시.

구간(색상) : Approach(파랑) / Sign(빨강,접촉) / Depart(초록).
z축 : 호버=MeasuredH(AXIS_DISTANCE), 접촉=0.
==========================================================
*/
class MainActivity : AppCompatActivity() {

    private val engine = Phase3dEngine()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        val penInput = findViewById<PenInputView>(R.id.penInput)
        val resultText = findViewById<TextView>(R.id.resultText)
        val statusText = findViewById<TextView>(R.id.statusText)
        val clearButton = findViewById<Button>(R.id.clearButton)

        /* FUNCTION NO : PHASE-9000-01 / 세션 완료 시 계산 */
        penInput.onSessionComplete = { points ->
            resultText.text = processAndFormat(points)
            statusText.text = "세션 완료: ${points.size} points 수집됨"
        }

        /* FUNCTION NO : PHASE-9000-02 / 지우기 */
        clearButton.setOnClickListener {
            penInput.clearCanvas()
            resultText.text = "결과 대기 중..."
            statusText.text = "S-Pen을 화면 위로 가져가 도형을 그리세요 (호버→접촉→호버)"
        }
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-9000-03
    기능 설명 : 궤적을 품질검사 후 엔진에 넣고 결과 문자열 생성.
    ========================================================
    */
    private fun processAndFormat(points: List<TrajectoryPoint>): String {
        val sb = StringBuilder()

        /* 구간별 점 수 */
        val nApproach = points.count { it.segment == Phase3dSegment.Approach }
        val nSign = points.count { it.segment == Phase3dSegment.Sign }
        val nDepart = points.count { it.segment == Phase3dSegment.Depart }
        sb.appendLine("=== phase3d 실입력 결과 ===")
        sb.appendLine("구간: Approach=$nApproach Sign=$nSign Depart=$nDepart")

        /* 품질 게이트 */
        val q = InputQualityGate.check(points)
        sb.appendLine("품질: ${q.reason}")
        sb.appendLine()
        if (!q.ok) {
            sb.appendLine("→ 계산 생략 (품질 미달)")
            return sb.toString()
        }

        /* 엔진 처리 */
        val result = engine.process(points)
        if (result.phases.isEmpty() || result.geometry.isEmpty()) {
            sb.appendLine("→ 엔진 표본 부족")
            return sb.toString()
        }

        /* 대표점(중앙) + 구간별 평균 */
        val mid = result.phases.size / 2
        sb.appendLine("[중앙점]")
        appendSample(sb, result.phases[mid], result.geometry[mid])
        sb.appendLine()

        /* 호버 구간 τ 평균(비틀림은 호버에서 의미) */
        val hoverTorsions = ArrayList<Float>()
        val contactKappas = ArrayList<Float>()
        for (i in result.resampled.indices) {
            if (i >= result.geometry.size) break
            val g = result.geometry[i]
            when (result.resampled[i].segment) {
                Phase3dSegment.Approach, Phase3dSegment.Depart ->
                    if (g.valid) hoverTorsions.add(g.torsion)
                Phase3dSegment.Sign ->
                    if (g.valid) contactKappas.add(g.curvatureXy)
            }
        }
        sb.appendLine("[구간 통계]")
        sb.appendLine("  호버 τ 평균 = ${avg(hoverTorsions)}")
        sb.appendLine("  접촉 κ 평균 = ${avg(contactKappas)}")
        sb.appendLine("  유효표본 = ${result.validCount}/${result.phases.size}")

        return sb.toString()
    }

    /* FUNCTION NO : PHASE-9000-04 / 한 점 출력 */
    private fun appendSample(sb: StringBuilder, p: PhaseSample, g: GeometrySample) {
        sb.appendLine("  phi_xy=${deg(p.phiXy)} phi_h=${deg(p.phiH)}")
        sb.appendLine("  tau =${fmt(g.torsion, 6)}")
        sb.appendLine("  k_xy=${fmt(g.curvatureXy, 5)} k_3d=${fmt(g.curvature3d, 5)}")
    }

    /* FUNCTION NO : PHASE-9000-05 / 평균(빈 리스트 안전) */
    private fun avg(v: List<Float>): String {
        if (v.isEmpty()) return "N/A"
        var s = 0f
        for (x in v) s += x
        return fmt(s / v.size, 6)
    }

    /* FUNCTION NO : PHASE-9000-06 / 라디안→도 */
    private fun deg(rad: Float): String =
        "${fmt(Math.toDegrees(rad.toDouble()).toFloat(), 1)}°"

    /* FUNCTION NO : PHASE-9000-07 / 소수 포맷(로케일 무관) */
    private fun fmt(v: Float, digits: Int): String =
        String.format(java.util.Locale.US, "%.${digits}f", v)
}