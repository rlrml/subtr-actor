// Included by SubtrActorPlugin.cpp; shares the plugin translation unit.
//
// Render-thread half of the passive HUD: draws the HudFrame published by
// hud_state.cpp. Nothing here may touch game objects or other plugin state.
namespace {
struct HudFont {
  ImFont *font = nullptr;
  float pixels = 0.0f;
};

struct HudTeamColors {
  int accent[3];
  int name[3];
};

constexpr HudTeamColors HUD_BLUE{{38, 140, 255}, {156, 208, 255}};
constexpr HudTeamColors HUD_ORANGE{{255, 138, 31}, {255, 204, 150}};
constexpr int HUD_PANEL[3] = {9, 12, 18};
constexpr int HUD_GOLD[3] = {255, 206, 92};
constexpr int HUD_GOLD_TEXT[3] = {255, 240, 200};
constexpr int HUD_LIVE[3] = {112, 255, 172};
constexpr int HUD_TEXT[3] = {246, 248, 250};

ImU32 hudColor(const int rgb[3], float alpha) {
  return IM_COL32(
      rgb[0],
      rgb[1],
      rgb[2],
      static_cast<int>(std::clamp(alpha, 0.0f, 1.0f) * 255.0f));
}

const HudTeamColors &hudTeamColors(bool isTeam0) {
  return isTeam0 ? HUD_BLUE : HUD_ORANGE;
}

float hudTextWidth(const HudFont &font, const std::string &text) {
  if (text.empty()) {
    return 0.0f;
  }
  return font.font
      ->CalcTextSizeA(font.pixels, FLT_MAX, 0.0f, text.data(), text.data() + text.size())
      .x;
}

void hudDrawText(
    ImDrawList *drawList,
    const HudFont &font,
    ImVec2 position,
    const int rgb[3],
    float alpha,
    const std::string &text) {
  if (text.empty()) {
    return;
  }
  const char *begin = text.data();
  const char *end = begin + text.size();
  const float shadowOffset = std::max(1.0f, font.pixels / 16.0f);
  drawList->AddText(
      font.font,
      font.pixels,
      ImVec2{position.x + shadowOffset, position.y + shadowOffset},
      IM_COL32(0, 0, 0, static_cast<int>(std::clamp(alpha, 0.0f, 1.0f) * 170.0f)),
      begin,
      end);
  drawList->AddText(font.font, font.pixels, position, hudColor(rgb, alpha), begin, end);
}

std::string hudFitText(const HudFont &font, std::string text, float maxWidth) {
  if (hudTextWidth(font, text) <= maxWidth) {
    return text;
  }
  while (text.size() > 1 && hudTextWidth(font, text + "..") > maxWidth) {
    text.pop_back();
  }
  return text + "..";
}

void hudDrawStatsPanel(
    ImDrawList *drawList,
    const SubtrActorPlugin::HudStatsPanel &panel,
    ImVec2 display,
    float scale,
    const HudFont &labelFont,
    const HudFont &nameFont,
    const HudFont &smallFont,
    const HudFont &valueFont) {
  const size_t columnCount = panel.columns.size();
  const float padding = 22.0f * scale;
  const float labelColumnWidth = 270.0f * scale;
  const float maxWidth = display.x * 0.86f;
  const float columnWidth = columnCount == 0
                                ? 0.0f
                                : std::clamp(
                                      (maxWidth - padding * 2.0f - labelColumnWidth) /
                                          static_cast<float>(columnCount),
                                      96.0f * scale,
                                      176.0f * scale);
  const float width = std::max(
      padding * 2.0f + labelColumnWidth + columnWidth * static_cast<float>(columnCount),
      660.0f * scale);
  const float titleHeight = 50.0f * scale;
  const float tabsHeight = 40.0f * scale;
  const float columnHeaderHeight = 44.0f * scale;
  const float rowHeight = 34.0f * scale;
  const float footerHeight = 36.0f * scale;
  const size_t rowCount = std::max<size_t>(panel.rows.size(), 1);
  const float height = titleHeight + tabsHeight + columnHeaderHeight +
                       rowHeight * static_cast<float>(rowCount) + footerHeight;
  const ImVec2 min{
      std::round((display.x - width) * 0.5f),
      // A fixed top edge keeps the tabs still while paging between pages
      // of different lengths.
      std::round(std::max(
          display.y * 0.02f,
          std::min(display.y * 0.17f, display.y * 0.96f - height))),
  };
  const ImVec2 max{min.x + width, min.y + height};
  const float rounding = 6.0f * scale;

  drawList->AddRectFilled(min, max, hudColor(HUD_PANEL, 0.92f), rounding);
  constexpr int titleBand[3] = {16, 21, 30};
  drawList->AddRectFilled(
      min,
      ImVec2{max.x, min.y + titleHeight},
      hudColor(titleBand, 0.98f),
      rounding,
      ImDrawCornerFlags_Top);
  drawList->AddRectFilled(
      ImVec2{min.x, min.y + titleHeight - std::max(1.0f, 2.0f * scale)},
      ImVec2{max.x, min.y + titleHeight},
      hudColor(HUD_GOLD, 0.9f));
  hudDrawText(
      drawList,
      labelFont,
      ImVec2{min.x + padding, min.y + (titleHeight - labelFont.pixels) * 0.5f - scale},
      HUD_TEXT,
      1.0f,
      "ADVANCED STATS");
  hudDrawText(
      drawList,
      smallFont,
      ImVec2{
          max.x - padding - hudTextWidth(smallFont, panel.scope),
          min.y + (titleHeight - smallFont.pixels) * 0.5f,
      },
      HUD_GOLD,
      0.95f,
      panel.scope);

  float tabX = min.x + padding;
  const float tabsTop = min.y + titleHeight;
  for (size_t index = 0; index < panel.pages.size(); index += 1) {
    const bool active = index == panel.page;
    const float tabWidth = hudTextWidth(nameFont, panel.pages[index]);
    const float textY = tabsTop + (tabsHeight - nameFont.pixels) * 0.5f;
    hudDrawText(
        drawList,
        nameFont,
        ImVec2{tabX, textY},
        active ? HUD_GOLD_TEXT : HUD_TEXT,
        active ? 1.0f : 0.5f,
        panel.pages[index]);
    if (active) {
      drawList->AddRectFilled(
          ImVec2{tabX, tabsTop + tabsHeight - 5.0f * scale},
          ImVec2{tabX + tabWidth, tabsTop + tabsHeight - 2.0f * scale},
          hudColor(HUD_GOLD, 1.0f));
    }
    tabX += tabWidth + 26.0f * scale;
  }

  const float columnsLeft = min.x + padding + labelColumnWidth;
  const float headerTop = tabsTop + tabsHeight;
  const float rowsTop = headerTop + columnHeaderHeight;
  const float rowsBottom = rowsTop + rowHeight * static_cast<float>(rowCount);
  for (size_t column = 0; column < columnCount; column += 1) {
    const HudTeamColors &team = hudTeamColors(panel.columns[column].isTeam0);
    const float left = columnsLeft + columnWidth * static_cast<float>(column);
    drawList->AddRectFilled(
        ImVec2{left, headerTop},
        ImVec2{left + columnWidth, rowsBottom},
        hudColor(team.accent, 0.07f));
    drawList->AddRectFilled(
        ImVec2{left + 3.0f * scale, rowsTop - 4.0f * scale},
        ImVec2{left + columnWidth - 3.0f * scale, rowsTop - 1.0f * scale},
        hudColor(team.accent, 1.0f));
    const std::string name =
        hudFitText(valueFont, panel.columns[column].name, columnWidth - 12.0f * scale);
    hudDrawText(
        drawList,
        valueFont,
        ImVec2{
            left + (columnWidth - hudTextWidth(valueFont, name)) * 0.5f,
            headerTop + (columnHeaderHeight - valueFont.pixels) * 0.5f - 3.0f * scale,
        },
        team.name,
        1.0f,
        name);
  }

  if (panel.rows.empty()) {
    const std::string empty =
        columnCount == 0 ? "Waiting for players" : "Nothing recorded on this page yet";
    hudDrawText(
        drawList,
        nameFont,
        ImVec2{min.x + padding, rowsTop + (rowHeight - nameFont.pixels) * 0.5f},
        HUD_TEXT,
        0.6f,
        empty);
  }
  for (size_t rowIndex = 0; rowIndex < panel.rows.size(); rowIndex += 1) {
    const SubtrActorPlugin::HudStatsRow &row = panel.rows[rowIndex];
    const float top = rowsTop + rowHeight * static_cast<float>(rowIndex);
    if (rowIndex % 2 == 1) {
      drawList->AddRectFilled(
          ImVec2{min.x, top},
          ImVec2{max.x, top + rowHeight},
          IM_COL32(255, 255, 255, 9));
    }
    const float textY = top + (rowHeight - nameFont.pixels) * 0.5f - scale * 0.5f;
    hudDrawText(drawList, nameFont, ImVec2{min.x + padding, textY}, HUD_TEXT, 0.9f, row.label);
    for (size_t column = 0; column < columnCount && column < row.values.size(); column += 1) {
      const std::string &value = row.values[column];
      const bool best = column < row.best.size() && row.best[column];
      const bool empty = value == "-";
      const float left = columnsLeft + columnWidth * static_cast<float>(column);
      hudDrawText(
          drawList,
          valueFont,
          ImVec2{
              left + (columnWidth - hudTextWidth(valueFont, value)) * 0.5f,
              top + (rowHeight - valueFont.pixels) * 0.5f - scale,
          },
          best ? HUD_GOLD : HUD_TEXT,
          empty ? 0.28f : best ? 1.0f : 0.86f,
          value);
    }
  }

  const std::string hint = "PAGE UP / PAGE DOWN  \xC2\xB7  D-PAD LEFT / RIGHT";
  hudDrawText(
      drawList,
      smallFont,
      ImVec2{
          max.x - padding - hudTextWidth(smallFont, hint),
          rowsBottom + (footerHeight - smallFont.pixels) * 0.5f,
      },
      HUD_TEXT,
      0.5f,
      hint);
}

float hudLivePulse() {
  return 0.55f + 0.45f * std::sin(static_cast<float>(ImGui::GetTime()) * 7.0f);
}

// `anchor` is the top centre of the callout.
void hudDrawCallout(
    ImDrawList *drawList,
    const SubtrActorPlugin::HudCallout &callout,
    ImVec2 anchor,
    float scale,
    const HudFont &wordFont,
    const HudFont &subFont) {
  const float alpha = std::clamp(callout.presence, 0.0f, 1.0f);
  const float top = std::round(anchor.y - (1.0f - callout.enter) * 14.0f * scale);
  const float wordWidth = hudTextWidth(wordFont, callout.label);
  hudDrawText(
      drawList,
      wordFont,
      ImVec2{std::round(anchor.x - wordWidth * 0.5f), top},
      HUD_GOLD_TEXT,
      alpha,
      callout.label);

  const float ruleWidth = std::round(300.0f * scale);
  const float ruleHeight = std::max(2.0f, std::round(3.0f * scale));
  const float ruleTop = std::round(top + wordFont.pixels + 7.0f * scale);
  const float ruleLeft = std::round(anchor.x - ruleWidth * 0.5f);
  drawList->AddRectFilled(
      ImVec2{ruleLeft, ruleTop},
      ImVec2{ruleLeft + ruleWidth, ruleTop + ruleHeight},
      IM_COL32(255, 255, 255, static_cast<int>(alpha * 51.0f)));
  if (callout.rule > 0.0f) {
    drawList->AddRectFilled(
        ImVec2{ruleLeft, ruleTop},
        ImVec2{ruleLeft + std::round(ruleWidth * callout.rule), ruleTop + ruleHeight},
        hudColor(HUD_GOLD, alpha));
  }

  const HudTeamColors &team = hudTeamColors(callout.isTeam0);
  const float square = std::round(9.0f * scale);
  const float gap = 10.0f * scale;
  const float playerWidth = hudTextWidth(subFont, callout.player);
  const float detailWidth = hudTextWidth(subFont, callout.detail);
  const float subWidth =
      square + gap + playerWidth + (callout.detail.empty() ? 0.0f : gap + detailWidth);
  const float subTop = ruleTop + ruleHeight + 8.0f * scale;
  float x = std::round(anchor.x - subWidth * 0.5f);
  const float squareTop = std::round(subTop + (subFont.pixels - square) * 0.5f);
  drawList->AddRectFilled(
      ImVec2{x, squareTop}, ImVec2{x + square, squareTop + square}, hudColor(team.accent, alpha));
  x += square + gap;
  hudDrawText(drawList, subFont, ImVec2{x, subTop - scale}, team.name, alpha, callout.player);
  x += playerWidth + gap;
  hudDrawText(
      drawList,
      subFont,
      ImVec2{x, subTop - scale},
      callout.live ? HUD_LIVE : HUD_TEXT,
      alpha,
      callout.detail);
}
} // namespace

void SubtrActorPlugin::renderHud() {
  HudFrame frame;
  {
    std::lock_guard lock(hudMutex);
    frame = hudFrame;
  }
  if (!frame.visible) {
    return;
  }
  const ImVec2 display = ImGui::GetIO().DisplaySize;
  if (display.x <= 0.0f || display.y <= 0.0f) {
    return;
  }

  const float scale = frame.scale * display.y / 1080.0f;
  GuiManagerWrapper gui = gameWrapper->GetGUIManager();
  auto resolveFont = [&](const std::string &name, float fallbackPixels) {
    if (ImFont *font = gui.GetFont(name)) {
      return HudFont{font, font->FontSize};
    }
    return HudFont{ImGui::GetFont(), fallbackPixels};
  };
  const HudFont labelFont = resolveFont(frame.labelFont, 23.0f * scale);
  const HudFont nameFont = resolveFont(frame.nameFont, 18.0f * scale);
  const HudFont smallFont = resolveFont(frame.smallFont, 15.0f * scale);
  ImDrawList *drawList = ImGui::GetBackgroundDrawList();

  for (const HudWorldTag &tag : frame.tags) {
    if (tag.alpha <= 0.01f) {
      continue;
    }
    const HudTeamColors &team = hudTeamColors(tag.isTeam0);
    const bool highlight = tag.tier == HudTier::Highlight;
    const float paddingX = 7.0f * scale;
    const float paddingY = 3.0f * scale;
    const float gap = 6.0f * scale;
    const float labelWidth = hudTextWidth(smallFont, tag.label);
    const float detailWidth = hudTextWidth(smallFont, tag.detail);
    const float width =
        paddingX * 2.0f + labelWidth + (tag.detail.empty() ? 0.0f : gap + detailWidth);
    const float height = smallFont.pixels + paddingY * 2.0f;
    const float rise = (1.0f - tag.alpha) * 8.0f * scale;
    const float centerX = tag.x * display.x;
    // The game draws a fixed-size nameplate just above this anchor.
    const float nameplateClearance = tag.ownCar ? 0.0f : 36.0f * display.y / 1080.0f;
    const float bottom = tag.y * display.y - nameplateClearance -
                         static_cast<float>(tag.stack) * (height + 4.0f * scale) + rise;
    const ImVec2 min{std::round(centerX - width * 0.5f), std::round(bottom - height)};
    const ImVec2 max{min.x + width, min.y + height};
    const float rounding = 3.0f * scale;

    drawList->AddRectFilled(min, max, hudColor(HUD_PANEL, 0.80f * tag.alpha), rounding);
    drawList->AddRectFilled(
        ImVec2{min.x, max.y - 2.0f * scale},
        max,
        hudColor(highlight ? HUD_GOLD : team.accent, tag.alpha),
        rounding,
        ImDrawCornerFlags_Bot);
    hudDrawText(
        drawList,
        smallFont,
        ImVec2{min.x + paddingX, min.y + paddingY - scale},
        highlight ? HUD_GOLD_TEXT : HUD_TEXT,
        tag.alpha,
        tag.label);
    if (!tag.detail.empty()) {
      hudDrawText(
          drawList,
          smallFont,
          ImVec2{min.x + paddingX + labelWidth + gap, min.y + paddingY - scale},
          tag.live ? HUD_LIVE : HUD_TEXT,
          tag.alpha * (tag.live ? 1.0f : 0.85f),
          tag.detail);
    }
  }

  if (frame.callout.visible && frame.callout.presence > 0.01f) {
    hudDrawCallout(
        drawList,
        frame.callout,
        ImVec2{std::round(display.x * 0.5f), std::round(frame.calloutY * display.y)},
        scale,
        resolveFont(frame.calloutFont, 60.0f * scale),
        resolveFont(frame.calloutSubFont, 21.0f * scale));
  }

  const bool alignRight = frame.anchorX >= 0.5f;
  const float anchorX = std::round(frame.anchorX * display.x);
  float cursorY = std::round(frame.anchorY * display.y);

  if (!frame.status.empty() && frame.statusAlpha > 0.01f) {
    std::string status = "SUBTR-ACTOR  \xC2\xB7  " + frame.status;
    if (frame.statusBusy) {
      status.append(static_cast<size_t>(1 + static_cast<int>(ImGui::GetTime() * 2.5) % 3), '.');
    }
    const float paddingX = 8.0f * scale;
    const float paddingY = 4.0f * scale;
    // Reserve room for the widest busy state so the chip does not jitter.
    const float width = hudTextWidth(smallFont, frame.statusBusy ? status + ".." : status) +
                        paddingX * 2.0f;
    const float height = smallFont.pixels + paddingY * 2.0f;
    const float left = alignRight ? anchorX - width : anchorX;
    const float top = cursorY - height - 8.0f * scale;
    drawList->AddRectFilled(
        ImVec2{left, top},
        ImVec2{left + width, top + height},
        hudColor(HUD_PANEL, 0.62f * frame.statusAlpha),
        3.0f * scale);
    hudDrawText(
        drawList,
        smallFont,
        ImVec2{left + paddingX, top + paddingY - scale},
        HUD_TEXT,
        0.82f * frame.statusAlpha,
        status);
  }

  for (const HudToast &toast : frame.toasts) {
    const float alpha = std::clamp(toast.presence, 0.0f, 1.0f);
    const bool highlight = toast.tier == HudTier::Highlight;
    const float height = std::round((highlight ? 36.0f : 32.0f) * scale);
    const float rowGap = 5.0f * scale;
    if (alpha > 0.01f) {
      const HudTeamColors &team = hudTeamColors(toast.isTeam0);
      const float skew = std::round(height * 0.30f);
      const float accentWidth = 5.0f * scale;
      const float paddingX = 11.0f * scale;
      const float gap = 9.0f * scale;
      const float markerWidth = highlight ? 15.0f * scale : 0.0f;
      const float liveDotWidth = toast.span ? 11.0f * scale : 0.0f;
      const HudFont &detailFont = toast.span ? nameFont : smallFont;
      const float labelWidth = hudTextWidth(labelFont, toast.label);
      const float detailWidth = hudTextWidth(detailFont, toast.detail);
      const float nameWidth = hudTextWidth(nameFont, toast.player);
      const float detailBlock =
          toast.detail.empty() ? 0.0f : gap + liveDotWidth + detailWidth;
      const float width = accentWidth + paddingX + markerWidth + labelWidth + detailBlock +
                          gap * 1.6f + nameWidth + paddingX;

      const float slide = (1.0f - toast.enter) * 46.0f * scale;
      const float left =
          std::round(alignRight ? anchorX - skew - width + slide : anchorX - slide);
      const float right = left + width;
      const float top = std::round(cursorY);
      const float bottom = top + height;

      const ImVec2 body[4] = {
          ImVec2{left + skew, top},
          ImVec2{right + skew, top},
          ImVec2{right, bottom},
          ImVec2{left, bottom},
      };
      drawList->AddConvexPolyFilled(body, 4, hudColor(HUD_PANEL, 0.78f * alpha));
      const ImVec2 accent[4] = {
          ImVec2{left + skew, top},
          ImVec2{left + skew + accentWidth, top},
          ImVec2{left + accentWidth, bottom},
          ImVec2{left, bottom},
      };
      drawList->AddConvexPolyFilled(accent, 4, hudColor(team.accent, alpha));
      if (highlight) {
        const float lineHeight = std::max(1.0f, std::round(2.0f * scale));
        const float lineSkew = skew * lineHeight / height;
        const ImVec2 line[4] = {
            ImVec2{left + skew + accentWidth, top},
            ImVec2{right + skew, top},
            ImVec2{right + skew - lineSkew, top + lineHeight},
            ImVec2{left + skew + accentWidth - lineSkew, top + lineHeight},
        };
        drawList->AddConvexPolyFilled(line, 4, hudColor(HUD_GOLD, 0.95f * alpha));
      }

      // Text sits on the parallelogram's centre line, so shift it by half
      // the skew to stay optically centred between the slanted edges.
      float textX = left + skew * 0.5f + accentWidth + paddingX;
      const float labelY = top + (height - labelFont.pixels) * 0.5f - scale;
      if (highlight) {
        const float radius = 4.5f * scale;
        const ImVec2 center{textX + radius, top + height * 0.5f};
        const ImVec2 diamond[4] = {
            ImVec2{center.x, center.y - radius},
            ImVec2{center.x + radius, center.y},
            ImVec2{center.x, center.y + radius},
            ImVec2{center.x - radius, center.y},
        };
        drawList->AddConvexPolyFilled(diamond, 4, hudColor(HUD_GOLD, alpha));
        textX += markerWidth;
      }
      hudDrawText(
          drawList,
          labelFont,
          ImVec2{textX, labelY},
          highlight ? HUD_GOLD_TEXT : HUD_TEXT,
          alpha,
          toast.label);
      textX += labelWidth;

      if (!toast.detail.empty()) {
        textX += gap;
        const float detailY = top + (height - detailFont.pixels) * 0.5f - scale * 0.5f;
        if (toast.span) {
          const float dotAlpha = toast.live ? hudLivePulse() : 0.45f;
          drawList->AddCircleFilled(
              ImVec2{textX + 3.5f * scale, top + height * 0.5f + scale * 0.5f},
              3.2f * scale,
              hudColor(toast.live ? HUD_LIVE : HUD_TEXT, dotAlpha * alpha),
              12);
          textX += liveDotWidth;
        }
        hudDrawText(
            drawList,
            detailFont,
            ImVec2{textX, detailY},
            toast.span ? (toast.live ? HUD_LIVE : HUD_TEXT) : HUD_GOLD,
            alpha * (toast.span && !toast.live ? 0.9f : 1.0f),
            toast.detail);
      }

      hudDrawText(
          drawList,
          nameFont,
          ImVec2{
              right + skew * 0.5f - paddingX - nameWidth,
              top + (height - nameFont.pixels) * 0.5f - scale * 0.5f,
          },
          team.name,
          alpha * 0.95f,
          toast.player);
    }
    cursorY += (height + rowGap) * std::clamp(toast.presence, 0.0f, 1.0f);
  }

  if (frame.stats.open) {
    hudDrawStatsPanel(
        drawList,
        frame.stats,
        display,
        scale,
        labelFont,
        nameFont,
        smallFont,
        resolveFont(frame.valueFont, 23.0f * scale));
  }
}
