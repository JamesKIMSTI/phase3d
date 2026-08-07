package com.phase3d

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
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
app/src/main/java/com/phase3d/VerifyActivity.kt

FUNCTION NO
SIG-VERIFY (자립형 / self-contained)

FUNCTION NAME
Signature Verification Activity — 서명 인증

ENGINEERING STAGE
☑ IMPLEMENTED
☐ TESTED (실기 SM-S908N 검증 필요)

DESCRIPTION
Phase 3D Signature 서명 인증 화면. 등록 앱과 동일한 자립형 구조.
서명을 받아 원시값 CSV(verify.csv)로 저장한다. 실제 인증 판정은
PC 로 CSV 옮겨 Rust verify_full(역주행+tolerance+속도)에서 수행한다.

[화면 - 사용자 인증 화면 이미지 반영]
  · 상단 : 종료 / 지우기 / 인증 레벨
  · 서명 패드 (900:560, 등록과 동일 비율 -> 좌표 호환)
  · "인증 레벨 <중간>" : accept_confidence 정책(높음/중간/낮음 순환)
  · "인증 결과: 대기" : 저장 후 상태 표시
  · 확인 : verify.csv 저장

[인증 레벨 → Rust accept_confidence 매핑]
  · 높음 = 0.8 (엄격, 보안 우선)
  · 중간 = 0.5 (기본)
  · 낮음 = 0.3 (관대)
  현재는 레벨을 CSV 헤더 주석 없이 화면 표시만 하고,
  실제 임계 적용은 Rust verify_full 호출 시 사용(수동 워크플로우).

[좌표 정규화] 등록과 동일 : 픽셀 -> 900×560 논리 좌표.
==========================================================
*/
class VerifyActivity : AppCompatActivity() {

    companion object {
        const val LOGICAL_WIDTH = 900f
        const val LOGICAL_HEIGHT = 560f
    }

    // ====== 데이터 모델 (등록과 동일 구조, 자립) ======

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

    data class PenStroke(val strokeId: Int, val points: List<StylusPoint>)

    data class SignatureData(val strokes: List<PenStroke>, val createdAt: Long) {
        fun totalPointCount(): Int = strokes.sumOf { it.points.size }
        fun strokeCount(): Int = strokes.size
        fun hasContent(): Boolean = strokes.any { it.points.isNotEmpty() }
    }

    // ====== 서명 수집 View (등록과 동일, 자립) ======

    inner class SignaturePadView(context: Context) : View(context) {
        private val completedStrokes = mutableListOf<PenStroke>()
        private val activePoints = mutableListOf<StylusPoint>()
        private var activePointerId = MotionEvent.INVALID_POINTER_ID
        private var sessionStartTime = 0L

        private val strokePaint = Paint().apply {
            color = Color.parseColor("#8B7FE8") // 인증 보라
            style = Paint.Style.STROKE
            strokeWidth = 5f
            strokeCap = Paint.Cap.ROUND
            strokeJoin = Paint.Join.ROUND
            isAntiAlias = true
        }

        var onSignatureChanged: ((SignatureData?) -> Unit)? = null

        // 접촉/획 분리 임계 (히스테리시스: 끊기<잇기)
        private val breakThreshold = 0.010f
        private val resumeThreshold = 0.025f
        private val minPointDistance = 0.5f
        private val minStrokePoints = 3

        private var penContact = false
        private var lastX = 0f
        private var lastY = 0f

        /* 현재 activePoints를 stroke로 확정. 최소 점수 미만은 파편으로 버림. */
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

        /* 점 추가 게이트 : 히스테리시스 + 최소이동거리(120Hz 점선 방지) */
        private fun addPoint(p: StylusPoint) {
            if (penContact) {
                if (p.pressure < breakThreshold) {
                    finalizeActiveStroke()
                    return
                }
                val dx = p.x - lastX
                val dy = p.y - lastY
                if (dx * dx + dy * dy >= minPointDistance * minPointDistance) {
                    activePoints.add(p)
                    lastX = p.x; lastY = p.y
                }
            } else {
                if (p.pressure >= resumeThreshold) {
                    penContact = true
                    activePoints.add(p)
                    lastX = p.x; lastY = p.y
                }
            }
        }

        /* S-Pen이 원 사이 호버로 전환하면 ACTION_UP 없이 획이 이어지는 문제를
           호버 진입 + pressure 골짜기로 분리(등록 앱과 동일 수정). */
        override fun onTouchEvent(event: MotionEvent): Boolean {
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
                    addHistoricalPoints(event, pointerIndex)
                    addPoint(buildPoint(event, pointerIndex))
                    invalidate()
                    return true
                }
                MotionEvent.ACTION_UP -> {
                    parent?.requestDisallowInterceptTouchEvent(false)
                    addPoint(buildPoint(event, pointerIndex))
                    finalizeActiveStroke()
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

        private fun buildPoint(event: MotionEvent, pointerIndex: Int): StylusPoint =
            StylusPoint(
                x = event.getX(pointerIndex),
                y = event.getY(pointerIndex),
                pressure = event.getPressure(pointerIndex),
                timestamp = event.eventTime,
                azimuth = event.getAxisValue(MotionEvent.AXIS_ORIENTATION, pointerIndex),
                tilt = event.getAxisValue(MotionEvent.AXIS_TILT, pointerIndex)
            )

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

        fun getSignature(): SignatureData? {
            val all = completedStrokes.toMutableList()
            if (activePoints.isNotEmpty()) {
                all.add(PenStroke(all.size + 1, activePoints.toList()))
            }
            val data = SignatureData(all, sessionStartTime)
            return if (data.hasContent()) data else null
        }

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

    // 인증 레벨 : 높음(0.8) / 중간(0.5) / 낮음(0.3)
    private val levelNames = listOf("낮음", "중간", "높음")
    private val levelValues = listOf(0.3f, 0.5f, 0.8f)
    private var levelIndex = 1 // 기본 '중간'

    private lateinit var signaturePad: SignaturePadView
    private lateinit var statusText: TextView
    private lateinit var levelText: TextView
    private lateinit var resultText: TextView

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
        updateLevelUi()
    }

    /*
    ========================================================
    FUNCTION NO : SIG-VERIFY-01
    기능 설명 : "확인" — 인증용 서명을 verify.csv 로 저장.
     실제 판정은 PC 로 옮겨 Rust verify_full 에서(수동 워크플로우).
    ========================================================
    */
    private fun onVerify() {
        val signature = signaturePad.getSignature()
        if (signature == null || !signature.hasContent()) {
            Toast.makeText(this, "서명을 입력해 주세요", Toast.LENGTH_SHORT).show()
            return
        }
        writeCsv(signature, "verify.csv")
        resultText.text = "인증 결과: 저장됨 (${levelNames[levelIndex]})"
        Toast.makeText(
            this,
            "verify.csv 저장\nDownload/phase3d_signatures/\n인증 레벨: ${levelNames[levelIndex]}\nPC에서 Rust 인증 실행",
            Toast.LENGTH_LONG
        ).show()
    }

    /*
    ========================================================
    FUNCTION NO : SIG-VERIFY-02
    기능 설명 : 인증 레벨 순환(낮음→중간→높음→낮음).
    ========================================================
    */
    private fun cycleLevel() {
        levelIndex = (levelIndex + 1) % levelNames.size
        updateLevelUi()
    }

    private fun updateLevelUi() {
        levelText.text = "인증 레벨 <${levelNames[levelIndex]}>"
    }

    /*
    ========================================================
    FUNCTION NO : SIG-VERIFY-03
    기능 설명 : 원시값 CSV 저장(Download 폴더) + 900×560 정규화.
     저장 위치 : Download/phase3d_signatures/ (MediaStore, 권한 불필요).
    ========================================================
    */
    private fun writeCsv(signature: SignatureData, fileName: String) {
        val padW = signaturePad.width.toFloat()
        val padH = signaturePad.height.toFloat()
        val scaleX = if (padW > 0f) LOGICAL_WIDTH / padW else 1f
        val scaleY = if (padH > 0f) LOGICAL_HEIGHT / padH else 1f

        val sb = StringBuilder()
        sb.append("strokeId,x,y,pressure,timestamp,azimuth,tilt\n")
        for (stroke in signature.strokes) {
            for (p in stroke.points) {
                val lx = p.x * scaleX
                val ly = p.y * scaleY
                sb.append("${stroke.strokeId},$lx,$ly,")
                sb.append("${p.normalizedPressure()},${p.timestamp},")
                sb.append("${p.azimuth},${p.tilt}\n")
            }
        }
        saveToDownload(fileName, sb.toString())
    }

    /*
    ========================================================
    FUNCTION NO : SIG-VERIFY-03B
    기능 설명 : Download/phase3d_signatures/ 에 저장(등록과 동일).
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

    /*
    ========================================================
    FUNCTION NO : SIG-VERIFY-04
    기능 설명 : 레이아웃 코드 생성(등록과 동일 패턴, 보라 계열).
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

        val title = TextView(this).apply {
            text = "서명 인증"
            setTextColor(Color.WHITE)
            textSize = 26f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
        }
        statusText = TextView(this).apply {
            text = "손의 움직임 감지 상태"
            setTextColor(Color.parseColor("#8B7FE8"))
            textSize = 15f
            setPadding(0, dp(8), 0, 0)
        }
        root.addView(title)
        root.addView(statusText)

        // 제어 버튼 : 종료 / 지우기 / 인증 레벨
        val controlRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(14) }
        }
        val exitBtn = makeButton("종료", "#2A3955", "#FFFFFF").apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 1f).apply {
                marginEnd = dp(5)
            }
            setOnClickListener { finish() }
        }
        val clearBtn = makeButton("지우기", "#2A3955", "#FFFFFF").apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 1f).apply {
                marginStart = dp(5); marginEnd = dp(5)
            }
            setOnClickListener {
                signaturePad.clearPad()
                statusText.text = "손의 움직임 감지 상태"
                resultText.text = "인증 결과: 대기"
            }
        }
        val levelBtn = makeButton("인증 레벨", "#463A7A", "#FFFFFF").apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(52), 1f).apply {
                marginStart = dp(5)
            }
            setOnClickListener { cycleLevel() }
        }
        controlRow.addView(exitBtn)
        controlRow.addView(clearBtn)
        controlRow.addView(levelBtn)
        root.addView(controlRow)

        // 서명 패드 (흰 배경 + 보라 테두리, 900:560)
        val padContainer = object : FrameLayout(this) {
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
                setStroke(dp(2), Color.parseColor("#8B7FE8"))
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

        val spacer = View(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
        }
        root.addView(spacer)

        // 인증 레벨 표시
        levelText = TextView(this).apply {
            text = "인증 레벨 <중간>"
            setTextColor(Color.parseColor("#3DD4A0"))
            textSize = 22f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setPadding(0, dp(10), 0, 0)
        }
        root.addView(levelText)

        // 인증 결과
        resultText = TextView(this).apply {
            text = "인증 결과: 대기"
            setTextColor(Color.WHITE)
            textSize = 18f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setPadding(0, dp(6), 0, 0)
        }
        root.addView(resultText)

        // 확인 버튼
        val confirmBtn = makeButton("확인", "#5A4AA0", "#FFFFFF").apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(58)
            ).apply { topMargin = dp(12) }
            textSize = 18f
            setOnClickListener { onVerify() }
        }
        root.addView(confirmBtn)

        return root
    }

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