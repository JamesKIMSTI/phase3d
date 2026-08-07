package com.phase3d

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import java.io.File

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/EnrollActivity.kt

FUNCTION NO
SIG-ENROLL (자립형 / self-contained)

FUNCTION NAME
Signature Enrollment Activity — 서명 등록 (5회)

ENGINEERING STAGE
☑ IMPLEMENTED
☐ TESTED (실기 SM-S908N 검증 필요)

DESCRIPTION
Phase 3D Signature 서명 등록 화면. 자립형 — 이 파일 하나에 전부 포함.
  · 데이터 모델(StylusPoint/PenStroke/SignatureData)
  · 다중 stroke 수집 View(SignaturePadView)
  · 원시값 CSV 저장
  · 화면(레이아웃 코드 생성, xml 불필요)
외부 파일 참조 0 -> 이 파일만 넣으면 동작(연쇄 빨간색 없음).

[핵심 설계 — 참고: 사용자 Compose SignatureCanvas]
  1. 다중 stroke : pen up 시 완성 stroke 를 리스트에 add(교체 X).
     -> "동그라미 2개 중 1개만" 버그 원천 차단.
  2. historical points : ACTION_MOVE 사이 놓친 점 복원(촘촘 + 시간 보존).
  3. 명시적 세션 : "입력 완료" 버튼이 저장 제어. 펜 뗌으로 종료 안 함.
  4. 원시값만 저장(x,y,pressure,timestamp,azimuth,tilt).
     MeasuredH(z) 계산은 Rust(measured_h.rs). (B 방식)

[CSV] strokeId,x,y,pressure,timestamp,azimuth,tilt
      저장 위치 : getExternalFilesDir(null)/signatures/enroll_1.csv ~ enroll_5.csv
==========================================================
*/
class EnrollActivity : AppCompatActivity() {

    companion object {
        /* 논리 캔버스 크기(기기 독립 기준). 모든 CSV 좌표는 이 좌표계로 정규화. */
        const val LOGICAL_WIDTH = 900f
        const val LOGICAL_HEIGHT = 560f
    }

    // ====== 데이터 모델 (자립: 이 파일 안에) ======

    /* FUNCTION NO : SIG-ENROLL-M1 / S-Pen 원시 점. 실측값만. */
    data class StylusPoint(
        val x: Float,
        val y: Float,
        val pressure: Float,
        val timestamp: Long,
        val azimuth: Float,
        val tilt: Float
    ) {
        fun normalizedPressure(): Float = pressure.coerceIn(0f, 1f)
    }

    /* FUNCTION NO : SIG-ENROLL-M2 / pen down~up 1개 stroke */
    data class PenStroke(
        val strokeId: Int,
        val points: List<StylusPoint>
    )

    /* FUNCTION NO : SIG-ENROLL-M3 / 전체 서명(다중 stroke) */
    data class SignatureData(
        val strokes: List<PenStroke>,
        val createdAt: Long
    ) {
        fun totalPointCount(): Int = strokes.sumOf { it.points.size }
        fun strokeCount(): Int = strokes.size
        fun hasContent(): Boolean = strokes.any { it.points.isNotEmpty() }
    }

    // ====== 서명 수집 View (자립: inner class) ======

    /*
    ========================================================
    FUNCTION NO : SIG-ENROLL-V
    기능 설명 : 다중 stroke S-Pen 수집 View.
    ========================================================
    */
    inner class SignaturePadView(context: Context) : View(context) {

        private val completedStrokes = mutableListOf<PenStroke>()
        private val activePoints = mutableListOf<StylusPoint>()
        private var activePointerId = MotionEvent.INVALID_POINTER_ID
        private var sessionStartTime = 0L

        private val strokePaint = Paint().apply {
            color = Color.parseColor("#F5A623") // Sign 앰버
            style = Paint.Style.STROKE
            strokeWidth = 5f
            strokeCap = Paint.Cap.ROUND
            strokeJoin = Paint.Join.ROUND
            isAntiAlias = true
        }

        var onSignatureChanged: ((SignatureData?) -> Unit)? = null

        // 접촉 판정 임계(이 압력 이하 = 펜 뗌으로 간주해 stroke 종료)
        // 접촉/획 분리 임계 (히스테리시스: 끊기<잇기)
        private val breakThreshold = 0.010f   // 이 압력 아래로 떨어지면 획 끊음(완화)
        private val resumeThreshold = 0.025f   // 다시 이으려면 이 압력 이상(완화: 약한 필압 허용)
        private val minPointDistance = 0.5f    // 이전 점과 이 거리 미만이면 스킵(완화: 느린 필기 허용)
        private val minStrokePoints = 3        // 이 개수 미만 획은 파편으로 버림

        // 히스테리시스 상태 : 현재 '접촉 중'인가
        private var penContact = false
        // 최소 이동거리 판정용 이전 점
        private var lastX = 0f
        private var lastY = 0f

        /* FUNCTION NO : SIG-ENROLL-V-00 / 현재 activePoints를 stroke로 확정.
           최소 점수 미만이면 파편으로 버린다(120Hz + 느린 필기 시 점선 방지). */
        private fun finalizeActiveStroke() {
            if (activePoints.size >= minStrokePoints) {
                completedStrokes.add(
                    PenStroke(completedStrokes.size + 1, activePoints.toList())
                )
                notifyChanged()
            }
            activePoints.clear()
            penContact = false
        }

        /* FUNCTION NO : SIG-ENROLL-V-00B / 점 추가 게이트.
           ① pressure 히스테리시스로 접촉 상태 갱신(임계 근처 진동 무시)
           ② 접촉 중이고 이전 점과 최소거리 이상일 때만 점 추가
           ③ 접촉 종료 전환 시 현재 stroke 확정
           반환: 점이 실제로 추가/처리됐으면 true */
        private fun addPoint(p: StylusPoint) {
            if (penContact) {
                // 접촉 중 : breakThreshold 아래로 떨어지면 획 끊음
                if (p.pressure < breakThreshold) {
                    finalizeActiveStroke() // penContact=false 로
                    return
                }
                // 최소 이동거리 필터 (같은 자리 점 다발 제거)
                val dx = p.x - lastX
                val dy = p.y - lastY
                if (dx * dx + dy * dy >= minPointDistance * minPointDistance) {
                    activePoints.add(p)
                    lastX = p.x; lastY = p.y
                }
            } else {
                // 비접촉 : resumeThreshold 이상이어야 새 접촉 시작
                if (p.pressure >= resumeThreshold) {
                    penContact = true
                    activePoints.add(p)
                    lastX = p.x; lastY = p.y
                }
            }
        }

        /* FUNCTION NO : SIG-ENROLL-V-01 / 터치 처리(접촉만, 다중 stroke)
           [핵심] S-Pen은 원 사이에 펜을 살짝 떼면 ACTION_UP 없이 호버로
           전환된다. 그래서 호버 진입(HOVER_ENTER)과 pressure 골짜기를
           모두 stroke 종료 신호로 사용해, 획을 정확히 분리한다. */
        override fun onTouchEvent(event: MotionEvent): Boolean {
            // 호버 진입/이탈 = 펜이 화면에서 떨어짐 -> 현재 stroke 종료
            if (isHoverAction(event.actionMasked)) {
                if (event.actionMasked == MotionEvent.ACTION_HOVER_ENTER ||
                    event.actionMasked == MotionEvent.ACTION_HOVER_EXIT
                ) {
                    finalizeActiveStroke()
                    activePointerId = MotionEvent.INVALID_POINTER_ID
                }
                return true
            }

            val pointerIndex = resolvePointerIndex(event)
            if (pointerIndex < 0 || pointerIndex >= event.pointerCount) return false
            if (event.getToolType(pointerIndex) != MotionEvent.TOOL_TYPE_STYLUS) return false

            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    parent?.requestDisallowInterceptTouchEvent(true)
                    if (completedStrokes.isEmpty() && activePoints.isEmpty()) {
                        sessionStartTime = event.eventTime
                    }
                    // 이전 stroke가 안 닫혔으면 먼저 확정(방어)
                    finalizeActiveStroke()
                    activePointerId = event.getPointerId(pointerIndex)
                    addPoint(buildPoint(event, pointerIndex))
                    invalidate()
                    return true
                }

                MotionEvent.ACTION_MOVE -> {
                    parent?.requestDisallowInterceptTouchEvent(true)
                    if (activePointerId == MotionEvent.INVALID_POINTER_ID) {
                        activePointerId = event.getPointerId(pointerIndex)
                    }
                    // historical points 먼저(시간순) -> 현재점. 모두 addPoint 게이트 통과.
                    addHistoricalPoints(event, pointerIndex)
                    addPoint(buildPoint(event, pointerIndex))
                    invalidate()
                    return true
                }

                MotionEvent.ACTION_UP -> {
                    parent?.requestDisallowInterceptTouchEvent(false)
                    addPoint(buildPoint(event, pointerIndex))
                    finalizeActiveStroke() // ★ 현재 stroke 확정(다중 stroke)
                    activePointerId = MotionEvent.INVALID_POINTER_ID
                    invalidate()
                    return true
                }

                MotionEvent.ACTION_CANCEL -> {
                    parent?.requestDisallowInterceptTouchEvent(false)
                    activePoints.clear()
                    penContact = false
                    activePointerId = MotionEvent.INVALID_POINTER_ID
                    invalidate()
                    return true
                }
            }
            return false
        }

        /* FUNCTION NO : SIG-ENROLL-V-02 / historical points 복원(시간 보존)
           촘촘한 점이 historical로 오므로, 모두 addPoint 게이트를 통과시켜
           히스테리시스·최소거리 필터를 일관 적용한다. */
        private fun addHistoricalPoints(event: MotionEvent, pointerIndex: Int) {
            for (h in 0 until event.historySize) {
                addPoint(
                    StylusPoint(
                        x = event.getHistoricalX(pointerIndex, h),
                        y = event.getHistoricalY(pointerIndex, h),
                        pressure = event.getHistoricalPressure(pointerIndex, h),
                        timestamp = event.getHistoricalEventTime(h),
                        azimuth = event.getHistoricalAxisValue(
                            MotionEvent.AXIS_ORIENTATION, pointerIndex, h
                        ),
                        tilt = event.getHistoricalAxisValue(
                            MotionEvent.AXIS_TILT, pointerIndex, h
                        )
                    )
                )
            }
        }

        /* FUNCTION NO : SIG-ENROLL-V-03 / 현재 점 생성 */
        private fun buildPoint(event: MotionEvent, pointerIndex: Int): StylusPoint =
            StylusPoint(
                x = event.getX(pointerIndex),
                y = event.getY(pointerIndex),
                pressure = event.getPressure(pointerIndex),
                timestamp = event.eventTime,
                azimuth = event.getAxisValue(MotionEvent.AXIS_ORIENTATION, pointerIndex),
                tilt = event.getAxisValue(MotionEvent.AXIS_TILT, pointerIndex)
            )

        /* FUNCTION NO : SIG-ENROLL-V-04 / 포인터 index 해석 */
        private fun resolvePointerIndex(event: MotionEvent): Int {
            val actionIndex = event.actionIndex.coerceIn(0, maxOf(0, event.pointerCount - 1))
            return when {
                event.actionMasked == MotionEvent.ACTION_DOWN -> actionIndex
                activePointerId != MotionEvent.INVALID_POINTER_ID -> {
                    val idx = event.findPointerIndex(activePointerId)
                    if (idx >= 0) idx else actionIndex
                }
                else -> actionIndex
            }
        }

        private fun isHoverAction(action: Int): Boolean =
            action == MotionEvent.ACTION_HOVER_ENTER ||
                    action == MotionEvent.ACTION_HOVER_MOVE ||
                    action == MotionEvent.ACTION_HOVER_EXIT

        /* FUNCTION NO : SIG-ENROLL-V-05 / 그리기(stroke별 Path, ghost line 없음) */
        override fun onDraw(canvas: Canvas) {
            super.onDraw(canvas)
            completedStrokes.forEach { drawStroke(canvas, it.points) }
            if (activePoints.isNotEmpty()) drawStroke(canvas, activePoints)
        }

        private fun drawStroke(canvas: Canvas, points: List<StylusPoint>) {
            if (points.size < 2) {
                if (points.size == 1) {
                    canvas.drawCircle(points[0].x, points[0].y, 2.5f, strokePaint)
                }
                return
            }
            val path = Path()
            path.moveTo(points[0].x, points[0].y)
            for (i in 1 until points.size) path.lineTo(points[i].x, points[i].y)
            canvas.drawPath(path, strokePaint)
        }

        /* FUNCTION NO : SIG-ENROLL-V-06 / 현재 서명 반환 */
        fun getSignature(): SignatureData? {
            val all = completedStrokes.toMutableList()
            if (activePoints.isNotEmpty()) {
                all.add(PenStroke(all.size + 1, activePoints.toList()))
            }
            val data = SignatureData(all, sessionStartTime)
            return if (data.hasContent()) data else null
        }

        /* FUNCTION NO : SIG-ENROLL-V-07 / 초기화 */
        fun clearPad() {
            completedStrokes.clear()
            activePoints.clear()
            penContact = false
            activePointerId = MotionEvent.INVALID_POINTER_ID
            sessionStartTime = 0L
            invalidate()
            notifyChanged()
        }

        private fun notifyChanged() {
            onSignatureChanged?.invoke(getSignature())
        }
    }

    // ====== Activity ======

    private val maxEnrollCount = 5
    private var currentStep = 1

    private lateinit var signaturePad: SignaturePadView
    private lateinit var guideText: TextView
    private lateinit var statusText: TextView
    private lateinit var confirmButton: Button

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(buildLayout())

        signaturePad.onSignatureChanged = { data ->
            statusText.text = if (data != null && data.hasContent()) {
                "획 ${data.strokeCount()}개 · 점 ${data.totalPointCount()}개 감지"
            } else {
                "손의 움직임 감지 상태"
            }
        }
        updateStepUi()
    }

    /*
    ========================================================
    FUNCTION NO : SIG-ENROLL-01
    기능 설명 : "입력 완료" — 현재 서명을 enroll_N.csv 저장.
    ========================================================
    */
    private fun onConfirm() {
        val signature = signaturePad.getSignature()
        if (signature == null || !signature.hasContent()) {
            Toast.makeText(this, "서명을 입력해 주세요", Toast.LENGTH_SHORT).show()
            return
        }
        writeCsv(signature, "enroll_%d.csv".format(currentStep))

        if (currentStep < maxEnrollCount) {
            currentStep += 1
            signaturePad.clearPad()
            updateStepUi()
            Toast.makeText(this, "${currentStep - 1}번째 저장 완료", Toast.LENGTH_SHORT).show()
        } else {
            Toast.makeText(
                this,
                "등록 완료 (5회)\n저장: Download/phase3d_signatures/",
                Toast.LENGTH_LONG
            ).show()
            finish()
        }
    }

    /*
    ========================================================
    FUNCTION NO : SIG-ENROLL-02
    기능 설명 : 원시값 CSV 저장(Download 폴더). MeasuredH 계산 안 함(B 방식).
     ★ 저장 위치 : Download/phase3d_signatures/ (MediaStore).
       Android/data 앱전용폴더는 PC 복사가 막히므로, 접근 쉬운
       Download 폴더에 저장한다. 권한 불필요(MediaStore, Android 10+).
     ★ 좌표 정규화 : 픽셀 x,y -> 900×560 논리 좌표(device-agnostic).
    ========================================================
    */
    private fun writeCsv(signature: SignatureData, fileName: String) {
        // 패드 실제 픽셀 크기 -> 900×560 정규화 배율
        val padW = signaturePad.width.toFloat()
        val padH = signaturePad.height.toFloat()
        val scaleX = if (padW > 0f) LOGICAL_WIDTH / padW else 1f
        val scaleY = if (padH > 0f) LOGICAL_HEIGHT / padH else 1f

        // CSV 문자열 조립
        val sb = StringBuilder()
        sb.append("strokeId,x,y,pressure,timestamp,azimuth,tilt\n")
        for (stroke in signature.strokes) {
            for (p in stroke.points) {
                val lx = p.x * scaleX // 900 논리 좌표
                val ly = p.y * scaleY // 560 논리 좌표
                sb.append("${stroke.strokeId},$lx,$ly,")
                sb.append("${p.normalizedPressure()},${p.timestamp},")
                sb.append("${p.azimuth},${p.tilt}\n")
            }
        }
        saveToDownload(fileName, sb.toString())
    }

    /*
    ========================================================
    FUNCTION NO : SIG-ENROLL-02B
    기능 설명 : Download/phase3d_signatures/ 에 텍스트 저장.
     Android 10+(Q) : MediaStore Downloads(권한 불필요).
     그 이하 : 레거시 Environment 경로(WRITE 권한 필요할 수 있음).
     같은 이름 파일 있으면 삭제 후 재생성(덮어쓰기).
    ========================================================
    */
    private fun saveToDownload(fileName: String, content: String) {
        val subDir = "phase3d_signatures"
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.Q) {
            val resolver = contentResolver
            val collection =
                android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI
            val relPath =
                android.os.Environment.DIRECTORY_DOWNLOADS + "/" + subDir

            // 기존 동일 파일 삭제(덮어쓰기 목적)
            val selection =
                android.provider.MediaStore.MediaColumns.DISPLAY_NAME + "=? AND " +
                        android.provider.MediaStore.MediaColumns.RELATIVE_PATH + "=?"
            val args = arrayOf(fileName, "$relPath/")
            resolver.delete(collection, selection, args)

            val values = android.content.ContentValues().apply {
                put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME, fileName)
                put(android.provider.MediaStore.MediaColumns.MIME_TYPE, "text/csv")
                put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH, relPath)
            }
            val uri = resolver.insert(collection, values)
            if (uri != null) {
                resolver.openOutputStream(uri)?.use { os ->
                    os.write(content.toByteArray(Charsets.UTF_8))
                }
            }
        } else {
            // 레거시(Android 9 이하)
            val dir = File(
                android.os.Environment.getExternalStoragePublicDirectory(
                    android.os.Environment.DIRECTORY_DOWNLOADS
                ),
                subDir
            )
            if (!dir.exists()) dir.mkdirs()
            File(dir, fileName).writeText(content, Charsets.UTF_8)
        }
    }

    private fun updateStepUi() {
        guideText.text = "${currentStep}번째 서명을 입력 · 총 ${maxEnrollCount}회"
        confirmButton.text = "${currentStep}번째 입력 완료"
    }

    /*
    ========================================================
    FUNCTION NO : SIG-ENROLL-03
    기능 설명 : 레이아웃을 코드로 생성(xml 불필요, 자립).
    ========================================================
    */
    private fun buildLayout(): View {
        val density = resources.displayMetrics.density
        fun dp(v: Int) = (v * density).toInt()

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#0A0E1A"))
            setPadding(dp(20), dp(20), dp(20), dp(20))
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        }

        // 헤더
        val title = TextView(this).apply {
            text = "서명 등록"
            setTextColor(Color.WHITE)
            textSize = 26f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
        }
        statusText = TextView(this).apply {
            text = "손의 움직임 감지 상태"
            setTextColor(Color.parseColor("#3DD4D0"))
            textSize = 15f
            setPadding(0, dp(8), 0, 0)
        }
        root.addView(title)
        root.addView(statusText)

        // 제어 버튼 : 종료 / 지우기
        val controlRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(14) }
        }
        val exitBtn = makeButton("종료", "#2A3955", "#FFFFFF").apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 1f).apply {
                marginEnd = dp(7)
            }
            setOnClickListener { finish() }
        }
        val clearBtn = makeButton("지우기", "#2A3955", "#FFFFFF").apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 1f).apply {
                marginStart = dp(7)
            }
            setOnClickListener {
                signaturePad.clearPad()
                statusText.text = "손의 움직임 감지 상태"
            }
        }
        controlRow.addView(exitBtn)
        controlRow.addView(clearBtn)
        root.addView(controlRow)

        // 서명 패드 (흰 배경 + 시안 테두리) — 900:560 비율 고정
        // 캔버스 비율을 등록/인증 동일하게 유지 -> 서명 좌표 일관성.
        val padContainer = object : FrameLayout(this) {
            /* FUNCTION NO : SIG-ENROLL-V-ASPECT
               너비 기준으로 높이를 560/900 배로 강제(가로:세로=900:560). */
            override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
                val width = MeasureSpec.getSize(widthMeasureSpec)
                val height = (width * LOGICAL_HEIGHT / LOGICAL_WIDTH).toInt()
                val newHeightSpec = MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY)
                super.onMeasure(widthMeasureSpec, newHeightSpec)
            }
        }.apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(14) }
            background = GradientDrawable().apply {
                setColor(Color.WHITE)
                cornerRadius = dp(24).toFloat()
                setStroke(dp(2), Color.parseColor("#45DDF2"))
            }
        }
        signaturePad = SignaturePadView(this).apply {
            val m = dp(3)
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            ).apply { setMargins(m, m, m, m) }
        }
        padContainer.addView(signaturePad)
        root.addView(padContainer)

        // 패드 아래 남는 공간 흡수(안내·완료 버튼을 하단으로 밀착)
        val spacer = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
        }
        root.addView(spacer)

        // 안내 텍스트
        guideText = TextView(this).apply {
            text = "1번째 서명을 입력 · 총 5회"
            setTextColor(Color.parseColor("#B8FFFFFF"))
            textSize = 16f
            setPadding(0, dp(14), 0, 0)
        }
        root.addView(guideText)

        // 입력 완료 버튼
        confirmButton = makeButton("1번째 입력 완료", "#15CAE3", "#0A0E1A").apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(58)
            ).apply { topMargin = dp(14) }
            textSize = 18f
            setOnClickListener { onConfirm() }
        }
        root.addView(confirmButton)

        return root
    }

    /* FUNCTION NO : SIG-ENROLL-04 / 라운드 버튼 생성 헬퍼 */
    private fun makeButton(label: String, bgColor: String, textColor: String): Button {
        val density = resources.displayMetrics.density
        return Button(this).apply {
            text = label
            setTextColor(Color.parseColor(textColor))
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            isAllCaps = false
            background = GradientDrawable().apply {
                setColor(Color.parseColor(bgColor))
                cornerRadius = 28 * density
            }
        }
    }
}