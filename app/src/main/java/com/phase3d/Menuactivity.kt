package com.phase3d

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

/*
==========================================================
[대상 경로]
app/src/main/java/com/phase3d/MenuActivity.kt

FUNCTION NO
PHASE-UI-1000

FUNCTION NAME
Main Menu Activity (glassmorphism hub)

ENGINEERING STAGE
☐ DRAFT
☑ IMPLEMENTED
☐ TESTED
☐ VALIDATED
☐ WHITEPAPER
☐ PATENT

DESCRIPTION
앱 진입 화면(글래스모피즘). 반투명 카드 + 왼쪽 컬러바 + 광원 배경.
카드 클릭 시 해당 기능 화면으로 이동한다.

3구간 색상 언어 :
  Approach 시안 #3DD4D0 / Sign 앰버 #F5A623 / Depart 바이올렛 #8B7FE8

정직한 범위 :
  - '분석 도구'만 실동작(MainActivity, phase3d 실입력 계산) -> LIVE 배지.
  - 나머지 4개는 미구현 -> '준비 중' 배지 + 클릭 시 토스트. 감추지 않는다.
==========================================================
*/
class MenuActivity : AppCompatActivity() {

    /*
    FUNCTION NO : PHASE-UI-1000-A
    기능 설명 : 카드 데이터. accentColor=컬러바/아이콘 색, isLive=실동작 여부.
    */
    private data class MenuCard(
        val title: String,
        val subtitle: String,
        val accentColor: String,
        val iconRes: Int,
        val isLive: Boolean,
        val targetActivity: Class<*>?
    )

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_menu)

        val container = findViewById<LinearLayout>(R.id.menuContainer)

        val cards = listOf(
            MenuCard(
                "장비 캘리브레이션", "Z-space 4점 보정",
                "#3DD4D0", R.drawable.ic_badge_check, false, null
            ),
            MenuCard(
                "서명 등록", "서명 생성 및 저장",
                "#8B7FE8", R.drawable.ic_pencil, false, EnrollActivity::class.java
            ),
            MenuCard(
                "서명 인증", "실시간 대조 검증",
                "#4C9BE8", R.drawable.ic_badge_check, false, VerifyActivity::class.java
            ),
            MenuCard(
                "분석 도구", "필압·속도·각도 분석",
                "#43C06B", R.drawable.ic_chart_line, true, MainActivity::class.java
            ),
            MenuCard(
                "데이터 관리", "서명 DB",
                "#C89040", R.drawable.ic_database, false, null
            )
        )

        cards.forEach { card -> container.addView(buildCardView(container, card)) }
    }

    /*
    FUNCTION NO : PHASE-UI-1000-B
    기능 설명 : 카드 데이터로 글래스 카드 뷰를 구성한다.
     - 컬러바/아이콘에 accentColor 적용
     - LIVE면 시안 배지, 아니면 준비중 배지
    */
    private fun buildCardView(parent: ViewGroup, card: MenuCard): View {
        val view = LayoutInflater.from(this)
            .inflate(R.layout.item_glass_card, parent, false)

        val accent = Color.parseColor(card.accentColor)

        /* 아이콘 : 색상 tint */
        val icon = view.findViewById<ImageView>(R.id.iconImage)
        icon.setImageResource(card.iconRes)
        icon.setColorFilter(accent)

        /* 왼쪽 컬러바 */
        view.findViewById<View>(R.id.colorBar).setBackgroundColor(accent)

        /* 텍스트 */
        view.findViewById<TextView>(R.id.cardTitle).text = card.title
        view.findViewById<TextView>(R.id.cardSubtitle).text = card.subtitle

        /* 배지 : LIVE(시안) / 준비 중(회색) */
        val badge = view.findViewById<TextView>(R.id.cardBadge)
        if (card.isLive) {
            badge.text = "● LIVE"
            badge.setTextColor(Color.parseColor("#3DD4D0"))
            badge.setBackgroundColor(Color.TRANSPARENT)
        } else {
            badge.text = "준비 중"
            badge.setTextColor(Color.parseColor("#5D6784"))
        }

        /* 클릭 : 카드 루트(view 자체)에 건다 */
        view.setOnClickListener {
            if (card.targetActivity != null) {
                startActivity(Intent(this, card.targetActivity))
            } else {
                android.widget.Toast.makeText(
                    this, "${card.title} — 준비 중입니다", android.widget.Toast.LENGTH_SHORT
                ).show()
            }
        }
        return view
    }
}