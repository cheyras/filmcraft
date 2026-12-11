# iPhone HLG / QuickTime color evidence

This folder records the comparison of FilmCraft's iPhone HLG mode with two
paused QuickTime frames from the private `IMG_1296.MOV`. The 36.9 s frame was
used to fit the indoor midtone curve; the 2.0 s frame was held out. The curve
uses `0.7032 × Y^1.1530` through working luminance 0.75, then a cubic Hermite
shoulder to (1, 1) with zero endpoint slope. The
[measurement data](metrics.json) includes mean CIEDE2000, signed and absolute
CIELCh hue and chroma differences, mean L* and L* differences, region masks,
pixel counts, and SHA-256 hashes of the inputs. The two [fit](summary_qt_t36_9.png)
and [held-out](summary_qt_t2.png) sheets show aggregate region colors and error
bars. They contain no frame pixels.

The private QuickTime screenshots, source footage, individual FilmCraft renders,
and full-frame comparison sheets remain in the director's local work folder.
Repository asset rules require openly licensed media and exclude third-party
marks, so the original frame images cannot be committed. The aggregate sheets
are original diagrams licensed with the project.

## Highlights

The same highlight mask is used for all four images. It includes pixels at or
above the QuickTime frame's 98th percentile of display-linear Rec.709
luminance, including ties. It also includes pixels where the after render is
above the QuickTime curve's output at working luminance 0.75 (about 0.505
display-linear). This second test estimates shoulder membership from the
8-bit render. Pixels near the cutoff are subject to quantization.

Each FilmCraft cell shows mean L* and mean ΔE2000 against QuickTime.

| Frame | Pixels | QuickTime L* | origin/main L* / ΔE2000 | 93639f9df L* / ΔE2000 | After L* / ΔE2000 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 36.9 s, fit | 105,703 | 77.632 | 97.749 / 13.077 | 90.183 / 8.734 | 78.209 / 2.122 |
| 2.0 s, held out | 85,766 | 78.443 | 97.738 / 12.413 | 90.549 / 8.145 | 78.574 / 1.545 |

These two indoor frames measure bright surfaces and reflections. Sky and
sunlit windows brighter than the highlights in these frames remain unmeasured.

## Recompute

Use Python 3.14 with Pillow, NumPy, and scikit-image. The private work folder
must have `qt-reference/quicktime_IMG1296_36.9s.webp` and
`qt-reference/quicktime_IMG1296_02.0s_finder-window.webp`, plus
`report/before_qt_t36_9.png`, `report/after_qt_t36_9.png`,
`report/before_qt_t2.png`, and `report/after_qt_t2.png`. Render the two
origin/main images to `scratch/main_qt_t36_9.png` and `scratch/main_qt_t2.png`
using the FilmCraft CLI from `57dc82ea2`. The other baseline images are from
`93639f9df`. The measured after images are from `0b58bd2c6`, which introduced
the shoulder used by the current QuickTime transform.

For each revision, use the same SDR Rec.709 sequence at the source dimensions
and frame rate (3840×2160, 30 fps), with the source placed at sequence time
zero, Auto Tone Map enabled, and no effects or color overrides. Render at
`--seconds 36.9` and `--seconds 2` using
`filmcraft-cli --project <project> render --seconds <seconds> --scale 0.5 --out <png>`.
Both screenshots carry an sRGB ICC profile. The script treats their RGB values
as sRGB and converts to CIELAB D65.

```sh
python3.14 docs/color/iphone-hlg/measure.py \
  --work-root "$HOME/Movies/MAKE-BTS-work/filmcraft-hdr" \
  --after-revision 0b58bd2c6 \
  --evidence-dir docs/color/iphone-hlg
cp "$HOME/Movies/MAKE-BTS-work/filmcraft-hdr/report/metrics.json" \
  docs/color/iphone-hlg/metrics.json
```

The script crops the Finder-window screenshot at `(20, 50, 1980, 1152)` and
scales both references to 1920×1080. It performs no geometric or temporal
warping. `report/comparison_qt_t*.png` are the full-frame local review sheets;
`summary_qt_t*.png` are privacy-safe aggregate diagrams. Regenerate the inputs
when rendering changes and supply the measured revision with `--after-revision`.
Overall errors also
include compression, scaling, and frame-motion differences; the fixed skin and
wall regions isolate color more closely.
