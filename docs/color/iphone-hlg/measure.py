"""QuickTime screenshot proof for FilmCraft's iPhone HLG mode.

Run with python3.14 and --work-root after rendering the same two frames from
FilmCraft as report/before_qt_t{36_9,2}.png and
report/after_qt_t{36_9,2}.png under that work root.
The 36.9 s frame was used for fitting; the 2.0 s frame is held out.
"""
from __future__ import annotations

import hashlib
import json
import argparse
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from skimage.color import deltaE_ciede2000, rgb2lab

WIDTH, HEIGHT = 1920, 1080
# Rectangles in normalized 1920x1080 frame coordinates, selected before
# measuring the actual after renders. They avoid sharp edges and moving mouths.
ROIS = {
    "36_9": {
        "skin": [(760, 345, 835, 420)],
        "walls": [(455, 245, 585, 395), (560, 60, 675, 380),
                  (1170, 260, 1430, 500)],
    },
    "2": {
        "skin": [(680, 350, 750, 440)],
        "walls": [(345, 230, 420, 355), (1030, 235, 1200, 400)],
    },
}
FRAMES = {
    "36_9": {
        "seconds": 36.9,
        "role": "fit",
        "reference": "quicktime_IMG1296_36.9s.webp",
        "crop": (0, 0, 2000, 1127),
    },
    "2": {
        "seconds": 2.0,
        "role": "held_out",
        "reference": "quicktime_IMG1296_02.0s_finder-window.webp",
        "crop": (20, 50, 1980, 1152),
    },
}


def image_rgb(path: Path, crop=None) -> np.ndarray:
    with Image.open(path) as im:
        im = im.convert("RGB")
        if crop is not None:
            im = im.crop(crop)
        if im.size != (WIDTH, HEIGHT):
            im = im.resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS)
        return np.asarray(im, dtype=np.float32) / 255.0


def mask_for(frame: str, region: str) -> np.ndarray:
    mask = np.zeros((HEIGHT, WIDTH), dtype=bool)
    if region == "overall":
        mask[:, :] = True
    else:
        for x0, y0, x1, y1 in ROIS[frame][region]:
            mask[y0:y1, x0:x1] = True
    return mask


def compare(candidate: np.ndarray, reference: np.ndarray, mask: np.ndarray) -> dict:
    # Stripe computation avoids holding multiple full-resolution Lab arrays.
    n = 0
    total_de = 0.0
    signed_h = 0.0
    abs_h = 0.0
    hue_n = 0
    signed_c = 0.0
    abs_c = 0.0
    signed_l = 0.0
    for top in range(0, HEIGHT, 128):
        bottom = min(top + 128, HEIGHT)
        m = mask[top:bottom]
        ref = rgb2lab(reference[top:bottom])
        got = rgb2lab(candidate[top:bottom])
        de = deltaE_ciede2000(ref, got)
        cr = np.hypot(ref[..., 1], ref[..., 2])
        cg = np.hypot(got[..., 1], got[..., 2])
        dh = np.degrees(np.arctan2(
            np.sin(np.arctan2(got[..., 2], got[..., 1]) -
                   np.arctan2(ref[..., 2], ref[..., 1])),
            np.cos(np.arctan2(got[..., 2], got[..., 1]) -
                   np.arctan2(ref[..., 2], ref[..., 1])),
        ))
        valid_h = m & (cr >= 2.0) & (cg >= 2.0)
        k = int(m.sum())
        n += k
        total_de += float(de[m].sum())
        signed_c += float((cg[m] - cr[m]).sum())
        abs_c += float(np.abs(cg[m] - cr[m]).sum())
        signed_l += float((got[..., 0][m] - ref[..., 0][m]).sum())
        hue_n += int(valid_h.sum())
        signed_h += float(dh[valid_h].sum())
        abs_h += float(np.abs(dh[valid_h]).sum())
    return {
        "pixels": n,
        "meanDeltaE2000": round(total_de / n, 3),
        "meanSignedLStarDifference": round(signed_l / n, 3),
        "meanSignedChromaDifference": round(signed_c / n, 3),
        "meanAbsoluteChromaDifference": round(abs_c / n, 3),
        "hueComparablePixels": hue_n,
        "meanSignedHueDifferenceDegrees": round(signed_h / hue_n, 3) if hue_n else None,
        "meanAbsoluteHueDifferenceDegrees": round(abs_h / hue_n, 3) if hue_n else None,
    }


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while block := f.read(1024 * 1024):
            h.update(block)
    return h.hexdigest()


def mean_rgb8(image: np.ndarray, mask: np.ndarray) -> list[int]:
    """Only aggregate display RGB is kept; no reference frame pixels are shipped."""
    return [int(round(float(v) * 255.0)) for v in image[mask].mean(axis=0)]


def evidence_sheet(frame: str, swatches: dict, values: dict,
                   evidence_dir: Path) -> str:
    """Draw a numerical comparison without copying any private image pixels."""
    image = Image.new("RGB", (1100, 490), (250, 250, 248))
    draw = ImageDraw.Draw(image)
    title_font = ImageFont.load_default(size=26)
    body_font = ImageFont.load_default(size=19)
    small_font = ImageFont.load_default(size=16)
    role = "fit" if frame == "36_9" else "held out"
    time = "36.9 s" if frame == "36_9" else "2.0 s"
    draw.text((30, 20), f"QuickTime color comparison | {time} ({role})",
              fill=(25, 31, 38), font=title_font)
    draw.text((30, 64), "Mean display color in each region; bars show mean CIEDE2000 error",
              fill=(80, 86, 92), font=small_font)
    regions = ("overall", "skin", "walls")
    for index, region in enumerate(regions):
        top = 110 + index * 118
        draw.text((30, top), region.title(), fill=(25, 31, 38), font=body_font)
        for column, label in enumerate(("reference", "before", "after")):
            left = 155 + column * 135
            color = tuple(swatches[label][region])
            draw.rectangle((left, top, left + 110, top + 54), fill=color,
                           outline=(100, 100, 100), width=1)
            draw.text((left, top + 62), label.title(), fill=(45, 50, 55), font=small_font)
        for offset, label, color in ((0, "before", (218, 104, 88)),
                                     (28, "after", (65, 139, 120))):
            value = values[label][region]["meanDeltaE2000"]
            left = 595
            y = top + offset
            width = max(1, round(270 * min(value, 16.0) / 16.0))
            draw.rectangle((left, y, left + width, y + 18), fill=color)
            draw.text((880, y - 1), f"{label.title()}  {value:.3f}",
                      fill=(35, 40, 45), font=small_font)
        draw.line((30, top + 104, 1070, top + 104), fill=(214, 218, 218))
    draw.text((30, 466), "Aggregate swatches only. Private frames and screenshots are not in the repository.",
              fill=(80, 86, 92), font=small_font)
    output = evidence_dir / f"summary_qt_t{frame}.png"
    image.save(output, optimize=True)
    return output.name


def comparison_png(frame: str, ref: np.ndarray, before: np.ndarray,
                   after: np.ndarray, values: dict, report_dir: Path) -> str:
    scale = 0.5
    panel_w, panel_h = int(WIDTH * scale), int(HEIGHT * scale)
    strip_h = 60
    sheet = Image.new("RGB", (panel_w * 3, panel_h + strip_h), (24, 24, 24))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(size=20)
    panels = [
        ("QuickTime reference", ref),
        (f"Before  ΔE {values['before']['overall']['meanDeltaE2000']:.2f}", before),
        (f"After  ΔE {values['after']['overall']['meanDeltaE2000']:.2f}", after),
    ]
    for i, (label, rgb) in enumerate(panels):
        im = Image.fromarray(np.clip(np.rint(rgb * 255), 0, 255).astype(np.uint8))
        im = im.resize((panel_w, panel_h), Image.Resampling.LANCZOS)
        sheet.paste(im, (panel_w * i, strip_h))
        draw.text((panel_w * i + 16, 19), label, font=font, fill=(245, 245, 245))
    out = report_dir / f"comparison_qt_t{frame}.png"
    sheet.save(out, optimize=True)
    return out.name


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work-root", required=True, type=Path,
                        help="private work folder containing report/ and qt-reference/")
    parser.add_argument("--evidence-dir", type=Path,
                        help="optional directory for privacy-safe summaries")
    args = parser.parse_args()
    root = args.work_root.resolve()
    report_dir = root / "report"
    reference_dir = root / "qt-reference"
    report_dir.mkdir(parents=True, exist_ok=True)
    evidence_dir = args.evidence_dir.resolve() if args.evidence_dir else None
    if evidence_dir is not None:
        evidence_dir.mkdir(parents=True, exist_ok=True)
    report = {
        "source": "private IMG_1296.MOV, iPhone HLG BT.2020 with Dolby Vision 8.4; read in place, never copied",
        "reference": "Chey's QuickTime Player screenshots; both WebPs embed an sRGB ICC profile (verified with Pillow ImageCms)",
        "fit": {
            "frameSeconds": 36.9,
            "heldOutFrameSeconds": 2.0,
            "curve": "For working Y <= 0.75: Y_out = 0.7032 * Y^1.1530. Above 0.75: cubic Hermite from fitted value and slope at 0.75 to (1,1) with zero endpoint slope; clamp at 1. Shared multiplier Y_out / Y_in is applied to linear RGB.",
            "caution": "The final metrics use actual FilmCraft renders, not an offline simulation of this curve.",
        },
        "method": {
            "color": "sRGB RGB to CIELAB D65; mean CIEDE2000 across matched pixels",
            "registration": "QuickTime 36.9 s full-frame 2000x1127 scaled to 1920x1080. At 2.0 s crop the Finder window screenshot at (20,50) to 1960x1102, then scale to 1920x1080. No geometric or temporal warping.",
            "skinAndWalls": "Fixed rectangular regions in 1920x1080 coordinates; see frame rois. Walls combine neutral beige wall and whiteboard.",
            "overall": "All 1920x1080 pixels, including compression, frame alignment and moving-subject differences. The 2 s QuickTime crop includes a small HDR badge and rounded window corners.",
            "hue": "Signed wrapped CIELCh hue angle difference, candidate minus reference. Pixels with C* < 2 in either image are excluded because hue is unstable near neutral. Mean absolute hue is also reported.",
            "chroma": "CIELCh C* difference, candidate minus reference, over every region pixel; mean absolute chroma is also reported.",
            "luminance": "Lab L* difference, candidate minus reference.",
            "beforeCommit": "93639f9df",
        },
        "frames": {},
    }
    for frame, info in FRAMES.items():
        refpath = reference_dir / info["reference"]
        beforepath = report_dir / f"before_qt_t{frame}.png"
        afterpath = report_dir / f"after_qt_t{frame}.png"
        ref = image_rgb(refpath, info["crop"])
        before = image_rgb(beforepath)
        after = image_rgb(afterpath)
        values = {}
        for label, rgb in (("before", before), ("after", after)):
            values[label] = {region: compare(rgb, ref, mask_for(frame, region))
                             for region in ("overall", "skin", "walls")}
        swatches = {
            label: {region: mean_rgb8(rgb, mask_for(frame, region))
                    for region in ("overall", "skin", "walls")}
            for label, rgb in (("reference", ref), ("before", before),
                               ("after", after))
        }
        report["frames"][frame] = {
            "seconds": info["seconds"], "role": info["role"],
            "reference": str(refpath.relative_to(root)),
            "beforeImage": str(beforepath.relative_to(root)),
            "afterImage": str(afterpath.relative_to(root)),
            "referenceSha256": sha256(refpath),
            "beforeSha256": sha256(beforepath),
            "afterSha256": sha256(afterpath),
            "rois": ROIS[frame],
            "metrics": values,
            "meanDisplayRgb8": swatches,
            "comparisonPng": comparison_png(frame, ref, before, after, values, report_dir),
        }
        if evidence_dir is not None:
            report["frames"][frame]["summaryPng"] = evidence_sheet(
                frame, swatches, values, evidence_dir)
        print(frame, {label: {reg: d["meanDeltaE2000"]
                              for reg, d in values[label].items()}
                      for label in ("before", "after")}, flush=True)
    (report_dir / "metrics.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
