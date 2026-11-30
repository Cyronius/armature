# Code ported from resvg

Armature's native SVG rasterizer uses the CPU filter primitives from resvg 0.48.1. Each ported file
keeps its source notice. Both license texts are in [the filter directory](../components/svg/render/filter).
Canvas also uses Gaussian blur code ported from resvg.

## Armature changes

### AR-001: Sample axis-aligned pattern tiles without filtering

- File: `components/svg/render/raster.rs`, originally `src/path.rs` in the vendored renderer.
- Why: Bicubic sampling of a repeated pattern tile blends colors from the opposite edge of the tile into its
  edges. When the pattern maps to the canvas without rotation or skew, sample the tile without filtering.
