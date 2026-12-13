"""
Padada (拍嗒) Official Final App Icon & Tray Icon Generator
Approved Concept: v2 Scheme 3 — 暖橙·拍嗒闪光 (Orange Snap)

Outputs (all in the same directory as this script):
  - icon-1024.png / 512 / 256 / 128 / 64 / 32 / 16.png  (RGBA, transparent background)
  - tray-light-32.png / tray-light-16.png                (Dark monochrome #1F2329 for light taskbar)
  - tray-dark-32.png / tray-dark-16.png                  (White monochrome #FFFFFF for dark taskbar)
  - padada-icon.svg / padada-tray.svg                    (Clean vector SVG sources)
  - preview-final.png                                    (Final showcase & 16px / taskbar verification sheet)

Requirements: Python 3.10+, numpy, Pillow
"""

import math
import os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT_DIR = os.path.dirname(os.path.abspath(__file__))
FONT_REG = r"C:\Windows\Fonts\msyh.ttc"
FONT_BOLD = r"C:\Windows\Fonts\msyhbd.ttc"

# Color palette (Orange Snap)
BG_TOP = "#FDBA74"
BG_MID = "#F97316"
BG_BOT = "#C2410C"
CARD_TOP = "#FFFFFF"
CARD_BOT = "#FFF7ED"
STAR_TOP = "#F97316"
STAR_BOT = "#C2410C"
TRAY_LIGHT_FG = (31, 35, 41)     # #1F2329 on light taskbar
TRAY_DARK_FG = (255, 255, 255)   # #FFFFFF on dark taskbar


# ============================================================
# Sub-pixel SDF Geometry Engine (2x supersampled master)
# ============================================================
def make_grid(size):
    lin = np.arange(size, dtype=np.float32) + 0.5
    yy, xx = np.meshgrid(lin, lin, indexing="ij")
    return xx, yy


def aa_mask(sdf, width=1.15):
    return np.clip(0.5 - sdf / width, 0.0, 1.0)


def sdf_rounded_box(xx, yy, cx, cy, hw, hh, r):
    qx = np.abs(xx - cx) - (hw - r)
    qy = np.abs(yy - cy) - (hh - r)
    out_d = np.sqrt(np.maximum(qx, 0.0) ** 2 + np.maximum(qy, 0.0) ** 2)
    in_d = np.minimum(np.maximum(qx, qy), 0.0)
    return out_d + in_d - r


def sdf_circle(xx, yy, cx, cy, r):
    return np.sqrt((xx - cx) ** 2 + (yy - cy) ** 2) - r


def sdf_soft_star(xx, yy, cx, cy, radius, inner_r, tip_round=0.0):
    """Plump 4-point 'Pa-da!' sparkle star with optional subtle tip rounding."""
    dx = np.abs(xx - cx)
    dy = np.abs(yy - cy)
    # Subtract 4 tangent circles centered at (k, k) from bounding rounded box
    r_eff = radius - tip_round
    in_eff = inner_r - tip_round
    k = r_eff * 0.96
    w = in_eff * 0.70710678
    R = math.sqrt((k - w) ** 2 + (k - w) ** 2)
    box = sdf_rounded_box(xx, yy, cx, cy, r_eff, r_eff, r_eff * 0.14)
    cut = R - np.sqrt((dx - k) ** 2 + (dy - k) ** 2)
    return np.maximum(box, cut) - tip_round


def rot_coords(xx, yy, cx, cy, deg):
    rad = math.radians(deg)
    c, s = math.cos(rad), math.sin(rad)
    dx = xx - cx
    dy = yy - cy
    return cx + dx * c + dy * s, cy - dx * s + dy * c


def hex_rgb(h):
    h = h.lstrip("#")
    return np.array([int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)], dtype=np.float32)


def linear_gradient(xx, yy, c1, c2, x1, y1, x2, y2):
    vx, vy = x2 - x1, y2 - y1
    denom = vx * vx + vy * vy + 1e-12
    t = np.clip(((xx - x1) * vx + (yy - y1) * vy) / denom, 0.0, 1.0)
    return c1[None, None, :] * (1.0 - t[:, :, None]) + c2[None, None, :] * t[:, :, None]


def multi_gradient(xx, yy, stops, x1, y1, x2, y2):
    vx, vy = x2 - x1, y2 - y1
    denom = vx * vx + vy * vy + 1e-12
    t = np.clip(((xx - x1) * vx + (yy - y1) * vy) / denom, 0.0, 1.0)
    out = np.zeros((xx.shape[0], xx.shape[1], 3), dtype=np.float32)
    for i in range(len(stops) - 1):
        t0, c0 = stops[i]
        t1, c1 = stops[i + 1]
        if i == 0:
            m = t <= t1
        elif i == len(stops) - 2:
            m = t > t0
        else:
            m = (t > t0) & (t <= t1)
        lt = np.clip((t - t0) / max(t1 - t0, 1e-6), 0.0, 1.0)
        seg = c0[None, None, :] * (1.0 - lt[:, :, None]) + c1[None, None, :] * lt[:, :, None]
        out = np.where(m[:, :, None], seg, out)
    return out


def over_rgba(dst, src_rgb, src_a):
    sa = np.clip(src_a, 0.0, 1.0)[:, :, None]
    da = dst[:, :, 3:4]
    out_a = sa + da * (1.0 - sa)
    safe_a = np.maximum(out_a, 1e-6)
    out_rgb = (src_rgb * sa + dst[:, :, :3] * da * (1.0 - sa)) / safe_a
    res = np.empty_like(dst)
    res[:, :, :3] = out_rgb
    res[:, :, 3:4] = out_a
    return res


def add_drop_shadow(canvas, mask, color_rgb, opacity, blur_radius, dx=0, dy=16):
    m_img = Image.fromarray((np.clip(mask, 0.0, 1.0) * 255).astype(np.uint8), mode="L")
    if dx != 0 or dy != 0:
        shifted = Image.new("L", m_img.size, 0)
        shifted.paste(m_img, (int(round(dx)), int(round(dy))))
        m_img = shifted
    blurred = m_img.filter(ImageFilter.GaussianBlur(radius=blur_radius))
    sh_a = (np.asarray(blurred, dtype=np.float32) / 255.0) * opacity
    sh_rgb = np.broadcast_to(color_rgb[None, None, :], (canvas.shape[0], canvas.shape[1], 3))
    return over_rgba(canvas, sh_rgb, sh_a)


def to_pil_rgba(canvas):
    out = np.empty((canvas.shape[0], canvas.shape[1], 4), dtype=np.uint8)
    out[:, :, :3] = np.clip(np.round(canvas[:, :, :3]), 0, 255).astype(np.uint8)
    out[:, :, 3] = np.clip(np.round(canvas[:, :, 3] * 255.0), 0, 255).astype(np.uint8)
    return Image.fromarray(out, mode="RGBA")


def render_dashed_marquee(render_size, scale_k=1.0, inset=128.0, radius=156.0,
                          stroke_w=10.5, dash_len=30.0, gap_len=22.0):
    """4-way symmetric dashed rounded-rectangle viewfinder marquee with smooth round caps."""
    # Work in logical 1024 space, draw at render_size * 2 for ultra-smooth caps
    base = 1024.0
    x0, y0 = inset, inset
    x1, y1 = base - inset, base - inset
    r = radius
    straight = (x1 - x0) - 2 * r

    pts = []
    n_arc = 72
    n_line = 72
    for i in range(n_line):
        pts.append((x0 + r + (i / n_line) * straight, y0))
    for i in range(n_arc):
        a = -math.pi / 2 + (i / n_arc) * (math.pi / 2)
        pts.append((x1 - r + r * math.cos(a), y0 + r + r * math.sin(a)))
    for i in range(n_line):
        pts.append((x1, y0 + r + (i / n_line) * straight))
    for i in range(n_arc):
        a = (i / n_arc) * (math.pi / 2)
        pts.append((x1 - r + r * math.cos(a), y1 - r + r * math.sin(a)))
    for i in range(n_line):
        pts.append((x1 - r - (i / n_line) * straight, y1))
    for i in range(n_arc):
        a = math.pi / 2 + (i / n_arc) * (math.pi / 2)
        pts.append((x0 + r + r * math.cos(a), y1 - r + r * math.sin(a)))
    for i in range(n_line):
        pts.append((x0, y1 - r - (i / n_line) * straight))
    for i in range(n_arc):
        a = math.pi + (i / n_arc) * (math.pi / 2)
        pts.append((x0 + r + r * math.cos(a), y0 + r + r * math.sin(a)))

    cum = [0.0]
    for i in range(1, len(pts)):
        cum.append(cum[-1] + math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]))
    total_len = cum[-1] + math.hypot(pts[0][0] - pts[-1][0], pts[0][1] - pts[-1][1])

    period_raw = dash_len + gap_len
    n_dashes = max(8, (int(round(total_len / period_raw)) // 4) * 4)
    period = total_len / n_dashes
    d_len = period * (dash_len / period_raw)

    draw_scale = (render_size / base) * 2.0
    img = Image.new("L", (render_size * 2, render_size * 2), 0)
    dr = ImageDraw.Draw(img)
    sw = max(1, int(round(stroke_w * draw_scale)))
    r_cap = sw / 2.0

    def pt_at(s):
        s = s % total_len
        lo, hi = 0, len(cum) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if cum[mid] <= s:
                lo = mid
            else:
                hi = mid - 1
        nxt = (lo + 1) % len(pts)
        seg = math.hypot(pts[nxt][0] - pts[lo][0], pts[nxt][1] - pts[lo][1])
        frac = (s - cum[lo]) / max(seg, 1e-6)
        return (
            (pts[lo][0] + (pts[nxt][0] - pts[lo][0]) * frac) * draw_scale,
            (pts[lo][1] + (pts[nxt][1] - pts[lo][1]) * frac) * draw_scale,
        )

    offset = -d_len * 0.5
    for k in range(n_dashes):
        s0 = offset + k * period
        s1 = s0 + d_len
        steps = 12
        seg_pts = [pt_at(s0 + (s1 - s0) * (j / steps)) for j in range(steps + 1)]
        dr.line(seg_pts, fill=255, width=sw, joint="curve")
        for ex, ey in (seg_pts[0], seg_pts[-1]):
            dr.ellipse([ex - r_cap, ey - r_cap, ex + r_cap, ey + r_cap], fill=255)

    out = img.resize((render_size, render_size), Image.Resampling.LANCZOS)
    return np.asarray(out, dtype=np.float32) / 255.0


# ============================================================
# Master & Small-Optical Renderer (Orange Snap)
# ============================================================
def render_orange_snap(render_size=2048, small_optical=False):
    """
    Render the approved Orange Snap icon at `render_size` (2048 for 2x supersampled 1024 master).
    All coordinates are authored in logical 1024 space and scaled cleanly.
    """
    k = render_size / 1024.0
    xx_px, yy_px = make_grid(render_size)
    xx = xx_px / k
    yy = yy_px / k
    aa = 1.25 / k

    canvas = np.zeros((render_size, render_size, 4), dtype=np.float32)

    # 1. Full-bleed rounded-square warm sunlit orange gradient (x: 32..992, r=224)
    bg_d = sdf_rounded_box(xx, yy, 512.0, 512.0, 480.0, 480.0, 224.0)
    bg_m = aa_mask(bg_d, aa)
    bg_stops = [(0.0, hex_rgb(BG_TOP)), (0.48, hex_rgb(BG_MID)), (1.0, hex_rgb(BG_BOT))]
    bg_rgb = multi_gradient(xx, yy, bg_stops, 32, 32, 992, 992)
    canvas = over_rgba(canvas, bg_rgb, bg_m)

    # Subtle 1.5px inner rim highlight along top/sides for polished icon finish
    if not small_optical:
        rim = aa_mask(np.abs(bg_d + 2.0) - 1.2, aa) * bg_m
        top_w = np.clip(1.05 - (yy - 32.0) / 560.0, 0.08, 1.0)
        canvas = over_rgba(canvas, np.broadcast_to(np.array([255.0, 255.0, 255.0], dtype=np.float32)[None, None, :],
                                                   (render_size, render_size, 3)), rim * 0.16 * top_w)

    # 2. Dashed selection marquee (omitted in 32/16px optical mode to prevent noisy sub-pixel haze)
    if not small_optical:
        marquee = render_dashed_marquee(render_size, scale_k=k, inset=128.0, radius=156.0,
                                        stroke_w=10.5, dash_len=30.0, gap_len=22.0)
        w_rgb = np.broadcast_to(np.array([255.0, 255.0, 255.0], dtype=np.float32)[None, None, :],
                                (render_size, render_size, 3))
        canvas = over_rgba(canvas, w_rgb, marquee * 0.38 * bg_m)

    # 3. Back tilted translucent card
    bx, by = 364.0, 364.0
    back_hw = 236.0 if not small_optical else 248.0
    brx, bry = rot_coords(xx, yy, bx, by, -10.0)
    back_m = aa_mask(sdf_rounded_box(brx, bry, bx, by, back_hw, back_hw, 96.0), aa) * bg_m

    # 4. Front tilted crisp white screenshot card
    if small_optical:
        fx, fy, front_hw, front_r = 524.0, 526.0, 342.0, 126.0
    else:
        fx, fy, front_hw, front_r = 536.0, 538.0, 308.0, 124.0
    frx, fry = rot_coords(xx, yy, fx, fy, 5.0)
    front_m = aa_mask(sdf_rounded_box(frx, fry, fx, fy, front_hw, front_hw, front_r), aa)

    # Soft unified stack shadow
    shadow_col = hex_rgb(BG_BOT) * 0.35
    canvas = add_drop_shadow(canvas, np.maximum(back_m * 0.55, front_m), shadow_col,
                             opacity=0.33, blur_radius=22.0 * k, dx=0.0, dy=16.0 * k)

    # Paint back card
    chip_rgb = linear_gradient(xx, yy, hex_rgb(CARD_TOP), hex_rgb(CARD_BOT), 180, 180, 840, 840)
    canvas = over_rgba(canvas, chip_rgb, back_m * 0.52)

    # Subtle lift shadow under front card
    canvas = add_drop_shadow(canvas, front_m, shadow_col,
                             opacity=0.18, blur_radius=14.0 * k, dx=0.0, dy=8.0 * k)

    # Paint front white card
    front_rgb = linear_gradient(frx, fry, hex_rgb(CARD_TOP), hex_rgb(CARD_BOT),
                                fx - front_hw, fy - front_hw, fx - front_hw, fy + front_hw)
    canvas = over_rgba(canvas, front_rgb, front_m)

    # 5. Central "Pa-da!" plump 4-point shutter flash stars (true crisp tips matching approved v2)
    if not small_optical:
        star_big = sdf_soft_star(frx, fry, fx - 28.0, fy + 22.0, 206.0, 86.0, tip_round=0.0)
        star_sm = sdf_soft_star(frx, fry, fx + 138.0, fy - 128.0, 82.0, 35.0, tip_round=0.0)
        dot = sdf_circle(frx, fry, fx + 144.0, fy + 122.0, 26.0)
        star_sdf = np.minimum(np.minimum(star_big, star_sm), dot)
    else:
        # Optical bold star for crisp 32px / 16px readability (clean dual star, no tiny dot clutter)
        star_big = sdf_soft_star(frx, fry, fx - 24.0, fy + 22.0, 224.0, 102.0, tip_round=0.0)
        star_sm = sdf_soft_star(frx, fry, fx + 142.0, fy - 128.0, 92.0, 44.0, tip_round=0.0)
        star_sdf = np.minimum(star_big, star_sm)

    star_m = aa_mask(star_sdf, aa) * front_m
    star_col = linear_gradient(frx, fry, hex_rgb(STAR_TOP), hex_rgb(STAR_BOT),
                               fx - 140.0, fy - 140.0, fx + 160.0, fy + 160.0)
    canvas = over_rgba(canvas, star_col, star_m)

    # Clean clip to outer rounded square
    canvas[:, :, 3] *= bg_m
    return to_pil_rgba(canvas)


# ============================================================
# Monochrome Tray Icons (16px & 32px pixel-grid crisp)
# ============================================================
def render_tray_icon(size, fg_rgb):
    """Pixel-aligned monochrome 'Pa-da!' dual-spark tray icon for light/dark taskbars."""
    ss = 8  # 8x supersampling for ultra-crisp 16px/32px edges
    N = size * ss
    xx, yy = make_grid(N)
    gx = xx / (N / 16.0)
    gy = yy / (N / 16.0)
    scale = N / 16.0

    # Tuned specifically so 16x16 has solid core and clear separation between big & mini stars
    if size <= 16:
        s1 = sdf_soft_star(gx, gy, 6.6, 8.9, 5.9, 2.55, tip_round=0.28)
        s2 = sdf_soft_star(gx, gy, 12.6, 3.6, 2.65, 1.20, tip_round=0.16)
    else:
        s1 = sdf_soft_star(gx, gy, 6.7, 8.8, 5.85, 2.45, tip_round=0.22)
        s2 = sdf_soft_star(gx, gy, 12.6, 3.6, 2.6, 1.12, tip_round=0.14)
    sdf = np.minimum(s1, s2)

    mask = aa_mask(sdf * scale, 1.1)
    rgba = np.zeros((N, N, 4), dtype=np.uint8)
    rgba[:, :, 0] = fg_rgb[0]
    rgba[:, :, 1] = fg_rgb[1]
    rgba[:, :, 2] = fg_rgb[2]
    rgba[:, :, 3] = np.clip(np.round(mask * 255.0), 0, 255).astype(np.uint8)
    return Image.fromarray(rgba, mode="RGBA").resize((size, size), Image.Resampling.LANCZOS)


# ============================================================
# Clean Vector SVG Exports (matching 1024 geometry 1:1)
# ============================================================
def star_svg_path(cx, cy, r, inner_r):
    """Smooth cubic-bezier 4-point sparkle star path centered at (cx, cy)."""
    # Control handle length creates exact plump concave waist passing near (inner_r * 0.707)
    w = inner_r * 0.70710678
    # For quadratic Q(cx+w, cy-w) from (cx, cy-r) to (cx+r, cy), midpoint is 0.25*(0+r)+0.5*w
    # Solve control point c so curve passes cleanly through (cx+w, cy-w):
    # Midpoint of quadratic B(0.5) = 0.25*P0 + 0.5*C + 0.25*P2 = (cx+w, cy-w)
    # => C_x = 2*w - 0.5*r + cx, C_y = cy - (2*w - 0.5*r)
    q = 2.0 * w - 0.5 * r
    return (
        f"M {cx:.1f} {cy - r:.1f} "
        f"Q {cx + q:.1f} {cy - q:.1f} {cx + r:.1f} {cy:.1f} "
        f"Q {cx + q:.1f} {cy + q:.1f} {cx:.1f} {cy + r:.1f} "
        f"Q {cx - q:.1f} {cy + q:.1f} {cx - r:.1f} {cy:.1f} "
        f"Q {cx - q:.1f} {cy - q:.1f} {cx:.1f} {cy - r:.1f} Z"
    )


def write_vector_svgs():
    # 1. Main app icon SVG
    big_path = star_svg_path(-28.0, 22.0, 206.0, 92.0)
    sm_path = star_svg_path(138.0, -128.0, 82.0, 38.0)
    icon_svg = f"""<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{BG_TOP}"/>
      <stop offset="48%" stop-color="{BG_MID}"/>
      <stop offset="100%" stop-color="{BG_BOT}"/>
    </linearGradient>
    <linearGradient id="card" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{CARD_TOP}"/>
      <stop offset="100%" stop-color="{CARD_BOT}"/>
    </linearGradient>
    <linearGradient id="spark" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{STAR_TOP}"/>
      <stop offset="100%" stop-color="{STAR_BOT}"/>
    </linearGradient>
    <filter id="cardShadow" x="-20%" y="-20%" width="140%" height="140%">
      <feGaussianBlur in="SourceAlpha" stdDeviation="20"/>
      <feOffset dx="0" dy="16"/>
      <feComponentTransfer><feFuncA type="linear" slope="0.32"/></feComponentTransfer>
      <feMerge>
        <feMergeNode/>
        <feMergeNode in="SourceGraphic"/>
      </feMerge>
    </filter>
    <clipPath id="outerClip">
      <rect x="32" y="32" width="960" height="960" rx="224" ry="224"/>
    </clipPath>
  </defs>

  <g clip-path="url(#outerClip)">
    <!-- Sunlit orange rounded-square backdrop -->
    <rect x="32" y="32" width="960" height="960" rx="224" ry="224" fill="url(#bg)"/>
    <rect x="34" y="34" width="956" height="956" rx="222" ry="222"
          fill="none" stroke="#FFFFFF" stroke-opacity="0.16" stroke-width="2.5"/>

    <!-- Dashed viewfinder selection marquee -->
    <rect x="128" y="128" width="768" height="768" rx="156" ry="156"
          fill="none" stroke="#FFFFFF" stroke-opacity="0.38" stroke-width="10.5"
          stroke-linecap="round" stroke-dasharray="30 22"/>

    <!-- Layered tilted screenshot cards + Pa-da sparkle mark -->
    <g filter="url(#cardShadow)">
      <g transform="translate(364 364) rotate(-10)">
        <rect x="-236" y="-236" width="472" height="472" rx="96" ry="96"
              fill="url(#card)" opacity="0.52"/>
      </g>
      <g transform="translate(536 538) rotate(5)">
        <rect x="-308" y="-308" width="616" height="616" rx="124" ry="124" fill="url(#card)"/>
        <path d="{big_path}" fill="url(#spark)"/>
        <path d="{sm_path}" fill="url(#spark)"/>
        <circle cx="144" cy="122" r="26" fill="url(#spark)"/>
      </g>
    </g>
  </g>
</svg>
"""
    with open(os.path.join(OUT_DIR, "padada-icon.svg"), "w", encoding="utf-8") as f:
        f.write(icon_svg)

    # 2. Monochrome tray icon SVG (uses currentColor for easy theming)
    t_big = star_svg_path(6.7, 8.8, 5.85, 2.55)
    t_sm = star_svg_path(12.6, 3.6, 2.6, 1.18)
    tray_svg = f"""<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 16 16">
  <path d="{t_big}" fill="currentColor"/>
  <path d="{t_sm}" fill="currentColor"/>
</svg>
"""
    with open(os.path.join(OUT_DIR, "padada-tray.svg"), "w", encoding="utf-8") as f:
        f.write(tray_svg)


# ============================================================
# Final Verification & Showcase Sheet
# ============================================================
def load_font(path, size):
    try:
        return ImageFont.truetype(path, size)
    except Exception:
        return ImageFont.load_default()


def build_final_preview(imgs, trays):
    W, H = 1880, 1180
    sheet = Image.new("RGBA", (W, H), (244, 246, 250, 255))
    draw = ImageDraw.Draw(sheet)

    f_h1 = load_font(FONT_BOLD, 36)
    f_sub = load_font(FONT_REG, 19)
    f_h2 = load_font(FONT_BOLD, 22)
    f_body = load_font(FONT_REG, 16)
    f_sm = load_font(FONT_REG, 14)
    f_xs = load_font(FONT_REG, 13)

    # Header
    draw.rectangle([0, 0, W, 118], fill=(24, 27, 34, 255))
    draw.text((48, 24), "Padada（拍嗒）应用图标最终定稿 — 暖橙·拍嗒闪光（Orange Snap）", font=f_h1, fill=(255, 255, 255, 255))
    draw.text(
        (48, 76),
        "2× 超采样 1024 母版精修 · 7 档彩色全尺寸（1024→16）· 浅/深任务栏托盘单色版（16/32）· 附 SVG 矢量源与复现脚本",
        font=f_sub, fill=(180, 188, 204, 255),
    )

    # Left Hero Card: 1024 Master on Split Light/Dark Wallpaper
    lx, ly, lw, lh = 48, 152, 560, 620
    draw.rounded_rectangle([lx, ly, lx + lw, ly + lh], radius=20, fill=(255, 255, 255, 255),
                           outline=(222, 226, 235, 255), width=2)
    draw.text((lx + 28, ly + 22), "1024 母版精修预览（浅色 / 深色壁纸对照）", font=f_h2, fill=(24, 28, 36, 255))

    sx, sy, sw, sh = lx + 28, ly + 68, lw - 56, 420
    split = Image.new("RGBA", (sw, sh), (240, 243, 248, 255))
    ImageDraw.Draw(split).rectangle([sw // 2, 0, sw, sh], fill=(24, 27, 34, 255))
    rmask = Image.new("L", (sw, sh), 0)
    ImageDraw.Draw(rmask).rounded_rectangle([0, 0, sw - 1, sh - 1], radius=16, fill=255)
    split.putalpha(rmask)
    sheet.alpha_composite(split, (sx, sy))
    draw.rounded_rectangle([sx, sy, sx + sw, sy + sh], radius=16, outline=(218, 224, 234, 255), width=2)

    hero340 = imgs[1024].resize((340, 340), Image.Resampling.LANCZOS)
    sheet.alpha_composite(hero340, (sx + (sw - 340) // 2, sy + (sh - 340) // 2 - 4))
    draw.text((sx + 16, sy + sh - 30), "浅色壁纸", font=f_sm, fill=(96, 104, 120, 255))
    draw.text((sx + sw - 74, sy + sh - 30), "深色壁纸", font=f_sm, fill=(182, 190, 206, 255))

    # Color swatches inside left card bottom
    swatches = [
        ("#FDBA74", "暖橙顶光"), ("#F97316", "品牌主橙"),
        ("#C2410C", "焦橘深色"), ("#FFF7ED", "柔白卡片"),
    ]
    px = lx + 28
    py = ly + 516
    for hx, name in swatches:
        rgb = tuple(int(hx.lstrip("#")[i:i+2], 16) for i in (0, 2, 4)) + (255,)
        draw.rounded_rectangle([px, py, px + 36, py + 36], radius=8, fill=rgb, outline=(204, 210, 222, 255))
        draw.text((px + 44, py + 1), name, font=f_sm, fill=(36, 42, 54, 255))
        draw.text((px + 44, py + 20), hx, font=f_xs, fill=(116, 124, 140, 255))
        px += 128

    # Right Top Card: All 7 App Icon Sizes (512->16 actual / scaled)
    rx, ry, rw = 640, 152, W - 640 - 48
    rh1 = 304
    draw.rounded_rectangle([rx, ry, rx + rw, ry + rh1], radius=20, fill=(255, 255, 255, 255),
                           outline=(222, 226, 235, 255), width=2)
    draw.text((rx + 28, ry + 22), "彩色应用图标全尺寸阶梯（1024/512/256/128/64/32/16）", font=f_h2, fill=(24, 28, 36, 255))
    draw.text((rx + 28, ry + 54), "64px 及以上含柔和虚线选区框；32px / 16px 启用小尺寸光学精修（隐去细虚线、加大白卡与四芒星）",
              font=f_sm, fill=(104, 112, 128, 255))

    # Display 160(repr 1024/512), 128, 64, 32, 16 side by side
    step_items = [
        (160, "1024 / 512", imgs[1024].resize((160, 160), Image.Resampling.LANCZOS)),
        (128, "256 / 128", imgs[128]),
        (64, "64px", imgs[64]),
        (32, "32px", imgs[32]),
        (16, "16px", imgs[16]),
    ]
    ix = rx + 36
    base_y = ry + 252
    for disp_sz, lbl, im in step_items:
        sheet.alpha_composite(im, (ix, base_y - disp_sz))
        draw.text((ix, base_y + 10), lbl, font=f_sm, fill=(76, 84, 100, 255))
        ix += disp_sz + 52

    # 8x Nearest-Neighbor Magnifier for 16px App Icon & 16px Tray Icon (proves zero blur/mud!)
    mx = rx + rw - 380
    my = ry + 102
    draw.rounded_rectangle([mx, my, mx + 348, my + 174], radius=14, fill=(247, 249, 252, 255),
                           outline=(226, 230, 238, 255))
    draw.text((mx + 16, my + 12), "16px 实际像素 6× 放大检视（锐利无糊）", font=f_sm, fill=(64, 72, 86, 255))
    app16_z = imgs[16].resize((96, 96), Image.Resampling.NEAREST)
    tl16_z = trays["light-16"].resize((96, 96), Image.Resampling.NEAREST)
    td16_z = trays["dark-16"].resize((96, 96), Image.Resampling.NEAREST)
    sheet.alpha_composite(app16_z, (mx + 18, my + 44))
    draw.text((mx + 34, my + 146), "彩色 16", font=f_xs, fill=(96, 104, 120, 255))
    draw.rounded_rectangle([mx + 128, my + 44, mx + 224, my + 140], radius=8, fill=(238, 242, 248, 255))
    sheet.alpha_composite(tl16_z, (mx + 128, my + 44))
    draw.text((mx + 146, my + 146), "浅栏 16", font=f_xs, fill=(96, 104, 120, 255))
    draw.rounded_rectangle([mx + 236, my + 44, mx + 332, my + 140], radius=8, fill=(26, 29, 36, 255))
    sheet.alpha_composite(td16_z, (mx + 236, my + 44))
    draw.text((mx + 254, my + 146), "深栏 16", font=f_xs, fill=(96, 104, 120, 255))

    # Right Bottom Card: Realistic Windows 11 Light & Dark Taskbar Simulation
    ry2 = ry + rh1 + 28
    rh2 = 288
    draw.rounded_rectangle([rx, ry2, rx + rw, ry2 + rh2], radius=20, fill=(255, 255, 255, 255),
                           outline=(222, 226, 235, 255), width=2)
    draw.text((rx + 28, ry2 + 22), "Windows 11 浅色 / 深色任务栏与系统托盘真实仿真", font=f_h2, fill=(24, 28, 36, 255))

    app24 = imgs[32].resize((24, 24), Image.Resampling.LANCZOS)
    # Light Taskbar
    tb1_y = ry2 + 74
    draw.rounded_rectangle([rx + 28, tb1_y, rx + rw - 28, tb1_y + 78], radius=14,
                           fill=(238, 242, 248, 255), outline=(210, 217, 228, 255), width=1)
    draw.text((rx + 50, tb1_y + 28), "浅色任务栏", font=f_body, fill=(48, 56, 70, 255))
    # Mock centered pinned icons + Padada highlighted
    draw.rounded_rectangle([rx + 210, tb1_y + 15, rx + 258, tb1_y + 63], radius=10,
                           fill=(255, 255, 255, 220), outline=(212, 218, 228, 255))
    sheet.alpha_composite(app24, (rx + 222, tb1_y + 27))
    draw.rounded_rectangle([rx + 228, tb1_y + 57, rx + 240, tb1_y + 60], radius=2, fill=(249, 115, 22, 255))
    draw.text((rx + 272, tb1_y + 29), "固定应用（24px 彩色）", font=f_sm, fill=(88, 96, 112, 255))
    # Tray icons on right
    sheet.alpha_composite(trays["light-32"], (rx + 540, tb1_y + 23))
    draw.text((rx + 582, tb1_y + 29), "托盘 32px（高分屏）", font=f_sm, fill=(88, 96, 112, 255))
    draw.text((rx + 812, tb1_y + 28), "^", font=f_body, fill=(88, 96, 112, 255))
    sheet.alpha_composite(trays["light-16"], (rx + 846, tb1_y + 31))
    draw.text((rx + 874, tb1_y + 29), "托盘 16px（100% DPI）", font=f_sm, fill=(88, 96, 112, 255))
    draw.text((rx + rw - 122, tb1_y + 19), "11:30", font=f_sm, fill=(38, 44, 56, 255))
    draw.text((rx + rw - 134, tb1_y + 40), "2026/12/13", font=f_xs, fill=(88, 96, 112, 255))

    # Dark Taskbar
    tb2_y = tb1_y + 98
    draw.rounded_rectangle([rx + 28, tb2_y, rx + rw - 28, tb2_y + 78], radius=14,
                           fill=(26, 29, 36, 255), outline=(52, 58, 72, 255), width=1)
    draw.text((rx + 50, tb2_y + 28), "深色任务栏", font=f_body, fill=(224, 230, 240, 255))
    draw.rounded_rectangle([rx + 210, tb2_y + 15, rx + 258, tb2_y + 63], radius=10,
                           fill=(44, 49, 60, 255), outline=(66, 73, 88, 255))
    sheet.alpha_composite(app24, (rx + 222, tb2_y + 27))
    draw.rounded_rectangle([rx + 228, tb2_y + 57, rx + 240, tb2_y + 60], radius=2, fill=(251, 146, 60, 255))
    draw.text((rx + 272, tb2_y + 29), "固定应用（24px 彩色）", font=f_sm, fill=(166, 174, 190, 255))
    sheet.alpha_composite(trays["dark-32"], (rx + 540, tb2_y + 23))
    draw.text((rx + 582, tb2_y + 29), "托盘 32px（高分屏）", font=f_sm, fill=(166, 174, 190, 255))
    draw.text((rx + 812, tb2_y + 28), "^", font=f_body, fill=(166, 174, 190, 255))
    sheet.alpha_composite(trays["dark-16"], (rx + 846, tb2_y + 31))
    draw.text((rx + 874, tb2_y + 29), "托盘 16px（100% DPI）", font=f_sm, fill=(166, 174, 190, 255))
    draw.text((rx + rw - 122, tb2_y + 19), "11:30", font=f_sm, fill=(236, 240, 248, 255))
    draw.text((rx + rw - 134, tb2_y + 40), "2026/12/13", font=f_xs, fill=(160, 168, 184, 255))

    # Bottom Spec & Asset Manifest Banner
    by = 804
    bh = H - by - 36
    draw.rounded_rectangle([48, by, W - 48, by + bh], radius=20, fill=(255, 255, 255, 255),
                           outline=(222, 226, 235, 255), width=2)
    draw.text((76, by + 24), "最终交付素材清单与开发接入指引（padada-icons-final）", font=f_h2, fill=(24, 28, 36, 255))

    specs = [
        "1. 彩色应用图标（7 档 PNG，透明通道）：icon-1024.png（2× 超采样精修母版）、icon-512.png、icon-256.png、icon-128.png、icon-64.png、icon-32.png、icon-16.png。",
        "2. 托盘单色图标（4 档 PNG，8× 超采样像素对齐）：浅色任务栏用 tray-light-32.png / tray-light-16.png（#1F2329）；深色任务栏用 tray-dark-32.png / tray-dark-16.png（#FFFFFF）。",
        "3. 矢量与可复现源：padada-icon.svg（主图标标准矢量）、padada-tray.svg（托盘 currentColor 矢量）、generate_final_icons.py（一键无损复现全部位图与 SVG）。",
        "4. 开发打包建议：Windows .ico 建议内嵌 icon-256 / 128 / 64 / 32 / 16（保留 32/16 光学简化版，切勿直接从 1024 粗缩）；macOS .icns 内嵌 1024→16，Menu Bar 模板图标直接用 tray-light-32 / padada-tray.svg。",
        "5. UI 内嵌品牌图标：设置窗口顶栏与关于页直接替换 crates/padada-ui/assets/brand/app-icon.png 为 icon-256.png（或 icon-512.png），无需改动其他布局。",
    ]
    sy_t = by + 68
    for line in specs:
        draw.text((76, sy_t), line, font=f_body, fill=(58, 66, 82, 255))
        sy_t += 48

    out_path = os.path.join(OUT_DIR, "preview-final.png")
    sheet.save(out_path, "PNG")
    print("Saved final preview:", out_path)


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    print("Rendering 2048x2048 supersampled master...")
    master_2x = render_orange_snap(render_size=2048, small_optical=False)
    master_1024 = master_2x.resize((1024, 1024), Image.Resampling.LANCZOS)

    print("Rendering small-optical 1024 source for 32px / 16px...")
    small_src = render_orange_snap(render_size=1024, small_optical=True)

    imgs = {1024: master_1024}
    master_1024.save(os.path.join(OUT_DIR, "icon-1024.png"), "PNG")
    for sz in (512, 256, 128, 64):
        im = master_2x.resize((sz, sz), Image.Resampling.LANCZOS)
        im.save(os.path.join(OUT_DIR, f"icon-{sz}.png"), "PNG")
        imgs[sz] = im

    for sz in (32, 16):
        im = small_src.resize((sz, sz), Image.Resampling.LANCZOS)
        im.save(os.path.join(OUT_DIR, f"icon-{sz}.png"), "PNG")
        imgs[sz] = im

    trays = {}
    for sz in (32, 16):
        tl = render_tray_icon(sz, TRAY_LIGHT_FG)
        td = render_tray_icon(sz, TRAY_DARK_FG)
        tl.save(os.path.join(OUT_DIR, f"tray-light-{sz}.png"), "PNG")
        td.save(os.path.join(OUT_DIR, f"tray-dark-{sz}.png"), "PNG")
        trays[f"light-{sz}"] = tl
        trays[f"dark-{sz}"] = td

    write_vector_svgs()
    build_final_preview(imgs, trays)
    print("All final assets exported successfully to:", OUT_DIR)


if __name__ == "__main__":
    main()
