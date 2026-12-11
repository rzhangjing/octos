# ew_gis — native wgpu WGS84 globe

A from-scratch GIS renderer built directly on **wgpu 29** and **winit 0.30**.
The current product has one scene mode: a **WGS84 3D globe** with quadtree
LOD imagery, batched vector plotting, labels, PNG icons, MVT overlays, picking
and editing. The former 2D Plane renderer and its world-copy path have been
removed.

## What is implemented

| Area | Details |
| --- | --- |
| Globe | WGS84 ellipsoid, WebMercator imagery tiles, quadtree LOD, frustum and horizon culling, skirts, polar cap; one merged indexed draw |
| Culling | GlobeCullMode selects the globe back-face state; per-edge single-sided skirts; plot fill/line/point shaders and label/icon layout discard the far hemisphere with a pixel-radius margin |
| Camera | Orbit (left drag grabs the ground under the pointer), eye-altitude drag (middle drag), wheel zoom anchored at the surface point, fly-to and fit-bounds |
| Tiles | `xyz` / `tms` / `wms` / `arcgis` / `single` providers, local tile directory, procedural fallback; 512² RGBA8 `texture_2d_array`, 64 layers, async fetch/decode |
| Vector plotting | Points, polylines, polygon fills, rectangles, ellipses, arrows, arcs, curves, sectors and search areas; batched fill/line/point passes with an element geometry cache |
| Labels and icons | Screen-space labels, styled label plates and path text; PNG icon atlas with a built-in 64×64 default sphere; dedicated `PlotIconPass` |
| Picking/editing | CPU screen-space picking, multi-select, box select, drag/vertex/transform handles, delete, undo/redo, copy/paste, grouping and element order |
| MVT | HTTP-template or local MVT tiles, geozero decoding, merged into the plot batches with LRU eviction and a shape cap |
| Screenshot | `EW_GIS_SCREENSHOT=<path>` renders an offscreen PNG |
| HUD | Globe LOD, plot statistics, selection, FPS, frame time and tile statistics |
| Zed host | `Help > ew-gis` embeds the renderer in a GPUI window; a render thread owns a headless viewer and presents readback frames |

## Run

```powershell
# default: WGS84 globe
cargo run -p ew_gis

# offscreen screenshot (waits for visible tiles)
$env:EW_GIS_SCREENSHOT='target\ew-gis-3d.png'
cargo run -p ew_gis -- --frames 30

# from Zed: Help > ew-gis
# ZED_EW_GIS_OPEN=1 opens it at startup
$env:ZED_EW_GIS_OPEN='1'
```

## Controls

| Input | Globe |
| --- | --- |
| Left drag (empty space) | Orbit, carrying the terrain under the pointer |
| Middle drag | Eye altitude (drag down = climb) |
| `Ctrl` + left drag | Tilt (pitch only) |
| Right drag | Zoom (down = out, up = in) |
| Right click | Select the target and request the context menu |
| Left double-click | Focus the hit/selected element |
| Left click on a plot shape | Select and start dragging |
| Left click on a label | Grab the label |
| `Shift` + left drag | Box select |
| `Delete` / `Backspace` | Delete the selection |
| `Ctrl+Z` | Undo the last edit |
| `Esc` | Clear selection; press again to quit |
| Wheel | Zoom anchored at the surface point; one notch ≈ 8.6% of altitude, glided over 0.12 s |

Mouse bindings live in [`input::MouseBindings`](src/input.rs): the default EW
profile keeps Shift+drag for box select, Ctrl+drag for tilt, middle-drag for
eye altitude, and right-drag for zoom. Right-click selects the target before
emitting `ContextMenuRequested`; double-click focuses the hit or selected
element. The host can replace the binding table without touching the gesture
implementation.

Picking is CPU screen-space. Layers are tried in the order **point > polyline >
polygon > sector**; inside a layer the nearest hit wins. A point is picked within
`max(size_px / 2, 7 px)`, a line within `width_px / 2 + 5 px`, and an area when
the cursor is inside its projected outer ring or within `width_px / 2 + 5 px`
of its edge. Far-side shapes are rejected by the same horizon test used by LOD.

## Scripted input

```powershell
# press at a pixel and drag
cargo run -p ew_gis -- --frames 8 --click-at 700,300 --drag-by 400,0 `
  --screenshot target\ew_gis_drag.png

# press at the projected centre of document shape N
cargo run -p ew_gis -- --zoom 8 --frames 14 --click-plot 201 --drag-by 220,-140 `
  --screenshot target\ew_gis_drag_3d.png

# document-level edit + undo
cargo run -p ew_gis -- --select-plot 202 --delete-plot --undo-plot `
  --frames 6 --screenshot target\ew_gis_undo.png

# scripted middle-button altitude drag
cargo run -p ew_gis -- --height-drag 400 --frames 30 `
  --screenshot target\ew-3d-height.png

# anchored wheel zoom
cargo run -p ew_gis -- --wheel 6 --frames 60 `
  --screenshot target\ew-3d-wheel-eased.png
```

`--click-at` / `--click-plot` go through the real mouse handlers. `--height-drag
DY` does the same for the middle button. `--center LON,LAT` sets the initial
globe yaw/pitch before zoom; `--zoom` applies wheel notches immediately, while
`--wheel` uses the eased interactive path. `--zoom-at X,Y` / `--wheel-at X,Y`
anchor the gesture at a pixel. `--select-plot N`, `--move-plot DX,DY`,
`--delete-plot`, `--undo-plot` and `--pick-probe X,Y` provide deterministic
document-level acceptance paths.

## Imagery providers

The default base map is **OpenStreetMap raster tiles, fetched online**.
`--imagery` (or `EW_GIS_IMAGERY`) selects the scheme; the fallback chain is
**online imagery → local tile directory → procedural**. `--offline` keeps local
and procedural sources, `--procedural` forces the generator, and `--online`
never reads the local directory. `--online/--offline/--procedural` are
independent of the imagery scheme.

## Architecture

```text
Viewer
  ├── GlobeCamera / GlobeView
  ├── GlobeScene / GlobePass
  ├── PlotScene / PlotPass
  │     ├── PlotGeometry (WGS84 ECEF)
  │     ├── ElementGeometryCache
  │     └── PlotDocument
  ├── PlotIconPass / IconAtlas
  ├── TextPass / labels
  ├── IconDemo / IconPass
  └── MvtLayer
```

The plot document is independent of the camera. Editing marks the document
dirty; the next `Viewer::update` rebuilds the CPU batches and uploads only when
needed. Camera motion updates uniforms only. Element revisions let unchanged
lines/fills reuse cached geometry; points are regenerated because they are
cheap.

### Public API

```rust
ViewerOptions { width, height, demo, center, zoom, ... } // no mode field
ViewState { center: [f64; 2], altitude_m: f64 }         // center = [yaw, pitch]

PlotGeometry::from_document(document, ellipsoid)
PlotGeometry::from_document_cached(document, ellipsoid, &mut cache)
PlotGeometry::from_shapes(shapes, ellipsoid)

PlotScene::new(gpu, ellipsoid)
PlotScene::with_document(gpu, document, ellipsoid)
PlotScene::update(gpu, ellipsoid)

Renderer::render(encoder, color, depth, plot, icons, globe)
Renderer::draw_calls(plot_draws)
```

There is no `SceneMode`, `PlaneCamera`, `PlaneScene`, `TilePass` or
`plot_copies` in the current API.

## Performance notes

The batched plot path keeps one fill/line/point pass per draw group. On the
development profile, 4000 points and 4000 line segments each render in one pass;
4000 rectangles produce two plot passes (fill + border). Labels dominate
end-to-end frame time at large counts, so keep visible label counts bounded.
Icons use the dedicated atlas pass and do not enter label layout.

## Known limitations

- The globe shows one hemisphere; elements behind the Earth are not visible.
- Near-limb picking and label placement are deliberately conservative.
- Very large label counts are expensive; there is no label virtualization yet.
- Polygon holes are not rendered; only the outer ring participates.
- MVT feature attributes are not yet exposed through picking.

## Roadmap

1. Camera-follow render origin + reverse-Z for near-ground precision.
2. Label virtualization/clustering for large label counts.
3. `.shp` reprojection (`.prj`), polygon holes, MVT attributes.
4. Host-side multi-select and edit polish inside the GPUI window.
