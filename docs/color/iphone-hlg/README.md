# iPhone HLG / QuickTime color evidence

This folder records the comparison of FilmCraft's iPhone HLG mode with two
paused QuickTime frames from the private `IMG_1296.MOV`. The 36.9 s frame was
used to fit the indoor midtone curve; the 2.0 s frame was held out. The curve
uses `0.7032 × Y^1.1530` through working luminance 0.75, then a cubic Hermite
shoulder to (1, 1) with zero endpoint slope. The
[measurement data](metrics.json) includes mean CIEDE2000, signed and absolute
CIELCh hue and chroma differences, L* differences, fixed skin and wall regions,
pixel counts, and SHA-256 hashes of the inputs. The two [fit](summary_qt_t36_9.png)
and [held-out](summary_qt_t2.png) sheets show aggregate region colors and error
bars. They contain no frame pixels.

The private QuickTime screenshots, source footage, individual FilmCraft renders,
and full-frame comparison sheets remain in the director's local work folder.
Repository asset rules require openly licensed media and exclude third-party
marks, so the original frame images cannot be committed. The aggregate sheets
are original diagrams licensed with the project.

## Recompute

Use Python 3.14 with Pillow, NumPy, and scikit-image. The private work folder
must have `qt-reference/quicktime_IMG1296_36.9s.webp` and
`qt-reference/quicktime_IMG1296_02.0s_finder-window.webp`, plus
`report/before_qt_t36_9.png`, `report/after_qt_t36_9.png`,
`report/before_qt_t2.png`, and `report/after_qt_t2.png`. The before images are
FilmCraft output from commit `93639f9df`; the after images must be rendered by
the revision under review. Both screenshots carry an sRGB ICC profile. The
script treats their RGB values as sRGB and converts to CIELAB D65.

```sh
python3.14 docs/color/iphone-hlg/measure.py \
  --work-root "$HOME/Movies/MAKE-BTS-work/filmcraft-hdr" \
  --evidence-dir docs/color/iphone-hlg
cp "$HOME/Movies/MAKE-BTS-work/filmcraft-hdr/report/metrics.json" \
  docs/color/iphone-hlg/metrics.json
```

The script crops the Finder-window screenshot at `(20, 50, 1980, 1152)` and
scales both references to 1920×1080. It performs no geometric or temporal
warping. `report/comparison_qt_t*.png` are the full-frame local review sheets;
`summary_qt_t*.png` are privacy-safe aggregate diagrams. Recompute the inputs
for each code revision before quoting its after values. Overall errors also
include compression, scaling, and frame-motion differences; the fixed skin and
wall regions isolate color more closely.
