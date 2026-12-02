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

float hudLivePulse() {
  return 0.55f + 0.45f * std::sin(static_cast<float>(ImGui::GetTime()) * 7.0f);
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
    const float nameplateClearance = 36.0f * display.y / 1080.0f;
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
}
