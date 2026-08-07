package com.phase3d.engine

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/engine/SavitzkyGolay.kt

FUNCTION NO
PHASE-1000

FUNCTION NAME
Savitzky-Golay Smoothed Differentiation

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
국소 창(window)의 점들을 저차 다항식으로 최소제곱 적합한 뒤,
그 다항식의 해석적 도함수를 미분값으로 취한다(평활+미분 동시).
순진한 이산 미분의 노이즈 폭발(곡률에서 최대 수백 배)을 억제한다.

검증(Python, 동일 알고리즘) :
 - sin(x) 1차 도함수 최대오차 0.00003, 2차 0.008, 3차 0.006
 - 노이즈(σ=0.02) 2차 미분 최대오차 : 순진 36.2 vs SG 0.785 (약 46배 안정)
 - 미분 계수 합 = 0 (상수 성분 소거 — 정확성 보증)

구현 방식 :
 계수를 부트 시 최소제곱(정규방정식)으로 1회 계산해 캐시한다.
 외부 수치 라이브러리에 의존하지 않는다(순수 Kotlin, 이식 대상).
LIMIT :
 - 창(window)이 크면 날카로운 꺾임이 평활될 수 있다(과평활). 창·차수는 튜닝 대상.
 - 경계(양 끝 h개 점)는 편측 창으로 처리한다.
==========================================================
*/

/*
========================================================
FUNCTION NO : PHASE-1000-CFG
기능 설명 : SG 파라미터. 후보 튜닝값.
 - halfWindow=5 : 창 반너비(전체 11점). 클수록 평활↑, 응답성↓.
 - polyOrder=3  : 다항 차수. 3차 → 비틀림(3차 도함수)까지 지원.
========================================================
*/
data class SavitzkyGolayConfig(
    val halfWindow: Int = 5,
    val polyOrder: Int = 3
)

/*
========================================================
FUNCTION NO : PHASE-1000
기능 설명 :
1·2·3차 도함수를 안정적으로 계산하는 SG 미분기.
생성 시 각 도함수 계수를 유도해 캐시한다.
========================================================
*/
class SavitzkyGolay(private val config: SavitzkyGolayConfig = SavitzkyGolayConfig()) {

    private val h = config.halfWindow
    private val windowSize = 2 * h + 1

    /* 도함수별 중심 계수(길이 windowSize). deriv=1,2,3 */
    private val coeff1: DoubleArray
    private val coeff2: DoubleArray
    private val coeff3: DoubleArray

    init {
        require(config.halfWindow >= 1) { "halfWindow는 1 이상이어야 한다" }
        require(config.polyOrder in 2..config.halfWindow * 2) {
            "polyOrder는 2 이상, 창 크기 미만이어야 한다"
        }
        coeff1 = deriveCoefficients(1)
        coeff2 = deriveCoefficients(2)
        coeff3 = deriveCoefficients(3)
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-1000-01
    INPUT   : values(등간격 표본), derivative(1|2|3)
    OUTPUT  : 각 점의 도함수 배열(간격 1 기준. 실제 간격 h로 나눠 사용)
    PURPOSE : 전 구간 SG 미분. 경계는 편측 창으로 근사.
    LIMIT   : 표본이 창보다 작으면 순진한 차분으로 대체(안전).
    ========================================================
    */
    fun differentiate(values: FloatArray, derivative: Int): FloatArray {
        val n = values.size
        val out = FloatArray(n)
        if (n == 0) return out

        val coeff = when (derivative) {
            1 -> coeff1
            2 -> coeff2
            3 -> coeff3
            else -> throw IllegalArgumentException("derivative는 1,2,3만 지원")
        }

        if (n < windowSize) {
            /* 표본 부족 → 순진한 중앙차분(안전 대체) */
            return naiveFallback(values, derivative)
        }

        for (i in 0 until n) {
            /* 경계 보정 : 창이 배열을 벗어나지 않도록 중심을 당긴다(편측 창) */
            val center = i.coerceIn(h, n - 1 - h)
            var acc = 0.0
            for (j in 0 until windowSize) {
                acc += coeff[j] * values[center - h + j]
            }
            out[i] = acc.toFloat()
        }
        return out
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-1000-02
    기능 설명 :
    위치 -h..h 에서 다항식을 적합할 때, 중심(0)의 deriv차 도함수 계수를 유도한다.
    정규방정식 (AᵀA) c = Aᵀ e_deriv 를 가우스 소거로 풀고 factorial(deriv)를 곱한다.
    A[k][p] = s_k^p  (s_k = -h..h, p = 0..order)
    ========================================================
    */
    private fun deriveCoefficients(derivative: Int): DoubleArray {
        val order = config.polyOrder
        val m = windowSize
        val cols = order + 1

        /* Vandermonde A (m×cols) */
        val A = Array(m) { k ->
            val s = (k - h).toDouble()
            DoubleArray(cols) { p -> powInt(s, p) }
        }

        /* 정규방정식 행렬 AtA (cols×cols), 그리고 각 표본 기여를 위한 AtA^{-1}Aᵀ */
        val AtA = Array(cols) { r -> DoubleArray(cols) { c ->
            var sum = 0.0
            for (k in 0 until m) sum += A[k][r] * A[k][c]
            sum
        } }

        /* AtA^{-1} 계산(가우스-조던) */
        val inv = invertMatrix(AtA)

        /* 중심점 deriv차 도함수 계수 :
           도함수는 다항계수 c_deriv 에 factorial(deriv)를 곱한 값.
           c = (AtA^{-1} Aᵀ) y 이므로, deriv행 = (AtA^{-1} Aᵀ)[deriv]
           표본별 계수 w_k = factorial(deriv) * Σ_p inv[deriv][p] * A[k][p]      */
        val fact = factorial(derivative).toDouble()
        val w = DoubleArray(m)
        for (k in 0 until m) {
            var sum = 0.0
            for (p in 0 until cols) sum += inv[derivative][p] * A[k][p]
            w[k] = fact * sum
        }
        return w
    }

    /* FUNCTION NO : PHASE-1000-03 / 정수 거듭제곱(0^0=1) */
    private fun powInt(base: Double, exp: Int): Double {
        var r = 1.0
        repeat(exp) { r *= base }
        return r
    }

    /* FUNCTION NO : PHASE-1000-04 / 팩토리얼(작은 값) */
    private fun factorial(n: Int): Int {
        var r = 1
        for (i in 2..n) r *= i
        return r
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-1000-05
    기능 설명 : 정방행렬 역행렬(가우스-조던). 소규모(cols≤4) 전용.
    LIMIT   : 특이행렬이면 예외. 여기서는 Vandermonde 정규방정식이라 정상 가역.
    ========================================================
    */
    private fun invertMatrix(src: Array<DoubleArray>): Array<DoubleArray> {
        val n = src.size
        val a = Array(n) { i -> DoubleArray(2 * n).also { row ->
            for (j in 0 until n) row[j] = src[i][j]
            row[n + i] = 1.0
        } }

        for (col in 0 until n) {
            /* 부분 피벗 */
            var pivot = col
            for (r in col + 1 until n) {
                if (kotlin.math.abs(a[r][col]) > kotlin.math.abs(a[pivot][col])) pivot = r
            }
            require(kotlin.math.abs(a[pivot][col]) > 1e-12) { "특이행렬: 역행렬 불가" }
            val tmp = a[col]; a[col] = a[pivot]; a[pivot] = tmp

            val pv = a[col][col]
            for (j in 0 until 2 * n) a[col][j] /= pv

            for (r in 0 until n) {
                if (r == col) continue
                val f = a[r][col]
                for (j in 0 until 2 * n) a[r][j] -= f * a[col][j]
            }
        }

        return Array(n) { i -> DoubleArray(n) { j -> a[i][n + j] } }
    }

    /*
    ========================================================
    FUNCTION NO : PHASE-1000-06
    기능 설명 : 표본이 창보다 작을 때의 순진한 차분 대체(안전).
    ========================================================
    */
    private fun naiveFallback(values: FloatArray, derivative: Int): FloatArray {
        val n = values.size
        val out = FloatArray(n)
        for (i in 0 until n) {
            val ip = (i + 1).coerceAtMost(n - 1)
            val im = (i - 1).coerceAtLeast(0)
            out[i] = when (derivative) {
                1 -> (values[ip] - values[im]) / 2f
                2 -> if (i in 1 until n - 1) values[ip] - 2 * values[i] + values[im] else 0f
                else -> 0f /* 3차는 표본 부족 시 0(가짜값 금지) */
            }
        }
        return out
    }
}