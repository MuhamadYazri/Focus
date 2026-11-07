package com.yazri.focus.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.platform.Font
import androidx.compose.ui.unit.sp

val StyroFontFamily = FontFamily(
    Font("font/styro_bold.ttf", FontWeight.Bold),
    Font("font/styro_black.ttf", FontWeight.Black)
)

val PanchangFontFamily = FontFamily(
    Font("font/panchang_regular.ttf", FontWeight.Normal),
    Font("font/panchang_medium.ttf", FontWeight.Medium),
    Font("font/panchang_semibold.ttf", FontWeight.SemiBold),
    Font("font/panchang_bold.ttf", FontWeight.Bold),
    Font("font/panchang_extrabold.ttf", FontWeight.ExtraBold)
)

val ClashDisplayFontFamily = FontFamily(
    Font("font/clash_display_regular.ttf", FontWeight.Normal),
    Font("font/clash_display_medium.ttf", FontWeight.Medium),
    Font("font/clash_display_semibold.ttf", FontWeight.SemiBold),
    Font("font/clash_display_bold.ttf", FontWeight.Bold)
)

val FocusTypography = Typography(
    displayLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Black,
        fontSize = 80.sp,
        lineHeight = 88.sp,
        letterSpacing = (-3).sp
    ),
    headlineLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.ExtraBold,
        fontSize = 28.sp,
        lineHeight = 36.sp,
        letterSpacing = (-0.8).sp
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.ExtraBold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
        letterSpacing = (-0.4).sp
    ),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        letterSpacing = (-0.2).sp
    ),
    labelSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 10.sp,
        lineHeight = 12.sp,
        letterSpacing = 0.5.sp
    )
)
