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
// The game thread stops publishing during loading screens and map changes,
// while the render thread keeps drawing.
constexpr auto HUD_FRAME_MAX_AGE = std::chrono::milliseconds(250);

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

// A dark rim under the text, so it stays legible over bright backgrounds
// without a panel behind it.
void hudDrawOutlinedText(
    ImDrawList *drawList,
    const HudFont &font,
    ImVec2 position,
    const int rgb[3],
    float alpha,
    const std::string &text) {
  if (text.empty()) {
    return;
  }
  const float radius = std::max(1.0f, std::round(font.pixels / 30.0f));
  const ImU32 rim = IM_COL32(0, 0, 0, static_cast<int>(std::clamp(alpha, 0.0f, 1.0f) * 110.0f));
  constexpr float offsets[8][2] = {
      {-1.0f, -1.0f}, {0.0f, -1.0f}, {1.0f, -1.0f}, {-1.0f, 0.0f},
      {1.0f, 0.0f}, {-1.0f, 1.0f}, {0.0f, 1.0f}, {1.0f, 1.0f}};
  for (const auto &offset : offsets) {
    drawList->AddText(
        font.font,
        font.pixels,
        ImVec2{position.x + offset[0] * radius, position.y + offset[1] * radius},
        rim,
        text.data(),
        text.data() + text.size());
  }
  hudDrawText(drawList, font, position, rgb, alpha, text);
}

std::string hudFitText(const HudFont &font, std::string text, float maxWidth) {
  // Callers often size the space from the same text; allow for rounding.
  maxWidth += 0.5f;
  if (hudTextWidth(font, text) <= maxWidth) {
    return text;
  }
  while (text.size() > 1 && hudTextWidth(font, text + "..") > maxWidth) {
    text.pop_back();
  }
  return text + "..";
}

void hudDrawDiamond(ImDrawList *drawList, ImVec2 center, float radius, ImU32 color) {
  const ImVec2 points[4] = {
      ImVec2{center.x, center.y - radius},
      ImVec2{center.x + radius, center.y},
      ImVec2{center.x, center.y + radius},
      ImVec2{center.x - radius, center.y},
  };
  drawList->AddConvexPolyFilled(points, 4, color);
}

std::string hudClockText(float seconds) {
  const int total = std::max(0, static_cast<int>(std::lround(seconds)));
  return std::format("{}:{:02d}", total / 60, total % 60);
}

// Wrapped rows of key entries, laid out from (0, 0) within `width`.
struct HudTimelineKeyLayout {
  std::vector<ImVec2> cellMin;
  std::vector<ImVec2> cellMax;
  float height = 0.0f;
};

struct HudTimelineKeyMetrics {
  float cellHeight;
  float padX;
  float iconSlot;
  float gap;
  float cellGapX;
  float cellGapY;

  explicit HudTimelineKeyMetrics(float scale)
      : cellHeight(26.0f * scale),
        padX(8.0f * scale),
        iconSlot(14.0f * scale),
        gap(6.0f * scale),
        cellGapX(6.0f * scale),
        cellGapY(5.0f * scale) {}
};

HudTimelineKeyLayout hudLayoutTimelineKey(
    const std::vector<SubtrActorPlugin::HudTimelineKeyEntry> &key,
    float width,
    float scale,
    const HudFont &smallFont,
    const HudFont &monoFont) {
  const HudTimelineKeyMetrics metrics(scale);
  HudTimelineKeyLayout layout;
  float x = 0.0f;
  float y = 0.0f;
  for (const SubtrActorPlugin::HudTimelineKeyEntry &entry : key) {
    const float cellWidth = std::min(
        width,
        metrics.padX * 2.0f + metrics.iconSlot + metrics.gap * 2.0f +
            hudTextWidth(smallFont, entry.label) +
            hudTextWidth(monoFont, std::format("{}", entry.count)));
    if (x > 0.0f && x + cellWidth > width) {
      x = 0.0f;
      y += metrics.cellHeight + metrics.cellGapY;
    }
    layout.cellMin.push_back(ImVec2{x, y});
    layout.cellMax.push_back(ImVec2{x + cellWidth, y + metrics.cellHeight});
    x += cellWidth + metrics.cellGapX;
  }
  layout.height = key.empty() ? 0.0f : y + metrics.cellHeight;
  return layout;
}

// One timeline mark shape centred at `center`; `size` scales it up for
// emphasis.
void hudDrawTimelineMark(
    ImDrawList *drawList,
    SubtrActorPlugin::HudTimelineMarkKind kind,
    ImVec2 center,
    float scale,
    float size,
    float alpha,
    bool emphasis) {
  switch (kind) {
  case SubtrActorPlugin::HudTimelineMarkKind::Tick: {
    const float halfW = std::max(0.75f, 1.0f * scale) * size;
    const float halfH = 8.0f * scale * size;
    drawList->AddRectFilled(
        ImVec2{center.x - halfW, center.y - halfH},
        ImVec2{center.x + halfW, center.y + halfH},
        hudColor(HUD_TEXT, (emphasis ? 1.0f : 0.75f) * alpha));
    break;
  }
  case SubtrActorPlugin::HudTimelineMarkKind::Diamond:
    hudDrawDiamond(
        drawList,
        center,
        6.0f * scale * size,
        hudColor(emphasis ? HUD_GOLD_TEXT : HUD_GOLD, alpha));
    break;
  case SubtrActorPlugin::HudTimelineMarkKind::Goal:
    drawList->AddCircle(
        center,
        5.5f * scale * size,
        hudColor(HUD_TEXT, (emphasis ? 1.0f : 0.95f) * alpha),
        16,
        std::max(1.5f, 2.0f * scale) * (emphasis ? 1.4f : 1.0f));
    break;
  }
}

bool hudStatsButton(
    std::vector<SubtrActorPlugin::HudStatsControl> *controls,
    SubtrActorPlugin::HudStatsAction action,
    ImVec2 min,
    ImVec2 max) {
  if (!controls) {
    return false;
  }
  const ImVec2 display = ImGui::GetIO().DisplaySize;
  controls->push_back({action, min.x / display.x, min.y / display.y,
                              max.x / display.x, max.y / display.y});
  const ImVec2 mouse = ImGui::GetMousePos();
  return mouse.x >= min.x && mouse.x < max.x && mouse.y >= min.y && mouse.y < max.y;
}

void hudDrawStatsTimeline(
    ImDrawList *drawList,
    const SubtrActorPlugin::HudStatsTimeline &timeline,
    const HudTimelineKeyLayout &keyLayout,
    ImVec2 min,
    ImVec2 max,
    float bodyTop,
    float padding,
    float legendHeight,
    float laneHeight,
    float laneGap,
    float axisHeight,
    float keyGap,
    float rowHeight,
    float scale,
    const HudFont &nameFont,
    const HudFont &smallFont,
    const HudFont &valueFont,
    const HudFont &monoFont,
    std::vector<SubtrActorPlugin::HudStatsControl> *controls) {
  using MarkKind = SubtrActorPlugin::HudTimelineMarkKind;
  struct HudLegendItem {
    // No mark: the span bar.
    std::optional<MarkKind> mark;
    const char *label;
  };
  const auto legendItems = std::to_array<HudLegendItem>({
      {MarkKind::Diamond, "Callout event"},
      {MarkKind::Tick, "Other event"},
      {MarkKind::Goal, "Goal"},
      {std::nullopt, "Duration"},
  });

  float legendX = min.x + padding;
  const float legendCenterY = bodyTop + legendHeight * 0.5f;
  const float legendTextY = bodyTop + (legendHeight - smallFont.pixels) * 0.5f - scale * 0.5f;
  const float legendIconGap = 7.0f * scale;
  const float legendItemGap = 22.0f * scale;
  for (const HudLegendItem &item : legendItems) {
    float iconWidth = 0.0f;
    if (item.mark) {
      iconWidth = 12.0f * scale;
      hudDrawTimelineMark(
          drawList,
          *item.mark,
          ImVec2{legendX + iconWidth * 0.5f, legendCenterY},
          scale,
          0.8f,
          1.0f,
          false);
    } else {
      iconWidth = 24.0f * scale;
      const float halfH = std::max(1.5f, 3.0f * scale);
      drawList->AddRectFilled(
          ImVec2{legendX, legendCenterY - halfH},
          ImVec2{legendX + iconWidth, legendCenterY + halfH},
          hudColor(HUD_GOLD, 0.55f));
    }
    const std::string label = item.label;
    hudDrawText(
        drawList,
        smallFont,
        ImVec2{legendX + iconWidth + legendIconGap, legendTextY},
        HUD_TEXT,
        0.65f,
        label);
    legendX += iconWidth + legendIconGap + hudTextWidth(smallFont, label) + legendItemGap;
  }

  const float lanesTop = bodyTop + legendHeight;
  if (timeline.lanes.empty() || !timeline.hasEvents) {
    const std::string empty =
        timeline.lanes.empty() ? "Waiting for players" : "No events recorded yet";
    hudDrawText(
        drawList,
        nameFont,
        ImVec2{min.x + padding, lanesTop + (rowHeight - nameFont.pixels) * 0.5f},
        HUD_TEXT,
        0.6f,
        empty);
    return;
  }

  const float nameColWidth = 160.0f * scale;
  const float summaryColWidth = 118.0f * scale;
  const float colGap = 14.0f * scale;
  const float nameLeft = min.x + padding;
  const float trackLeft = nameLeft + nameColWidth + colGap;
  const float trackRight = max.x - padding - summaryColWidth - colGap;
  const float summaryRight = max.x - padding;
  const float trackInset = 8.0f * scale;
  const float markLeft = trackLeft + trackInset;
  const float markWidth = std::max(1.0f, trackRight - trackLeft - trackInset * 2.0f);
  const float borderWidth = std::max(2.0f, 3.0f * scale);
  const float spanHalfH = std::max(1.5f, 3.5f * scale);
  constexpr float emphasisSize = 1.35f;

  for (size_t laneIndex = 0; laneIndex < timeline.lanes.size(); laneIndex += 1) {
    const SubtrActorPlugin::HudTimelineLane &lane = timeline.lanes[laneIndex];
    const HudTeamColors &team = hudTeamColors(lane.isTeam0);
    const float laneTop = lanesTop + static_cast<float>(laneIndex) * (laneHeight + laneGap);
    const float laneBottom = laneTop + laneHeight;
    const float centerY = laneTop + laneHeight * 0.5f;

    const std::string name = hudFitText(valueFont, lane.name, nameColWidth);
    const float nameTop = laneTop + (laneHeight - valueFont.pixels) * 0.5f - scale;
    hudDrawText(
        drawList,
        valueFont,
        ImVec2{nameLeft, lane.pingMs ? laneTop : nameTop},
        team.name,
        1.0f,
        name);
    if (lane.pingMs) {
      hudDrawText(drawList, monoFont, {nameLeft, laneBottom - monoFont.pixels - 2.0f * scale},
                  HUD_TEXT, 0.65f, std::format("{} ms", *lane.pingMs));
    }

    drawList->AddRectFilled(
        ImVec2{trackLeft, laneTop},
        ImVec2{trackRight, laneBottom},
        hudColor(team.accent, 0.09f));
    drawList->AddRectFilled(
        ImVec2{trackLeft, laneTop},
        ImVec2{trackLeft + borderWidth, laneBottom},
        hudColor(team.accent, 1.0f));

    // Spans under shapes, goals over other shapes, and the key cursor's kind
    // over everything.
    for (const bool emphasis : {false, true}) {
      for (const SubtrActorPlugin::HudTimelineMark &mark : lane.marks) {
        if (!mark.hasSpan || mark.emphasis != emphasis) {
          continue;
        }
        const float barStart = markLeft + std::clamp(mark.start, 0.0f, 1.0f) * markWidth;
        const float rawBarEnd = markLeft + std::clamp(mark.end, 0.0f, 1.0f) * markWidth;
        const float barEnd =
            std::min(trackRight - 2.0f * scale, std::max(rawBarEnd, barStart + 6.0f * scale));
        const float halfH = emphasis ? spanHalfH * emphasisSize : spanHalfH;
        drawList->AddRectFilled(
            ImVec2{barStart, centerY - halfH},
            ImVec2{barEnd, centerY + halfH},
            hudColor(HUD_GOLD, emphasis ? 0.85f : 0.55f));
      }
      for (const auto kind :
           {MarkKind::Tick, MarkKind::Diamond, MarkKind::Goal}) {
        for (const SubtrActorPlugin::HudTimelineMark &mark : lane.marks) {
          if (mark.kind != kind || mark.emphasis != emphasis) {
            continue;
          }
          hudDrawTimelineMark(
              drawList,
              kind,
              ImVec2{markLeft + std::clamp(mark.start, 0.0f, 1.0f) * markWidth, centerY},
              scale,
              emphasis ? emphasisSize : 1.0f,
              1.0f,
              emphasis);
        }
      }
    }

    const size_t shown = lane.markTotal;
    const std::string countText = std::format("{}", shown);
    const std::string suffixText = shown == 1 ? "event" : "events";
    const float suffixWidth = hudTextWidth(smallFont, suffixText);
    const float countWidth = hudTextWidth(monoFont, countText);
    const float suffixX = summaryRight - suffixWidth;
    const float countX = suffixX - 6.0f * scale - countWidth;
    hudDrawText(
        drawList,
        monoFont,
        ImVec2{countX, laneTop + (laneHeight - monoFont.pixels) * 0.5f},
        HUD_TEXT,
        shown > 0 ? 0.95f : 0.35f,
        countText);
    hudDrawText(
        drawList,
        smallFont,
        ImVec2{suffixX, laneTop + (laneHeight - smallFont.pixels) * 0.5f - scale * 0.5f},
        HUD_TEXT,
        0.7f,
        suffixText);
  }

  const float lanesBottom =
      lanesTop + static_cast<float>(timeline.lanes.size()) * laneHeight +
      static_cast<float>(timeline.lanes.size() - 1) * laneGap;
  const float playheadX =
      std::round(markLeft + std::clamp(timeline.playhead, 0.0f, 1.0f) * markWidth);
  const float playheadHalfW = std::max(0.75f, 1.0f * scale);
  const float playheadOverhang = 3.0f * scale;
  drawList->AddRectFilled(
      ImVec2{playheadX - playheadHalfW, lanesTop - playheadOverhang},
      ImVec2{playheadX + playheadHalfW, lanesBottom + playheadOverhang},
      hudColor(HUD_TEXT, 0.90f));

  const float axisY = lanesBottom + 6.0f * scale;
  const std::string startLabel = "0:00";
  const std::string endLabel =
      timeline.isReplay ? hudClockText(timeline.durationSeconds) : "NOW";
  const float startRight = trackLeft + hudTextWidth(monoFont, startLabel);
  const float endLeft = trackRight - hudTextWidth(monoFont, endLabel);
  hudDrawText(drawList, monoFont, ImVec2{trackLeft, axisY}, HUD_TEXT, 0.45f, startLabel);
  hudDrawText(drawList, monoFont, ImVec2{endLeft, axisY}, HUD_TEXT, 0.45f, endLabel);
  if (timeline.isReplay) {
    const std::string nowLabel = hudClockText(timeline.nowSeconds);
    const float nowWidth = hudTextWidth(monoFont, nowLabel);
    const float nowLeft = playheadX - nowWidth * 0.5f;
    if (nowLeft > startRight + 10.0f * scale && nowLeft + nowWidth < endLeft - 10.0f * scale) {
      hudDrawText(drawList, monoFont, ImVec2{nowLeft, axisY}, HUD_TEXT, 0.7f, nowLabel);
    }
  }

  const HudTimelineKeyMetrics metrics(scale);
  const ImVec2 keyOrigin{min.x + padding, lanesBottom + axisHeight + keyGap};
  drawList->AddRectFilled(
      ImVec2{min.x + padding, keyOrigin.y - keyGap * 0.5f},
      ImVec2{max.x - padding, keyOrigin.y - keyGap * 0.5f + std::max(1.0f, scale)},
      IM_COL32(255, 255, 255, 22));
  for (size_t index = 0; index < timeline.key.size() && index < keyLayout.cellMin.size();
       index += 1) {
    const SubtrActorPlugin::HudTimelineKeyEntry &entry = timeline.key[index];
    const ImVec2 cellMin{
        keyOrigin.x + keyLayout.cellMin[index].x, keyOrigin.y + keyLayout.cellMin[index].y};
    const ImVec2 cellMax{
        keyOrigin.x + keyLayout.cellMax[index].x, keyOrigin.y + keyLayout.cellMax[index].y};
    const float rounding = 3.0f * scale;
    const bool hovered = hudStatsButton(
        controls, {SubtrActorPlugin::HudStatsAction::Kind::TimelineEvent,
                   static_cast<size_t>(entry.mechanic)}, cellMin, cellMax);
    if (entry.shown || hovered) {
      drawList->AddRectFilled(cellMin, cellMax, hudColor(HUD_TEXT, hovered ? 0.16f : 0.07f), rounding);
    }
    if (entry.cursor) {
      drawList->AddRect(
          cellMin,
          cellMax,
          hudColor(HUD_GOLD, 1.0f),
          rounding,
          ImDrawCornerFlags_All,
          std::max(1.5f, 2.0f * scale));
    }
    const float centerY = (cellMin.y + cellMax.y) * 0.5f;
    const float iconAlpha = entry.shown ? 1.0f : 0.25f;
    float x = cellMin.x + metrics.padX;
    hudDrawTimelineMark(
        drawList,
        entry.kind,
        ImVec2{x + metrics.iconSlot * 0.5f, centerY},
        scale,
        entry.kind == MarkKind::Tick ? 0.8f : 0.9f,
        iconAlpha,
        false);
    x += metrics.iconSlot + metrics.gap;
    const std::string countText = std::format("{}", entry.count);
    const float labelSpace = cellMax.x - metrics.padX - hudTextWidth(monoFont, countText) -
                             metrics.gap - x;
    hudDrawText(
        drawList,
        smallFont,
        ImVec2{x, centerY - smallFont.pixels * 0.5f - scale * 0.5f},
        HUD_TEXT,
        entry.shown ? 0.92f : 0.32f,
        hudFitText(smallFont, entry.label, labelSpace));
    hudDrawText(
        drawList,
        monoFont,
        ImVec2{
            cellMax.x - metrics.padX - hudTextWidth(monoFont, countText),
            centerY - monoFont.pixels * 0.5f,
        },
        HUD_TEXT,
        entry.shown ? 0.7f : 0.25f,
        countText);
  }
}

constexpr float HUD_POST_GAME_TOP = 224.0f / 1080.0f;
constexpr float HUD_POST_GAME_BOTTOM = 0.97f;

float hudReferenceWidth(ImVec2 display) {
  return std::min(display.x, display.y * (16.0f / 9.0f));
}

// Returns the panel's size; a null draw list only measures.
ImVec2 hudDrawStatsPanel(
    ImDrawList *drawList,
    const SubtrActorPlugin::HudStatsPanel &panel,
    ImVec2 display,
    float viewportLeft,
    float scale,
    const HudFont &labelFont,
    const HudFont &nameFont,
    const HudFont &smallFont,
    const HudFont &valueFont,
    const HudFont &monoFont,
    std::vector<SubtrActorPlugin::HudStatsControl> *controls) {
  const size_t columnCount = panel.columns.size();
  const float padding = 22.0f * scale;
  const float labelColumnWidth = 270.0f * scale;
  const float maxWidth = display.x * 0.86f;
  float columnWidth = columnCount == 0
                          ? 0.0f
                          : std::clamp(
                                (maxWidth - padding * 2.0f - labelColumnWidth) /
                                    static_cast<float>(columnCount),
                                96.0f * scale,
                                176.0f * scale);
  float tabsMinWidth = padding * 2.0f;
  for (size_t index = 0; index < panel.pages.size(); index += 1) {
    tabsMinWidth += hudTextWidth(nameFont, panel.pages[index]);
    if (index + 1 < panel.pages.size()) {
      tabsMinWidth += 26.0f * scale;
    }
  }
  float width = std::max(
      {padding * 2.0f + labelColumnWidth + columnWidth * static_cast<float>(columnCount),
       660.0f * scale,
       tabsMinWidth});
  const float titleHeight = 50.0f * scale;
  const float tabsHeight = 40.0f * scale;
  const float columnHeaderHeight = 44.0f * scale;
  const float rowHeight = 34.0f * scale;
  const float teamRowsHeight = rowHeight * static_cast<float>(panel.teamRows.size());
  const float footerBaseHeight = 36.0f * scale;
  const float legendHeight = 36.0f * scale;
  const float laneHeight = 38.0f * scale;
  const float laneGap = 5.0f * scale;
  const float axisHeight = 24.0f * scale;
  const float keyGap = 12.0f * scale;
  const size_t rowCount = std::max<size_t>(panel.rows.size(), 1);
  float bodyHeight = 0.0f;
  HudTimelineKeyLayout keyLayout;
  if (panel.isTimeline) {
    if (!panel.timeline.lanes.empty() && panel.timeline.hasEvents) {
      const size_t laneCount = panel.timeline.lanes.size();
      keyLayout = hudLayoutTimelineKey(
          panel.timeline.key, width - padding * 2.0f, scale, smallFont, monoFont);
      bodyHeight = legendHeight + static_cast<float>(laneCount) * laneHeight +
                   static_cast<float>(laneCount - 1) * laneGap + axisHeight + keyGap +
                   keyLayout.height;
    } else {
      bodyHeight = legendHeight + rowHeight;
    }
  } else {
    bodyHeight = teamRowsHeight + columnHeaderHeight + rowHeight * static_cast<float>(rowCount);
  }
  // Each line is a run of (action, keys) pairs.
  struct Hint {
    const char *action;
    const char *keys;
  };
  std::vector<std::vector<Hint>> hints;
  if (panel.isTimeline) {
    hints.push_back({
        {"SELECT EVENT", "UP / DOWN  \xC2\xB7  D-PAD UP / DOWN"},
        {"SHOW / HIDE", "ENTER  \xC2\xB7  R3"},
    });
  }
  hints.push_back({{"CHANGE PAGE", "PAGE UP / PAGE DOWN  \xC2\xB7  D-PAD LEFT / RIGHT"}});
  const float hintLineHeight = smallFont.pixels + 6.0f * scale;
  const float footerHeight =
      footerBaseHeight + static_cast<float>(hints.size() - 1) * hintLineHeight;
  float height = titleHeight + tabsHeight + bodyHeight + footerHeight;
  ImVec2 min{
      (display.x - width) * 0.5f,
      // A fixed top edge keeps the tabs still while paging between pages
      // of different lengths.
      std::round(std::max(
          display.y * 0.02f,
          std::min(display.y * 0.17f, display.y * 0.96f - height))),
  };
  if (panel.postGame) {
    // Sits over the game's own scoreboard and hides it. That board is right
    // of centre, beside the post-game menu, and grows by a row per player.
    const float boardBottom =
        display.y * (400.0f + 56.0f * static_cast<float>(columnCount)) / 1080.0f;
    min.y = std::round(display.y * HUD_POST_GAME_TOP);
    width = std::max(width, display.x * 0.56f);
    if (columnCount != 0) {
      columnWidth =
          (width - padding * 2.0f - labelColumnWidth) / static_cast<float>(columnCount);
    }
    height = std::max(height, boardBottom - min.y);
    const float left = display.x * 0.25f;
    min.x = std::clamp(
        display.x * 0.607f - width * 0.5f, left, std::max(left, display.x * 0.985f - width));
  } else if (panel.replacingScoreboard) {
    // The native team tables grow down past the shortest pages.
    const float boardBottom =
        display.y * std::min(0.95f, 0.56f + 0.031f * static_cast<float>(columnCount));
    width = std::max(width, display.x * 0.68f);
    if (columnCount != 0) {
      columnWidth =
          (width - padding * 2.0f - labelColumnWidth) / static_cast<float>(columnCount);
    }
    min.x = (display.x - width) * 0.5f;
    height = std::max(height, boardBottom - min.y);
  }
  min.x = std::round(viewportLeft + min.x);
  if (!drawList) {
    return ImVec2{width, height};
  }
  const ImVec2 max{min.x + width, min.y + height};
  const float rounding = 6.0f * scale;

  const bool coveringScoreboard = panel.postGame || panel.replacingScoreboard;
  drawList->AddRectFilled(min, max, hudColor(HUD_PANEL, coveringScoreboard ? 1.0f : 0.96f), rounding);
  constexpr int titleBand[3] = {16, 21, 30};
  drawList->AddRectFilled(
      min,
      ImVec2{max.x, min.y + titleHeight},
      hudColor(titleBand, coveringScoreboard ? 1.0f : 0.98f),
      rounding,
      ImDrawCornerFlags_Top);
  drawList->AddRectFilled(
      ImVec2{min.x, min.y + titleHeight - std::max(1.0f, 2.0f * scale)},
      ImVec2{max.x, min.y + titleHeight},
      hudColor(HUD_GOLD, 0.9f));
  const float titleY = min.y + (titleHeight - labelFont.pixels) * 0.5f - scale;
  float scopeRight = max.x - padding;
  if (panel.clickable) {
    const float closeWidth = hudTextWidth(smallFont, "CLOSE");
    const float closeX = scopeRight - closeWidth;
    const bool hovered = hudStatsButton(
        controls, {SubtrActorPlugin::HudStatsAction::Kind::Close},
        {closeX - 9.0f * scale, min.y}, {max.x, min.y + titleHeight});
    hudDrawText(drawList, smallFont,
        ImVec2{closeX, min.y + (titleHeight - smallFont.pixels) * 0.5f},
        hovered ? HUD_GOLD_TEXT : HUD_TEXT, 1.0f, "CLOSE");
    scopeRight = closeX - 20.0f * scale;
  }
  hudDrawText(
      drawList,
      labelFont,
      ImVec2{min.x + padding, titleY},
      HUD_TEXT,
      1.0f,
      panel.postGame ? "FULL TIME" : "ADVANCED STATS");
  if (panel.finalScore) {
    const std::string blue = std::format("BLUE  {}", panel.finalScore->first);
    const std::string orange = std::format("{}  ORANGE", panel.finalScore->second);
    const std::string dash = "   -   ";
    const float blueWidth = hudTextWidth(labelFont, blue);
    const float dashWidth = hudTextWidth(labelFont, dash);
    float x = (min.x + max.x) * 0.5f - blueWidth - dashWidth * 0.5f;
    hudDrawText(drawList, labelFont, ImVec2{x, titleY}, HUD_BLUE.name, 1.0f, blue);
    x += blueWidth;
    hudDrawText(drawList, labelFont, ImVec2{x, titleY}, HUD_TEXT, 0.6f, dash);
    x += dashWidth;
    hudDrawText(drawList, labelFont, ImVec2{x, titleY}, HUD_ORANGE.name, 1.0f, orange);
  }
  hudDrawText(
      drawList,
      smallFont,
      ImVec2{
          scopeRight - hudTextWidth(smallFont, panel.scope),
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
    const bool hovered = hudStatsButton(
        controls, {SubtrActorPlugin::HudStatsAction::Kind::Page, index},
        {tabX - 8.0f * scale, tabsTop},
        {tabX + tabWidth + 8.0f * scale, tabsTop + tabsHeight});
    hudDrawText(
        drawList,
        nameFont,
        ImVec2{tabX, textY},
        active ? HUD_GOLD_TEXT : HUD_TEXT,
        active || hovered ? 1.0f : 0.5f,
        panel.pages[index]);
    if (active) {
      drawList->AddRectFilled(
          ImVec2{tabX, tabsTop + tabsHeight - 5.0f * scale},
          ImVec2{tabX + tabWidth, tabsTop + tabsHeight - 2.0f * scale},
          hudColor(HUD_GOLD, 1.0f));
    }
    tabX += tabWidth + 26.0f * scale;
  }

  const float bodyTop = tabsTop + tabsHeight;
  const float bodyBottom = bodyTop + bodyHeight;
  if (panel.isTimeline) {
    hudDrawStatsTimeline(
        drawList,
        panel.timeline,
        keyLayout,
        min,
        max,
        bodyTop,
        padding,
        legendHeight,
        laneHeight,
        laneGap,
        axisHeight,
        keyGap,
        rowHeight,
        scale,
        nameFont,
        smallFont,
        valueFont,
        monoFont,
        controls);
  } else {
    const float columnsLeft = min.x + padding + labelColumnWidth;
    const float teamCellWidth = (max.x - padding - columnsLeft) / 3.0f;
    const std::array<const int *, 3> teamColors{HUD_BLUE.name, HUD_TEXT, HUD_ORANGE.name};
    for (size_t index = 0; index < panel.teamRows.size(); ++index) {
      const auto &row = panel.teamRows[index];
      const float top = bodyTop + rowHeight * static_cast<float>(index);
      const float textY = top + (rowHeight - nameFont.pixels) * 0.5f;
      drawList->AddRectFilled({min.x, top}, {max.x, top + rowHeight}, hudColor(HUD_TEXT, 0.055f));
      hudDrawText(drawList, nameFont, {min.x + padding, textY}, HUD_TEXT, 0.9f, row.label);
      for (size_t column = 0; column < row.values.size(); ++column) {
        const float left = columnsLeft + teamCellWidth * static_cast<float>(column);
        const std::string value = hudFitText(nameFont, row.values[column], teamCellWidth - 8.0f * scale);
        const float x = left + (teamCellWidth - hudTextWidth(nameFont, value)) * 0.5f;
        hudDrawText(drawList, nameFont, {x, textY}, teamColors[column], 0.95f, value);
      }
    }
    const float headerTop = bodyTop + teamRowsHeight;
    const float rowsTop = headerTop + columnHeaderHeight;
    const float rowsBottom = bodyBottom;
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
      const auto ping = panel.columns[column].pingMs;
      const float nameTop = ping ? headerTop + 2.0f * scale
                                 : headerTop + (columnHeaderHeight - valueFont.pixels) * 0.5f -
                                       3.0f * scale;
      hudDrawText(
          drawList,
          valueFont,
          ImVec2{
              left + (columnWidth - hudTextWidth(valueFont, name)) * 0.5f,
              nameTop,
          },
          team.name,
          1.0f,
          name);
      if (ping) {
        const std::string text = std::format("{} ms", *ping);
        const float x = left + (columnWidth - hudTextWidth(monoFont, text)) * 0.5f;
        hudDrawText(drawList, monoFont, {x, rowsTop - monoFont.pixels - 8.0f * scale},
                    HUD_TEXT, 0.65f, text);
      }
    }

    if (panel.rows.empty()) {
      const std::string empty = !panel.emptyText.empty()
                                    ? panel.emptyText
                                    : columnCount == 0 ? "Waiting for players"
                                                       : "Nothing recorded on this page yet";
      hudDrawText(
          drawList,
          nameFont,
          ImVec2{min.x + padding, rowsTop + (rowHeight - nameFont.pixels) * 0.5f},
          HUD_TEXT,
          0.6f,
          empty);
    }

    const bool barsStyle = panel.style == SubtrActorPlugin::HudStatsStyle::Bars;
    const float cellPadX = 8.0f * scale;
    const float barGap = 6.0f * scale;
    const float barHeight = std::max(2.0f, 7.0f * scale);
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

      float fullBarWidth = columnWidth * 0.62f;
      if (barsStyle) {
        float maxValueWidth = 0.0f;
        for (size_t column = 0; column < columnCount && column < row.values.size(); column += 1) {
          if (row.values[column] != "-") {
            maxValueWidth = std::max(maxValueWidth, hudTextWidth(monoFont, row.values[column]));
          }
        }
        fullBarWidth = std::max(
            0.0f,
            std::min(
                columnWidth * 0.62f,
                columnWidth - cellPadX * 2.0f - barGap - maxValueWidth));
      }

      for (size_t column = 0; column < columnCount && column < row.values.size(); column += 1) {
        const std::string &value = row.values[column];
        const bool best = column < row.best.size() && row.best[column];
        const bool empty = value == "-";
        const float left = columnsLeft + columnWidth * static_cast<float>(column);
        if (barsStyle) {
          const float valueY = top + (rowHeight - monoFont.pixels) * 0.5f;
          if (empty) {
            hudDrawText(drawList, monoFont, ImVec2{left + cellPadX, valueY}, HUD_TEXT, 0.28f, value);
          } else {
            const float fraction = column < row.fractions.size()
                                       ? std::clamp(row.fractions[column], 0.0f, 1.0f)
                                       : 0.0f;
            const HudTeamColors &team = hudTeamColors(panel.columns[column].isTeam0);
            const float barWidth =
                fraction > 0.0f ? std::max(2.0f * scale, fullBarWidth * fraction) : 0.0f;
            const float barTop = std::round(top + (rowHeight - barHeight) * 0.5f);
            if (barWidth > 0.0f) {
              drawList->AddRectFilled(
                  ImVec2{left + cellPadX, barTop},
                  ImVec2{left + cellPadX + barWidth, barTop + barHeight},
                  hudColor(best ? HUD_GOLD : team.accent, 1.0f));
            }
            hudDrawText(
                drawList,
                monoFont,
                ImVec2{left + cellPadX + barWidth + (barWidth > 0.0f ? barGap : 0.0f), valueY},
                HUD_TEXT,
                best ? 1.0f : 0.85f,
                value);
          }
        } else {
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
    }
  }

  const float hintsHeight =
      static_cast<float>(hints.size() - 1) * hintLineHeight + smallFont.pixels;
  const float hintsTop = max.y - footerHeight + (footerHeight - hintsHeight) * 0.5f;
  const float hintWordGap = 8.0f * scale;
  const float hintPairGap = 26.0f * scale;
  for (size_t index = 0; index < hints.size(); index += 1) {
    float lineWidth = 0.0f;
    for (const Hint &hint : hints[index]) {
      lineWidth += hudTextWidth(smallFont, hint.action) + hintWordGap +
                   hudTextWidth(smallFont, hint.keys) + hintPairGap;
    }
    float x = max.x - padding - (lineWidth - hintPairGap);
    const float y = hintsTop + static_cast<float>(index) * hintLineHeight;
    for (const Hint &hint : hints[index]) {
      hudDrawText(drawList, smallFont, ImVec2{x, y}, HUD_GOLD, 0.95f, hint.action);
      x += hudTextWidth(smallFont, hint.action) + hintWordGap;
      hudDrawText(drawList, smallFont, ImVec2{x, y}, HUD_TEXT, 0.9f, hint.keys);
      x += hudTextWidth(smallFont, hint.keys) + hintPairGap;
    }
  }
  return ImVec2{width, height};
}

float hudLivePulse() {
  return 0.55f + 0.45f * std::sin(static_cast<float>(ImGui::GetTime()) * 7.0f);
}

void hudDrawCallout(
    ImDrawList *drawList,
    const SubtrActorPlugin::HudCallout &callout,
    ImVec2 display,
    float anchorY,
    float scale,
    HudFont wordFont,
    HudFont subFont) {
  const float alpha = std::clamp(callout.presence, 0.0f, 1.0f);
  const float resolutionScale = display.y / 1080.0f;
  const float screenCenter = display.x * 0.5f;
  const float referenceWidth = hudReferenceWidth(display);
  // The scoreboard and animated stat popups share the centre of the native HUD.
  const float left = screenCenter - referenceWidth * 0.48f;
  const float right = screenCenter - std::min(referenceWidth * 0.20f, 250.0f * resolutionScale);
  const float ruleWidth = 300.0f * scale;
  const float wordWidth = hudTextWidth(wordFont, callout.label);
  const float playerWidth = hudTextWidth(subFont, callout.player);
  const float detailWidth = hudTextWidth(subFont, callout.detail);
  const float square = 9.0f * scale;
  const float gap = 10.0f * scale;
  const float subWidth =
      square + gap + playerWidth + (callout.detail.empty() ? 0.0f : gap + detailWidth);
  const float width = std::max({ruleWidth, wordWidth, subWidth});
  const float fit = std::min(1.0f, (right - left) * 0.98f / width);
  const float halfWidth = width * fit * 0.5f;
  const float anchorX =
      std::clamp(screenCenter - 450.0f * resolutionScale, left + halfWidth, right - halfWidth);
  wordFont.pixels *= fit;
  subFont.pixels *= fit;
  scale *= fit;

  const float top = std::round(anchorY - (1.0f - callout.enter) * 14.0f * scale);
  hudDrawOutlinedText(
      drawList,
      wordFont,
      ImVec2{std::round(anchorX - wordWidth * fit * 0.5f), top},
      HUD_GOLD_TEXT,
      alpha,
      callout.label);

  const float fittedRuleWidth = std::round(ruleWidth * fit);
  const float ruleHeight = std::max(2.0f, std::round(3.0f * scale));
  const float ruleTop = std::round(top + wordFont.pixels + 4.0f * scale);
  const float ruleLeft = std::round(anchorX - fittedRuleWidth * 0.5f);
  drawList->AddRectFilled(
      ImVec2{ruleLeft, ruleTop},
      ImVec2{ruleLeft + fittedRuleWidth, ruleTop + ruleHeight},
      IM_COL32(255, 255, 255, static_cast<int>(alpha * 51.0f)));
  if (callout.rule > 0.0f) {
    drawList->AddRectFilled(
        ImVec2{ruleLeft, ruleTop},
        ImVec2{ruleLeft + std::round(fittedRuleWidth * callout.rule), ruleTop + ruleHeight},
        hudColor(HUD_GOLD, alpha));
  }

  const HudTeamColors &team = hudTeamColors(callout.isTeam0);
  const float fittedSquare = std::round(square * fit);
  const float subTop = ruleTop + ruleHeight + 6.0f * scale;
  float x = std::round(anchorX - subWidth * fit * 0.5f);
  const float squareTop = std::round(subTop + (subFont.pixels - fittedSquare) * 0.5f);
  drawList->AddRectFilled(
      ImVec2{x, squareTop},
      ImVec2{x + fittedSquare, squareTop + fittedSquare},
      hudColor(team.accent, alpha));
  x += fittedSquare + gap * fit;
  hudDrawOutlinedText(drawList, subFont, ImVec2{x, subTop - scale}, team.name, alpha, callout.player);
  x += (playerWidth + gap) * fit;
  hudDrawOutlinedText(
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
    if (std::chrono::steady_clock::now() - hudFramePublishedAt > HUD_FRAME_MAX_AGE) {
      return;
    }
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
        hudColor(team.accent, tag.alpha),
        rounding,
        ImDrawCornerFlags_Bot);
    hudDrawText(
        drawList,
        smallFont,
        ImVec2{min.x + paddingX, min.y + paddingY - scale},
        HUD_TEXT,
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
        display,
        frame.calloutY * display.y,
        scale,
        resolveFont(frame.calloutFont, 60.0f * scale),
        resolveFont(frame.calloutSubFont, 21.0f * scale));
  }

  const bool alignRight = frame.anchorX >= 0.5f;
  const float anchorX = std::round(frame.anchorX * display.x);
  float cursorY = std::round(frame.anchorY * display.y);

  // The stats panel would cover the chip; its scope label carries the mode.
  if (!frame.status.empty() && frame.statusAlpha > 0.01f && !frame.stats.open) {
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
    const float height = std::round(32.0f * scale);
    const float rowGap = 5.0f * scale;
    if (alpha > 0.01f) {
      const HudTeamColors &team = hudTeamColors(toast.isTeam0);
      const float skew = std::round(height * 0.30f);
      const float accentWidth = 5.0f * scale;
      const float paddingX = 11.0f * scale;
      const float gap = 9.0f * scale;
      const float liveDotWidth = toast.span ? 11.0f * scale : 0.0f;
      const HudFont &detailFont = toast.span ? nameFont : smallFont;
      const float labelWidth = hudTextWidth(labelFont, toast.label);
      const float detailWidth = hudTextWidth(detailFont, toast.detail);
      const float nameWidth = hudTextWidth(nameFont, toast.player);
      const float detailBlock =
          toast.detail.empty() ? 0.0f : gap + liveDotWidth + detailWidth;
      const float width = accentWidth + paddingX + labelWidth + detailBlock +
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

      // Text sits on the parallelogram's centre line, so shift it by half
      // the skew to stay optically centred between the slanted edges.
      float textX = left + skew * 0.5f + accentWidth + paddingX;
      const float labelY = top + (height - labelFont.pixels) * 0.5f - scale;
      hudDrawText(drawList, labelFont, ImVec2{textX, labelY}, HUD_TEXT, alpha, toast.label);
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
    const HudFont valueFont = resolveFont(frame.valueFont, 23.0f * scale);
    const HudFont monoFont = resolveFont(frame.monoFont, 14.0f * scale);
    // Rocket League's scoreboards use a centered 16:9 viewport on ultrawide displays.
    const ImVec2 statsViewport{
        frame.stats.postGame || frame.stats.replacingScoreboard ? hudReferenceWidth(display)
                                                               : display.x,
        display.y,
    };
    const float viewportLeft = (display.x - statsViewport.x) * 0.5f;
    std::vector<HudStatsControl> controls;
    auto drawPanel = [&](ImDrawList *target, float factor) {
      auto resize = [factor](HudFont font) {
        font.pixels *= factor;
        return font;
      };
      return hudDrawStatsPanel(
          target,
          frame.stats,
          statsViewport,
          viewportLeft,
          scale * factor,
          resize(labelFont),
          resize(nameFont),
          resize(smallFont),
          resize(valueFont),
          resize(monoFont),
          target && frame.stats.clickable ? &controls : nullptr);
    };
    const ImVec2 size = drawPanel(nullptr, 1.0f);
    // Post-game, its top is pinned over the game's scoreboard; long pages shrink to fit.
    const float heightLimit =
        frame.stats.postGame ? HUD_POST_GAME_BOTTOM - HUD_POST_GAME_TOP : 0.94f;
    const float widthLimit = frame.stats.postGame ? 0.735f : 0.96f;
    const float factor = std::clamp(
        std::min(display.y * heightLimit / size.y, statsViewport.x * widthLimit / size.x),
        0.5f,
        1.0f);
    drawPanel(drawList, factor);
    std::lock_guard lock(hudMutex);
    hudStatsControls = std::move(controls);
    hudStatsControlsPage = frame.stats.page;
    hudStatsControlsRenderedAt = std::chrono::steady_clock::now();
  }
}
